use crate::region_api::RegionRect;
use fusion_core::{FusionError, FusionResult, ImageSize};
use image::{ImageBuffer, ImageFormat, Luma};
use omr_engine::{image_io::decode_gray_image_bytes, GrayImageBuffer};
use std::io::Cursor;

pub fn decode_source_image(bytes: &[u8]) -> FusionResult<GrayImageBuffer> {
    decode_gray_image_bytes(bytes)
}

pub fn crop_gray_region(
    image: &GrayImageBuffer,
    rect: RegionRect,
) -> FusionResult<GrayImageBuffer> {
    if !rect.is_valid() {
        return Err(FusionError::invalid_input("invalid region rectangle"));
    }

    let left = rect.x.floor() as i64;
    let top = rect.y.floor() as i64;
    let right = (rect.x + rect.width).ceil() as i64;
    let bottom = (rect.y + rect.height).ceil() as i64;

    if left < 0 || top < 0 || right <= left || bottom <= top {
        return Err(FusionError::invalid_input("invalid region rectangle"));
    }

    let size = image.size();
    if right > i64::from(size.width) || bottom > i64::from(size.height) {
        return Err(FusionError::invalid_input(
            "region crop is outside image bounds",
        ));
    }

    let crop_width = u32::try_from(right - left)
        .map_err(|_| FusionError::invalid_input("invalid region rectangle"))?;
    let crop_height = u32::try_from(bottom - top)
        .map_err(|_| FusionError::invalid_input("invalid region rectangle"))?;
    let crop_size = ImageSize::new(crop_width, crop_height)?;
    let mut pixels = Vec::with_capacity(crop_width as usize * crop_height as usize);

    for y in top as u32..bottom as u32 {
        for x in left as u32..right as u32 {
            pixels.push(image.get(x, y).ok_or_else(|| {
                FusionError::invalid_input("region crop is outside image bounds")
            })?);
        }
    }

    GrayImageBuffer::new(crop_size, pixels)
}

pub fn encode_gray_png_bytes(image: &GrayImageBuffer) -> FusionResult<Vec<u8>> {
    let size = image.size();
    let buffer = ImageBuffer::<Luma<u8>, Vec<u8>>::from_raw(
        size.width,
        size.height,
        image.pixels().to_vec(),
    )
    .ok_or_else(|| {
        FusionError::image_decode("gray image buffer dimensions did not match pixels")
    })?;

    let mut bytes = Cursor::new(Vec::new());
    buffer
        .write_to(&mut bytes, ImageFormat::Png)
        .map_err(|error| {
            FusionError::invalid_input(format!("PNG bytes could not be encoded: {error}"))
        })?;
    Ok(bytes.into_inner())
}
