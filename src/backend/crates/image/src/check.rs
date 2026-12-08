//! Whether downloaded bytes are an image worth caching: a whole PNG, JPEG or
//! WebP file of a sensible size.

use std::io::Cursor;

use image::{ImageFormat, ImageReader, Limits};

/// The largest width or height kept. Item images are at most 2048 pixels on
/// a side.
const MAX_SIDE: u32 = 4096;

/// The most memory one decode may take: a full-size RGBA image.
const MAX_ALLOC: u64 = MAX_SIDE as u64 * MAX_SIDE as u64 * 4;

/// The format of an image file by its first bytes: `image/png`,
/// `image/jpeg` or `image/webp`, or `None` for anything else.
pub fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// The media type of `bytes` when they are a whole PNG, JPEG or WebP image
/// no larger than [`MAX_SIDE`] on a side; otherwise why they are not. The
/// size is read from the header before anything is decoded, so a small file
/// that claims a huge image is refused without allocating it.
pub fn check(bytes: &[u8]) -> Result<&'static str, String> {
    decode(bytes).map(|(media_type, _)| media_type)
}

/// Whether a whole image shows nothing an item icon should: (almost) fully
/// transparent, or an opaque square of near-white. The export has such
/// white squares for icons the game tints as a mask. A white glyph on a
/// transparent background is not blank.
pub fn is_blank(bytes: &[u8]) -> Result<bool, String> {
    let (_, image) = decode(bytes)?;
    let rgba = image.to_rgba8();
    let pixels = rgba.pixels().len();
    if pixels == 0 {
        return Ok(true);
    }
    let mut visible = 0usize;
    let mut white = 0usize;
    for pixel in rgba.pixels() {
        let [r, g, b, a] = pixel.0;
        if a < VISIBLE_ALPHA {
            continue;
        }
        visible += 1;
        if r >= NEAR_WHITE && g >= NEAR_WHITE && b >= NEAR_WHITE {
            white += 1;
        }
    }
    let share = |part: usize, whole: usize| part as f64 / whole as f64;
    Ok(share(visible, pixels) < MIN_VISIBLE_SHARE
        || (share(visible, pixels) >= SOLID_SHARE && share(white, visible) >= SOLID_SHARE))
}

/// Alpha (0-255) from which a pixel counts as visible.
const VISIBLE_ALPHA: u8 = 32;
/// Each channel at or above this is near white.
const NEAR_WHITE: u8 = 230;
/// An image with fewer visible pixels than this share shows (almost) nothing.
const MIN_VISIBLE_SHARE: f64 = 0.02;
/// The share of opaque, near-white pixels that makes a solid white square.
const SOLID_SHARE: f64 = 0.97;

/// The media type and the decoded image, within the size limits.
pub(crate) fn decode(bytes: &[u8]) -> Result<(&'static str, image::DynamicImage), String> {
    let media_type = image_type(bytes).ok_or("not a PNG, JPEG or WebP file")?;
    let format = match media_type {
        "image/png" => ImageFormat::Png,
        "image/jpeg" => ImageFormat::Jpeg,
        _ => ImageFormat::WebP,
    };
    let reader = || ImageReader::with_format(Cursor::new(bytes), format);

    let (width, height) = reader()
        .into_dimensions()
        .map_err(|error| format!("unreadable header: {error}"))?;
    if width > MAX_SIDE || height > MAX_SIDE {
        return Err(format!(
            "{width}x{height} pixels, more than {MAX_SIDE} on a side"
        ));
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    let mut decoder = reader();
    decoder.limits(limits);
    let image = decoder
        .decode()
        .map_err(|error| format!("does not decode: {error}"))?;
    Ok((media_type, image))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image::RgbImage::new(width, height)
            .write_to(&mut bytes, format)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn image_formats_are_known_by_their_first_bytes() {
        assert_eq!(image_type(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
        assert_eq!(image_type(&[0xFF, 0xD8, 0xFF, 0xE0, 0]), Some("image/jpeg"));
        assert_eq!(image_type(b"RIFF\x10\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(image_type(b"<!DOCTYPE html>"), None);
        assert_eq!(image_type(b"RIFF\x10\0\0\0WAVE"), None);
        assert_eq!(image_type(b""), None);
    }

    #[test]
    fn whole_png_and_jpeg_images_pass() {
        assert_eq!(check(&encoded(8, 4, ImageFormat::Png)), Ok("image/png"));
        assert_eq!(check(&encoded(8, 4, ImageFormat::Jpeg)), Ok("image/jpeg"));
    }

    fn rgba_png(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let image = image::RgbaImage::from_fn(width, height, |x, y| image::Rgba(pixel(x, y)));
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn transparent_images_and_white_squares_are_blank() {
        assert_eq!(is_blank(&rgba_png(16, 16, |_, _| [0, 0, 0, 0])), Ok(true));
        assert_eq!(
            is_blank(&rgba_png(16, 16, |_, _| [255, 255, 255, 255])),
            Ok(true)
        );
        assert_eq!(is_blank(&encoded(16, 16, ImageFormat::Jpeg)), Ok(false));
    }

    #[test]
    fn white_glyphs_and_coloured_squares_are_not_blank() {
        // A white cross on a transparent background, as sigils are.
        let glyph = rgba_png(16, 16, |x, y| {
            if x == 8 || y == 8 {
                [255, 255, 255, 255]
            } else {
                [0, 0, 0, 0]
            }
        });
        assert_eq!(is_blank(&glyph), Ok(false));
        // A solid colour, as kubrow and kavat colours are.
        assert_eq!(
            is_blank(&rgba_png(16, 16, |_, _| [180, 60, 40, 255])),
            Ok(false)
        );
    }

    #[test]
    fn a_web_page_with_an_image_name_is_refused() {
        assert!(check(b"<!DOCTYPE html><title>404</title>").is_err());
    }

    #[test]
    fn a_cut_off_image_is_refused() {
        let png = encoded(64, 64, ImageFormat::Png);
        assert!(check(&png[..png.len() / 2]).is_err());
        let jpeg = encoded(64, 64, ImageFormat::Jpeg);
        assert!(check(&jpeg[..40]).is_err());
    }

    #[test]
    fn an_image_larger_than_the_limit_is_refused_by_its_header() {
        let error = check(&encoded(MAX_SIDE + 1, 1, ImageFormat::Png)).unwrap_err();
        assert!(error.contains("more than"), "{error}");
    }

    /// The CRC-32 a PNG chunk ends with.
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    #[test]
    fn a_header_that_claims_a_huge_image_is_refused_before_decoding() {
        // A valid PNG header for a 100000 by 100000 image, with one pixel of
        // data behind it: refused on its size, not on a broken checksum.
        let mut png = encoded(1, 1, ImageFormat::Png);
        png[16..20].copy_from_slice(&100_000u32.to_be_bytes());
        png[20..24].copy_from_slice(&100_000u32.to_be_bytes());
        let crc = crc32(&png[12..29]);
        png[29..33].copy_from_slice(&crc.to_be_bytes());
        let error = check(&png).unwrap_err();
        assert!(error.contains("more than"), "{error}");
    }
}
