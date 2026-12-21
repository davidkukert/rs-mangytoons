//! Inspection of uploaded images: real type (magic bytes), size and dimensions.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageInfo {
    pub content_type: &'static str,
    pub extension: &'static str,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImageError {
    #[error("file is empty")]
    Empty,
    #[error("file exceeds the maximum size of {max} bytes")]
    TooLarge { max: usize },
    #[error("unsupported file type (allowed: JPEG, PNG, WebP, GIF)")]
    UnsupportedType,
    #[error("could not read image dimensions")]
    Unreadable,
    #[error("image dimensions {width}x{height} are outside the allowed range")]
    BadDimensions { width: u32, height: u32 },
}

pub const MIN_SIDE: u32 = 16;
pub const MAX_SIDE: u32 = 32_000;
pub const MAX_PIXELS: u64 = 120_000_000;

/// Detects the type from the file signature (never from the client's claim).
pub fn sniff(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("image/jpeg", "jpg"))
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(("image/png", "png"))
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(("image/webp", "webp"))
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(("image/gif", "gif"))
    } else {
        None
    }
}

pub fn inspect(bytes: &[u8], max_bytes: usize) -> Result<ImageInfo, ImageError> {
    if bytes.is_empty() {
        return Err(ImageError::Empty);
    }
    if bytes.len() > max_bytes {
        return Err(ImageError::TooLarge { max: max_bytes });
    }
    let (content_type, extension) = sniff(bytes).ok_or(ImageError::UnsupportedType)?;
    let size = imagesize::blob_size(bytes).map_err(|_| ImageError::Unreadable)?;
    let (width, height) = (size.width as u32, size.height as u32);
    if width < MIN_SIDE
        || height < MIN_SIDE
        || width > MAX_SIDE
        || height > MAX_SIDE
        || (width as u64) * (height as u64) > MAX_PIXELS
    {
        return Err(ImageError::BadDimensions { width, height });
    }
    Ok(ImageInfo {
        content_type,
        extension,
        width,
        height,
    })
}

/// Encodes a simple RGB PNG (used for development sample pages and tests).
pub fn encode_png(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    let mut data = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        for x in 0..width {
            data.extend_from_slice(&pixel(x, y));
        }
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, width, height);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().expect("png header");
        writer.write_image_data(&data).expect("png data");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_png_and_reads_dimensions() {
        let png = encode_png(40, 60, |_, _| [10, 20, 30]);
        let info = inspect(&png, 1 << 20).unwrap();
        assert_eq!(info.content_type, "image/png");
        assert_eq!((info.width, info.height), (40, 60));
    }

    #[test]
    fn rejects_fake_and_bad_files() {
        assert_eq!(inspect(b"", 10), Err(ImageError::Empty));
        assert_eq!(
            inspect(b"<svg></svg>", 100),
            Err(ImageError::UnsupportedType)
        );
        let png = encode_png(40, 60, |_, _| [0, 0, 0]);
        assert_eq!(inspect(&png, 10), Err(ImageError::TooLarge { max: 10 }));
        let tiny = encode_png(4, 4, |_, _| [0, 0, 0]);
        assert!(matches!(
            inspect(&tiny, 1 << 20),
            Err(ImageError::BadDimensions { .. })
        ));
        // a PNG signature followed by garbage
        let mut broken = png[..8].to_vec();
        broken.extend_from_slice(b"garbage");
        assert_eq!(inspect(&broken, 1 << 20), Err(ImageError::Unreadable));
    }
}
