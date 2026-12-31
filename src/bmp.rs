//! Writes 32-bit BMP files, for `--preview`.

/// Size of the file header.
const FILE_BYTES: u32 = 14;
/// Size of a `BITMAPINFOHEADER`.
const INFO_BYTES: u32 = 40;
/// Size of a `BITMAPV4HEADER`, which can say where the alpha is.
const INFO_V4_BYTES: u32 = 108;
/// The compression of plain pixels.
const BI_RGB: u32 = 0;
/// The compression of pixels whose channels are given by masks.
const BI_BITFIELDS: u32 = 3;
/// Where red, green, blue and alpha are in a pixel.
const MASKS: [u32; 4] = [0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000];
/// `BITMAPV4HEADER`'s colour space for ordinary sRGB (`LCS_sRGB`).
const SRGB: u32 = 0x7352_4742;
/// Bytes left in a `BITMAPV4HEADER` after the colour space: calibration
/// sRGB doesn't use.
const UNUSED_V4_BYTES: usize = 48;
/// An opaque alpha.
const OPAQUE: u32 = 255;
/// Bytes per pixel.
const PIXEL_BYTES: u32 = 4;
/// Bits per pixel.
const PIXEL_BITS: u16 = 32;
/// Pixels per metre at 96 DPI, for the header's resolution fields.
const PIXELS_PER_METRE: i32 = 3_780;

/// Encodes `0x00RRGGBB` pixels (rows top to bottom) as a BMP file.
/// `None` if the size doesn't fit a BMP or doesn't match `pixels`.
pub fn encode(width: u32, height: u32, pixels: &[u32]) -> Option<Vec<u8>> {
    let mut out = header(width, height, pixels.len(), false)?;
    for pixel in pixels {
        out.extend_from_slice(&pixel.to_le_bytes());
    }
    Some(out)
}

/// Encodes see-through `0xAARRGGBB` pixels with premultiplied colours, as
/// the canvas makes them, as a BMP file with alpha (whose colours aren't
/// premultiplied). `None` as for `encode`.
pub fn encode_alpha(
    width: u32,
    height: u32,
    pixels: &[u32],
) -> Option<Vec<u8>> {
    let mut out = header(width, height, pixels.len(), true)?;
    for &pixel in pixels {
        out.extend_from_slice(&straight(pixel));
    }
    Some(out)
}

/// A premultiplied pixel's blue, green, red and alpha, with the colours
/// at full strength.
fn straight(pixel: u32) -> [u8; 4] {
    let [blue, green, red, alpha] = pixel.to_le_bytes();
    let opacity = u32::from(alpha);
    let full = |channel: u8| {
        u32::from(channel)
            .saturating_mul(OPAQUE)
            .saturating_add(opacity >> 1)
            .checked_div(opacity)
            .map_or(0, |c| u8::try_from(c).unwrap_or(u8::MAX))
    };
    [full(blue), full(green), full(red), alpha]
}

/// The headers of a BMP file with that many `pixels`, with room for them.
fn header(
    width: u32,
    height: u32,
    pixels: usize,
    alpha: bool,
) -> Option<Vec<u8>> {
    let count = usize::try_from(width.checked_mul(height)?).ok()?;
    if pixels != count {
        return None;
    }
    let image_bytes = width.checked_mul(height)?.checked_mul(PIXEL_BYTES)?;
    let info_bytes = if alpha { INFO_V4_BYTES } else { INFO_BYTES };
    let header_bytes = FILE_BYTES.checked_add(info_bytes)?;
    let file_bytes = image_bytes.checked_add(header_bytes)?;
    let width_i = i32::try_from(width).ok()?;
    // Negative height: rows stored top to bottom.
    let height_i = i32::try_from(height).ok()?.checked_neg()?;

    let mut out = Vec::with_capacity(usize::try_from(file_bytes).ok()?);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&file_bytes.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes()); // reserved
    out.extend_from_slice(&header_bytes.to_le_bytes()); // pixel offset
    out.extend_from_slice(&info_bytes.to_le_bytes());
    out.extend_from_slice(&width_i.to_le_bytes());
    out.extend_from_slice(&height_i.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes()); // planes
    out.extend_from_slice(&PIXEL_BITS.to_le_bytes());
    let compression = if alpha { BI_BITFIELDS } else { BI_RGB };
    out.extend_from_slice(&compression.to_le_bytes());
    out.extend_from_slice(&image_bytes.to_le_bytes());
    out.extend_from_slice(&PIXELS_PER_METRE.to_le_bytes());
    out.extend_from_slice(&PIXELS_PER_METRE.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes()); // palette size
    out.extend_from_slice(&0_u32.to_le_bytes()); // important colours
    if alpha {
        for mask in MASKS {
            out.extend_from_slice(&mask.to_le_bytes());
        }
        out.extend_from_slice(&SRGB.to_le_bytes());
        out.extend_from_slice(&[0; UNUSED_V4_BYTES]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::{encode, encode_alpha, straight};

    #[test]
    fn encodes_header_and_pixels() {
        let file = encode(2, 1, &[0x00FF_0000, 0x0000_00FF]);
        let file = file.unwrap_or_default();
        assert_eq!(file.len(), 54 + 8);
        assert_eq!(file.get(..2), Some(b"BM".as_slice()));
        assert_eq!(file.get(18..22), Some(2_i32.to_le_bytes().as_slice()));
        assert_eq!(file.get(22..26), Some((-1_i32).to_le_bytes().as_slice()));
        // First pixel, red: stored blue, green, red, 0.
        assert_eq!(file.get(54..58), Some([0, 0, 255, 0].as_slice()));
    }

    #[test]
    fn encodes_alpha_with_full_strength_colours() {
        // Half-strength red, premultiplied.
        let file = encode_alpha(1, 1, &[0x8080_0000]).unwrap_or_default();
        assert_eq!(file.len(), 14 + 108 + 4);
        assert_eq!(file.get(10..14), Some(122_u32.to_le_bytes().as_slice()));
        assert_eq!(file.get(122..), Some([0, 0, 255, 128].as_slice()));
        assert_eq!(straight(0), [0; 4]);
        assert_eq!(straight(0xFF12_3456), [0x56, 0x34, 0x12, 0xFF]);
    }

    #[test]
    fn rejects_mismatched_sizes() {
        assert_eq!(encode(2, 2, &[0; 3]), None);
        assert_eq!(encode_alpha(2, 2, &[0; 3]), None);
    }
}
