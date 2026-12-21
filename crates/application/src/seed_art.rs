//! Procedural artwork for the development seed: legible covers (title, type
//! and a composition per work) and comic-style pages, so the catalog does
//! not look empty in development, end-to-end tests and visual snapshots.
//!
//! Everything is deterministic: the same inputs produce the same PNG bytes.

use infrastructure::images;

type Rgb = [u8; 3];

/// A small RGB canvas with the drawing helpers the seed needs.
struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<Rgb>,
}

impl Canvas {
    fn new(width: u32, height: u32, fill: impl Fn(u32, u32) -> Rgb) -> Self {
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            for x in 0..width {
                pixels.push(fill(x, y));
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    fn set(&mut self, x: i64, y: i64, c: Rgb) {
        if x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height {
            self.pixels[(y as u32 * self.width + x as u32) as usize] = c;
        }
    }

    fn get(&self, x: u32, y: u32) -> Rgb {
        self.pixels[(y * self.width + x) as usize]
    }

    fn rect(&mut self, x: i64, y: i64, w: i64, h: i64, c: Rgb) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, c);
            }
        }
    }

    /// Mixes `c` over the area with weight `alpha` (0..=255).
    fn shade(&mut self, x: u32, y: u32, w: u32, h: u32, c: Rgb, alpha: u8) {
        for yy in y..(y + h).min(self.height) {
            for xx in x..(x + w).min(self.width) {
                let p = self.get(xx, yy);
                self.set(xx as i64, yy as i64, mix(p, c, alpha));
            }
        }
    }

    fn circle(&mut self, cx: i64, cy: i64, r: i64, c: Rgb) {
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                if (x - cx).pow(2) + (y - cy).pow(2) <= r * r {
                    self.set(x, y, c);
                }
            }
        }
    }

    fn ring(&mut self, cx: i64, cy: i64, r: i64, thickness: i64, c: Rgb) {
        let (outer, inner) = (r * r, (r - thickness).max(0).pow(2));
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                let d = (x - cx).pow(2) + (y - cy).pow(2);
                if d <= outer && d > inner {
                    self.set(x, y, c);
                }
            }
        }
    }

    /// Text in the 5×7 bitmap font; each font pixel becomes `scale`² pixels.
    fn text(&mut self, s: &str, x: i64, y: i64, scale: i64, c: Rgb) {
        let mut cx = x;
        for ch in s.chars() {
            let glyph = glyph(ch);
            for (row, bits) in glyph.iter().enumerate() {
                for col in 0..5 {
                    if bits & (0x10 >> col) != 0 {
                        self.rect(cx + col * scale, y + row as i64 * scale, scale, scale, c);
                    }
                }
            }
            cx += 6 * scale;
        }
    }

    fn png(&self) -> Vec<u8> {
        images::encode_png(self.width, self.height, |x, y| self.get(x, y))
    }
}

fn mix(a: Rgb, b: Rgb, alpha: u8) -> Rgb {
    let t = u32::from(alpha);
    let m = |x: u8, y: u8| ((u32::from(x) * (255 - t) + u32::from(y) * t) / 255) as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

/// HSL (hue in degrees, saturation and lightness in percent) to RGB.
fn hsl(h: u32, s: u32, l: u32) -> Rgb {
    let (h, s, l) = (
        f64::from(h % 360),
        f64::from(s) / 100.0,
        f64::from(l) / 100.0,
    );
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [to(r), to(g), to(b)]
}

/// Width in pixels of `s` written at `scale`.
fn text_width(s: &str, scale: i64) -> i64 {
    (s.chars().count() as i64 * 6 - 1).max(0) * scale
}

/// Uppercase without diacritics (the bitmap font has plain capitals only).
fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c.to_uppercase().next().unwrap_or(c) {
            'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
            'É' | 'È' | 'Ê' | 'Ë' => 'E',
            'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
            'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
            'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
            'Ç' => 'C',
            'Ñ' => 'N',
            other => other,
        })
        .collect()
}

/// Greedy word wrap to `max` characters per line.
fn wrap(s: &str, max: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in s.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= max => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// 5×7 glyphs (one byte per row, bit 4 = leftmost column).
fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '.' => [0, 0, 0, 0, 0, 0x0C, 0x0C],
        ',' => [0, 0, 0, 0, 0x0C, 0x04, 0x08],
        ':' => [0, 0x0C, 0x0C, 0, 0x0C, 0x0C, 0],
        '-' => [0, 0, 0, 0x1F, 0, 0, 0],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0, 0x04],
        '?' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0, 0x04],
        '\'' => [0x04, 0x04, 0x08, 0, 0, 0, 0],
        '·' => [0, 0, 0, 0x0C, 0x0C, 0, 0],
        _ => [0; 7],
    }
}

/// Cover art: a gradient sky, one of four compositions and the title on a
/// dark band at the bottom (the type is shown by the interface, not the art).
pub fn cover(title: &str, index: u32, width: u32, height: u32) -> Vec<u8> {
    let hue = (index * 137 + 210) % 360;
    let (top, bottom) = (hsl(hue, 55, 22), hsl(hue + 40, 65, 48));
    let mut c = Canvas::new(width, height, |_, y| {
        mix(top, bottom, (y * 255 / height) as u8)
    });
    let (w, h) = (i64::from(width), i64::from(height));
    let accent = hsl(hue + 180, 80, 65);
    let deep = hsl(hue + 20, 45, 12);

    match index % 4 {
        // sun over layered mountains
        0 => {
            c.circle(w * 2 / 3, h / 3, w / 5, accent);
            for (layer, light) in [(0i64, 30u32), (1, 20), (2, 12)] {
                let base = h / 2 + layer * h / 10;
                let color = hsl(hue + 10, 40, light);
                for x in 0..w {
                    let peak = ((x + layer * 53) % 120 - 60).abs();
                    for y in base + peak / 2..h {
                        c.set(x, y, color);
                    }
                }
            }
        }
        // concentric rings and a star field
        1 => {
            for i in 0..90i64 {
                let (sx, sy) = ((i * 97 + 13) % w, (i * 61 + 7) % (h * 2 / 3));
                c.rect(sx, sy, 2, 2, [235, 235, 245]);
            }
            for (k, r) in [w / 2, w * 2 / 5, w * 3 / 10, w / 5]
                .into_iter()
                .enumerate()
            {
                let light = 40 + 8 * k as u32;
                c.ring(
                    w / 3,
                    h * 2 / 5,
                    r,
                    10,
                    hsl(hue + 180 + 15 * k as u32, 70, light),
                );
            }
            c.circle(w / 3, h * 2 / 5, w / 10, accent);
        }
        // diagonal bands under a crescent moon
        2 => {
            for y in 0..h {
                for x in 0..w {
                    if (x + y) % 70 < 22 && y > h / 3 {
                        let p = c.get(x as u32, y as u32);
                        c.set(x, y, mix(p, deep, 140));
                    }
                }
            }
            c.circle(w / 3, h / 4, w / 7, [245, 238, 214]);
            c.circle(w / 3 + w / 16, h / 4 - w / 30, w / 8, top);
        }
        // city skyline at night
        _ => {
            c.circle(w * 3 / 4, h / 5, w / 10, accent);
            let mut x = 0i64;
            let mut i = 0i64;
            while x < w {
                let bw = 30 + (i * 37) % 40;
                let bh = h / 4 + (i * 71) % (h / 3);
                let top_y = h * 4 / 5 - bh;
                c.rect(x, top_y, bw - 4, h - top_y, deep);
                for wy in (top_y + 10..h * 4 / 5).step_by(18) {
                    for wx in (x + 6..x + bw - 10).step_by(12) {
                        if (wx * 7 + wy * 3 + i) % 5 < 2 {
                            c.rect(wx, wy, 5, 7, hsl(hue + 180, 90, 72));
                        }
                    }
                }
                x += bw;
                i += 1;
            }
        }
    }

    // title band
    let title = fold(title);
    let scale = 3;
    let max_chars = ((w - 48) / (6 * scale)) as usize;
    let lines = wrap(&title, max_chars);
    let line_h = 9 * scale;
    let band_h = lines.len() as i64 * line_h + 44;
    let band_y = h - band_h;
    c.shade(0, band_y as u32, width, band_h as u32, [8, 8, 14], 200);
    c.rect(24, band_y, 48, 4, accent);
    for (i, line) in lines.iter().enumerate() {
        c.text(
            line,
            24,
            band_y + 22 + i as i64 * line_h,
            scale,
            [250, 250, 252],
        );
    }

    c.png()
}

/// Page art: paper, three to four panels (the layout varies per page), shapes
/// tinted per work and a caption with the page number.
pub fn page(index: u32, number: u32, width: u32, height: u32) -> Vec<u8> {
    let hue = (index * 137 + 210) % 360;
    let paper = [246, 243, 236];
    let ink = [24, 22, 30];
    let mut c = Canvas::new(width, height, |_, _| paper);
    let (w, h) = (i64::from(width), i64::from(height));
    let (m, g) = (20i64, 12i64);

    // panel rectangles (x, y, w, h)
    let inner_w = w - 2 * m;
    let row1 = (h - 2 * m - 2 * g) * 2 / 5;
    let row2 = (h - 2 * m - 2 * g) / 3;
    let row3 = h - 2 * m - 2 * g - row1 - row2;
    let half = (inner_w - g) / 2;
    let panels: Vec<(i64, i64, i64, i64)> = match number % 3 {
        0 => vec![
            (m, m, inner_w, row1),
            (m, m + row1 + g, half, row2),
            (m + half + g, m + row1 + g, half, row2),
            (m, m + row1 + row2 + 2 * g, inner_w, row3),
        ],
        1 => vec![
            (m, m, half, row1),
            (m + half + g, m, half, row1),
            (m, m + row1 + g, inner_w, row2 + g + row3),
        ],
        _ => vec![
            (m, m, inner_w, row1 + g + row2),
            (m, m + row1 + row2 + 2 * g, half, row3),
            (m + half + g, m + row1 + row2 + 2 * g, half, row3),
        ],
    };

    for (k, &(x, y, pw, ph)) in panels.iter().enumerate() {
        let k = k as i64;
        let tone = hsl(hue + k as u32 * 25, 35, 78 + (k as u32 % 2) * 6);
        c.rect(x, y, pw, ph, tone);
        // a horizon and a figure-like shape, placed per panel
        let horizon = y + ph * 2 / 3;
        c.rect(x, horizon, pw, y + ph - horizon, hsl(hue + 30, 30, 62));
        let fx = x + pw * (1 + (k + i64::from(number)) % 3) / 4;
        c.circle(
            fx,
            horizon - ph / 5,
            (ph / 9).max(8),
            hsl(hue + 200, 35, 40),
        );
        c.rect(
            fx - ph / 12,
            horizon - ph / 8,
            ph / 6,
            ph / 8,
            hsl(hue + 200, 35, 40),
        );
        // speed lines in the first panel
        if k == 0 {
            for i in 0..8 {
                let ly = y + 14 + i * (ph / 10);
                c.rect(x + pw / 2, ly, pw / 2 - 14, 2, hsl(hue, 20, 88));
            }
        }
        // panel border
        for t in 0..4 {
            c.rect(x - t, y - t, pw + 2 * t, 1, ink);
            c.rect(x - t, y + ph + t - 1, pw + 2 * t, 1, ink);
            c.rect(x - t, y - t, 1, ph + 2 * t, ink);
            c.rect(x + pw + t - 1, y - t, 1, ph + 2 * t, ink);
        }
    }

    // caption box with the page number
    let caption = format!("PAGINA {number}");
    let (cx, cy) = (m + 12, m + 12);
    let cw = text_width(&caption, 3) + 24;
    c.rect(cx - 3, cy - 3, cw + 6, 21 + 24 + 6, ink);
    c.rect(cx, cy, cw, 21 + 24, [255, 252, 240]);
    c.text(&caption, cx + 12, cy + 12, 3, ink);

    c.png()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_accents_and_wraps_titles() {
        assert_eq!(fold("O Último Dragão de Jade"), "O ULTIMO DRAGAO DE JADE");
        assert_eq!(fold("Café na Lua"), "CAFE NA LUA");
        assert_eq!(
            wrap("O ULTIMO DRAGAO DE JADE", 16),
            vec!["O ULTIMO DRAGAO", "DE JADE"]
        );
    }

    #[test]
    fn every_seed_title_character_has_a_glyph() {
        for title in [
            "A Lâmina do Crepúsculo",
            "Jardim de Neon",
            "O Último Dragão de Jade",
            "Café na Lua",
        ] {
            for ch in fold(title).chars().filter(|c| *c != ' ') {
                assert_ne!(glyph(ch), [0; 7], "missing glyph for {ch:?}");
            }
        }
    }

    #[test]
    fn art_is_deterministic_png() {
        let a = cover("Jardim de Neon", 1, 360, 540);
        assert_eq!(a, cover("Jardim de Neon", 1, 360, 540));
        assert!(a.starts_with(b"\x89PNG"));
        for i in 0..4 {
            assert!(cover("Teste", i, 360, 540).starts_with(b"\x89PNG"));
        }
        let p = page(2, 5, 400, 600);
        assert_eq!(p, page(2, 5, 400, 600));
        assert!(p.starts_with(b"\x89PNG"));
    }
}
