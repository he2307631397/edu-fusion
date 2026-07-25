use crate::image_buffer::GrayImageBuffer;
use fusion_core::{FusionResult, ImageSize};

pub fn resize_nearest_gray(
    image: &GrayImageBuffer,
    target_size: ImageSize,
) -> FusionResult<GrayImageBuffer> {
    ImageSize::new(target_size.width, target_size.height)?;

    if image.size() == target_size {
        return Ok(image.clone());
    }

    let source_size = image.size();
    let mut pixels = Vec::with_capacity(target_size.width as usize * target_size.height as usize);

    for target_y in 0..target_size.height {
        let source_y =
            (target_y as u64 * source_size.height as u64 / target_size.height as u64) as u32;
        for target_x in 0..target_size.width {
            let source_x =
                (target_x as u64 * source_size.width as u64 / target_size.width as u64) as u32;
            pixels.push(
                image
                    .get(source_x, source_y)
                    .expect("nearest-neighbor source coordinate is in bounds"),
            );
        }
    }

    GrayImageBuffer::new(target_size, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_clone_when_size_already_matches() {
        let image = GrayImageBuffer::new(
            ImageSize {
                width: 2,
                height: 2,
            },
            vec![1, 2, 3, 4],
        )
        .expect("image");

        let resized = resize_nearest_gray(
            &image,
            ImageSize {
                width: 2,
                height: 2,
            },
        )
        .expect("same-size resize");

        assert_eq!(resized, image);
    }

    #[test]
    fn upsizes_with_nearest_neighbor_sampling() {
        let image = GrayImageBuffer::new(
            ImageSize {
                width: 2,
                height: 2,
            },
            vec![10, 20, 30, 40],
        )
        .expect("image");

        let resized = resize_nearest_gray(
            &image,
            ImageSize {
                width: 4,
                height: 4,
            },
        )
        .expect("resize");

        assert_eq!(
            resized.size(),
            ImageSize {
                width: 4,
                height: 4
            }
        );
        assert_eq!(
            resized.pixels(),
            &[10, 10, 20, 20, 10, 10, 20, 20, 30, 30, 40, 40, 30, 30, 40, 40]
        );
    }

    #[test]
    fn downsizes_with_nearest_neighbor_sampling() {
        let image = GrayImageBuffer::new(
            ImageSize {
                width: 4,
                height: 4,
            },
            vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
        )
        .expect("image");

        let resized = resize_nearest_gray(
            &image,
            ImageSize {
                width: 2,
                height: 2,
            },
        )
        .expect("resize");

        assert_eq!(resized.pixels(), &[1, 3, 9, 11]);
    }
}
