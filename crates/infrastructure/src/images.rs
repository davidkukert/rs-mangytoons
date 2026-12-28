//! Uploaded images: real type (magic bytes), size, dimensions and conversion to
//! WebP.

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
    #[error("unsupported file type (allowed: JPEG, PNG, WebP, GIF, AVIF, TIFF, BMP)")]
    UnsupportedType,
    #[error("could not read image dimensions")]
    Unreadable,
    #[error("image dimensions {width}x{height} are outside the allowed range")]
    BadDimensions { width: u32, height: u32 },
    #[error("image is too large to convert; send it as JPEG, PNG or WebP")]
    TooLargeToConvert,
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
    } else if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" && &bytes[8..12] == b"avif" {
        Some(("image/avif", "avif"))
    } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        Some(("image/tiff", "tiff"))
    } else if bytes.starts_with(b"BM") {
        Some(("image/bmp", "bmp"))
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

const CONVERT_QUALITY: f32 = 90.0;
/// From 0 to 6. The default of libwebp, 4, takes two to four times longer than
/// this one for about the same weight and look (docs/operations/performance.md).
const CONVERT_EFFORT: i32 = 2;
/// Without loss takes many times longer: only for images up to this size.
const LOSSLESS_MAX_PIXELS: u64 = 10_000_000;

/// Converts an image already inspected to WebP. What every browser shows
/// (JPEG, PNG, GIF) stays as it came when it moves, is too large or would only
/// get heavier; the other formats always change, to JPEG if too tall for WebP.
/// CPU-bound: call it from a blocking task.
pub fn to_webp(info: ImageInfo, bytes: Vec<u8>) -> Result<(ImageInfo, Vec<u8>), ImageError> {
    let shown_everywhere = match info.extension {
        "webp" => return Ok((info, bytes)),
        "jpg" | "png" | "gif" => true,
        _ => false,
    };
    if shown_everywhere && (info.height > WEBP_MAX_SIDE || info.width > WEBP_MAX_SIDE) {
        return Ok((info, bytes));
    }
    if moves(&bytes) {
        return Ok((info, bytes));
    }
    let img = match decode_upright(&info, &bytes) {
        Ok(img) => img,
        Err(_) if shown_everywhere => return Ok((info, bytes)),
        Err(e) => return Err(e),
    };
    let (width, height) = (img.width(), img.height());
    let made = |content_type, extension, bytes| {
        let info = ImageInfo {
            content_type,
            extension,
            width,
            height,
        };
        Ok((info, bytes))
    };
    if width > WEBP_MAX_SIDE || height > WEBP_MAX_SIDE {
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 92)
            .encode_image(&flatten(&img.to_rgba8()))
            .map_err(|_| ImageError::Unreadable)?;
        return made("image/jpeg", "jpg", jpeg);
    }
    let webp = encode_webp(&img, false)?;
    if !shown_everywhere || webp.len() < bytes.len() {
        return made("image/webp", "webp", webp);
    }
    // few colors: lighter without loss than with it
    if info.extension != "jpg" && u64::from(width) * u64::from(height) <= LOSSLESS_MAX_PIXELS {
        let webp = encode_webp(&img, true)?;
        if webp.len() < bytes.len() {
            return made("image/webp", "webp", webp);
        }
    }
    Ok((info, bytes))
}

fn encode_webp(img: &image::DynamicImage, lossless: bool) -> Result<Vec<u8>, ImageError> {
    let (w, h) = (img.width(), img.height());
    let mut config = webp::WebPConfig::new().map_err(|_| ImageError::Unreadable)?;
    config.quality = CONVERT_QUALITY;
    if lossless {
        config.lossless = 1;
        config.alpha_compression = 0;
    } else {
        config.method = CONVERT_EFFORT;
    }
    let encode = |e: webp::Encoder| {
        e.encode_advanced(&config)
            .map(|m| m.to_vec())
            .map_err(|_| ImageError::Unreadable)
    };
    if img.color().has_alpha() {
        encode(webp::Encoder::from_rgba(&img.to_rgba8(), w, h))
    } else {
        encode(webp::Encoder::from_rgb(&img.to_rgb8(), w, h))
    }
}

/// Like [`is_animated`], but a GIF with a single frame doesn't move.
fn moves(bytes: &[u8]) -> bool {
    use image::AnimationDecoder;
    if !matches!(sniff(bytes), Some((_, "gif"))) {
        return is_animated(bytes);
    }
    // one that can't be read is left alone
    image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes))
        .map_or(true, |d| d.into_frames().take(2).count() != 1)
}

/// The pixels as a browser shows them: turned as the camera says and in sRGB,
/// since WebP copies carry neither.
fn decode_upright(info: &ImageInfo, bytes: &[u8]) -> Result<image::DynamicImage, ImageError> {
    use image::{DynamicImage, ImageDecoder, ImageReader, Limits};

    // four bytes per pixel at most
    if u64::from(info.width) * u64::from(info.height) * 4 > RESIZE_MAX_ALLOC {
        return Err(ImageError::TooLargeToConvert);
    }
    if info.extension == "avif" {
        // its parser may panic with a damaged file, instead of refusing it
        return std::panic::catch_unwind(|| decode_avif(bytes))
            .unwrap_or(Err(ImageError::Unreadable));
    }
    let mut reader = ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| ImageError::Unreadable)?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(RESIZE_MAX_ALLOC);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| ImageError::Unreadable)?;
    let turn = decoder.orientation().ok();
    let profile = decoder.icc_profile().ok().flatten();
    let img = DynamicImage::from_decoder(decoder).map_err(|_| ImageError::Unreadable)?;
    let mut img = match profile {
        Some(p) => to_srgb(img, &p),
        None => img,
    };
    if let Some(turn) = turn {
        img.apply_orientation(turn);
    }
    Ok(img)
}

/// Applies a color profile. One that doesn't fit the pixels is ignored.
fn to_srgb(img: image::DynamicImage, icc: &[u8]) -> image::DynamicImage {
    use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};

    let convert = || {
        let from = ColorProfile::new_from_slice(icc).ok()?;
        let to = ColorProfile::new_srgb();
        let (w, h) = (img.width(), img.height());
        let alpha = img.color().has_alpha();
        let run = |src: &[u8], src_layout, dst_layout, channels: usize| {
            let mut out = vec![0u8; w as usize * h as usize * channels];
            from.create_transform_8bit(src_layout, &to, dst_layout, TransformOptions::default())
                .ok()?
                .transform(src, &mut out)
                .ok()?;
            Some(out)
        };
        match (from.color_space, img.color().has_color(), alpha) {
            (DataColorSpace::Rgb, true, false) => {
                let out = run(&img.to_rgb8(), Layout::Rgb, Layout::Rgb, 3)?;
                image::RgbImage::from_raw(w, h, out).map(Into::into)
            }
            (DataColorSpace::Rgb, true, true) => {
                let out = run(&img.to_rgba8(), Layout::Rgba, Layout::Rgba, 4)?;
                image::RgbaImage::from_raw(w, h, out).map(Into::into)
            }
            (DataColorSpace::Gray, false, false) => {
                let out = run(&img.to_luma8(), Layout::Gray, Layout::Rgb, 3)?;
                image::RgbImage::from_raw(w, h, out).map(Into::into)
            }
            (DataColorSpace::Gray, false, true) => {
                let out = run(&img.to_luma_alpha8(), Layout::GrayAlpha, Layout::Rgba, 4)?;
                image::RgbaImage::from_raw(w, h, out).map(Into::into)
            }
            _ => None,
        }
    };
    let converted: Option<image::DynamicImage> = convert();
    converted.unwrap_or(img)
}

fn decode_avif(bytes: &[u8]) -> Result<image::DynamicImage, ImageError> {
    use avif_decode::Image;

    let bad = |_| ImageError::Unreadable;
    // the size in the video data is the one that takes memory, and it may not
    // be the one the file claims; up to 16 bits per channel
    let data = avif_parse::read_avif(&mut &bytes[..]).map_err(bad)?;
    let mut parts = vec![data.primary_item_metadata().map_err(bad)?];
    parts.extend(data.alpha_item_metadata().map_err(bad)?);
    if parts.iter().any(|m| {
        u64::from(m.max_frame_width.get()) * u64::from(m.max_frame_height.get()) * 8
            > RESIZE_MAX_ALLOC
    }) {
        return Err(ImageError::TooLargeToConvert);
    }
    drop(data);
    let img = avif_decode::Decoder::from_avif(bytes)
        .and_then(|d| d.to_image())
        .map_err(|_| ImageError::Unreadable)?;
    let high = |v: u16| (v >> 8) as u8;
    macro_rules! pixels {
        ($buffer:ty, $img:ident, |$p:ident| $channels:expr) => {{
            let (w, h) = ($img.width() as u32, $img.height() as u32);
            let raw = $img.pixels().flat_map(|$p| $channels).collect();
            <$buffer>::from_raw(w, h, raw).map(image::DynamicImage::from)
        }};
    }
    use image::{GrayImage, RgbImage, RgbaImage};
    match img {
        Image::Rgb8(i) => pixels!(RgbImage, i, |p| [p.r, p.g, p.b]),
        Image::Rgb16(i) => pixels!(RgbImage, i, |p| [high(p.r), high(p.g), high(p.b)]),
        Image::Rgba8(i) => pixels!(RgbaImage, i, |p| [p.r, p.g, p.b, p.a]),
        Image::Rgba16(i) => {
            pixels!(RgbaImage, i, |p| [
                high(p.r),
                high(p.g),
                high(p.b),
                high(p.a)
            ])
        }
        Image::Gray8(i) => pixels!(GrayImage, i, |p| [p.value()]),
        Image::Gray16(i) => pixels!(GrayImage, i, |p| [high(p.value())]),
    }
    .ok_or(ImageError::Unreadable)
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
    flatten(
        &img.resize_exact(width, height, image::imageops::FilterType::Lanczos3)
            .to_rgba8(),
    )
}

/// Puts what is transparent over white.
fn flatten(rgba: &image::RgbaImage) -> image::RgbImage {
    image::RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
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

    /// Heavy as PNG.
    fn noise(w: u32, h: u32) -> Vec<u8> {
        encode_png(w, h, |x, y| {
            let n = (x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503)) >> 7;
            [n as u8, (n >> 8) as u8, (n >> 16) as u8]
        })
    }

    #[test]
    fn page_copies_are_webp_and_worth_it() {
        let page = noise(800, 400);
        let copies = page_copies(&page).unwrap();
        let sizes: Vec<_> = copies.iter().map(|c| (c.width, c.height)).collect();
        assert_eq!(sizes, vec![(720, 360)]);
        for c in &copies {
            assert_eq!(sniff(&c.bytes).unwrap().1, "webp");
            assert!(c.bytes.len() < page.len());
        }
        // already lighter than any copy would be
        let rough = resize(&decode(&noise(800, 400)).unwrap(), 800);
        let rough = webp::Encoder::from_rgb(&rough, 800, 400).encode(2.0);
        assert!(page_copies(&rough).unwrap().is_empty());
        // taller than a WebP can be
        assert!(page_copies(&encode_png(760, 17_500, |_, _| [9, 9, 9]))
            .unwrap()
            .is_empty());
        assert!(page_copies(b"GIF89a, which may move").unwrap().is_empty());
        assert!(page_copies(b"not an image").is_err());
    }

    fn converted(bytes: Vec<u8>) -> (ImageInfo, Vec<u8>) {
        let info = inspect(&bytes, usize::MAX).unwrap();
        let (made, out) = to_webp(info, bytes).unwrap();
        // what is said about the new file is true
        assert_eq!(inspect(&out, usize::MAX).unwrap(), made);
        (made, out)
    }

    fn encoded(img: &image::DynamicImage, format: image::ImageFormat) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    fn close(got: image::Rgba<u8>, want: [u8; 4]) -> bool {
        got.0.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 12)
    }

    /// Red on the left, blue on the right, with some noise.
    fn two_sides(w: u32, h: u32) -> image::DynamicImage {
        image::RgbImage::from_fn(w, h, |x, y| {
            let n = ((x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503)) >> 13) as u8 % 6;
            image::Rgb(if x < w / 2 {
                [200 + n, 40, 40 + n]
            } else {
                [40, 40 + n, 200 + n]
            })
        })
        .into()
    }

    #[test]
    fn every_format_becomes_webp() {
        use image::ImageFormat::{Bmp, Gif, Jpeg, Png, Tiff};
        let img = two_sides(320, 200);
        for format in [Png, Jpeg, Gif, Tiff, Bmp] {
            let (info, out) = converted(encoded(&img, format));
            assert_eq!(
                (info.content_type, info.width, info.height),
                ("image/webp", 320, 200),
                "{format:?}"
            );
            let seen = decode(&out).unwrap().to_rgba8();
            assert!(close(*seen.get_pixel(40, 100), [202, 40, 42, 255]));
            assert!(close(*seen.get_pixel(280, 100), [40, 42, 202, 255]));
        }
        // a WebP is kept as it is
        let webp = encode_webp(&img, false).unwrap();
        assert_eq!(converted(webp.clone()).1, webp);
    }

    #[test]
    fn avif_becomes_webp_with_its_transparency() {
        let (info, out) = converted(include_bytes!("../testdata/rgb10.avif").to_vec());
        assert_eq!((info.extension, info.width, info.height), ("webp", 32, 48));
        let seen = decode(&out).unwrap().to_rgba8();
        assert!(close(*seen.get_pixel(4, 24), [200, 40, 40, 255]));
        assert!(close(*seen.get_pixel(28, 24), [40, 40, 200, 255]));

        let (_, out) = converted(include_bytes!("../testdata/rgba10.avif").to_vec());
        let seen = decode(&out).unwrap().to_rgba8();
        assert!(close(*seen.get_pixel(4, 6), [200, 40, 40, 255]));
        assert!(seen.get_pixel(4, 42).0[3] < 12);

        // cut in the middle: refused, never kept
        let cut = include_bytes!("../testdata/rgb10.avif")[..250].to_vec();
        let info = inspect(&cut, usize::MAX).unwrap();
        assert_eq!(to_webp(info, cut), Err(ImageError::Unreadable));
    }

    #[test]
    fn keeps_what_should_not_change() {
        use image::{codecs::gif::GifEncoder, Frame};
        // moves
        let mut gif = Vec::new();
        {
            let mut e = GifEncoder::new(&mut gif);
            for _ in 0..2 {
                e.encode_frame(Frame::new(two_sides(40, 40).to_rgba8()))
                    .unwrap();
            }
        }
        assert_eq!(converted(gif.clone()).1, gif);
        // taller than a WebP can be
        let tall = encode_png(20, 17_000, |_, y| [y as u8, 9, 9]);
        assert_eq!(converted(tall.clone()).1, tall);
        let bmp = encoded(&decode(&tall).unwrap(), image::ImageFormat::Bmp);
        assert_eq!(converted(bmp).0.content_type, "image/jpeg");
        // already lighter than the WebP would be
        let mut rough = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut rough, 5)
            .encode_image(&decode(&noise(320, 200)).unwrap())
            .unwrap();
        assert_eq!(converted(rough.clone()).1, rough);
        // damaged after the start, as accepted before
        let mut broken = encode_png(40, 60, |x, y| [x as u8, y as u8, 0]);
        broken.truncate(60);
        assert_eq!(converted(broken.clone()).1, broken);
    }

    #[test]
    fn turns_as_the_camera_says_and_keeps_the_colors() {
        use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder};
        // EXIF orientation 6: a quarter turn clockwise
        let jpeg = encoded(&two_sides(320, 200), image::ImageFormat::Jpeg);
        let exif = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        let mut turned = vec![0xFF, 0xD8, 0xFF, 0xE1, 0, exif.len() as u8 + 2];
        turned.extend_from_slice(exif);
        turned.extend_from_slice(&jpeg[2..]);
        let (info, out) = converted(turned);
        assert_eq!((info.width, info.height), (200, 320));
        let seen = decode(&out).unwrap().to_rgba8();
        assert!(close(*seen.get_pixel(100, 40), [202, 40, 42, 255]));

        // the same numbers in a wider profile are a stronger red in sRGB
        let profile = moxcms::ColorProfile::new_display_p3().encode().unwrap();
        let mut png = Vec::new();
        let mut e = PngEncoder::new(&mut png);
        e.set_icc_profile(profile).unwrap();
        e.write_image(
            two_sides(320, 200).as_bytes(),
            320,
            200,
            ExtendedColorType::Rgb8,
        )
        .unwrap();
        let (_, out) = converted(png);
        let red = decode(&out).unwrap().to_rgba8().get_pixel(40, 100).0;
        assert!(red[0] > 210 && red[1] < 30, "{red:?}");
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
