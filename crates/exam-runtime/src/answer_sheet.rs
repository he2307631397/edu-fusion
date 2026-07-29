use answer_sheet_engine::aggregate::{aggregate_answers, AggregationBubble, FieldAnswer};
use answer_sheet_engine::layout::expand_template_bubbles;
use answer_sheet_engine::template::AnswerSheetTemplate;
use answer_sheet_engine::template_io::load_template_json_file;
use fusion_core::{FusionError, FusionResult, ImageArtifact, ImageSize};
use omr_engine::answer_sheet_engine_types;
use omr_engine::image_buffer::GrayImageBuffer;
use omr_engine::image_io::decode_gray_image_file;
use omr_engine::normalize::resize_nearest_gray;
#[cfg(feature = "pdf")]
use omr_engine::pdf_render::{render_pdf_page_file, PdfRenderMetadata, PdfRenderOptions};
use omr_engine::{OmrEngine, OmrInput, OmrOptions, OmrStatus};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct RecognizeAnswerSheetRequest {
    pub template: AnswerSheetTemplate,
    pub normalized_image: GrayImageBuffer,
    pub source_image: Option<ImageArtifact>,
    pub options: OmrOptions,
}

#[derive(Debug, Clone)]
pub struct RecognizeAnswerSheetFilesRequest {
    pub template_path: PathBuf,
    pub image_path: PathBuf,
    pub options: OmrOptions,
}

#[cfg(feature = "pdf")]
#[derive(Debug, Clone)]
pub struct RecognizeAnswerSheetPdfRequest {
    pub template_path: PathBuf,
    pub pdf_path: PathBuf,
    pub page_number: u16,
    pub dpi: u16,
    pub options: OmrOptions,
}

#[cfg(feature = "pdf")]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerSheetPdfRecognitionResult {
    pub recognition: AnswerSheetRecognitionResult,
    pub render: PdfRenderMetadata,
    pub diagnostics: AnswerSheetPdfDiagnostics,
}

#[cfg(feature = "pdf")]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerSheetPdfDiagnostics {
    pub rendered_size: fusion_core::ImageSize,
    pub template_size: fusion_core::ImageSize,
    pub scale_x: f32,
    pub scale_y: f32,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerSheetRecognitionResult {
    pub status: AnswerSheetRecognitionStatus,
    pub template_id: String,
    pub answers: Vec<FieldAnswer>,
    pub source_image: Option<ImageArtifact>,
    pub normalized_image: Option<ImageArtifact>,
    pub marked_image: Option<ImageArtifact>,
    pub warnings: Vec<String>,
}

pub fn stable_answer_sheet_recognition_json(result: AnswerSheetRecognitionResult) -> Value {
    sort_json(json!({
        "status": result.status,
        "template_id": result.template_id,
        "answers": result.answers,
        "warnings": result.warnings,
    }))
}

fn sort_json(value: Value) -> Value {
    match value {
        Value::Array(values) => Value::Array(values.into_iter().map(sort_json).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, value)| (key, sort_json(value)))
                .collect(),
        ),
        other => other,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerSheetRecognitionStatus {
    Recognized,
    RecognizedWithWarnings,
    NeedsReview,
    TemplateMismatch,
    MarkerNotFound,
    Failed,
}

pub fn recognize_answer_sheet_files(
    request: RecognizeAnswerSheetFilesRequest,
) -> FusionResult<AnswerSheetRecognitionResult> {
    let template = load_template_json_file(&request.template_path)?;
    let raw_image = decode_gray_image_file(&request.image_path)?;
    let normalized_image = resize_nearest_gray(&raw_image, template_image_size(&template)?)?;

    recognize_answer_sheet(RecognizeAnswerSheetRequest {
        template,
        normalized_image,
        source_image: Some(ImageArtifact {
            artifact_ref: request.image_path.display().to_string(),
            artifact_type: fusion_core::ImageArtifactType::Source,
        }),
        options: request.options,
    })
}

#[cfg(feature = "pdf")]
pub fn recognize_answer_sheet_pdf(
    request: RecognizeAnswerSheetPdfRequest,
) -> FusionResult<AnswerSheetPdfRecognitionResult> {
    let render_options = PdfRenderOptions {
        page_number: request.page_number,
        dpi: request.dpi,
    }
    .validate()?;

    let template = load_template_json_file(&request.template_path)?;
    let template_size = template_image_size(&template)?;
    let rendered = render_pdf_page_file(&request.pdf_path, render_options)?;
    let rendered_size = rendered.image.size();
    let normalized_image = resize_nearest_gray(&rendered.image, template_size)?;
    let mut diagnostics = AnswerSheetPdfDiagnostics {
        rendered_size,
        template_size,
        scale_x: template_size.width as f32 / rendered_size.width as f32,
        scale_y: template_size.height as f32 / rendered_size.height as f32,
        warnings: Vec::new(),
    };
    if rendered_size != template_size {
        diagnostics.warnings.push(format!(
            "rendered PDF page {}x{} was normalized to template page {}x{}",
            rendered_size.width, rendered_size.height, template_size.width, template_size.height
        ));
    }

    let recognition = recognize_answer_sheet(RecognizeAnswerSheetRequest {
        template,
        normalized_image,
        source_image: Some(ImageArtifact {
            artifact_ref: format!(
                "{}#page={}&dpi={}",
                request.pdf_path.display(),
                request.page_number,
                request.dpi
            ),
            artifact_type: fusion_core::ImageArtifactType::Source,
        }),
        options: request.options,
    })?;

    Ok(AnswerSheetPdfRecognitionResult {
        recognition,
        render: rendered.metadata,
        diagnostics,
    })
}

pub fn recognize_answer_sheet(
    request: RecognizeAnswerSheetRequest,
) -> FusionResult<AnswerSheetRecognitionResult> {
    let expanded = expand_template_bubbles(&request.template)?;
    let omr_bubbles: Vec<answer_sheet_engine_types::BubbleSpec> = expanded
        .iter()
        .map(|bubble| answer_sheet_engine_types::BubbleSpec {
            field_label: bubble.field_label.clone(),
            value: bubble.value.clone(),
            region: bubble.region,
        })
        .collect();

    let output = OmrEngine::new().recognize_normalized(OmrInput {
        image: request.normalized_image,
        bubbles: omr_bubbles,
        options: request.options,
        normalized_image_ref: None,
    })?;

    let aggregation_bubbles = output
        .bubble_results
        .iter()
        .zip(expanded.iter())
        .map(|(result, spec)| AggregationBubble {
            field_label: result.field_label.clone(),
            field_type: spec.field_type.clone(),
            value: result.value.clone(),
            marked: result.marked,
            confidence: result.confidence,
            evidence: result.evidence.clone(),
        })
        .collect();
    let answers = aggregate_answers(
        aggregation_bubbles,
        request.options.review_confidence_threshold,
    );
    let needs_review = answers.iter().any(|answer| {
        !matches!(
            answer.status,
            answer_sheet_engine::aggregate::FieldAnswerStatus::Recognized
                | answer_sheet_engine::aggregate::FieldAnswerStatus::Blank
        )
    });

    Ok(AnswerSheetRecognitionResult {
        status: map_status(output.status, needs_review),
        template_id: request.template.template.template_id,
        answers,
        source_image: request.source_image,
        normalized_image: output.normalized_image,
        marked_image: output.marked_image,
        warnings: output
            .warnings
            .iter()
            .map(|warning| format!("{warning:?}"))
            .collect(),
    })
}

fn template_image_size(template: &AnswerSheetTemplate) -> FusionResult<ImageSize> {
    let page = template.document.page_size;
    if !page.width.is_finite()
        || !page.height.is_finite()
        || page.width <= 0.0
        || page.height <= 0.0
    {
        return Err(FusionError::template_invalid(
            "document.pageSize width and height must be positive",
        ));
    }
    Ok(ImageSize {
        width: page.width.round() as u32,
        height: page.height.round() as u32,
    })
}

fn map_status(status: OmrStatus, needs_review: bool) -> AnswerSheetRecognitionStatus {
    match status {
        OmrStatus::Recognized => {
            if needs_review {
                AnswerSheetRecognitionStatus::NeedsReview
            } else {
                AnswerSheetRecognitionStatus::Recognized
            }
        }
        OmrStatus::RecognizedWithWarnings => {
            if needs_review {
                AnswerSheetRecognitionStatus::NeedsReview
            } else {
                AnswerSheetRecognitionStatus::RecognizedWithWarnings
            }
        }
        OmrStatus::MarkerNotFound => AnswerSheetRecognitionStatus::MarkerNotFound,
        OmrStatus::TemplateMismatch => AnswerSheetRecognitionStatus::TemplateMismatch,
        OmrStatus::ImageQualityLow | OmrStatus::Failed => AnswerSheetRecognitionStatus::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use answer_sheet_engine::template::*;

    fn sample_template() -> AnswerSheetTemplate {
        AnswerSheetTemplate {
            schema_version: "1.1".to_string(),
            template: TemplateMetadata {
                template_id: "standard-choice-sheet-v1".to_string(),
                name: "Standard Choice".to_string(),
                version: "1.1.0".to_string(),
                status: Some(TemplateStatus::Active),
                owner: None,
                created_at: None,
                updated_at: None,
            },
            document: DocumentSpec {
                page_count: 1,
                page_size: PageSize {
                    width: 40.0,
                    height: 20.0,
                    unit: Some(PageUnit::Pt),
                },
                scan: None,
            },
            render: None,
            calibration: None,
            regions: vec![RegionSpec {
                region_id: "choice_1".to_string(),
                page: 1,
                region_type: RegionType::QuestionBlock,
                geometry: GeometrySpec {
                    x: 0.0,
                    y: 0.0,
                    width: 40.0,
                    height: 20.0,
                    coordinate: CoordinateType::Page,
                },
                recognition: RecognitionSpec {
                    engine: RecognitionEngine::Omr,
                    profile: None,
                },
                field: FieldSpec::Question(QuestionField {
                    name: "choiceQuestions".to_string(),
                    question_type: QuestionType::Choice,
                    selection: SelectionSpec {
                        mode: SelectionMode::Single,
                        min: 1,
                        max: 1,
                    },
                    start_no: 1,
                    end_no: 1,
                    options: vec![
                        OptionSpec {
                            code: "A".to_string(),
                            value: "A".to_string(),
                        },
                        OptionSpec {
                            code: "B".to_string(),
                            value: "B".to_string(),
                        },
                    ],
                    grid: Some(OmrGridSpec {
                        origin: PointSpec {
                            x: 10.0,
                            y: 10.0,
                            coordinate: Some(CoordinateType::Page),
                            anchor: Some(BubbleAnchor::Center),
                        },
                        bubble: OmrBubbleSpec {
                            width: 10.0,
                            height: 10.0,
                            shape: Some("CIRCLE".to_string()),
                            color: Some("BLACK_GRAY".to_string()),
                            anchor: BubbleAnchor::Center,
                        },
                        layout: GridLayoutSpec::CustomRow {
                            question_layout: QuestionLayoutSpec {
                                layout_type: QuestionLayoutType::Row,
                                rows: vec![QuestionRowSpec {
                                    count: 1,
                                    offset: GapSpec { x: 0.0, y: 0.0 },
                                    gap: GapSpec { x: 20.0, y: 0.0 },
                                }],
                            },
                            bubble_layout: BubbleLayoutSpec {
                                direction: BubbleDirection::Horizontal,
                                count: 2,
                                gap: GapSpec { x: 15.0, y: 0.0 },
                            },
                        },
                        threshold: Some(ThresholdSpec {
                            filled: 0.5,
                            empty: 0.2,
                        }),
                    }),
                }),
            }],
            output_schema: None,
        }
    }

    fn write_temp_template_file() -> std::path::PathBuf {
        let template_json = r#"{
          "schemaVersion": "1.1",
          "template": {
            "templateId": "simple-choice-v1",
            "name": "Simple Choice",
            "version": "1.1.0",
            "status": "ACTIVE"
          },
          "document": {
            "pageCount": 1,
            "pageSize": { "width": 40.0, "height": 20.0, "unit": "pt" }
          },
          "regions": [{
            "regionId": "choice_1",
            "page": 1,
            "type": "QUESTION_BLOCK",
            "geometry": { "x": 0.0, "y": 0.0, "width": 40.0, "height": 20.0, "coordinate": "PAGE" },
            "recognition": { "engine": "OMR" },
            "field": {
              "fieldType": "QUESTION",
              "name": "choiceQuestions",
              "questionType": "CHOICE",
              "selection": { "mode": "SINGLE", "min": 1, "max": 1 },
              "startNo": 1,
              "endNo": 1,
              "options": [
                { "code": "A", "value": "A" },
                { "code": "B", "value": "B" }
              ],
              "grid": {
                "origin": { "x": 10.0, "y": 10.0, "coordinate": "PAGE", "anchor": "CENTER" },
                "bubble": { "width": 10.0, "height": 10.0, "shape": "CIRCLE", "color": "BLACK_GRAY", "anchor": "CENTER" },
                "layout": {
                  "type": "CUSTOM_ROW",
                  "questionLayout": {
                    "type": "ROW",
                    "rows": [{ "count": 1, "offset": { "x": 0.0, "y": 0.0 }, "gap": { "x": 20.0, "y": 0.0 } }]
                  },
                  "bubbleLayout": { "direction": "HORIZONTAL", "count": 2, "gap": { "x": 15.0, "y": 0.0 } }
                },
                "threshold": { "filled": 0.5, "empty": 0.2 }
              }
            }
          }]
        }"#;
        let mut path = std::env::temp_dir();
        path.push(format!(
            "edufusion-runtime-template-{}.json",
            std::process::id()
        ));
        std::fs::write(&path, template_json).expect("write template file");
        path
    }

    fn write_temp_png_file() -> std::path::PathBuf {
        let image = image::ImageBuffer::<image::Luma<u8>, Vec<u8>>::from_fn(40, 20, |x, y| {
            if (5..15).contains(&x) && (5..15).contains(&y) {
                image::Luma([60])
            } else {
                image::Luma([220])
            }
        });
        let mut path = std::env::temp_dir();
        path.push(format!(
            "edufusion-runtime-sheet-{}.png",
            std::process::id()
        ));
        image.save(&path).expect("write png file");
        path
    }

    #[test]
    fn recognizes_answer_sheet_from_template_and_image_files() {
        let template_path = write_temp_template_file();
        let image_path = write_temp_png_file();

        let result = recognize_answer_sheet_files(RecognizeAnswerSheetFilesRequest {
            template_path: template_path.clone(),
            image_path: image_path.clone(),
            options: OmrOptions {
                review_confidence_threshold: 0.5,
                ..Default::default()
            },
        })
        .expect("recognize files");

        std::fs::remove_file(template_path).expect("remove template file");
        std::fs::remove_file(image_path).expect("remove image file");

        assert_eq!(result.status, AnswerSheetRecognitionStatus::Recognized);
        assert_eq!(result.template_id, "simple-choice-v1");
        assert_eq!(result.answers[0].field_label, "q1");
        assert_eq!(result.answers[0].selected, vec!["A"]);
        assert!(result.source_image.is_some());
    }

    #[test]
    fn recognizes_answer_sheet_from_synthetic_normalized_image() {
        let mut image = GrayImageBuffer::filled(40, 20, 220).expect("image");
        for y in 5..15 {
            for x in 5..15 {
                image.set(x, y, 60).expect("set marked bubble");
            }
        }

        let result = recognize_answer_sheet(RecognizeAnswerSheetRequest {
            template: sample_template(),
            normalized_image: image,
            source_image: None,
            options: OmrOptions {
                review_confidence_threshold: 0.5,
                ..Default::default()
            },
        })
        .expect("recognized");

        assert_eq!(result.status, AnswerSheetRecognitionStatus::Recognized);
        assert_eq!(result.answers[0].field_label, "q1");
        assert_eq!(result.answers[0].selected, vec!["A"]);
    }

    #[cfg(feature = "pdf")]
    #[test]
    fn recognize_answer_sheet_pdf_rejects_zero_page_number() {
        let error = recognize_answer_sheet_pdf(RecognizeAnswerSheetPdfRequest {
            template_path: PathBuf::from("missing-template.json"),
            pdf_path: PathBuf::from("missing.pdf"),
            page_number: 0,
            dpi: 200,
            options: OmrOptions::default(),
        })
        .expect_err("zero page number is invalid");

        assert_eq!(error.kind(), &fusion_core::FusionErrorKind::InvalidInput);
        assert!(error.message().contains("page_number"));
    }

    #[test]
    fn preserves_recognized_with_warnings_when_answers_do_not_need_review() {
        assert_eq!(
            map_status(OmrStatus::RecognizedWithWarnings, false),
            AnswerSheetRecognitionStatus::RecognizedWithWarnings
        );
    }

    #[test]
    fn escalates_omr_warnings_to_needs_review_when_answers_need_review() {
        assert_eq!(
            map_status(OmrStatus::RecognizedWithWarnings, true),
            AnswerSheetRecognitionStatus::NeedsReview
        );
    }
}
