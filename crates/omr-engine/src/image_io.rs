use crate::image_buffer::GrayImageBuffer;
use fusion_core::{FusionError, FusionResult, ImageSize};
use image::ImageReader;
use std::fs;
use std::io::Cursor;
use std::path::Path;

pub fn decode_gray_image_bytes(bytes: &[u8]) -> FusionResult<GrayImageBuffer> {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| {
            FusionError::image_decode(format!("image format could not be guessed: {error}"))
        })?;
    let image = reader.decode().map_err(|error| {
        FusionError::image_decode(format!("image bytes could not be decoded: {error}"))
    })?;
    let gray = image.to_luma8();
    let size = ImageSize::new(gray.width(), gray.height())?;
    GrayImageBuffer::new(size, gray.into_raw())
}

pub fn decode_gray_image_file(path: impl AsRef<Path>) -> FusionResult<GrayImageBuffer> {
    let path = path.as_ref();
    let bytes = fs::read(path).map_err(|error| {
        FusionError::invalid_input(format!(
            "image file {} could not be read: {error}",
            path.display()
        ))
    })?;
    decode_gray_image_bytes(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, ImageFormat, Luma, Rgb};

    #[test]
    fn decodes_png_bytes_to_gray_image_buffer() {
        let image = ImageBuffer::<Luma<u8>, Vec<u8>>::from_fn(2, 2, |x, y| {
            if x == y {
                Luma([32])
            } else {
                Luma([220])
            }
        });
        let mut bytes = Cursor::new(Vec::new());
        image
            .write_to(&mut bytes, ImageFormat::Png)
            .expect("encode png");

        let decoded = decode_gray_image_bytes(bytes.get_ref()).expect("decode png");

        assert_eq!(
            decoded.size(),
            ImageSize {
                width: 2,
                height: 2
            }
        );
        assert_eq!(decoded.get(0, 0), Some(32));
        assert_eq!(decoded.get(1, 0), Some(220));
    }

    #[test]
    fn decodes_rgb_jpeg_bytes_to_gray_image_buffer() {
        let image = ImageBuffer::<Rgb<u8>, Vec<u8>>::from_fn(2, 1, |x, _| {
            if x == 0 {
                Rgb([0, 0, 0])
            } else {
                Rgb([255, 255, 255])
            }
        });
        let mut bytes = Cursor::new(Vec::new());
        image
            .write_to(&mut bytes, ImageFormat::Jpeg)
            .expect("encode jpeg");

        let decoded = decode_gray_image_bytes(bytes.get_ref()).expect("decode jpeg");

        assert_eq!(
            decoded.size(),
            ImageSize {
                width: 2,
                height: 1
            }
        );
        assert!(decoded.get(0, 0).expect("black pixel") < 20);
        assert!(decoded.get(1, 0).expect("white pixel") > 235);
    }

    #[test]
    fn rejects_non_image_bytes() {
        let error = decode_gray_image_bytes(b"not an image").expect_err("decode fails");
        assert!(error.message().contains("image"));
    }
}
