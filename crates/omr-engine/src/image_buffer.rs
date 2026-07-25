use fusion_core::{FusionError, FusionResult, ImageSize};

#[derive(Debug, Clone, PartialEq)]
pub struct GrayImageBuffer {
    size: ImageSize,
    pixels: Vec<u8>,
}

impl GrayImageBuffer {
    pub fn new(size: ImageSize, pixels: Vec<u8>) -> FusionResult<Self> {
        let expected = size.width as usize * size.height as usize;
        if pixels.len() != expected {
            return Err(FusionError::invalid_input(format!(
                "gray image pixel count must be {expected}, got {}",
                pixels.len()
            )));
        }
        Ok(Self { size, pixels })
    }

    pub fn filled(width: u32, height: u32, value: u8) -> FusionResult<Self> {
        let size = ImageSize::new(width, height)?;
        Self::new(size, vec![value; width as usize * height as usize])
    }

    pub fn size(&self) -> ImageSize {
        self.size
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn get(&self, x: u32, y: u32) -> Option<u8> {
        if x >= self.size.width || y >= self.size.height {
            return None;
        }
        Some(self.pixels[y as usize * self.size.width as usize + x as usize])
    }

    pub fn set(&mut self, x: u32, y: u32, value: u8) -> FusionResult<()> {
        if x >= self.size.width || y >= self.size.height {
            return Err(FusionError::invalid_input(
                "pixel coordinate is outside image",
            ));
        }
        let index = y as usize * self.size.width as usize + x as usize;
        self.pixels[index] = value;
        Ok(())
    }
}
