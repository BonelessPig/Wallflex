//! Small decoded images (profile pictures, server icons).

/// A decoded image. Pixels are premultiplied `0xAARRGGBB`, rows top to
/// bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// `width` x `height` pixels.
    pub pixels: Vec<u32>,
}

impl Image {
    /// An image from premultiplied BGRA bytes (WIC's `32bppPBGRA`).
    /// `None` if the byte count doesn't match the size.
    pub fn from_pbgra(
        width: usize,
        height: usize,
        bytes: &[u8],
    ) -> Option<Self> {
        let count = width.checked_mul(height)?;
        if bytes.len() != count.checked_mul(4)? {
            return None;
        }
        let (chunks, _) = bytes.as_chunks::<4>();
        let pixels = chunks.iter().map(|p| u32::from_le_bytes(*p)).collect();
        Some(Self {
            width,
            height,
            pixels,
        })
    }

    /// The pixel at (`x`, `y`), or transparent outside the image.
    pub fn packed(&self, x: usize, y: usize) -> u32 {
        let index = y.checked_mul(self.width).and_then(|r| r.checked_add(x));
        let inside = x < self.width && y < self.height;
        let pixel = index.filter(|_| inside).and_then(|i| self.pixels.get(i));
        pixel.copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::Image;

    #[test]
    fn reads_pbgra() {
        let image = Image::from_pbgra(2, 1, &[0, 0, 255, 255, 10, 20, 30, 128])
            .unwrap();
        assert_eq!(image.packed(0, 0), 0xFFFF_0000);
        assert_eq!(image.packed(5, 0), 0);
        assert!(Image::from_pbgra(2, 2, &[0; 8]).is_none());
    }
}
