use crate::region_api::{
    validate_region_batch_request, OmrCoordinate, OmrLayoutRule, RegionBatchLimits,
    RegionBatchRegion, RegionBatchRequest, RegionBatchSheet, RegionMethod, RegionRect, RegionRule,
};
use crate::region_image::{crop_gray_region, decode_source_image, encode_gray_png_bytes};
use crate::region_rules::{resolve_region_rule, RegionRuleRegistry, RuleSource};
use async_trait::async_trait;
use fusion_core::{FusionError, FusionResult};
use omr_engine::{pdf_render::PdfRenderOptions, GrayImageBuffer};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Duration;
use tokio::sync::Semaphore;

pub(crate) const SOURCE_IMAGE_TOO_LARGE_STORE_ERROR_PREFIX: &str = "source_image_too_large:";

#[async_trait]
pub trait RegionObjectStore: Clone + Send + Sync + 'static {
    async fn get_object_bytes(&self, key: &str) -> Result<Vec<u8>, String>;
    async fn put_object(&self, key: &str, bytes: &[u8]) -> Result<(), String>;
}

#[async_trait]
pub trait RegionOcrRecognizer: Clone + Send + Sync + 'static {
    async fn recognize_ocr(
        &self,
        region_id: &str,
        profile: Option<&str>,
        crop: &GrayImageBuffer,
    ) -> Result<OcrRecognitionOutput, String>;
}

#[async_trait]
pub trait RegionOmrRecognizer: Clone + Send + Sync + 'static {
    async fn recognize_omr(
        &self,
        region_id: &str,
        layout: &OmrLayoutRule,
        crop: &GrayImageBuffer,
    ) -> Result<OmrRecognitionOutput, String>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegionRecognitionOptions {
    pub archive_prefix: String,
    pub limits: RegionBatchLimits,
    pub max_source_image_bytes_in_memory: usize,
    pub max_batch_bytes_in_memory: usize,
    pub max_concurrent_sheets: usize,
    pub max_concurrent_regions_per_sheet: usize,
    pub allow_request_rules: bool,
    pub prefer_request_rules: bool,
    pub pdf_render: PdfRenderOptions,
    pub ocr_region_timeout: Duration,
}

impl Default for RegionRecognitionOptions {
    fn default() -> Self {
        Self {
            archive_prefix: "vision/region-archive".to_string(),
            limits: RegionBatchLimits::default(),
            max_source_image_bytes_in_memory: 10 * 1024 * 1024,
            max_batch_bytes_in_memory: 64 * 1024 * 1024,
            max_concurrent_sheets: 1,
            max_concurrent_regions_per_sheet: 4,
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions::default(),
            ocr_region_timeout: Duration::from_secs(10 * 60),
        }
    }
}

#[derive(Clone)]
pub struct RegionRecognitionService<S, OCR, OMR> {
    store: S,
    registry: RegionRuleRegistry,
    ocr: OCR,
    omr: OMR,
    options: RegionRecognitionOptions,
}

impl<S, OCR, OMR> RegionRecognitionService<S, OCR, OMR>
where
    S: RegionObjectStore,
    OCR: RegionOcrRecognizer,
    OMR: RegionOmrRecognizer,
{
    pub fn new(
        store: S,
        registry: RegionRuleRegistry,
        ocr: OCR,
        omr: OMR,
        options: RegionRecognitionOptions,
    ) -> Self {
        Self {
            store,
            registry,
            ocr,
            omr,
            options,
        }
    }

    pub async fn recognize(
        &self,
        request: RegionBatchRequest,
    ) -> FusionResult<RegionBatchResponse> {
        validate_region_batch_request(&request, self.options.limits).map_err(|error| {
            FusionError::invalid_input(format!("invalid region batch request: {error}"))
        })?;

        let request = std::sync::Arc::new(request);
        let batch_bytes_in_memory = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let sheet_concurrency = self.options.max_concurrent_sheets.max(1);
        let sheet_permits = std::sync::Arc::new(Semaphore::new(sheet_concurrency));
        let mut tasks = Vec::with_capacity(request.sheets.len());
        for (index, sheet) in request.sheets.iter().cloned().enumerate() {
            let service = self.clone();
            let request = request.clone();
            let sheet_permits = sheet_permits.clone();
            let batch_bytes_in_memory = batch_bytes_in_memory.clone();
            tasks.push(tokio::spawn(async move {
                let _permit = sheet_permits
                    .acquire_owned()
                    .await
                    .expect("sheet semaphore should not be closed");
                let response = service
                    .download_and_recognize_sheet(&request, sheet, batch_bytes_in_memory)
                    .await;
                (index, response)
            }));
        }

        let mut indexed_sheets = Vec::with_capacity(tasks.len());
        for task in tasks {
            indexed_sheets.push(task.await.map_err(|error| {
                FusionError::invalid_input(format!("sheet task failed: {error}"))
            })?);
        }
        indexed_sheets.sort_by_key(|(index, _)| *index);
        let sheets = indexed_sheets
            .into_iter()
            .map(|(_, sheet)| sheet)
            .collect::<Vec<_>>();

        let status = batch_status(&sheets);
        Ok(RegionBatchResponse {
            request_id: request.request_id.clone(),
            template_id: request.template_id.clone(),
            status,
            sheets,
            warnings: Vec::new(),
        })
    }

    async fn download_and_recognize_sheet(
        &self,
        request: &RegionBatchRequest,
        sheet: RegionBatchSheet,
        batch_bytes_in_memory: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    ) -> RegionSheetResponse {
        let bytes = match self.store.get_object_bytes(&sheet.oss_key).await {
            Ok(bytes) => bytes,
            Err(error) => {
                let region_error = if error.starts_with(SOURCE_IMAGE_TOO_LARGE_STORE_ERROR_PREFIX) {
                    RegionError::new(
                        "source_image_too_large",
                        error
                            .trim_start_matches(SOURCE_IMAGE_TOO_LARGE_STORE_ERROR_PREFIX)
                            .trim()
                            .to_string(),
                    )
                } else {
                    RegionError::new(
                        "image_read_failed",
                        format!("source image could not be read: {error}"),
                    )
                };
                return RegionSheetResponse {
                    sheet_id: sheet.sheet_id,
                    business_id: sheet.business_id,
                    status: SheetStatus::Failed,
                    regions: Vec::new(),
                    error: Some(region_error),
                    warnings: Vec::new(),
                };
            }
        };

        if bytes.len() > self.options.max_source_image_bytes_in_memory {
            return RegionSheetResponse {
                sheet_id: sheet.sheet_id,
                business_id: sheet.business_id,
                status: SheetStatus::Failed,
                regions: Vec::new(),
                error: Some(RegionError::new(
                    "source_image_too_large",
                    format!(
                        "source image is {} bytes, limit is {}",
                        bytes.len(),
                        self.options.max_source_image_bytes_in_memory
                    ),
                )),
                warnings: Vec::new(),
            };
        }

        if let Err(error) = self.reserve_batch_bytes(&batch_bytes_in_memory, bytes.len()) {
            return RegionSheetResponse {
                sheet_id: sheet.sheet_id,
                business_id: sheet.business_id,
                status: SheetStatus::Failed,
                regions: Vec::new(),
                error: Some(error),
                warnings: Vec::new(),
            };
        }

        self.recognize_sheet(request, sheet, bytes).await
    }

    fn reserve_batch_bytes(
        &self,
        batch_bytes_in_memory: &std::sync::atomic::AtomicUsize,
        bytes_len: usize,
    ) -> Result<(), RegionError> {
        loop {
            let previous_batch_bytes =
                batch_bytes_in_memory.load(std::sync::atomic::Ordering::Acquire);
            let Some(next_batch_bytes) = previous_batch_bytes.checked_add(bytes_len) else {
                return Err(RegionError::new(
                    "batch_image_bytes_too_large",
                    "batch source image byte accounting overflowed",
                ));
            };
            if next_batch_bytes > self.options.max_batch_bytes_in_memory {
                return Err(RegionError::new(
                    "batch_image_bytes_too_large",
                    format!(
                        "batch source images total {next_batch_bytes} bytes, limit is {}",
                        self.options.max_batch_bytes_in_memory
                    ),
                ));
            }
            if batch_bytes_in_memory
                .compare_exchange(
                    previous_batch_bytes,
                    next_batch_bytes,
                    std::sync::atomic::Ordering::AcqRel,
                    std::sync::atomic::Ordering::Acquire,
                )
                .is_ok()
            {
                return Ok(());
            }
        }
    }

    async fn recognize_sheet(
        &self,
        request: &RegionBatchRequest,
        sheet: RegionBatchSheet,
        bytes: Vec<u8>,
    ) -> RegionSheetResponse {
        let image = match decode_source_image(&bytes, self.options.pdf_render) {
            Ok(decoded) => decoded.image,
            Err(error) => {
                return RegionSheetResponse {
                    sheet_id: sheet.sheet_id.clone(),
                    business_id: sheet.business_id.clone(),
                    status: SheetStatus::Failed,
                    regions: Vec::new(),
                    error: Some(RegionError::new("image_decode_failed", error.to_string())),
                    warnings: Vec::new(),
                };
            }
        };

        let image = std::sync::Arc::new(image);
        let region_concurrency = self.options.max_concurrent_regions_per_sheet.max(1);
        let region_permits = std::sync::Arc::new(Semaphore::new(region_concurrency));
        let mut tasks = Vec::with_capacity(sheet.regions.len());
        for (index, region) in sheet.regions.iter().cloned().enumerate() {
            let service = self.clone();
            let request = request.clone();
            let sheet_id = sheet.sheet_id.clone();
            let image = image.clone();
            let region_permits = region_permits.clone();
            tasks.push(tokio::spawn(async move {
                let _permit = region_permits
                    .acquire_owned()
                    .await
                    .expect("region semaphore should not be closed");
                let result = service
                    .recognize_region(&request, &sheet_id, &region, &image)
                    .await;
                (index, result)
            }));
        }

        let mut indexed_regions = Vec::with_capacity(tasks.len());
        for task in tasks {
            match task.await {
                Ok(indexed) => indexed_regions.push(indexed),
                Err(error) => indexed_regions.push((
                    usize::MAX,
                    RegionRecognitionResult {
                        region_id: "unknown".to_string(),
                        region_type: "unknown".to_string(),
                        method: RegionMethod::Ocr,
                        status: RegionStatus::Failed,
                        rule_source: None,
                        archive: None,
                        ocr: None,
                        omr: None,
                        error: Some(RegionError::new("region_task_failed", error.to_string())),
                        warnings: Vec::new(),
                    },
                )),
            }
        }
        indexed_regions.sort_by_key(|(index, _)| *index);
        let regions = indexed_regions
            .into_iter()
            .map(|(_, region)| region)
            .collect::<Vec<_>>();
        let status = sheet_status(&regions);
        RegionSheetResponse {
            sheet_id: sheet.sheet_id,
            business_id: sheet.business_id,
            status,
            regions,
            error: None,
            warnings: Vec::new(),
        }
    }

    async fn recognize_region(
        &self,
        request: &RegionBatchRequest,
        sheet_id: &str,
        region: &RegionBatchRegion,
        image: &GrayImageBuffer,
    ) -> RegionRecognitionResult {
        let request_rule = request
            .recognition_rules
            .as_ref()
            .and_then(|rules| rules.get(&region.region_type));
        let resolved = match resolve_region_rule(
            &request.template_id,
            &region.region_type,
            request_rule,
            &self.registry,
            self.options.allow_request_rules,
            self.options.prefer_request_rules,
        ) {
            Ok(resolved) => resolved,
            Err(error) => return failed_region(region, error.code(), error.to_string()),
        };
        if resolved.rule.method() != region.method {
            return failed_region(
                region,
                "region_method_mismatch",
                format!(
                    "region method {:?} does not match resolved rule method {:?}",
                    region.method,
                    resolved.rule.method()
                ),
            );
        }

        let crop_rect = region_rect_pt_to_px(region.region, self.options.pdf_render.dpi);
        let crop = match crop_gray_region(image, crop_rect) {
            Ok(crop) => crop,
            Err(error) => return failed_region(region, "invalid_region_crop", error.to_string()),
        };
        let png = match encode_gray_png_bytes(&crop) {
            Ok(png) => png,
            Err(error) => return failed_region(region, "crop_encode_failed", error.to_string()),
        };
        let archive_key = archive_key(
            &self.options.archive_prefix,
            &request.request_id,
            &request.template_id,
            sheet_id,
            &region.region_id,
        );
        if let Err(error) = self.store.put_object(&archive_key, &png).await {
            return failed_region(
                region,
                "archive_upload_failed",
                format!("crop archive could not be uploaded: {error}"),
            );
        }

        match resolved.rule.method() {
            RegionMethod::Ocr => {
                self.recognize_ocr(region, resolved.rule, resolved.source, archive_key, &crop)
                    .await
            }
            RegionMethod::Omr => {
                self.recognize_omr(
                    region,
                    resolved.rule,
                    resolved.source,
                    archive_key,
                    &crop,
                    crop_rect,
                )
                .await
            }
        }
    }

    async fn recognize_ocr(
        &self,
        region: &RegionBatchRegion,
        rule: RegionRule,
        source: RuleSource,
        archive_key: String,
        crop: &GrayImageBuffer,
    ) -> RegionRecognitionResult {
        match self
            .ocr
            .recognize_ocr(&region.region_id, rule.ocr_profile.as_deref(), crop)
            .await
        {
            Ok(output) => succeeded_region(region, source, archive_key, Some(output), None),
            Err(error) => failed_region(region, "ocr_failed", error),
        }
    }

    async fn recognize_omr(
        &self,
        region: &RegionBatchRegion,
        rule: RegionRule,
        source: RuleSource,
        archive_key: String,
        crop: &GrayImageBuffer,
        crop_rect_px: RegionRect,
    ) -> RegionRecognitionResult {
        let Some(layout) = rule.layout.as_ref() else {
            return failed_region(region, "invalid_omr_rule", "OMR rule is missing layout");
        };
        let layout =
            normalize_omr_layout_to_crop_pixels(layout, crop_rect_px, self.options.pdf_render.dpi);
        match self
            .omr
            .recognize_omr(&region.region_id, &layout, crop)
            .await
        {
            Ok(output) if omr_output_is_empty(&output) => needs_review_region(
                region,
                source,
                archive_key,
                None,
                Some(output),
                RegionWarning {
                    code: "omr_empty_result".to_string(),
                    message: "OMR completed but produced no marked bubbles".to_string(),
                },
            ),
            Ok(output) => succeeded_region(region, source, archive_key, None, Some(output)),
            Err(error) => failed_region(region, "omr_failed", error),
        }
    }
}

fn normalize_omr_layout_to_crop_pixels(
    layout: &OmrLayoutRule,
    crop_rect_px: RegionRect,
    dpi: u16,
) -> OmrLayoutRule {
    let scale = f32::from(dpi) / 72.0;
    let mut layout = layout.clone();
    layout.bubble_dimensions.width *= scale;
    layout.bubble_dimensions.height *= scale;
    for block in &mut layout.field_blocks {
        block.bubbles_gap.x *= scale;
        block.bubbles_gap.y *= scale;
        block.labels_gap.x *= scale;
        block.labels_gap.y *= scale;
        block.origin.x *= scale;
        block.origin.y *= scale;
        if block.origin.coordinate == Some(OmrCoordinate::Page) {
            block.origin.x -= crop_rect_px.x;
            block.origin.y -= crop_rect_px.y;
        }
        block.origin.coordinate = Some(OmrCoordinate::Region);
    }
    layout
}

fn omr_output_is_empty(output: &OmrRecognitionOutput) -> bool {
    let answers_empty = output.answers.iter().all(|answer| answer.trim().is_empty());
    let fields_empty = output.fields.values().all(|value| value.trim().is_empty());
    answers_empty && fields_empty && output.confidence <= 0.0
}

fn region_rect_pt_to_px(rect: RegionRect, dpi: u16) -> RegionRect {
    let scale = f32::from(dpi) / 72.0;
    RegionRect {
        x: rect.x * scale,
        y: rect.y * scale,
        width: rect.width * scale,
        height: rect.height * scale,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegionBatchResponse {
    pub request_id: String,
    pub template_id: String,
    pub status: BatchStatus,
    pub sheets: Vec<RegionSheetResponse>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<RegionWarning>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegionSheetResponse {
    pub sheet_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub business_id: Option<String>,
    pub status: SheetStatus,
    pub regions: Vec<RegionRecognitionResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RegionError>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<RegionWarning>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegionRecognitionResult {
    pub region_id: String,
    pub region_type: String,
    pub method: RegionMethod,
    pub status: RegionStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archive: Option<RegionArchiveRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ocr: Option<OcrRecognitionOutput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omr: Option<OmrRecognitionOutput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RegionError>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<RegionWarning>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegionArchiveRef {
    pub artifact_type: RegionArchiveArtifactType,
    pub oss_key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegionArchiveArtifactType {
    CropPng,
}

impl RegionArchiveArtifactType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CropPng => "crop_png",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrRecognitionOutput {
    pub text: String,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OmrRecognitionOutput {
    pub answers: Vec<String>,
    #[serde(default)]
    pub fields: BTreeMap<String, String>,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionError {
    pub code: String,
    pub message: String,
}

impl RegionError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionWarning {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BatchStatus {
    Succeeded,
    PartialSucceeded,
    Failed,
}

impl BatchStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Succeeded => "succeeded",
            Self::PartialSucceeded => "partial_succeeded",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SheetStatus {
    Succeeded,
    PartialSucceeded,
    Failed,
}

impl SheetStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Succeeded => "succeeded",
            Self::PartialSucceeded => "partial_succeeded",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegionStatus {
    Succeeded,
    NeedsReview,
    Failed,
}

impl RegionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Succeeded => "succeeded",
            Self::NeedsReview => "needs_review",
            Self::Failed => "failed",
        }
    }
}

fn succeeded_region(
    region: &RegionBatchRegion,
    source: RuleSource,
    archive_key: String,
    ocr: Option<OcrRecognitionOutput>,
    omr: Option<OmrRecognitionOutput>,
) -> RegionRecognitionResult {
    RegionRecognitionResult {
        region_id: region.region_id.clone(),
        region_type: region.region_type.clone(),
        method: region.method,
        status: RegionStatus::Succeeded,
        rule_source: Some(rule_source_str(source).to_string()),
        archive: Some(RegionArchiveRef {
            artifact_type: RegionArchiveArtifactType::CropPng,
            oss_key: archive_key,
        }),
        ocr,
        omr,
        error: None,
        warnings: Vec::new(),
    }
}

fn needs_review_region(
    region: &RegionBatchRegion,
    source: RuleSource,
    archive_key: String,
    ocr: Option<OcrRecognitionOutput>,
    omr: Option<OmrRecognitionOutput>,
    warning: RegionWarning,
) -> RegionRecognitionResult {
    RegionRecognitionResult {
        region_id: region.region_id.clone(),
        region_type: region.region_type.clone(),
        method: region.method,
        status: RegionStatus::NeedsReview,
        rule_source: Some(rule_source_str(source).to_string()),
        archive: Some(RegionArchiveRef {
            artifact_type: RegionArchiveArtifactType::CropPng,
            oss_key: archive_key,
        }),
        ocr,
        omr,
        error: None,
        warnings: vec![warning],
    }
}

fn failed_region(
    region: &RegionBatchRegion,
    code: impl Into<String>,
    message: impl Into<String>,
) -> RegionRecognitionResult {
    RegionRecognitionResult {
        region_id: region.region_id.clone(),
        region_type: region.region_type.clone(),
        method: region.method,
        status: RegionStatus::Failed,
        rule_source: None,
        archive: None,
        ocr: None,
        omr: None,
        error: Some(RegionError::new(code, message)),
        warnings: Vec::new(),
    }
}

fn sheet_status(regions: &[RegionRecognitionResult]) -> SheetStatus {
    let succeeded = regions
        .iter()
        .filter(|region| region.status == RegionStatus::Succeeded)
        .count();
    let non_failed = regions
        .iter()
        .filter(|region| region.status != RegionStatus::Failed)
        .count();
    match (succeeded, non_failed, regions.len()) {
        (_, _, 0) => SheetStatus::Failed,
        (_, 0, _) => SheetStatus::Failed,
        (successes, _, total) if successes == total => SheetStatus::Succeeded,
        _ => SheetStatus::PartialSucceeded,
    }
}

fn batch_status(sheets: &[RegionSheetResponse]) -> BatchStatus {
    if sheets.is_empty() {
        return BatchStatus::Failed;
    }
    let succeeded = sheets
        .iter()
        .filter(|sheet| sheet.status == SheetStatus::Succeeded)
        .count();
    if succeeded == sheets.len() {
        return BatchStatus::Succeeded;
    }
    if sheets
        .iter()
        .any(|sheet| sheet.status != SheetStatus::Failed)
    {
        return BatchStatus::PartialSucceeded;
    }
    BatchStatus::Failed
}

fn rule_source_str(source: RuleSource) -> &'static str {
    match source {
        RuleSource::Request => "request",
        RuleSource::Registry => "registry",
    }
}

fn archive_key(
    prefix: &str,
    request_id: &str,
    template_id: &str,
    sheet_id: &str,
    region_id: &str,
) -> String {
    let prefix = prefix.trim_matches('/');
    if prefix.is_empty() {
        format!("{request_id}/{template_id}/{sheet_id}/{region_id}.png")
    } else {
        format!("{prefix}/{request_id}/{template_id}/{sheet_id}/{region_id}.png")
    }
}

#[cfg(test)]
mod tests {
    use super::{normalize_omr_layout_to_crop_pixels, OmrRecognitionOutput};
    use crate::region_api::{
        OmrBubbleDimensions, OmrCoordinate, OmrDirection, OmrFieldBlock, OmrFieldType, OmrGap,
        OmrLayoutRule, OmrPageDimensions, OmrPoint, RegionRect,
    };
    use std::collections::BTreeMap;

    #[test]
    fn omr_output_serializes_answers_and_fields() {
        let output = OmrRecognitionOutput {
            answers: vec!["B".to_string()],
            fields: BTreeMap::from([("q1".to_string(), "B".to_string())]),
            confidence: 0.91,
        };

        let json = serde_json::to_value(output).expect("OMR output should serialize");

        assert_eq!(json["answers"], serde_json::json!(["B"]));
        assert_eq!(json["fields"]["q1"], serde_json::json!("B"));
        let confidence = json["confidence"]
            .as_f64()
            .expect("confidence serializes as number");
        assert!((confidence - 0.91).abs() < 0.000_001);
    }

    #[test]
    fn normalizes_page_omr_origin_by_scaling_then_subtracting_crop_offset() {
        let normalized = normalize_omr_layout_to_crop_pixels(
            &layout_with_origin(OmrCoordinate::Page, 30.0, 50.0),
            RegionRect {
                x: 20.0,
                y: 35.0,
                width: 200.0,
                height: 100.0,
            },
            144,
        );
        let block = &normalized.field_blocks[0];

        assert_eq!(block.origin.coordinate, Some(OmrCoordinate::Region));
        assert_eq!(block.origin.x, 40.0);
        assert_eq!(block.origin.y, 65.0);
        assert_eq!(block.bubbles_gap.x, 20.0);
        assert_eq!(normalized.bubble_dimensions.width, 16.0);
    }

    #[test]
    fn normalizes_region_omr_origin_without_subtracting_crop_offset() {
        let normalized = normalize_omr_layout_to_crop_pixels(
            &layout_with_origin(OmrCoordinate::Region, 30.0, 50.0),
            RegionRect {
                x: 20.0,
                y: 35.0,
                width: 200.0,
                height: 100.0,
            },
            144,
        );
        let block = &normalized.field_blocks[0];

        assert_eq!(block.origin.coordinate, Some(OmrCoordinate::Region));
        assert_eq!(block.origin.x, 60.0);
        assert_eq!(block.origin.y, 100.0);
        assert_eq!(block.labels_gap.y, 40.0);
        assert_eq!(normalized.bubble_dimensions.height, 12.0);
    }

    fn layout_with_origin(coordinate: OmrCoordinate, x: f32, y: f32) -> OmrLayoutRule {
        OmrLayoutRule {
            page_dimensions: Some(OmrPageDimensions {
                width: 595.0,
                height: 842.0,
            }),
            bubble_dimensions: OmrBubbleDimensions {
                width: 8.0,
                height: 6.0,
            },
            field_blocks: vec![OmrFieldBlock {
                field_type: OmrFieldType::SingleChoice,
                field_labels: vec!["q1".to_string()],
                bubble_values: vec!["A".to_string(), "B".to_string()],
                origin: OmrPoint {
                    coordinate: Some(coordinate),
                    x,
                    y,
                },
                bubbles_gap: OmrGap { x: 10.0, y: 0.0 },
                labels_gap: OmrGap { x: 0.0, y: 20.0 },
                direction: OmrDirection::Horizontal,
                method: None,
            }],
            output_columns: vec!["q1".to_string()],
        }
    }
}
