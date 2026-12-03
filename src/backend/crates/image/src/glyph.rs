//! Glyphs: icons drawn in one colour, white or black, on a transparent
//! background, such as sigils and focus symbols. The game tints them; on a
//! page of the same colour they would not show, so the image server draws
//! them in the page's text colour instead.

use std::io::Cursor;

use crate::check::decode;

/// Alpha (0-255) from which a pixel counts as visible.
const VISIBLE_ALPHA: u8 = 32;
/// Relative luminance (0-1) at or above which a pixel is light, such as
/// white or a pale tint, and at or below which it is dark.
const LIGHT: f64 = 0.85;
const DARK: f64 = 0.15;
/// A glyph covers at least this share of the image, so an empty image is no
/// glyph.
const MIN_VISIBLE_SHARE: f64 = 0.02;
/// And at most this share: a glyph has a transparent background. A solid
/// square of white or black is not one.
const MAX_VISIBLE_SHARE: f64 = 0.9;
/// The share of visible pixels that must be light, or dark.
const TONE_SHARE: f64 = 0.9;

/// Whether a whole image is a glyph: mostly transparent, with nearly all of
/// what shows light (white or a pale tint) or nearly all dark.
pub fn is_glyph(bytes: &[u8]) -> Result<bool, String> {
    let (_, image) = decode(bytes)?;
    let rgba = image.to_rgba8();
    let pixels = rgba.pixels().len();
    if pixels == 0 {
        return Ok(false);
    }
    let (mut visible, mut light, mut dark) = (0usize, 0usize, 0usize);
    for pixel in rgba.pixels() {
        let [r, g, b, a] = pixel.0;
        if a < VISIBLE_ALPHA {
            continue;
        }
        visible += 1;
        let luminance =
            (0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b)) / 255.0;
        if luminance >= LIGHT {
            light += 1;
        } else if luminance <= DARK {
            dark += 1;
        }
    }
    let cover = visible as f64 / pixels as f64;
    if !(MIN_VISIBLE_SHARE..MAX_VISIBLE_SHARE).contains(&cover) {
        return Ok(false);
    }
    let tone = light.max(dark) as f64 / visible as f64;
    Ok(tone >= TONE_SHARE)
}

/// The image drawn in `ink`: every pixel takes the colour and keeps its own
/// transparency, so the glyph's shape and soft edges stay. A PNG.
pub fn recolour(bytes: &[u8], ink: [u8; 3]) -> Result<Vec<u8>, String> {
    let (_, image) = decode(bytes)?;
    let mut rgba = image.to_rgba8();
    for pixel in rgba.pixels_mut() {
        let [_, _, _, a] = pixel.0;
        pixel.0 = [ink[0], ink[1], ink[2], a];
    }
    let mut out = Cursor::new(Vec::new());
    rgba.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|error| format!("could not be encoded: {error}"))?;
    Ok(out.into_inner())
}

/// A colour written as six hex digits, `rrggbb`.
pub fn parse_ink(text: &str) -> Option<[u8; 3]> {
    if text.len() != 6 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(&text[at..at + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let image = image::RgbaImage::from_fn(16, 16, |x, y| image::Rgba(pixel(x, y)));
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    /// A cross of `colour` on a transparent background.
    fn cross(colour: [u8; 3]) -> Vec<u8> {
        png(|x, y| {
            if x == 8 || y == 8 {
                [colour[0], colour[1], colour[2], 255]
            } else {
                [0, 0, 0, 0]
            }
        })
    }

    #[test]
    fn white_pale_and_black_drawings_on_transparency_are_glyphs() {
        assert_eq!(is_glyph(&cross([255, 255, 255])), Ok(true));
        // A pale cyan, as some clan sigils are.
        assert_eq!(is_glyph(&cross([205, 240, 250])), Ok(true));
        assert_eq!(is_glyph(&cross([0, 0, 0])), Ok(true));
    }

    #[test]
    fn colour_icons_solid_squares_and_empty_images_are_not() {
        assert_eq!(is_glyph(&cross([200, 120, 40])), Ok(false));
        assert_eq!(is_glyph(&png(|_, _| [255, 255, 255, 255])), Ok(false));
        assert_eq!(is_glyph(&png(|_, _| [0, 0, 0, 255])), Ok(false));
        assert_eq!(is_glyph(&png(|_, _| [0, 0, 0, 0])), Ok(false));
    }

    #[test]
    fn a_recoloured_glyph_keeps_its_shape_in_the_new_colour() {
        let glyph = cross([255, 255, 255]);
        let recoloured = recolour(&glyph, [0x1f, 0x23, 0x28]).unwrap();
        let image = image::load_from_memory(&recoloured).unwrap().to_rgba8();
        assert_eq!(image.get_pixel(8, 3).0, [0x1f, 0x23, 0x28, 255]);
        assert_eq!(image.get_pixel(2, 3).0[3], 0);
    }

    #[test]
    fn only_six_hex_digits_are_an_ink() {
        assert_eq!(parse_ink("1f2328"), Some([0x1f, 0x23, 0x28]));
        assert_eq!(parse_ink("E8E5DF"), Some([0xe8, 0xe5, 0xdf]));
        for bad in ["", "1f232", "1f23289", "#1f232", "zz2328", "1f 328"] {
            assert_eq!(parse_ink(bad), None, "{bad:?}");
        }
    }
}
