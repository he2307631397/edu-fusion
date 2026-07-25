use crate::image_buffer::GrayImageBuffer;
use fusion_core::{FusionError, FusionResult, Region};

pub fn mean_gray(image: &GrayImageBuffer, region: Region) -> FusionResult<f32> {
    if !region.fits_in(image.size()) {
        return Err(FusionError::template_mismatch(
            "ROI is outside normalized image",
        ));
    }

    let x0 = region.x.round() as u32;
    let y0 = region.y.round() as u32;
    let x1 = region.right().round() as u32;
    let y1 = region.bottom().round() as u32;

    let mut sum = 0u64;
    let mut count = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            sum += image.get(x, y).expect("bounds checked") as u64;
            count += 1;
        }
    }

    if count == 0 {
        return Err(FusionError::invalid_input("ROI contains no pixels"));
    }

    Ok(sum as f32 / count as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fusion_core::{ImageSize, Region};

    #[test]
    fn samples_mean_gray_from_rectangular_roi() {
        let mut image = GrayImageBuffer::filled(4, 4, 200).expect("image");
        image.set(1, 1, 50).expect("set");
        image.set(2, 1, 50).expect("set");
        image.set(1, 2, 50).expect("set");
        image.set(2, 2, 50).expect("set");
        let region = Region::new(1.0, 1.0, 2.0, 2.0).expect("region");
        assert_eq!(mean_gray(&image, region).expect("mean"), 50.0);
    }

    #[test]
    fn rejects_roi_outside_image() {
        let image = GrayImageBuffer::filled(4, 4, 200).expect("image");
        let region = Region::new(3.0, 3.0, 2.0, 2.0).expect("region");
        let error = mean_gray(&image, region).expect_err("outside ROI rejected");
        assert_eq!(
            error.kind(),
            &fusion_core::FusionErrorKind::TemplateMismatch
        );
        assert!(ImageSize::new(4, 4).is_ok());
    }
}
