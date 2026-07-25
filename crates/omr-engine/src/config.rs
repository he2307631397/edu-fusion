use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ThresholdConfig {
    pub min_gap: f32,
    pub min_jump: f32,
    pub confident_surplus: f32,
    pub white_page_fallback_threshold: f32,
    pub black_page_fallback_threshold: f32,
    pub page_type: PageType,
}

impl Default for ThresholdConfig {
    fn default() -> Self {
        Self {
            min_gap: 30.0,
            min_jump: 25.0,
            confident_surplus: 5.0,
            white_page_fallback_threshold: 200.0,
            black_page_fallback_threshold: 100.0,
            page_type: PageType::White,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageType {
    White,
    Black,
}
