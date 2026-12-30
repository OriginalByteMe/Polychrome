//! Drawing the live-readings screen: a clock and a tile per reading (name,
//! value and, for temperatures and percentages, a bar), laid out to suit
//! the screen's shape, over a dimmed picture or a dark background.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::{Rgba, RgbaImage};
use std::sync::OnceLock;

/// One reading to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub label: String,
    pub value: String,
    /// 0–1 for the bar; None draws no bar.
    pub frac: Option<f32>,
}

fn font() -> &'static FontRef<'static> {
    static F: OnceLock<FontRef<'static>> = OnceLock::new();
    F.get_or_init(|| FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).expect("bundled font"))
}

/// Width of `text` at `px`.
pub fn text_width(text: &str, px: f32) -> f32 {
    let f = font().as_scaled(PxScale::from(px));
    let mut w = 0.0;
    let mut prev = None;
    for c in text.chars() {
        let id = f.glyph_id(c);
        if let Some(p) = prev {
            w += f.kern(p, id);
        }
        w += f.h_advance(id);
        prev = Some(id);
    }
    w
}

/// Draw `text` with its top-left at (x, y).
pub fn draw_text(img: &mut RgbaImage, text: &str, x: f32, y: f32, px: f32, color: [u8; 3]) {
    let f = font().as_scaled(PxScale::from(px));
    let base = y + f.ascent();
    let mut pen = x;
    let mut prev = None;
    let (w, h) = img.dimensions();
    for c in text.chars() {
        let id = f.glyph_id(c);
        if let Some(p) = prev {
            pen += f.kern(p, id);
        }
        let g = id.with_scale_and_position(PxScale::from(px), ab_glyph::point(pen, base));
        pen += f.h_advance(id);
        prev = Some(id);
        let Some(o) = font().outline_glyph(g) else { continue };
        let b = o.px_bounds();
        o.draw(|gx, gy, cov| {
            let px_ = b.min.x as i32 + gx as i32;
            let py_ = b.min.y as i32 + gy as i32;
            if px_ < 0 || py_ < 0 || px_ as u32 >= w || py_ as u32 >= h {
                return;
            }
            blend(img.get_pixel_mut(px_ as u32, py_ as u32), color, cov);
        });
    }
}

fn blend(p: &mut Rgba<u8>, c: [u8; 3], a: f32) {
    let a = a.clamp(0.0, 1.0);
    for i in 0..3 {
        p[i] = (p[i] as f32 * (1.0 - a) + c[i] as f32 * a).round() as u8;
    }
    p[3] = 255;
}

fn rect(img: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, c: [u8; 3], a: f32) {
    let (iw, ih) = img.dimensions();
    let x0 = x.max(0.0) as u32;
    let y0 = y.max(0.0) as u32;
    let x1 = ((x + w).max(0.0) as u32).min(iw);
    let y1 = ((y + h).max(0.0) as u32).min(ih);
    for yy in y0..y1 {
        for xx in x0..x1 {
            blend(img.get_pixel_mut(xx, yy), c, a);
        }
    }
}

/// Columns × rows for `n` tiles in a `w`×`h` box, chosen so the tiles come
/// out as large as possible at roughly 1.7:1.
pub fn grid(n: usize, w: f32, h: f32) -> (usize, usize) {
    let n = n.max(1);
    let mut best = (1, n, 0.0f32);
    for cols in 1..=n {
        let rows = n.div_ceil(cols);
        let (tw, th) = (w / cols as f32, h / rows as f32);
        let size = (tw / 1.7).min(th);
        if size > best.2 + 0.5 {
            best = (cols, rows, size);
        }
    }
    (best.0, best.1)
}

/// The readings screen.
pub fn stats(
    w: u32,
    h: u32,
    round: bool,
    readings: &[Reading],
    clock: &str,
    background: Option<&RgbaImage>,
    accent: [u8; 3],
) -> RgbaImage {
    let mut img = match background {
        Some(bg) if bg.dimensions() == (w, h) => {
            let mut i = bg.clone();
            for p in i.pixels_mut() {
                for c in 0..3 {
                    p[c] = (p[c] as u16 * 35 / 100) as u8;
                }
                p[3] = 255;
            }
            i
        }
        _ => {
            let mut i = RgbaImage::new(w, h);
            for (_, y, p) in i.enumerate_pixels_mut() {
                let t = y as f32 / h.max(1) as f32;
                let v = (20.0 - 8.0 * t) as u8;
                *p = Rgba([v, v + 2, v + 6, 255]);
            }
            i
        }
    };

    // Round screens: keep everything inside the inscribed square.
    let (bx, by, bw, bh) = if round {
        let s = w.min(h) as f32 * 0.70;
        ((w as f32 - s) / 2.0, (h as f32 - s) / 2.0, s, s)
    } else {
        let m = (w.min(h) as f32 * 0.04).max(4.0);
        (m, m, w as f32 - 2.0 * m, h as f32 - 2.0 * m)
    };

    // Clock line.
    let clock_px = (bw.min(bh) * 0.11).clamp(12.0, 64.0);
    let cw = text_width(clock, clock_px);
    draw_text(&mut img, clock, bx + (bw - cw) / 2.0, by, clock_px, [210, 214, 222]);
    let top = by + clock_px * 1.35;
    let (bw, bh) = (bw, bh - (top - by));

    if readings.is_empty() {
        let msg = "Pick readings in Polychrome";
        let px = (bw / msg.len() as f32 * 1.8).clamp(10.0, 40.0);
        let tw = text_width(msg, px);
        draw_text(&mut img, msg, bx + (bw - tw) / 2.0, top + bh / 2.0 - px / 2.0, px, [150, 156, 166]);
        return img;
    }

    let (cols, rows) = grid(readings.len(), bw, bh);
    let (tw, th) = (bw / cols as f32, bh / rows as f32);
    let gap = (tw.min(th) * 0.06).max(2.0);
    for (i, r) in readings.iter().enumerate() {
        let (cx, cy) = (i % cols, i / cols);
        let x = bx + cx as f32 * tw + gap / 2.0;
        let y = top + cy as f32 * th + gap / 2.0;
        let (iw, ih) = (tw - gap, th - gap);
        rect(&mut img, x, y, iw, ih, [255, 255, 255], 0.06);

        let pad = (iw.min(ih) * 0.08).max(2.0);
        let label_px = (ih * 0.20).min(iw * 0.11).max(9.0);
        let mut label = r.label.clone();
        while text_width(&label, label_px) > iw - 2.0 * pad && label.chars().count() > 3 {
            label.pop();
            label = label.trim_end().to_string();
            if !label.ends_with('…') {
                label.pop();
                label.push('…');
            }
        }
        draw_text(&mut img, &label, x + pad, y + pad, label_px, [160, 166, 178]);

        let mut value_px = (ih * 0.46).min(iw * 0.30);
        while value_px > 8.0 && text_width(&r.value, value_px) > iw - 2.0 * pad {
            value_px -= 1.0;
        }
        let vy = y + pad + label_px * 1.2;
        draw_text(&mut img, &r.value, x + pad, vy, value_px, [240, 242, 246]);

        if let Some(f) = r.frac {
            let bar_h = (ih * 0.07).max(2.0);
            let bar_y = y + ih - pad - bar_h;
            let bar_w = iw - 2.0 * pad;
            rect(&mut img, x + pad, bar_y, bar_w, bar_h, [255, 255, 255], 0.12);
            rect(&mut img, x + pad, bar_y, bar_w * f.clamp(0.0, 1.0), bar_h, accent, 0.95);
        }
    }

    if round {
        // Outside the circle is never seen; black keeps JPEGs small.
        let (cx, cy, r) = (w as f32 / 2.0, h as f32 / 2.0, w.min(h) as f32 / 2.0);
        for (x, y, p) in img.enumerate_pixels_mut() {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            if dx * dx + dy * dy > r * r {
                *p = Rgba([0, 0, 0, 255]);
            }
        }
    }
    img
}

pub fn portrait(mut img: RgbaImage, readings: &[Reading], title: &str, accent: [u8; 3]) -> RgbaImage {
    let s = img.width() as f32 / 240.0;
    for (x, y, p) in img.enumerate_pixels_mut() {
        let (dx, dy) = ((x as f32 + 0.5) / s - 120.0, (y as f32 + 0.5) / s - 120.0);
        if dx * dx + dy * dy > 120.0 * 120.0 {
            *p = Rgba([0, 0, 0, 255]);
        } else {
            let shade = ((dy - 8.0) / 48.0).max((-dy - 73.0) / 33.0).clamp(0.0, 1.0);
            blend(p, [4, 12, 23], shade * 0.88);
        }
    }
    let mut center = |text: &str, x: f32, y: f32, px: f32, width: f32, color| {
        let mut text: String = text.chars().take(32).collect();
        if text_width(&text, px) > width {
            while text_width(&text, px) > width - px {
                text.pop();
            }
            text.push('…');
        }
        let left = x - text_width(&text, px) * 0.5;
        for offset in [0.0, 0.55] {
            draw_text(&mut img, &text, (left + offset) * s, y * s, px * s, color);
        }
    };
    center(title, 120.0, 14.0, 19.0, 106.0, [255; 3]);
    for (i, r) in readings.iter().take(2).enumerate() {
        let x = if readings.len() == 1 { 120.0 } else { 76.0 + i as f32 * 88.0 };
        center(&r.label, x, 147.0, 16.0, 80.0, accent.map(|c| c.max(108)));
        let px = 31.0_f32.min(81.0 / text_width(&r.value, 1.0));
        center(&r.value, x, 163.0, px, 82.0, [255; 3]);
    }
    if let Some(r) = readings.get(2) {
        center(&format!("{}  {}", r.label, r.value), 120.0, 197.0, 17.0, 131.0, [243, 248, 255]);
    }
    img
}

pub fn orbit(base: &RgbaImage, seconds: f32, accent: [u8; 3]) -> RgbaImage {
    let mut img = base.clone();
    let s = img.width() as f32 / 240.0;
    let phase = seconds * std::f32::consts::TAU / 14.0;
    for (x, y, p) in img.enumerate_pixels_mut() {
        let (dx, dy) = ((x as f32 + 0.5) / s - 120.0, (y as f32 + 0.5) / s - 120.0);
        let radius = (dx * dx + dy * dy).sqrt();
        if !(108.0..120.0).contains(&radius) {
            continue;
        }
        let angle = phase - dy.atan2(dx);
        let tail = angle.rem_euclid(std::f32::consts::PI);
        let d = (radius - 116.5).abs();
        let glow = (1.0 - tail / 2.7).max(0.0).powi(2);
        blend(p, accent, (2.0 - d).clamp(0.0, 1.0) * (0.18 + glow) + glow * (1.0 - d / 8.0) * 0.45);
        blend(p, [255; 3], 3.2 - d.hypot(tail.min(std::f32::consts::PI - tail) * radius));
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_moves_without_covering_the_portrait_or_readings() {
        let photo = RgbaImage::from_pixel(240, 240, Rgba([196, 137, 91, 255]));
        let fan = Reading { label: "Fan #1".into(), value: "1750 RPM".into(), frac: None };
        let base = portrait(photo.clone(), &[fan], "Strata", [95, 229, 220]);
        let a = orbit(&base, 0.0, [95, 229, 220]);
        let b = orbit(&base, 2.0, [95, 229, 220]);
        assert_eq!(a.get_pixel(105, 90), photo.get_pixel(105, 90));
        assert!(a.enumerate_pixels().filter(|(x, y, p)| b.get_pixel(*x, *y) != *p).count() > 100);
        assert_eq!(a.get_pixel(0, 0), &Rgba([0, 0, 0, 255]));
        assert!(a.enumerate_pixels().any(|(_, y, p)| y > 150 && p[2] > 220));
    }

    #[test]
    fn grid_shapes() {
        assert_eq!(grid(4, 1900.0, 440.0), (4, 1)); // long strip: one row
        assert_eq!(grid(4, 460.0, 1880.0), (1, 4)); // tall screen: one column
        assert_eq!(grid(4, 300.0, 200.0), (2, 2));
        assert_eq!(grid(1, 300.0, 300.0), (1, 1));
    }

    #[test]
    fn draws_text_and_bars() {
        let r = vec![
            Reading { label: "CPU".into(), value: "54.0°C".into(), frac: Some(0.54) },
            Reading { label: "GPU".into(), value: "61.5°C".into(), frac: Some(0.6) },
        ];
        let img = stats(320, 240, false, &r, "12:34", None, [0, 200, 160]);
        assert_eq!(img.dimensions(), (320, 240));
        // Text lit some pixels well above the background.
        assert!(img.pixels().filter(|p| p[0] > 180).count() > 200);
        // The accent bar is there.
        assert!(img.pixels().any(|p| p[1] > 150 && p[0] < 60));
        let round = stats(240, 240, true, &r, "12:34", None, [0, 200, 160]);
        assert_eq!(round.get_pixel(0, 0), &Rgba([0, 0, 0, 255]));
    }
}
