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

/// Whether it moves: an animated GIF, PNG or WebP. Both formats say so near
/// the start; any GIF counts, since telling them apart takes decoding.
pub fn is_animated(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(4096)];
    let has = |mark: &[u8]| head.windows(mark.len()).any(|w| w == mark);
    match sniff(bytes) {
        Some(("image/gif", _)) => true,
        Some(("image/png", _)) => has(b"acTL"),
        Some(("image/webp", _)) => has(b"ANIM"),
        _ => false,
    }
}

/// Widths of the resized copies of a cover: list thumbnails, cards and the
/// work page (2x for dense screens is covered by the next width up).
pub const COVER_WIDTHS: [u32; 3] = [160, 320, 640];

/// Widths of the smaller copies of a chapter page.
pub const PAGE_WIDTHS: [u32; 2] = [720, 1080];
const PAGE_QUALITY: f32 = 75.0;
/// A copy of a page is kept only if it takes at most this share of the original.
const WORTH_KEEPING: f64 = 0.85;
/// Longest side a WebP can have.
const WEBP_MAX_SIDE: u32 = 16_383;

/// Memory ceiling for decoding an image to make copies (larger images keep
/// only the original).
const RESIZE_MAX_ALLOC: u64 = 256 * 1024 * 1024;

/// A resized copy: JPEG for covers, WebP for pages.
#[derive(Debug, Clone)]
pub struct Resized {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

/// JPEG copies of an image at each of `widths` narrower than the original,
/// keeping the aspect ratio. Transparency is flattened onto white. CPU-bound:
/// call it from a blocking task.
pub fn resized_copies(bytes: &[u8], widths: &[u32]) -> Result<Vec<Resized>, ImageError> {
    use image::codecs::jpeg::JpegEncoder;

    let img = decode(bytes)?;
    let mut out = Vec::new();
    for &target in widths.iter().filter(|&&t| t < img.width()) {
        let rgb = resize(&img, target);
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, 82)
            .encode_image(&rgb)
            .map_err(|_| ImageError::Unreadable)?;
        out.push(Resized {
            width: target,
            height: rgb.height(),
            bytes: jpeg,
        });
    }
    Ok(out)
}

/// WebP copies of a chapter page, only the ones clearly lighter than it.
/// None for what moves. CPU-bound: call it from a blocking task.
pub fn page_copies(bytes: &[u8]) -> Result<Vec<Resized>, ImageError> {
    if is_animated(bytes) {
        return Ok(Vec::new());
    }
    let img = decode(bytes)?;
    let mut out = Vec::new();
    for &target in PAGE_WIDTHS.iter().filter(|&&t| t < img.width()) {
        if scaled_height(&img, target) > WEBP_MAX_SIDE {
            continue;
        }
        let rgb = resize(&img, target);
        let webp = webp::Encoder::from_rgb(&rgb, rgb.width(), rgb.height())
            .encode_simple(false, PAGE_QUALITY)
            .map_err(|_| ImageError::Unreadable)?;
        if webp.len() as f64 <= bytes.len() as f64 * WORTH_KEEPING {
            out.push(Resized {
                width: target,
                height: rgb.height(),
                bytes: webp.to_vec(),
            });
        }
    }
    Ok(out)
}

fn decode(bytes: &[u8]) -> Result<image::DynamicImage, ImageError> {
    use image::{ImageReader, Limits};

    let mut reader = ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| ImageError::Unreadable)?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(RESIZE_MAX_ALLOC);
    reader.limits(limits);
    reader.decode().map_err(|_| ImageError::Unreadable)
}

/// Height at `width`, keeping the aspect ratio.
fn scaled_height(img: &image::DynamicImage, width: u32) -> u32 {
    let (w, h) = (u64::from(img.width()), u64::from(img.height()));
    ((h * u64::from(width) + w / 2) / w).max(1) as u32
}

/// Transparency is flattened onto white.
fn resize(img: &image::DynamicImage, width: u32) -> image::RgbImage {
    let height = scaled_height(img, width);
    let rgba = img
        .resize_exact(width, height, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    image::RgbImage::from_fn(width, height, |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let blend =
            |c: u8| ((u16::from(c) * u16::from(a) + 255 * (255 - u16::from(a))) / 255) as u8;
        image::Rgb([blend(r), blend(g), blend(b)])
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
    fn makes_narrower_jpeg_copies_only() {
        let png = encode_png(400, 600, |x, _| [(x % 256) as u8, 40, 90]);
        let copies = resized_copies(&png, &COVER_WIDTHS).unwrap();
        let sizes: Vec<_> = copies.iter().map(|c| (c.width, c.height)).collect();
        assert_eq!(sizes, vec![(160, 240), (320, 480)]);
        for c in &copies {
            let info = inspect(&c.bytes, usize::MAX).unwrap();
            assert_eq!(
                (info.content_type, info.width, info.height),
                ("image/jpeg", c.width, c.height)
            );
        }
        assert!(resized_copies(b"not an image", &COVER_WIDTHS).is_err());
    }

    #[test]
    fn page_copies_are_webp_and_worth_it() {
        // noise: heavy as PNG
        let noisy = |w, h| {
            encode_png(w, h, |x, y| {
                let n = (x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503)) >> 7;
                [n as u8, (n >> 8) as u8, (n >> 16) as u8]
            })
        };
        let page = noisy(800, 400);
        let copies = page_copies(&page).unwrap();
        let sizes: Vec<_> = copies.iter().map(|c| (c.width, c.height)).collect();
        assert_eq!(sizes, vec![(720, 360)]);
        for c in &copies {
            assert_eq!(sniff(&c.bytes).unwrap().1, "webp");
            assert!(c.bytes.len() < page.len());
        }
        // already lighter than any copy would be
        let rough = resize(&decode(&noisy(800, 400)).unwrap(), 800);
        let rough = webp::Encoder::from_rgb(&rough, 800, 400).encode(2.0);
        assert!(page_copies(&rough).unwrap().is_empty());
        // taller than a WebP can be
        assert!(page_copies(&encode_png(760, 17_500, |_, _| [9, 9, 9]))
            .unwrap()
            .is_empty());
        assert!(page_copies(b"GIF89a, which may move").unwrap().is_empty());
        assert!(page_copies(b"not an image").is_err());
    }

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
