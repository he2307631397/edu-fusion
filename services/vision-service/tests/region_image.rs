use fusion_core::ImageSize;
use image::{ImageBuffer, ImageFormat, Luma};
use omr_engine::pdf_render::PdfRenderOptions;
use omr_engine::GrayImageBuffer;
use std::io::Cursor;
use vision_service::region_api::RegionRect;
use vision_service::region_image::{
    crop_gray_region, decode_source_image, encode_gray_png_bytes, SourceImageKind,
};

fn pdf_options() -> PdfRenderOptions {
    PdfRenderOptions {
        page_number: 1,
        dpi: 150,
    }
}

fn tiny_png_bytes() -> Vec<u8> {
    let buffer = ImageBuffer::<Luma<u8>, Vec<u8>>::from_raw(2, 2, vec![1, 2, 3, 4]).unwrap();
    let mut bytes = Cursor::new(Vec::new());
    buffer.write_to(&mut bytes, ImageFormat::Png).unwrap();
    bytes.into_inner()
}

#[test]
fn decode_source_image_routes_pdf_header_bytes_through_pdf_renderer() {
    let error = decode_source_image(b"%PDF-not-a-real-pdf", pdf_options()).unwrap_err();

    assert!(error.to_string().contains("PDF bytes could not be loaded"));
}

#[test]
fn decode_source_image_decodes_png_bytes_as_image_source() {
    let decoded = decode_source_image(&tiny_png_bytes(), pdf_options()).unwrap();

    assert_eq!(decoded.kind, SourceImageKind::Image);
    assert_eq!(decoded.pdf_metadata, None);
    assert_eq!(
        decoded.image.size(),
        ImageSize {
            width: 2,
            height: 2
        }
    );
}

#[test]
fn crops_requested_region_pixels() {
    let image = GrayImageBuffer::new(
        ImageSize {
            width: 4,
            height: 3,
        },
        vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
    )
    .unwrap();

    let crop = crop_gray_region(
        &image,
        RegionRect {
            x: 1.0,
            y: 1.0,
            width: 2.0,
            height: 2.0,
        },
    )
    .unwrap();

    assert_eq!(
        crop.size(),
        ImageSize {
            width: 2,
            height: 2
        }
    );
    assert_eq!(crop.pixels(), &[6, 7, 10, 11]);
}

#[test]
fn rounds_fractional_bounds_outward() {
    let image = GrayImageBuffer::new(
        ImageSize {
            width: 4,
            height: 3,
        },
        vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
    )
    .unwrap();

    let crop = crop_gray_region(
        &image,
        RegionRect {
            x: 1.4,
            y: 0.2,
            width: 1.2,
            height: 1.7,
        },
    )
    .unwrap();

    assert_eq!(
        crop.size(),
        ImageSize {
            width: 2,
            height: 2
        }
    );
    assert_eq!(crop.pixels(), &[2, 3, 6, 7]);
}

#[test]
fn rejects_region_outside_source_image() {
    let image = GrayImageBuffer::filled(10, 10, 200).unwrap();

    let error = crop_gray_region(
        &image,
        RegionRect {
            x: 9.0,
            y: 9.0,
            width: 2.0,
            height: 1.0,
        },
    )
    .unwrap_err();

    assert!(error.to_string().contains("outside image bounds"));
}

#[test]
fn rejects_non_finite_or_non_positive_rectangles() {
    let image = GrayImageBuffer::filled(10, 10, 200).unwrap();

    for rect in [
        RegionRect {
            x: f32::NAN,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        },
        RegionRect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 1.0,
        },
        RegionRect {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: -1.0,
        },
    ] {
        let error = crop_gray_region(&image, rect).unwrap_err();
        assert!(error.to_string().contains("invalid region rectangle"));
    }
}

#[test]
fn encoded_crop_png_round_trips() {
    let image = GrayImageBuffer::filled(2, 2, 88).unwrap();

    let bytes = encode_gray_png_bytes(&image).unwrap();
    let decoded = decode_source_image(&bytes, pdf_options()).unwrap();

    assert_eq!(
        decoded.image.size(),
        ImageSize {
            width: 2,
            height: 2
        }
    );
    assert_eq!(decoded.image.pixels(), &[88, 88, 88, 88]);
}
