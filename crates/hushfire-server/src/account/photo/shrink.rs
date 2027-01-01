//! Making the server's own small copy of an uploaded photo: a square JPEG, with nothing in it but the pixels.
//!
//! The file comes from anyone, so its format is found from what's in it, and what it can cost is limited
//! before it's opened.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, GenericImageView, ImageDecoder, ImageReader, Limits, Rgb, RgbImage};
use tokio::sync::Semaphore;

/// How wide and tall a copy is, in pixels. Enough for the largest place it's shown, on a sharp screen.
pub const SIDE: u32 = 256;
/// The widest or tallest photo that's opened, in pixels.
const LONGEST_SIDE: u32 = 12_000;
/// The most memory one photo can take while it's open: a 40-megapixel one, and some to spare.
const MOST_BYTES: u64 = 128 * 1024 * 1024;
/// How many are opened at once. The others wait.
static OPEN: Semaphore = Semaphore::const_new(2);

/// It isn't a photo the server can open, or it's too large to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a photo the server can open")]
pub struct NotAPhoto;

/// Makes the copy, away from the threads that answer requests.
///
/// # Errors
///
/// Returns [`NotAPhoto`] if it can't be opened.
pub(super) async fn shrink(file: Vec<u8>) -> Result<Vec<u8>, NotAPhoto> {
    let _open = OPEN.acquire().await.map_err(|_| NotAPhoto)?;
    // A decoder that panics on a strange file spoils only this upload.
    tokio::task::spawn_blocking(move || copy(&file))
        .await
        .map_err(|_| NotAPhoto)?
}

fn copy(file: &[u8]) -> Result<Vec<u8>, NotAPhoto> {
    let mut reader = ImageReader::new(Cursor::new(file))
        .with_guessed_format()
        .map_err(|_| NotAPhoto)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LONGEST_SIDE);
    limits.max_image_height = Some(LONGEST_SIDE);
    limits.max_alloc = Some(MOST_BYTES);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| NotAPhoto)?;
    if decoder.total_bytes() > MOST_BYTES {
        return Err(NotAPhoto);
    }
    // Phones store photos sideways and say so in the metadata, which the copy won't have.
    let turned = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut photo = DynamicImage::from_decoder(decoder).map_err(|_| NotAPhoto)?;
    photo.apply_orientation(turned);
    let square = on_white(&photo.resize_to_fill(SIDE, SIDE, FilterType::Triangle));
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 85)
        .encode_image(&square)
        .map_err(|_| NotAPhoto)?;
    Ok(jpeg)
}

/// A JPEG can't be see-through, so anything that was is white.
fn on_white(photo: &DynamicImage) -> RgbImage {
    let mut solid = RgbImage::new(photo.width(), photo.height());
    for (x, y, pixel) in photo.pixels() {
        let [red, green, blue, alpha] = pixel.0;
        let over = |colour: u8| {
            let (colour, alpha) = (u32::from(colour), u32::from(alpha));
            u8::try_from((colour * alpha + 255 * (255 - alpha)) / 255).unwrap_or(u8::MAX)
        };
        solid.put_pixel(x, y, Rgb([over(red), over(green), over(blue)]));
    }
    solid
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgba, RgbaImage};

    fn file(photo: &DynamicImage, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        photo.write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    }

    /// Red on the left half and blue on the right.
    fn halves(width: u32, height: u32) -> DynamicImage {
        let colour = |x, _| {
            Rgb(if x < width / 2 {
                [220, 0, 0]
            } else {
                [0, 0, 220]
            })
        };
        DynamicImage::ImageRgb8(RgbImage::from_fn(width, height, colour))
    }

    /// Puts this in a JPEG, straight after its first two bytes, as cameras do.
    fn with_segment(jpeg: &[u8], marker: u8, data: &[u8]) -> Vec<u8> {
        let length = u16::try_from(data.len() + 2).unwrap().to_be_bytes();
        [&jpeg[..2], &[0xFF, marker], &length, data, &jpeg[2..]].concat()
    }

    fn opened(copy: &[u8]) -> RgbImage {
        let format = image::guess_format(copy).unwrap();
        assert_eq!(format, ImageFormat::Jpeg);
        image::load_from_memory(copy).unwrap().into_rgb8()
    }

    fn is_red(pixel: Rgb<u8>) -> bool {
        pixel.0[0] > 150 && pixel.0[2] < 90
    }

    #[test]
    fn every_kind_becomes_a_small_square_jpeg_cut_from_the_middle() {
        for format in [ImageFormat::Jpeg, ImageFormat::Png, ImageFormat::WebP] {
            for (width, height) in [(900, 300), (300, 900), (40, 40)] {
                let copy = copy(&file(&halves(width, height), format)).unwrap();
                let photo = opened(&copy);
                assert_eq!(photo.dimensions(), (SIDE, SIDE), "{format:?}");
                assert!(is_red(*photo.get_pixel(20, 128)), "{format:?}");
                assert!(!is_red(*photo.get_pixel(236, 128)), "{format:?}");
                assert!(copy.len() < 100_000);
            }
        }
    }

    #[test]
    fn nothing_is_left_of_where_it_was_taken_and_a_sideways_one_is_turned() {
        // A TIFF header with one entry: orientation 6, a quarter turn.
        let turned = b"Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let jpeg = file(&halves(300, 300), ImageFormat::Jpeg);
        let marked = with_segment(&jpeg, 0xFE, b"GPS 52.2053 N");
        let marked = with_segment(&marked, 0xE1, turned);
        let copy = copy(&marked).unwrap();
        for secret in [&b"GPS"[..], b"Exif", b"52.2053"] {
            assert!(!copy.windows(secret.len()).any(|bytes| bytes == secret));
        }
        // What was on the left is at the top.
        let photo = opened(&copy);
        assert!(is_red(*photo.get_pixel(236, 20)));
        assert!(!is_red(*photo.get_pixel(20, 236)));
    }

    #[test]
    fn what_was_see_through_is_white() {
        let clear = DynamicImage::ImageRgba8(RgbaImage::from_pixel(50, 50, Rgba([0, 0, 0, 0])));
        let copy = copy(&file(&clear, ImageFormat::Png)).unwrap();
        assert!(opened(&copy).pixels().all(|p| p.0.iter().all(|c| *c > 250)));
    }

    #[test]
    fn what_isnt_a_photo_or_costs_too_much_isnt_opened() {
        let png = file(&halves(30, 30), ImageFormat::Png);
        // It says it's far larger than it is. Its checksum is then wrong too, so a JPEG shows the limit.
        let mut wide = file(&halves(30, 30), ImageFormat::Jpeg);
        let size = wide.windows(2).position(|b| b == [0xFF, 0xC0]).unwrap() + 5;
        wide[size..size + 4].copy_from_slice(&[0x75, 0x30, 0x75, 0x30]);
        for file in [
            &b""[..],
            b"hello",
            b"<svg xmlns='http://www.w3.org/2000/svg'/>",
            b"GIF89a\x01\0\x01\0\0\0\0;",
            &png[..png.len() / 2],
            &wide,
        ] {
            assert_eq!(copy(file), Err(NotAPhoto));
        }
    }
}
