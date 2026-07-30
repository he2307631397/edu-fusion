use crate::region_api::{OmrDirection, OmrFieldBlock, OmrLayoutRule};
use crate::region_recognition::{
    OcrRecognitionOutput, OmrRecognitionOutput, RegionOcrRecognizer, RegionOmrRecognizer,
};
use answer_sheet_engine::field_range::expand_field_labels;
use async_trait::async_trait;
use fusion_core::Region;
use ocr_runtime::{NoopOcrBackend, OcrBackend, OcrRuntime, OcrTextStatus};
use omr_engine::GrayImageBuffer;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const DEFAULT_OCR_REGION_TIMEOUT: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Default)]
pub struct PixelOmrRecognizer;

pub struct BackendRegionOcrRecognizer<B> {
    backend: Arc<B>,
    timeout: Duration,
}

impl<B> BackendRegionOcrRecognizer<B> {
    pub fn new(backend: B) -> Self {
        Self::new_with_timeout(backend, DEFAULT_OCR_REGION_TIMEOUT)
    }

    pub fn new_with_timeout(backend: B, timeout: Duration) -> Self {
        Self {
            backend: Arc::new(backend),
            timeout,
        }
    }
}

impl<B> Clone for BackendRegionOcrRecognizer<B> {
    fn clone(&self) -> Self {
        Self {
            backend: Arc::clone(&self.backend),
            timeout: self.timeout,
        }
    }
}

impl<B> Default for BackendRegionOcrRecognizer<B>
where
    B: Default,
{
    fn default() -> Self {
        Self::new(B::default())
    }
}

pub type RuntimeOcrRecognizer = BackendRegionOcrRecognizer<NoopOcrBackend>;

#[cfg(feature = "franken-ocr")]
pub enum FrankenRegionOcrRecognizer {
    Disabled(RuntimeOcrRecognizer),
    Franken(BackendRegionOcrRecognizer<ocr_runtime::FrankenOcrBackend>),
}

#[cfg(feature = "franken-ocr")]
impl FrankenRegionOcrRecognizer {
    pub fn new(backend: ocr_runtime::FrankenOcrBackend) -> Self {
        Self::Franken(BackendRegionOcrRecognizer::new(backend))
    }

    pub fn new_with_timeout(backend: ocr_runtime::FrankenOcrBackend, timeout: Duration) -> Self {
        Self::Franken(BackendRegionOcrRecognizer::new_with_timeout(
            backend, timeout,
        ))
    }
}

#[cfg(feature = "franken-ocr")]
impl Clone for FrankenRegionOcrRecognizer {
    fn clone(&self) -> Self {
        match self {
            Self::Disabled(recognizer) => Self::Disabled(recognizer.clone()),
            Self::Franken(recognizer) => Self::Franken(recognizer.clone()),
        }
    }
}

#[cfg(feature = "franken-ocr")]
impl Default for FrankenRegionOcrRecognizer {
    fn default() -> Self {
        Self::Disabled(RuntimeOcrRecognizer::default())
    }
}

#[cfg(feature = "franken-ocr")]
#[async_trait]
impl RegionOcrRecognizer for FrankenRegionOcrRecognizer {
    async fn recognize_ocr(
        &self,
        region_id: &str,
        profile: Option<&str>,
        crop: &GrayImageBuffer,
    ) -> Result<OcrRecognitionOutput, String> {
        match self {
            Self::Disabled(recognizer) => recognizer.recognize_ocr(region_id, profile, crop).await,
            Self::Franken(recognizer) => recognizer.recognize_ocr(region_id, profile, crop).await,
        }
    }
}

#[async_trait]
impl RegionOmrRecognizer for PixelOmrRecognizer {
    async fn recognize_omr(
        &self,
        region_id: &str,
        layout: &OmrLayoutRule,
        crop: &GrayImageBuffer,
    ) -> Result<OmrRecognitionOutput, String> {
        let samples = expand_bubble_samples(layout, crop)?;
        let (fields, answers, confidence) = recognize_fields(layout, &samples);
        emit_omr_debug_report(region_id, layout, crop, &samples, &fields);
        Ok(OmrRecognitionOutput {
            answers,
            fields,
            confidence,
        })
    }
}

fn emit_omr_debug_report(
    region_id: &str,
    layout: &OmrLayoutRule,
    crop: &GrayImageBuffer,
    samples: &[BubbleSample],
    fields: &BTreeMap<String, String>,
) {
    let enabled = std::env::var("VISION_OMR_DEBUG")
        .map(|value| matches!(value.as_str(), "1" | "true" | "TRUE" | "yes" | "YES"))
        .unwrap_or(false);
    let debug_dir = std::env::var_os("VISION_OMR_DEBUG_DIR").map(PathBuf::from);
    if !enabled && debug_dir.is_none() {
        return;
    }

    let report = match omr_debug_report_from_samples(region_id, layout, crop, samples, fields) {
        Ok(report) => report,
        Err(error) => format!("OMR_DEBUG region={region_id} error={error}\n"),
    };

    if enabled {
        eprintln!("{report}");
    }
    if let Some(dir) = debug_dir {
        if let Err(error) = write_omr_debug_files(&dir, region_id, crop, &report) {
            eprintln!("OMR_DEBUG region={region_id} write_failed={error}");
        }
    }
}

fn write_omr_debug_files(
    dir: &std::path::Path,
    region_id: &str,
    crop: &GrayImageBuffer,
    report: &str,
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let safe_region_id = safe_debug_file_stem(region_id);
    std::fs::write(dir.join(format!("{safe_region_id}-omr-debug.txt")), report)
        .map_err(|error| error.to_string())?;
    let png =
        crate::region_image::encode_gray_png_bytes(crop).map_err(|error| error.to_string())?;
    std::fs::write(dir.join(format!("{safe_region_id}-crop.png")), png)
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn safe_debug_file_stem(value: &str) -> String {
    value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_') {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
fn omr_debug_report(
    region_id: &str,
    layout: &OmrLayoutRule,
    crop: &GrayImageBuffer,
) -> Result<String, String> {
    let samples = expand_bubble_samples(layout, crop)?;
    let (fields, _answers, _confidence) = recognize_fields(layout, &samples);
    omr_debug_report_from_samples(region_id, layout, crop, &samples, &fields)
}

fn omr_debug_report_from_samples(
    region_id: &str,
    layout: &OmrLayoutRule,
    crop: &GrayImageBuffer,
    samples: &[BubbleSample],
    fields: &BTreeMap<String, String>,
) -> Result<String, String> {
    let size = crop.size();
    let mut report = String::new();
    report.push_str(&format!(
        "OMR_DEBUG region={region_id} crop={}x{} bubble={}x{}\n",
        size.width, size.height, layout.bubble_dimensions.width, layout.bubble_dimensions.height
    ));

    for (index, block) in layout.field_blocks.iter().enumerate() {
        report.push_str(&format!(
            "block index={index} fieldType={:?} origin=({:.2},{:.2}) coordinate={:?} bubblesGap=({:.2},{:.2}) labelsGap=({:.2},{:.2}) direction={:?}\n",
            block.field_type,
            block.origin.x,
            block.origin.y,
            block.origin.coordinate,
            block.bubbles_gap.x,
            block.bubbles_gap.y,
            block.labels_gap.x,
            block.labels_gap.y,
            block.direction
        ));

        let labels = expand_field_labels(&block.field_labels)
            .map_err(|error| format!("invalid OMR fieldLabels: {}", error.message()))?;
        for (label_index, label) in labels.iter().enumerate() {
            let mut darkest: Option<(&str, f32)> = None;
            for (value_index, value) in block.bubble_values.iter().enumerate() {
                let rect = bubble_rect(layout, block, label_index, value_index, crop)?;
                let sample = samples
                    .iter()
                    .find(|sample| sample.field_label == *label && sample.value == *value)
                    .ok_or_else(|| format!("missing sample for {label}={value}"))?;
                let mean = sample.mean;
                if darkest
                    .map(|(_, darkest_mean)| mean < darkest_mean)
                    .unwrap_or(true)
                {
                    darkest = Some((value.as_str(), mean));
                }
                report.push_str(&format!(
                    "sample label={label} value={value} rect=[{},{},{},{}] mean={mean:.2} centerMean={:.2} darkRatio={:.3} darkScore={:.2}\n",
                    rect.left,
                    rect.top,
                    rect.right,
                    rect.bottom,
                    sample.center_mean,
                    sample.dark_ratio,
                    sample.dark_score
                ));
            }
            let (darkest_value, darkest_mean) = darkest.unwrap_or(("", 0.0));
            let recognized = fields.get(label).map(String::as_str).unwrap_or("");
            report.push_str(&format!(
                "field label={label} darkest={darkest_value} darkestMean={darkest_mean:.2} recognized={recognized}\n"
            ));
        }
    }

    Ok(report)
}

#[async_trait]
impl<B> RegionOcrRecognizer for BackendRegionOcrRecognizer<B>
where
    B: OcrBackend + Send + Sync + 'static,
{
    async fn recognize_ocr(
        &self,
        region_id: &str,
        profile: Option<&str>,
        crop: &GrayImageBuffer,
    ) -> Result<OcrRecognitionOutput, String> {
        if is_blank_ocr_crop(crop) {
            return Ok(OcrRecognitionOutput {
                text: String::new(),
                confidence: 0.0,
            });
        }

        let size = crop.size();
        let request = ocr_runtime::OcrRequest {
            image: ocr_runtime::OcrImage {
                image_id: format!("region:{region_id}"),
                size,
                pixels: crop.pixels().to_vec(),
            },
            regions: vec![ocr_runtime::OcrRegion {
                region_id: region_id.to_string(),
                label: region_id.to_string(),
                kind: ocr_region_kind(profile),
                rect: Region {
                    x: 0.0,
                    y: 0.0,
                    width: size.width as f32,
                    height: size.height as f32,
                },
                expected_language: None,
                metadata: profile
                    .map(|profile| BTreeMap::from([("profile".to_string(), profile.to_string())]))
                    .unwrap_or_default(),
            }],
            options: ocr_runtime::OcrOptions::default(),
            source_image: None,
        };

        let backend = Arc::clone(&self.backend);
        let timeout = self.timeout;
        let region_id_for_error = region_id.to_string();
        let results = tokio::time::timeout(
            timeout,
            tokio::task::spawn_blocking(move || {
                OcrRuntime::new()
                    .recognize(backend.as_ref(), request)
                    .map_err(|error| error.to_string())
            }),
        )
        .await
        .map_err(|_| {
            format!(
                "OCR runtime timed out for region {region_id_for_error} after {} ms",
                timeout.as_millis()
            )
        })?
        .map_err(|error| format!("OCR runtime worker failed for region {region_id}: {error}"))??;
        let result = results
            .into_iter()
            .find(|result| result.region_id == region_id)
            .ok_or_else(|| format!("OCR runtime returned no result for region {region_id}"))?;

        match result.status {
            OcrTextStatus::Recognized | OcrTextStatus::Blank | OcrTextStatus::LowConfidence => {
                Ok(OcrRecognitionOutput {
                    text: result.text,
                    confidence: result.confidence.value(),
                })
            }
            OcrTextStatus::BackendUnavailable => Err(unavailable_ocr_backend_error().to_string()),
            OcrTextStatus::Failed => Err(format!("OCR runtime failed for region {region_id}")),
        }
    }
}

#[cfg(not(feature = "franken-ocr"))]
fn unavailable_ocr_backend_error() -> &'static str {
    "OCR backend is unavailable because vision-service was built without franken-ocr"
}

#[cfg(feature = "franken-ocr")]
fn unavailable_ocr_backend_error() -> &'static str {
    "OCR runtime backend is not configured; provide Franken OCR model configuration or enable a production OCR backend"
}

fn is_blank_ocr_crop(crop: &GrayImageBuffer) -> bool {
    let pixels = crop.pixels();
    if pixels.is_empty() {
        return true;
    }
    let dark_pixels = pixels.iter().filter(|pixel| **pixel < 245).count();
    let dark_ratio = dark_pixels as f32 / pixels.len() as f32;
    dark_ratio < 0.001
}

#[derive(Debug, Clone)]
struct BubbleSample {
    field_label: String,
    field_type: crate::region_api::OmrFieldType,
    value: String,
    mean: f32,
    center_mean: f32,
    dark_ratio: f32,
    dark_score: f32,
}

#[derive(Clone, Copy)]
struct PixelRect {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
}

fn expand_bubble_samples(
    layout: &OmrLayoutRule,
    crop: &GrayImageBuffer,
) -> Result<Vec<BubbleSample>, String> {
    if layout.field_blocks.is_empty() {
        return Err("OMR layout must contain at least one fieldBlock".to_string());
    }

    let mut samples = Vec::new();
    for block in &layout.field_blocks {
        if block.bubble_values.is_empty() {
            return Err("OMR fieldBlock must contain at least one bubbleValue".to_string());
        }
        let labels = expand_field_labels(&block.field_labels)
            .map_err(|error| format!("invalid OMR fieldLabels: {}", error.message()))?;
        if labels.is_empty() {
            return Err("OMR fieldBlock must expand to at least one fieldLabel".to_string());
        }
        for (label_index, label) in labels.iter().enumerate() {
            for (value_index, value) in block.bubble_values.iter().enumerate() {
                let rect = bubble_rect(layout, block, label_index, value_index, crop)?;
                let measurement = measure_bubble(crop, rect)?;
                samples.push(BubbleSample {
                    field_label: label.clone(),
                    field_type: block.field_type.clone(),
                    value: value.clone(),
                    mean: measurement.mean,
                    center_mean: measurement.center_mean,
                    dark_ratio: measurement.dark_ratio,
                    dark_score: measurement.dark_score,
                });
            }
        }
    }

    if samples.is_empty() {
        return Err("OMR layout did not produce any bubble samples".to_string());
    }
    Ok(samples)
}

#[derive(Debug, Clone, Copy)]
struct BubbleMeasurement {
    mean: f32,
    center_mean: f32,
    dark_ratio: f32,
    dark_score: f32,
}

fn measure_bubble(crop: &GrayImageBuffer, rect: PixelRect) -> Result<BubbleMeasurement, String> {
    let mean = mean_gray(crop, rect)?;
    let center_rect = center_rect(rect);
    let center_mean = mean_gray(crop, center_rect)?;
    let dark_cutoff = adaptive_dark_cutoff(mean);
    let dark_ratio = dark_pixel_ratio(crop, rect, dark_cutoff)?;
    let dark_score = (255.0 - mean).max(0.0) * 0.35
        + (255.0 - center_mean).max(0.0) * 0.45
        + dark_ratio * 255.0 * 0.20;
    Ok(BubbleMeasurement {
        mean,
        center_mean,
        dark_ratio,
        dark_score,
    })
}

fn center_rect(rect: PixelRect) -> PixelRect {
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    let inset_x = ((width as f32) * 0.25).floor() as u32;
    let inset_y = ((height as f32) * 0.25).floor() as u32;
    let left = rect.left + inset_x;
    let top = rect.top + inset_y;
    let right = rect.right.saturating_sub(inset_x).max(left + 1);
    let bottom = rect.bottom.saturating_sub(inset_y).max(top + 1);
    PixelRect {
        left,
        top,
        right,
        bottom,
    }
}

fn adaptive_dark_cutoff(mean: f32) -> u8 {
    (mean - 20.0).clamp(80.0, 220.0) as u8
}

fn dark_pixel_ratio(crop: &GrayImageBuffer, rect: PixelRect, cutoff: u8) -> Result<f32, String> {
    let mut dark = 0u64;
    let mut count = 0u64;
    for y in rect.top..rect.bottom {
        for x in rect.left..rect.right {
            let pixel = crop
                .get(x, y)
                .ok_or_else(|| "OMR bubble ROI exceeded crop bounds".to_string())?;
            if pixel <= cutoff {
                dark += 1;
            }
            count += 1;
        }
    }
    if count == 0 {
        return Err("OMR bubble ROI is empty".to_string());
    }
    Ok(dark as f32 / count as f32)
}

fn bubble_rect(
    layout: &OmrLayoutRule,
    block: &OmrFieldBlock,
    label_index: usize,
    value_index: usize,
    crop: &GrayImageBuffer,
) -> Result<PixelRect, String> {
    let (value_offset_x, value_offset_y) = match block.direction {
        OmrDirection::Horizontal | OmrDirection::Vertical => (
            value_index as f32 * block.bubbles_gap.x,
            value_index as f32 * block.bubbles_gap.y,
        ),
    };
    let width = layout.bubble_dimensions.width;
    let height = layout.bubble_dimensions.height;
    let center_x = block.origin.x + label_index as f32 * block.labels_gap.x + value_offset_x;
    let center_y = block.origin.y + label_index as f32 * block.labels_gap.y + value_offset_y;
    let left = center_x - width / 2.0;
    let top = center_y - height / 2.0;

    if !left.is_finite() || !top.is_finite() || !width.is_finite() || !height.is_finite() {
        return Err("OMR bubble ROI contains non-finite geometry".to_string());
    }
    if width <= 0.0 || height <= 0.0 {
        return Err("OMR bubbleDimensions must be positive".to_string());
    }

    let left = left.round() as i64;
    let top = top.round() as i64;
    let right = (left as f32 + width).round() as i64;
    let bottom = (top as f32 + height).round() as i64;
    if right <= left || bottom <= top {
        return Err("OMR bubble ROI rounded to zero pixels".to_string());
    }

    let size = crop.size();
    if left < 0 || top < 0 || right > size.width as i64 || bottom > size.height as i64 {
        return Err(format!(
            "OMR bubble ROI [{left},{top},{right},{bottom}] exceeds crop bounds {}x{}",
            size.width, size.height
        ));
    }

    Ok(PixelRect {
        left: left as u32,
        top: top as u32,
        right: right as u32,
        bottom: bottom as u32,
    })
}

fn mean_gray(crop: &GrayImageBuffer, rect: PixelRect) -> Result<f32, String> {
    let mut total = 0u64;
    let mut count = 0u64;
    for y in rect.top..rect.bottom {
        for x in rect.left..rect.right {
            total += u64::from(
                crop.get(x, y)
                    .ok_or_else(|| "OMR bubble ROI exceeded crop bounds".to_string())?,
            );
            count += 1;
        }
    }
    if count == 0 {
        return Err("OMR bubble ROI is empty".to_string());
    }
    Ok(total as f32 / count as f32)
}

const GLOBAL_THRESHOLD_WHITE: f32 = 200.0;
const MIN_LOCAL_GAP: f32 = 30.0;
const MIN_GLOBAL_JUMP: f32 = 25.0;
const MAX_ALL_MARKED_MEAN: f32 = GLOBAL_THRESHOLD_WHITE - MIN_LOCAL_GAP;
const MIN_SINGLE_SCORE_MARGIN: f32 = 22.0;
const MIN_SINGLE_ABSOLUTE_SCORE: f32 = 45.0;
const MIN_MULTIPLE_ABSOLUTE_SCORE: f32 = 42.0;
const MIN_MULTIPLE_SCORE_MARGIN_FROM_BACKGROUND: f32 = 20.0;

fn recognize_fields(
    layout: &OmrLayoutRule,
    samples: &[BubbleSample],
) -> (BTreeMap<String, String>, Vec<String>, f32) {
    let global = global_threshold(samples);
    let mut grouped: BTreeMap<String, Vec<&BubbleSample>> = BTreeMap::new();
    let mut traversal_order = Vec::<String>::new();

    for sample in samples {
        if !grouped.contains_key(&sample.field_label) {
            traversal_order.push(sample.field_label.clone());
        }
        grouped
            .entry(sample.field_label.clone())
            .or_default()
            .push(sample);
    }

    let mut fields = BTreeMap::new();
    let mut confidences = Vec::new();

    for label in &traversal_order {
        let field_samples = grouped.get(label).expect("label came from grouped samples");
        let means: Vec<f32> = field_samples.iter().map(|sample| sample.mean).collect();
        let darkest = means
            .iter()
            .copied()
            .min_by(|left, right| left.total_cmp(right))
            .unwrap_or(255.0);
        let lightest = means
            .iter()
            .copied()
            .max_by(|left, right| left.total_cmp(right))
            .unwrap_or(darkest);
        let contrast = lightest - darkest;
        let field_type = &field_samples[0].field_type;
        let recognition = if field_type.allows_multiple() {
            recognize_multiple_choice_field(field_samples, contrast, global)
        } else {
            recognize_single_choice_field(field_samples, contrast, global)
        };

        confidences.push(recognition.confidence);
        fields.insert(label.clone(), recognition.value);
    }

    let answers = answers_in_output_order(layout, &fields, &traversal_order);
    let confidence = if confidences.is_empty() {
        0.0
    } else {
        confidences.iter().sum::<f32>() / confidences.len() as f32
    };

    (fields, answers, confidence)
}

struct FieldRecognition {
    value: String,
    confidence: f32,
}

fn recognize_single_choice_field(
    field_samples: &[&BubbleSample],
    contrast: f32,
    global: f32,
) -> FieldRecognition {
    let means: Vec<f32> = field_samples.iter().map(|sample| sample.mean).collect();
    if contrast >= MIN_LOCAL_GAP {
        let threshold = local_threshold(&means, global);
        let mut marked: Vec<&BubbleSample> = field_samples
            .iter()
            .copied()
            .filter(|sample| sample.mean < threshold)
            .collect();
        if !marked.is_empty() {
            marked.sort_by(|left, right| left.mean.total_cmp(&right.mean));
            return FieldRecognition {
                value: marked[0].value.clone(),
                confidence: (contrast / 255.0).clamp(0.0, 1.0),
            };
        }
    }

    let mut ranked = field_samples.to_vec();
    ranked.sort_by(|left, right| right.dark_score.total_cmp(&left.dark_score));
    let Some(best) = ranked.first() else {
        return blank_field();
    };
    let second_score = ranked.get(1).map(|sample| sample.dark_score).unwrap_or(0.0);
    let margin = best.dark_score - second_score;
    if best.dark_score >= MIN_SINGLE_ABSOLUTE_SCORE && margin >= MIN_SINGLE_SCORE_MARGIN {
        FieldRecognition {
            value: best.value.clone(),
            confidence: ((margin + best.dark_score * 0.25) / 255.0).clamp(0.05, 1.0),
        }
    } else {
        blank_field()
    }
}

fn recognize_multiple_choice_field(
    field_samples: &[&BubbleSample],
    contrast: f32,
    global: f32,
) -> FieldRecognition {
    if contrast < MIN_LOCAL_GAP
        && field_samples
            .iter()
            .all(|sample| sample.mean < global.min(MAX_ALL_MARKED_MEAN))
    {
        return FieldRecognition {
            value: field_samples
                .iter()
                .map(|sample| sample.value.as_str())
                .collect::<String>(),
            confidence: (contrast / 255.0).clamp(0.05, 1.0),
        };
    }

    if contrast >= MIN_LOCAL_GAP {
        let means: Vec<f32> = field_samples.iter().map(|sample| sample.mean).collect();
        let threshold = local_threshold(&means, global);
        let marked: Vec<&BubbleSample> = field_samples
            .iter()
            .copied()
            .filter(|sample| sample.mean < threshold)
            .collect();
        if !marked.is_empty() {
            return FieldRecognition {
                value: marked
                    .iter()
                    .map(|sample| sample.value.as_str())
                    .collect::<String>(),
                confidence: (contrast / 255.0).clamp(0.0, 1.0),
            };
        }
    }

    let background_score = field_samples
        .iter()
        .map(|sample| sample.dark_score)
        .min_by(|left, right| left.total_cmp(right))
        .unwrap_or(0.0);
    let marked: Vec<&BubbleSample> = field_samples
        .iter()
        .copied()
        .filter(|sample| {
            sample.dark_score >= MIN_MULTIPLE_ABSOLUTE_SCORE
                && sample.dark_score - background_score >= MIN_MULTIPLE_SCORE_MARGIN_FROM_BACKGROUND
        })
        .collect();

    if marked.is_empty() {
        blank_field()
    } else {
        let average_margin = marked
            .iter()
            .map(|sample| sample.dark_score - background_score)
            .sum::<f32>()
            / marked.len() as f32;
        FieldRecognition {
            value: marked
                .iter()
                .map(|sample| sample.value.as_str())
                .collect::<String>(),
            confidence: (average_margin / 255.0).clamp(0.05, 1.0),
        }
    }
}

fn blank_field() -> FieldRecognition {
    FieldRecognition {
        value: String::new(),
        confidence: 0.0,
    }
}

fn answers_in_output_order(
    layout: &OmrLayoutRule,
    fields: &BTreeMap<String, String>,
    traversal_order: &[String],
) -> Vec<String> {
    let order = if layout.output_columns.is_empty() {
        traversal_order
    } else {
        &layout.output_columns
    };
    order
        .iter()
        .filter_map(|label| fields.get(label).cloned())
        .collect()
}

fn global_threshold(samples: &[BubbleSample]) -> f32 {
    threshold_from_values(
        samples.iter().map(|sample| sample.mean).collect(),
        MIN_GLOBAL_JUMP,
        GLOBAL_THRESHOLD_WHITE,
    )
}

fn local_threshold(values: &[f32], global: f32) -> f32 {
    threshold_from_values(values.to_vec(), MIN_LOCAL_GAP, global)
}

fn threshold_from_values(mut values: Vec<f32>, min_jump: f32, fallback: f32) -> f32 {
    if values.len() < 2 {
        return fallback;
    }
    values.sort_by(|left, right| left.total_cmp(right));

    let mut best_jump = 0.0;
    let mut best_midpoint = fallback;
    for window in values.windows(2) {
        let jump = window[1] - window[0];
        if jump > best_jump {
            best_jump = jump;
            best_midpoint = (window[0] + window[1]) / 2.0;
        }
    }

    if best_jump >= min_jump {
        best_midpoint
    } else {
        fallback
    }
}

fn ocr_region_kind(profile: Option<&str>) -> ocr_runtime::OcrRegionKind {
    match profile.unwrap_or_default() {
        "student_name" | "student-name" | "names" => ocr_runtime::OcrRegionKind::StudentName,
        "school_name" | "school-name" => ocr_runtime::OcrRegionKind::SchoolName,
        "class_name" | "class-name" => ocr_runtime::OcrRegionKind::ClassName,
        "subjective_answer" | "subjective-answer" | "essay" => {
            ocr_runtime::OcrRegionKind::SubjectiveAnswer
        }
        _ => ocr_runtime::OcrRegionKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::region_api::{OmrBubbleDimensions, OmrFieldBlock, OmrFieldType, OmrGap, OmrPoint};
    use fusion_core::{Confidence, FusionResult, ImageSize};
    use ocr_runtime::OcrTextResult;
    use std::time::Duration;

    #[tokio::test]
    async fn pixel_omr_selects_darkest_horizontal_option() {
        let mut pixels = Vec::new();
        for _ in 0..10 {
            pixels.extend_from_slice(&[20; 10]);
            pixels.extend_from_slice(&[240; 10]);
            pixels.extend_from_slice(&[235; 10]);
            pixels.extend_from_slice(&[245; 10]);
        }
        let crop = GrayImageBuffer::new(
            ImageSize {
                width: 40,
                height: 10,
            },
            pixels,
        )
        .unwrap();
        let output = PixelOmrRecognizer
            .recognize_omr("choice_1", &layout(), &crop)
            .await
            .unwrap();

        assert_eq!(output.answers, vec!["A".to_string()]);
        assert!(output.confidence > 0.5);
    }

    #[tokio::test]
    async fn pixel_omr_selects_darkest_vertical_option() {
        let mut pixels = Vec::new();
        for row in 0..40 {
            let value = match row / 10 {
                0 => 240,
                1 => 245,
                2 => 25,
                _ => 235,
            };
            pixels.extend_from_slice(&[value; 10]);
        }
        let crop = GrayImageBuffer::new(
            ImageSize {
                width: 10,
                height: 40,
            },
            pixels,
        )
        .unwrap();
        let output = PixelOmrRecognizer
            .recognize_omr(
                "choice_1",
                &OmrLayoutRule {
                    field_blocks: vec![OmrFieldBlock {
                        origin: OmrPoint {
                            coordinate: None,
                            x: 5.0,
                            y: 5.0,
                        },
                        bubbles_gap: OmrGap { x: 0.0, y: 10.0 },
                        direction: OmrDirection::Vertical,
                        ..field_block()
                    }],
                    ..layout()
                },
                &crop,
            )
            .await
            .unwrap();

        assert_eq!(output.answers, vec!["C".to_string()]);
        assert!(output.confidence > 0.5);
    }

    #[tokio::test]
    async fn pixel_omr_returns_blank_for_low_contrast_crop() {
        let crop = GrayImageBuffer::new(
            ImageSize {
                width: 40,
                height: 10,
            },
            vec![240; 400],
        )
        .unwrap();
        let output = PixelOmrRecognizer
            .recognize_omr("choice_1", &layout(), &crop)
            .await
            .unwrap();

        assert_eq!(output.fields.get("q1"), Some(&String::new()));
        assert_eq!(output.answers, vec![String::new()]);
        assert_eq!(output.confidence, 0.0);
    }

    #[tokio::test]
    async fn pixel_omr_selects_weak_center_single_choice_mark() {
        let mut crop = white_crop(40, 10);
        fill_rect(&mut crop, 13, 3, 4, 4, 90); // B, full ROI mean is only weakly darker

        let output = PixelOmrRecognizer
            .recognize_omr("weak_choice", &layout(), &crop)
            .await
            .unwrap();

        assert_eq!(output.fields.get("q1"), Some(&"B".to_string()));
        assert_eq!(output.answers, vec!["B".to_string()]);
        assert!(output.confidence > 0.0);
    }

    #[tokio::test]
    async fn pixel_omr_recognizes_multi_question_horizontal_grid() {
        let mut crop = white_crop(140, 60);
        fill_rect(&mut crop, 10, 10, 10, 10, 20); // q1 A
        fill_rect(&mut crop, 70, 30, 10, 10, 20); // q2 C
        fill_rect(&mut crop, 100, 50, 10, 10, 20); // q3 D

        let layout = OmrLayoutRule {
            bubble_dimensions: OmrBubbleDimensions {
                width: 10.0,
                height: 10.0,
            },
            output_columns: Vec::new(),
            field_blocks: vec![OmrFieldBlock {
                field_type: OmrFieldType::SingleChoice,
                field_labels: vec!["q1..3".to_string()],
                bubble_values: vec![
                    "A".to_string(),
                    "B".to_string(),
                    "C".to_string(),
                    "D".to_string(),
                ],
                origin: OmrPoint {
                    coordinate: None,
                    x: 15.0,
                    y: 15.0,
                },
                bubbles_gap: OmrGap { x: 30.0, y: 0.0 },
                labels_gap: OmrGap { x: 0.0, y: 20.0 },
                direction: OmrDirection::Horizontal,
                method: None,
            }],
            ..layout()
        };

        let output = PixelOmrRecognizer
            .recognize_omr("choices", &layout, &crop)
            .await
            .unwrap();

        assert_eq!(output.fields.get("q1"), Some(&"A".to_string()));
        assert_eq!(output.fields.get("q2"), Some(&"C".to_string()));
        assert_eq!(output.fields.get("q3"), Some(&"D".to_string()));
        assert_eq!(
            output.answers,
            vec!["A".to_string(), "C".to_string(), "D".to_string()]
        );
        assert!(output.confidence > 0.5);
    }

    #[tokio::test]
    async fn pixel_omr_recognizes_vertical_digit_bubbles() {
        let mut crop = white_crop(50, 120);
        fill_rect(&mut crop, 10, 40, 8, 8, 15); // digit1 = 4
        fill_rect(&mut crop, 30, 90, 8, 8, 15); // digit2 = 9

        let layout = OmrLayoutRule {
            bubble_dimensions: OmrBubbleDimensions {
                width: 8.0,
                height: 8.0,
            },
            field_blocks: vec![OmrFieldBlock {
                field_type: OmrFieldType::DigitBubbles,
                field_labels: vec!["digit1..2".to_string()],
                bubble_values: (0..=9).map(|value| value.to_string()).collect(),
                origin: OmrPoint {
                    coordinate: None,
                    x: 14.0,
                    y: 4.0,
                },
                bubbles_gap: OmrGap { x: 0.0, y: 10.0 },
                labels_gap: OmrGap { x: 20.0, y: 0.0 },
                direction: OmrDirection::Vertical,
                method: None,
            }],
            output_columns: vec!["digit1".to_string(), "digit2".to_string()],
            ..layout()
        };

        let output = PixelOmrRecognizer
            .recognize_omr("digits", &layout, &crop)
            .await
            .unwrap();

        assert_eq!(output.fields.get("digit1"), Some(&"4".to_string()));
        assert_eq!(output.fields.get("digit2"), Some(&"9".to_string()));
        assert_eq!(output.answers, vec!["4".to_string(), "9".to_string()]);
    }

    #[tokio::test]
    async fn pixel_omr_selects_weak_center_digit_bubble() {
        let mut crop = white_crop(50, 120);
        fill_rect(&mut crop, 12, 42, 3, 3, 90); // digit1 = 4, weak full ROI contrast

        let layout = OmrLayoutRule {
            bubble_dimensions: OmrBubbleDimensions {
                width: 8.0,
                height: 8.0,
            },
            field_blocks: vec![OmrFieldBlock {
                field_type: OmrFieldType::DigitBubbles,
                field_labels: vec!["digit1".to_string()],
                bubble_values: (0..=9).map(|value| value.to_string()).collect(),
                origin: OmrPoint {
                    coordinate: None,
                    x: 14.0,
                    y: 4.0,
                },
                bubbles_gap: OmrGap { x: 0.0, y: 10.0 },
                labels_gap: OmrGap { x: 20.0, y: 0.0 },
                direction: OmrDirection::Vertical,
                method: None,
            }],
            output_columns: vec!["digit1".to_string()],
            ..layout()
        };

        let output = PixelOmrRecognizer
            .recognize_omr("weak_digit", &layout, &crop)
            .await
            .unwrap();

        assert_eq!(output.fields.get("digit1"), Some(&"4".to_string()));
        assert_eq!(output.answers, vec!["4".to_string()]);
        assert!(output.confidence > 0.0);
    }

    #[tokio::test]
    async fn pixel_omr_treats_origin_as_first_bubble_center() {
        let mut crop = white_crop(50, 120);
        fill_rect(&mut crop, 10, 40, 8, 8, 15); // digit1 = 4, center = (14, 44)
        let layout = OmrLayoutRule {
            bubble_dimensions: OmrBubbleDimensions {
                width: 8.0,
                height: 8.0,
            },
            field_blocks: vec![OmrFieldBlock {
                field_type: OmrFieldType::DigitBubbles,
                field_labels: vec!["digit1".to_string()],
                bubble_values: (0..=9).map(|value| value.to_string()).collect(),
                origin: OmrPoint {
                    coordinate: None,
                    x: 14.0,
                    y: 4.0,
                },
                bubbles_gap: OmrGap { x: 0.0, y: 10.0 },
                labels_gap: OmrGap { x: 20.0, y: 0.0 },
                direction: OmrDirection::Vertical,
                method: None,
            }],
            output_columns: vec!["digit1".to_string()],
            ..layout()
        };

        let report = omr_debug_report("digits", &layout, &crop).unwrap();
        assert!(
            report.contains("sample label=digit1 value=4 rect=[10,40,18,48]"),
            "{report}"
        );

        let output = PixelOmrRecognizer
            .recognize_omr("digits", &layout, &crop)
            .await
            .unwrap();

        assert_eq!(output.fields.get("digit1"), Some(&"4".to_string()));
        assert_eq!(output.answers, vec!["4".to_string()]);
    }

    #[test]
    fn omr_debug_report_includes_bubble_rect_means_and_darkest_rows() {
        let mut crop = white_crop(50, 120);
        fill_rect(&mut crop, 10, 40, 8, 8, 15); // digit1 = 4
        fill_rect(&mut crop, 30, 90, 8, 8, 15); // digit2 = 9
        let layout = OmrLayoutRule {
            bubble_dimensions: OmrBubbleDimensions {
                width: 8.0,
                height: 8.0,
            },
            field_blocks: vec![OmrFieldBlock {
                field_type: OmrFieldType::DigitBubbles,
                field_labels: vec!["digit1..2".to_string()],
                bubble_values: (0..=9).map(|value| value.to_string()).collect(),
                origin: OmrPoint {
                    coordinate: None,
                    x: 14.0,
                    y: 4.0,
                },
                bubbles_gap: OmrGap { x: 0.0, y: 10.0 },
                labels_gap: OmrGap { x: 20.0, y: 0.0 },
                direction: OmrDirection::Vertical,
                method: None,
            }],
            output_columns: vec!["digit1".to_string(), "digit2".to_string()],
            ..layout()
        };

        let report = omr_debug_report("digits", &layout, &crop).unwrap();

        assert!(report.contains("region=digits crop=50x120"), "{report}");
        assert!(
            report.contains("sample label=digit1 value=4 rect=[10,40,18,48]"),
            "{report}"
        );
        assert!(report.contains("centerMean="), "{report}");
        assert!(report.contains("darkRatio="), "{report}");
        assert!(report.contains("darkScore="), "{report}");
        assert!(report.contains("field label=digit1 darkest=4"), "{report}");
        assert!(report.contains("field label=digit2 darkest=9"), "{report}");
    }

    #[tokio::test]
    async fn pixel_omr_concatenates_multiple_choice_values() {
        let mut crop = white_crop(120, 30);
        fill_rect(&mut crop, 40, 10, 10, 10, 20); // B
        fill_rect(&mut crop, 100, 10, 10, 10, 20); // D

        let layout = OmrLayoutRule {
            bubble_dimensions: OmrBubbleDimensions {
                width: 10.0,
                height: 10.0,
            },
            field_blocks: vec![OmrFieldBlock {
                field_type: OmrFieldType::MultipleChoice,
                field_labels: vec!["q1".to_string()],
                bubble_values: vec![
                    "A".to_string(),
                    "B".to_string(),
                    "C".to_string(),
                    "D".to_string(),
                ],
                origin: OmrPoint {
                    coordinate: None,
                    x: 15.0,
                    y: 15.0,
                },
                bubbles_gap: OmrGap { x: 30.0, y: 0.0 },
                labels_gap: OmrGap { x: 0.0, y: 20.0 },
                direction: OmrDirection::Horizontal,
                method: None,
            }],
            ..layout()
        };

        let output = PixelOmrRecognizer
            .recognize_omr("multi", &layout, &crop)
            .await
            .unwrap();
        assert_eq!(output.fields.get("q1"), Some(&"BD".to_string()));
        assert_eq!(output.answers, vec!["BD".to_string()]);
    }

    #[tokio::test]
    async fn pixel_omr_selects_weak_center_multiple_choice_marks() {
        let mut crop = white_crop(120, 30);
        fill_rect(&mut crop, 43, 13, 4, 4, 90); // B, weak full ROI contrast
        fill_rect(&mut crop, 103, 13, 4, 4, 90); // D, weak full ROI contrast

        let layout = OmrLayoutRule {
            bubble_dimensions: OmrBubbleDimensions {
                width: 10.0,
                height: 10.0,
            },
            field_blocks: vec![OmrFieldBlock {
                field_type: OmrFieldType::MultipleChoice,
                field_labels: vec!["q1".to_string()],
                bubble_values: vec![
                    "A".to_string(),
                    "B".to_string(),
                    "C".to_string(),
                    "D".to_string(),
                ],
                origin: OmrPoint {
                    coordinate: None,
                    x: 15.0,
                    y: 15.0,
                },
                bubbles_gap: OmrGap { x: 30.0, y: 0.0 },
                labels_gap: OmrGap { x: 0.0, y: 20.0 },
                direction: OmrDirection::Horizontal,
                method: None,
            }],
            ..layout()
        };

        let output = PixelOmrRecognizer
            .recognize_omr("weak_multi", &layout, &crop)
            .await
            .unwrap();

        assert_eq!(output.fields.get("q1"), Some(&"BD".to_string()));
        assert_eq!(output.answers, vec!["BD".to_string()]);
        assert!(output.confidence > 0.0);
    }

    #[tokio::test]
    async fn pixel_omr_recognizes_all_selected_multiple_choice_values() {
        let mut crop = white_crop(120, 30);
        fill_rect(&mut crop, 10, 10, 10, 10, 20); // A
        fill_rect(&mut crop, 40, 10, 10, 10, 20); // B
        fill_rect(&mut crop, 70, 10, 10, 10, 20); // C
        fill_rect(&mut crop, 100, 10, 10, 10, 20); // D

        let layout = OmrLayoutRule {
            bubble_dimensions: OmrBubbleDimensions {
                width: 10.0,
                height: 10.0,
            },
            field_blocks: vec![OmrFieldBlock {
                field_type: OmrFieldType::MultipleChoice,
                field_labels: vec!["q1".to_string()],
                bubble_values: vec![
                    "A".to_string(),
                    "B".to_string(),
                    "C".to_string(),
                    "D".to_string(),
                ],
                origin: OmrPoint {
                    coordinate: None,
                    x: 15.0,
                    y: 15.0,
                },
                bubbles_gap: OmrGap { x: 30.0, y: 0.0 },
                labels_gap: OmrGap { x: 0.0, y: 20.0 },
                direction: OmrDirection::Horizontal,
                method: None,
            }],
            ..layout()
        };

        let output = PixelOmrRecognizer
            .recognize_omr("multi_all", &layout, &crop)
            .await
            .unwrap();
        assert_eq!(output.fields.get("q1"), Some(&"ABCD".to_string()));
        assert_eq!(output.answers, vec!["ABCD".to_string()]);
    }

    #[tokio::test]
    async fn pixel_omr_keeps_low_contrast_gray_multiple_choice_blank() {
        let crop = GrayImageBuffer::new(
            ImageSize {
                width: 120,
                height: 30,
            },
            vec![180; 120 * 30],
        )
        .unwrap();
        let output = PixelOmrRecognizer
            .recognize_omr(
                "multi_gray_blank",
                &OmrLayoutRule {
                    field_blocks: vec![OmrFieldBlock {
                        field_type: OmrFieldType::MultipleChoice,
                        origin: OmrPoint {
                            coordinate: None,
                            x: 15.0,
                            y: 15.0,
                        },
                        bubbles_gap: OmrGap { x: 30.0, y: 0.0 },
                        ..field_block()
                    }],
                    ..layout()
                },
                &crop,
            )
            .await
            .unwrap();

        assert_eq!(output.fields.get("q1"), Some(&String::new()));
        assert_eq!(output.answers, vec![String::new()]);
    }

    #[tokio::test]
    async fn pixel_omr_answers_follow_output_columns() {
        let mut crop = white_crop(140, 60);
        fill_rect(&mut crop, 10, 10, 10, 10, 20); // q1 A
        fill_rect(&mut crop, 70, 30, 10, 10, 20); // q2 C

        let layout = OmrLayoutRule {
            bubble_dimensions: OmrBubbleDimensions {
                width: 10.0,
                height: 10.0,
            },
            output_columns: vec!["q2".to_string(), "q1".to_string()],
            field_blocks: vec![OmrFieldBlock {
                field_type: OmrFieldType::SingleChoice,
                field_labels: vec!["q1..2".to_string()],
                bubble_values: vec![
                    "A".to_string(),
                    "B".to_string(),
                    "C".to_string(),
                    "D".to_string(),
                ],
                origin: OmrPoint {
                    coordinate: None,
                    x: 15.0,
                    y: 15.0,
                },
                bubbles_gap: OmrGap { x: 30.0, y: 0.0 },
                labels_gap: OmrGap { x: 0.0, y: 20.0 },
                direction: OmrDirection::Horizontal,
                method: None,
            }],
            ..layout()
        };

        let output = PixelOmrRecognizer
            .recognize_omr("ordered", &layout, &crop)
            .await
            .unwrap();
        assert_eq!(output.answers, vec!["C".to_string(), "A".to_string()]);
    }

    #[tokio::test]
    async fn pixel_omr_returns_empty_field_for_blank_marks() {
        let crop = white_crop(120, 30);
        let output = PixelOmrRecognizer
            .recognize_omr("blank", &layout(), &crop)
            .await
            .unwrap();

        assert_eq!(output.fields.get("q1"), Some(&String::new()));
        assert_eq!(output.answers, vec![String::new()]);
        assert!(output.confidence <= 0.05);
    }

    #[tokio::test]
    async fn pixel_omr_returns_empty_field_for_low_contrast_gray_blank() {
        let crop = GrayImageBuffer::new(
            ImageSize {
                width: 120,
                height: 30,
            },
            vec![180; 120 * 30],
        )
        .unwrap();
        let output = PixelOmrRecognizer
            .recognize_omr("gray_blank", &layout(), &crop)
            .await
            .unwrap();

        assert_eq!(output.fields.get("q1"), Some(&String::new()));
        assert_eq!(output.answers, vec![String::new()]);
        assert_eq!(output.confidence, 0.0);
    }

    #[tokio::test]
    async fn pixel_omr_rejects_bubble_roi_outside_crop() {
        let crop = white_crop(20, 20);
        let error = PixelOmrRecognizer
            .recognize_omr("bad", &layout(), &crop)
            .await
            .expect_err("ROI should exceed crop bounds");

        assert!(error.contains("exceeds crop bounds"), "{error}");
    }

    #[tokio::test]
    async fn pixel_omr_recognizes_multiple_field_blocks() {
        let crop = GrayImageBuffer::new(
            ImageSize {
                width: 40,
                height: 10,
            },
            vec![240; 400],
        )
        .unwrap();
        let output = PixelOmrRecognizer
            .recognize_omr(
                "choice_1",
                &OmrLayoutRule {
                    field_blocks: vec![field_block(), field_block_with_label("q2")],
                    ..layout()
                },
                &crop,
            )
            .await
            .unwrap();

        assert_eq!(output.fields.get("q1"), Some(&String::new()));
        assert_eq!(output.fields.get("q2"), Some(&String::new()));
    }

    #[tokio::test]
    async fn backend_region_ocr_recognizer_returns_fixture_text() {
        let backend =
            ocr_runtime::StaticFixtureOcrBackend::new(vec![ocr_runtime::StaticFixtureText {
                region_id: "answer_text".to_string(),
                text: "解答过程".to_string(),
                confidence: Confidence::clamp(0.82),
            }])
            .unwrap();
        let crop = GrayImageBuffer::new(
            ImageSize {
                width: 8,
                height: 4,
            },
            vec![240; 32],
        )
        .unwrap();

        let output = BackendRegionOcrRecognizer::new(backend)
            .recognize_ocr("answer_text", Some("subjective_answer"), &crop)
            .await
            .unwrap();

        assert_eq!(output.text, "解答过程");
        assert_eq!(output.confidence, Confidence::clamp(0.82).value());
    }

    #[derive(Clone)]
    struct PanicIfCalledOcrBackend;

    impl OcrBackend for PanicIfCalledOcrBackend {
        fn backend_id(&self) -> &str {
            "panic-if-called"
        }

        fn recognize_text(
            &self,
            _request: &ocr_runtime::OcrRequest,
        ) -> FusionResult<Vec<OcrTextResult>> {
            panic!("blank crops should not call the OCR backend")
        }
    }

    #[derive(Clone)]
    struct SlowOcrBackend;

    impl OcrBackend for SlowOcrBackend {
        fn backend_id(&self) -> &str {
            "slow"
        }

        fn recognize_text(
            &self,
            _request: &ocr_runtime::OcrRequest,
        ) -> FusionResult<Vec<OcrTextResult>> {
            std::thread::sleep(Duration::from_millis(200));
            Ok(Vec::new())
        }
    }

    #[tokio::test]
    async fn backend_region_ocr_recognizer_times_out_slow_backend() {
        let crop = GrayImageBuffer::new(
            ImageSize {
                width: 2,
                height: 2,
            },
            vec![0, 0, 0, 0],
        )
        .unwrap();

        let error =
            BackendRegionOcrRecognizer::new_with_timeout(SlowOcrBackend, Duration::from_millis(25))
                .recognize_ocr("slow_region", Some("subjective_answer"), &crop)
                .await
                .expect_err("slow backend should be bounded by OCR timeout");

        assert!(error.contains("timed out"), "{error}");
        assert!(error.contains("slow_region"), "{error}");
    }

    #[tokio::test]
    async fn backend_region_ocr_recognizer_returns_blank_without_backend_for_near_white_crop() {
        let crop = GrayImageBuffer::new(
            ImageSize {
                width: 527,
                height: 36,
            },
            vec![255; 527 * 36],
        )
        .unwrap();

        let output = BackendRegionOcrRecognizer::new(PanicIfCalledOcrBackend)
            .recognize_ocr("blank_name_area", Some("printed_name"), &crop)
            .await
            .unwrap();

        assert_eq!(output.text, "");
        assert_eq!(output.confidence, 0.0);
    }

    #[tokio::test]
    async fn runtime_ocr_reports_backend_unavailable_with_clear_message() {
        let crop = GrayImageBuffer::new(
            ImageSize {
                width: 2,
                height: 2,
            },
            vec![0, 255, 255, 255],
        )
        .unwrap();
        let error = RuntimeOcrRecognizer::default()
            .recognize_ocr("student_name", Some("names"), &crop)
            .await
            .expect_err("backend is intentionally not configured");

        assert!(error.contains("OCR runtime backend is not configured"));
        assert!(error.contains("Franken OCR model configuration"));
    }

    fn layout() -> OmrLayoutRule {
        OmrLayoutRule {
            page_dimensions: None,
            bubble_dimensions: OmrBubbleDimensions {
                width: 10.0,
                height: 10.0,
            },
            field_blocks: vec![field_block()],
            output_columns: vec!["q1".to_string()],
        }
    }

    fn field_block() -> OmrFieldBlock {
        field_block_with_label("q1")
    }

    fn field_block_with_label(label: &str) -> OmrFieldBlock {
        OmrFieldBlock {
            field_type: OmrFieldType::SingleChoice,
            field_labels: vec![label.to_string()],
            bubble_values: vec![
                "A".to_string(),
                "B".to_string(),
                "C".to_string(),
                "D".to_string(),
            ],
            origin: OmrPoint {
                coordinate: None,
                x: 5.0,
                y: 5.0,
            },
            bubbles_gap: OmrGap { x: 10.0, y: 0.0 },
            labels_gap: OmrGap { x: 0.0, y: 0.0 },
            direction: OmrDirection::Horizontal,
            method: None,
        }
    }

    fn white_crop(width: u32, height: u32) -> GrayImageBuffer {
        GrayImageBuffer::new(
            ImageSize { width, height },
            vec![245; (width * height) as usize],
        )
        .unwrap()
    }

    fn fill_rect(
        crop: &mut GrayImageBuffer,
        left: u32,
        top: u32,
        width: u32,
        height: u32,
        value: u8,
    ) {
        for y in top..top + height {
            for x in left..left + width {
                crop.set(x, y, value).expect("test fill stays in bounds");
            }
        }
    }
}
