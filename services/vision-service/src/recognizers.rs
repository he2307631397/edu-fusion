use crate::region_api::{OmrDirection, OmrFieldBlock, OmrLayoutRule};
use crate::region_recognition::{
    OcrRecognitionOutput, OmrRecognitionOutput, RegionOcrRecognizer, RegionOmrRecognizer,
};
use async_trait::async_trait;
use fusion_core::Region;
use ocr_runtime::{NoopOcrBackend, OcrBackend, OcrRuntime, OcrTextStatus};
use omr_engine::GrayImageBuffer;
use std::collections::BTreeMap;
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
        _region_id: &str,
        layout: &OmrLayoutRule,
        crop: &GrayImageBuffer,
    ) -> Result<OmrRecognitionOutput, String> {
        let block = single_supported_block(layout)?;

        let bands = option_bands(block, crop)?;
        let means = bands
            .iter()
            .map(|band| mean_gray(crop, *band))
            .collect::<Result<Vec<_>, _>>()?;
        let (darkest_index, darkest_mean) = means
            .iter()
            .enumerate()
            .min_by(|(_, left), (_, right)| left.total_cmp(right))
            .ok_or_else(|| "OMR layout did not produce option bands".to_string())?;
        let lightest_mean = means
            .iter()
            .copied()
            .max_by(|left, right| left.total_cmp(right))
            .unwrap_or(*darkest_mean);

        let contrast = lightest_mean - *darkest_mean;
        if contrast < 16.0 || *darkest_mean > 245.0 {
            return Ok(OmrRecognitionOutput {
                answers: Vec::new(),
                fields: Default::default(),
                confidence: 0.0,
            });
        }

        let confidence = (contrast / 255.0).clamp(0.0, 1.0) as f32;
        let selected_value = block.bubble_values[darkest_index].clone();
        Ok(OmrRecognitionOutput {
            answers: vec![selected_value.clone()],
            fields: BTreeMap::from([(block.field_labels[0].clone(), selected_value)]),
            confidence,
        })
    }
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
            OcrTextStatus::BackendUnavailable => Err("OCR runtime backend is not configured; provide Franken OCR model configuration or enable a production OCR backend".to_string()),
            OcrTextStatus::Failed => Err(format!("OCR runtime failed for region {region_id}")),
        }
    }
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

#[derive(Clone, Copy)]
struct PixelBand {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
}

fn single_supported_block(layout: &OmrLayoutRule) -> Result<&OmrFieldBlock, String> {
    if layout.field_blocks.is_empty() {
        return Err("OMR layout must contain at least one fieldBlock".to_string());
    }
    if layout.field_blocks.len() != 1 || layout.field_blocks[0].field_labels.len() != 1 {
        return Err(
            "Pixel OMR recognizer currently supports one question per cropped region".to_string(),
        );
    }
    let block = &layout.field_blocks[0];
    if block.bubble_values.is_empty() {
        return Err("OMR fieldBlock must contain at least one bubbleValue".to_string());
    }
    Ok(block)
}

fn option_bands(block: &OmrFieldBlock, crop: &GrayImageBuffer) -> Result<Vec<PixelBand>, String> {
    let size = crop.size();
    let option_count = block.bubble_values.len() as u32;
    if size.width == 0 || size.height == 0 {
        return Err("OMR crop must not be empty".to_string());
    }

    let mut bands = Vec::with_capacity(block.bubble_values.len());
    match block.direction {
        OmrDirection::Horizontal => {
            if size.width < option_count {
                return Err("OMR crop is too narrow for configured options".to_string());
            }
            for index in 0..option_count {
                let left = index * size.width / option_count;
                let right = (index + 1) * size.width / option_count;
                bands.push(PixelBand {
                    left,
                    top: 0,
                    right,
                    bottom: size.height,
                });
            }
        }
        OmrDirection::Vertical => {
            if size.height < option_count {
                return Err("OMR crop is too short for configured options".to_string());
            }
            for index in 0..option_count {
                let top = index * size.height / option_count;
                let bottom = (index + 1) * size.height / option_count;
                bands.push(PixelBand {
                    left: 0,
                    top,
                    right: size.width,
                    bottom,
                });
            }
        }
    }
    Ok(bands)
}

fn mean_gray(crop: &GrayImageBuffer, band: PixelBand) -> Result<f32, String> {
    let mut total = 0u64;
    let mut count = 0u64;
    for y in band.top..band.bottom {
        for x in band.left..band.right {
            total += u64::from(
                crop.get(x, y)
                    .ok_or_else(|| "OMR option band exceeded crop bounds".to_string())?,
            );
            count += 1;
        }
    }
    if count == 0 {
        return Err("OMR option band is empty".to_string());
    }
    Ok(total as f32 / count as f32)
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

        assert!(output.answers.is_empty());
        assert_eq!(output.confidence, 0.0);
    }

    #[tokio::test]
    async fn pixel_omr_rejects_multi_question_crop() {
        let crop = GrayImageBuffer::new(
            ImageSize {
                width: 40,
                height: 10,
            },
            vec![240; 400],
        )
        .unwrap();
        let error = PixelOmrRecognizer
            .recognize_omr(
                "choice_1",
                &OmrLayoutRule {
                    field_blocks: vec![field_block(), field_block_with_label("q2")],
                    ..layout()
                },
                &crop,
            )
            .await
            .expect_err("multi-question crop is not supported yet");

        assert!(error.contains("one question"));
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
            origin: OmrPoint { x: 0.0, y: 0.0 },
            bubbles_gap: OmrGap { x: 10.0, y: 0.0 },
            labels_gap: OmrGap { x: 0.0, y: 0.0 },
            direction: OmrDirection::Horizontal,
            method: None,
        }
    }
}
