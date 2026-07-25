use fusion_core::{ImageSize, Point, Region};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnswerSheetTemplate {
    pub template_id: String,
    pub version: String,
    pub page: ImageSize,
    pub defaults: TemplateDefaults,
    pub field_blocks: Vec<FieldBlock>,
    pub output_columns: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateDefaults {
    pub bubble_width: f32,
    pub bubble_height: f32,
    pub empty_value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldBlock {
    pub block_id: String,
    pub field_type: FieldType,
    pub field_labels: Vec<String>,
    pub bubble_values: Vec<String>,
    pub origin: Point,
    pub bubble_gap: Gap,
    pub label_gap: Gap,
    pub direction: BubbleDirection,
    pub bubble_size: Option<BubbleSize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gap {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BubbleSize {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldType {
    SingleChoice,
    MultipleChoice,
    DigitBubbles,
    CustomBubbles,
}

impl FieldType {
    pub fn allows_multiple(&self) -> bool {
        matches!(self, Self::MultipleChoice | Self::CustomBubbles)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BubbleDirection {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BubbleSpec {
    pub field_label: String,
    pub field_type: FieldType,
    pub value: String,
    pub region: Region,
}
