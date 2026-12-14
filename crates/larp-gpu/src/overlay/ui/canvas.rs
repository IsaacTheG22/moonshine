//! The menu's drawing surface: an RGB picture with a clip rectangle and a
//! global opacity, and the primitives the menu is made of: anti-aliased
//! rounded rectangles (straight spans are filled, only the edges are
//! measured), discs, rings, capsule strokes, soft shadows, vertical
//! gradients and text from cached glyph bitmaps.

use super::super::{blend, ttf};

pub(crate) type Rgb = [u8; 3];

/// A rectangle in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Rect {
    pub(crate) x0: f32,
    pub(crate) y0: f32,
    pub(crate) x1: f32,
    pub(crate) y1: f32,
}

impl Rect {
    pub(crate) const fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self { x0, y0, x1, y1 }
    }

    pub(crate) fn w(&self) -> f32 {
        self.x1 - self.x0
    }

    pub(crate) fn h(&self) -> f32 {
        self.y1 - self.y0
    }

    pub(crate) fn cx(&self) -> f32 {
        (self.x0 + self.x1) / 2.0
    }

    pub(crate) fn cy(&self) -> f32 {
        (self.y0 + self.y1) / 2.0
    }

    pub(crate) fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }

    pub(crate) fn inset(&self, d: f32) -> Rect {
        Rect::new(self.x0 + d, self.y0 + d, self.x1 - d, self.y1 - d)
    }

    pub(crate) fn offset(&self, dx: f32, dy: f32) -> Rect {
        Rect::new(self.x0 + dx, self.y0 + dy, self.x1 + dx, self.y1 + dy)
    }
}

pub(crate) struct Canvas {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<Rgb>,
    clip: (i32, i32, i32, i32),
    /// Multiplies every alpha drawn (a fade).
    pub(crate) opacity: f32,
}

impl Canvas {
    pub(crate) fn new(width: u32, height: u32, fill: Rgb) -> Self {
        Self {
            width,
            height,
            pixels: vec![fill; (width * height) as usize],
            clip: (0, 0, width as i32, height as i32),
            opacity: 1.0,
        }
    }

    pub(crate) fn from_pixels(width: u32, height: u32, pixels: Vec<Rgb>) -> Self {
        debug_assert_eq!(pixels.len(), (width * height) as usize);
        Self { width, height, pixels, clip: (0, 0, width as i32, height as i32), opacity: 1.0 }
    }

    /// Restricts drawing to `r` (None: the whole picture); returns the clip
    /// before, to put back.
    pub(crate) fn clip(&mut self, r: Option<Rect>) -> (i32, i32, i32, i32) {
        let old = self.clip;
        self.clip = match r {
            Some(r) => (
                (r.x0.floor() as i32).max(0),
                (r.y0.floor() as i32).max(0),
                (r.x1.ceil() as i32).min(self.width as i32),
                (r.y1.ceil() as i32).min(self.height as i32),
            ),
            None => (0, 0, self.width as i32, self.height as i32),
        };
        old
    }

    pub(crate) fn restore_clip(&mut self, c: (i32, i32, i32, i32)) {
        self.clip = c;
    }

    #[inline]
    fn mix(&mut self, i: usize, colour: Rgb, a: f32) {
        let a = a * self.opacity;
        if a >= 0.999 {
            self.pixels[i] = colour;
        } else if a > 0.002 {
            self.pixels[i] = blend(self.pixels[i], colour, a);
        }
    }

    /// One pixel, blended by `alpha`.
    pub(crate) fn put(&mut self, x: i32, y: i32, colour: Rgb, alpha: f32) {
        let (cx0, cy0, cx1, cy1) = self.clip;
        if x < cx0 || y < cy0 || x >= cx1 || y >= cy1 {
            return;
        }
        let i = (y as u32 * self.width + x as u32) as usize;
        self.mix(i, colour, alpha);
    }

    /// A span of one row filled with `colour` at `alpha`.
    fn span(&mut self, y: i32, xa: i32, xb: i32, colour: Rgb, alpha: f32) {
        let (cx0, cy0, cx1, cy1) = self.clip;
        if y < cy0 || y >= cy1 {
            return;
        }
        let (xa, xb) = (xa.max(cx0), xb.min(cx1));
        if xa >= xb {
            return;
        }
        let row = (y as u32 * self.width) as usize;
        let a = alpha * self.opacity;
        if a >= 0.999 {
            self.pixels[row + xa as usize..row + xb as usize].fill(colour);
        } else if a > 0.002 {
            for p in &mut self.pixels[row + xa as usize..row + xb as usize] {
                *p = blend(*p, colour, a);
            }
        }
    }

    pub(crate) fn rect(&mut self, r: Rect, colour: Rgb, alpha: f32) {
        for y in r.y0.round() as i32..r.y1.round() as i32 {
            self.span(y, r.x0.round() as i32, r.x1.round() as i32, colour, alpha);
        }
    }

    /// A rounded rectangle; the edge is smoothed by coverage.
    pub(crate) fn round(&mut self, r: Rect, radius: f32, colour: Rgb, alpha: f32) {
        if r.w() <= 0.0 || r.h() <= 0.0 || alpha <= 0.0 {
            return;
        }
        let rad = radius.min(r.w() / 2.0).min(r.h() / 2.0).max(0.0);
        let (cx, cy) = (r.cx(), r.cy());
        let (hx, hy) = (r.w() / 2.0 - rad, r.h() / 2.0 - rad);
        let sdf = |x: f32, y: f32| {
            let (qx, qy) = ((x - cx).abs() - hx, (y - cy).abs() - hy);
            qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rad
        };
        let (cx0, cy0, cx1, cy1) = self.clip;
        let ya = (r.y0.floor() as i32 - 1).max(cy0);
        let yb = (r.y1.ceil() as i32 + 1).min(cy1);
        // Pixels whose centres lie within the straight section.
        let sa = (cx - hx - 0.5).ceil() as i32;
        let sb = (cx + hx - 0.5).floor() as i32 + 1;
        let (sa, sb) = if sa < sb { (sa, sb) } else { (cx.floor() as i32, cx.floor() as i32) };
        let (ea, eb) = ((r.x0.floor() as i32 - 1).max(cx0), (r.x1.ceil() as i32 + 1).min(cx1));
        for y in ya..yb {
            let py = y as f32 + 0.5;
            let qy = (py - cy).abs() - hy;
            let cover = (0.5 - (qy - rad)).clamp(0.0, 1.0);
            if cover > 0.0 && sa < sb {
                self.span(y, sa, sb, colour, cover * alpha);
            }
            // The two ends: measured pixel by pixel.
            for range in [ea..sa.max(ea).min(eb), sb.max(ea).min(eb)..eb] {
                for x in range {
                    let c = (0.5 - sdf(x as f32 + 0.5, py)).clamp(0.0, 1.0);
                    if c > 0.0 {
                        self.put(x, y, colour, c * alpha);
                    }
                }
            }
        }
    }

    /// A rounded outline `width` thick, inside `r`.
    pub(crate) fn stroke(&mut self, r: Rect, radius: f32, width: f32, colour: Rgb, alpha: f32) {
        let rad = radius.min(r.w() / 2.0).min(r.h() / 2.0).max(0.0);
        let (cx, cy) = (r.cx(), r.cy());
        let (hx, hy) = (r.w() / 2.0 - rad, r.h() / 2.0 - rad);
        let (cx0, cy0, cx1, cy1) = self.clip;
        let sdf = |x: f32, y: f32| {
            let (qx, qy) = ((x - cx).abs() - hx, (y - cy).abs() - hy);
            qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rad
        };
        for y in (r.y0.floor() as i32 - 1).max(cy0)..(r.y1.ceil() as i32 + 1).min(cy1) {
            let py = y as f32 + 0.5;
            let qy = (py - cy).abs() - hy;
            let inner_rows = qy < -(rad + width + 1.0);
            for x in (r.x0.floor() as i32 - 1).max(cx0)..(r.x1.ceil() as i32 + 1).min(cx1) {
                let px = x as f32 + 0.5;
                if inner_rows && (px - cx).abs() < hx + rad - width - 1.0 {
                    // Deep inside: jump past the middle of the row.
                    continue;
                }
                let d = sdf(px, py);
                let outside = (0.5 - d).clamp(0.0, 1.0);
                let inside = (0.5 + d + width).clamp(0.0, 1.0);
                let c = outside.min(inside);
                if c > 0.0 {
                    self.put(x, y, colour, c * alpha);
                }
            }
        }
    }

    pub(crate) fn disc(&mut self, cx: f32, cy: f32, r: f32, colour: Rgb, alpha: f32) {
        self.round(Rect::new(cx - r, cy - r, cx + r, cy + r), r, colour, alpha);
    }

    pub(crate) fn ring(&mut self, cx: f32, cy: f32, r: f32, width: f32, colour: Rgb, alpha: f32) {
        self.stroke(Rect::new(cx - r, cy - r, cx + r, cy + r), r, width, colour, alpha);
    }

    /// A line with round caps, `width` thick.
    pub(crate) fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, colour: Rgb, alpha: f32) {
        let half = width / 2.0;
        let (cx0, cy0, cx1, cy1) = self.clip;
        let (minx, maxx) = (a.0.min(b.0) - half - 1.0, a.0.max(b.0) + half + 1.0);
        let (miny, maxy) = (a.1.min(b.1) - half - 1.0, a.1.max(b.1) + half + 1.0);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        for y in (miny.floor() as i32).max(cy0)..(maxy.ceil() as i32).min(cy1) {
            for x in (minx.floor() as i32).max(cx0)..(maxx.ceil() as i32).min(cx1) {
                let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                let t = ((px * dx + py * dy) / len2).clamp(0.0, 1.0);
                let d = ((px - t * dx).powi(2) + (py - t * dy).powi(2)).sqrt() - half;
                let c = (0.5 - d).clamp(0.0, 1.0);
                if c > 0.0 {
                    self.put(x, y, colour, c * alpha);
                }
            }
        }
    }

    /// A polyline through `points`.
    pub(crate) fn poly(&mut self, points: &[(f32, f32)], width: f32, colour: Rgb, alpha: f32) {
        for w in points.windows(2) {
            self.line(w[0], w[1], width, colour, alpha);
        }
    }

    /// An arc of a circle from angle `a0` to `a1` (radians, clockwise from
    /// the right), as a polyline.
    pub(crate) fn arc(&mut self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, width: f32, colour: Rgb, alpha: f32) {
        let steps = ((a1 - a0).abs() * r / 2.0).ceil().max(4.0) as usize;
        let pts: Vec<_> = (0..=steps)
            .map(|i| {
                let a = a0 + (a1 - a0) * i as f32 / steps as f32;
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        self.poly(&pts, width, colour, alpha);
    }

    /// A soft shadow under `r`: layers of rounded rectangles that grow and fade.
    pub(crate) fn shadow(&mut self, r: Rect, radius: f32, blur: f32, dy: f32, strength: f32) {
        const LAYERS: usize = 7;
        for i in 0..LAYERS {
            let t = (i + 1) as f32 / LAYERS as f32;
            let grow = blur * (1.0 - t);
            let a = strength * t * t / LAYERS as f32 * 2.2;
            self.round(Rect::new(r.x0 - grow, r.y0 - grow + dy, r.x1 + grow, r.y1 + grow + dy), radius + grow, [0, 0, 0], a);
        }
    }

    /// Fades the rows near the top or bottom of `r` into `colour`.
    pub(crate) fn fade_edge(&mut self, r: Rect, top: bool, depth: f32, colour: Rgb, strength: f32) {
        let n = depth.round().max(1.0) as i32;
        for i in 0..n {
            let t = 1.0 - i as f32 / n as f32;
            let y = if top { r.y0.round() as i32 + i } else { r.y1.round() as i32 - 1 - i };
            self.span(y, r.x0.round() as i32, r.x1.round() as i32, colour, t * t * strength);
        }
    }

    /// Text with its left edge at `x`, vertically centred on `cy` by its
    /// capitals. Returns the width drawn.
    pub(crate) fn text(&mut self, text: &str, x: f32, cy: f32, size: f32, bold: bool, colour: Rgb, alpha: f32) -> f32 {
        let baseline = (cy + size * 0.36).round();
        self.text_at(text, x, baseline, size, bold, colour, alpha)
    }

    /// Text on a baseline.
    pub(crate) fn text_at(&mut self, text: &str, x: f32, baseline: f32, size: f32, bold: bool, colour: Rgb, alpha: f32) -> f32 {
        if !ttf::available() {
            let mut touched = Vec::new();
            ttf::draw(text, x, baseline, size, bold, |px, py, cover| touched.push((px, py, cover)));
            for (px, py, cover) in touched {
                self.put(px, py, colour, cover * alpha);
            }
            return ttf::width(text, size, bold);
        }
        let base = baseline.round() as i32;
        let mut pen = Vec::new();
        let advance = ttf::run(text, size, bold, |c, dx| pen.push((c, dx)));
        for (c, dx) in pen {
            if c == ' ' {
                continue;
            }
            let gx = x + dx;
            let ix = gx.floor();
            let sub = (((gx - ix) * 4.0) as u8).min(3);
            let Some(b) = ttf::bitmap(c, size, bold, sub) else { continue };
            let (ox, oy) = (ix as i32 + b.left, base + b.top);
            let (cx0, cy0, cx1, cy1) = self.clip;
            for row in 0..b.h {
                let y = oy + row;
                if y < cy0 || y >= cy1 {
                    continue;
                }
                for col in 0..b.w {
                    let cover = b.cover[(row * b.w + col) as usize];
                    let px = ox + col;
                    if cover == 0 || px < cx0 || px >= cx1 {
                        continue;
                    }
                    let i = (y as u32 * self.width + px as u32) as usize;
                    self.mix(i, colour, f32::from(cover) / 255.0 * alpha);
                }
            }
        }
        advance
    }

    /// Text centred on `cx`.
    pub(crate) fn text_centered(&mut self, text: &str, cx: f32, cy: f32, size: f32, bold: bool, colour: Rgb, alpha: f32) {
        let w = ttf::width(text, size, bold);
        self.text(text, cx - w / 2.0, cy, size, bold, colour, alpha);
    }

    /// Text right-aligned to `right`.
    pub(crate) fn text_right(&mut self, text: &str, right: f32, cy: f32, size: f32, bold: bool, colour: Rgb, alpha: f32) {
        let w = ttf::width(text, size, bold);
        self.text(text, right - w, cy, size, bold, colour, alpha);
    }
}

pub(crate) fn text_width(text: &str, size: f32, bold: bool) -> f32 {
    ttf::width(text, size, bold)
}

/// `text` cut to fit `max` pixels, with an ellipsis if it was cut.
pub(crate) fn fit(text: &str, size: f32, bold: bool, max: f32) -> String {
    if text_width(text, size, bold) <= max {
        return text.to_owned();
    }
    let mut out = String::new();
    for c in text.chars() {
        out.push(c);
        if text_width(&format!("{out}\u{2026}"), size, bold) > max {
            out.pop();
            break;
        }
    }
    format!("{}…", out.trim_end())
}

/// `text` broken into lines of at most `max` pixels.
pub(crate) fn wrap(text: &str, size: f32, max: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if text_width(&format!("{line} {word}"), size, false) <= max => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rounded_rect_is_solid_inside_smooth_on_the_edge_and_leaves_outside_alone() {
        let mut c = Canvas::new(60, 40, [0, 0, 0]);
        c.round(Rect::new(10.0, 10.0, 50.0, 30.0), 8.0, [200, 100, 50], 1.0);
        assert_eq!(c.pixels[20 * 60 + 30], [200, 100, 50]);
        assert_eq!(c.pixels[5 * 60 + 5], [0, 0, 0]);
        // The corner pixel is partly covered or not at all, never the full colour.
        assert_ne!(c.pixels[10 * 60 + 10], [200, 100, 50]);
        // A half-covered edge exists somewhere on the left side's curve.
        let partial = c.pixels.iter().filter(|p| **p != [0, 0, 0] && **p != [200, 100, 50]).count();
        assert!(partial > 10);
        // Everything is within the rectangle (plus the smoothing pixel).
        for y in 0..40 {
            for x in 0..60 {
                if c.pixels[y * 60 + x] != [0, 0, 0] {
                    assert!((9..=50).contains(&x) && (9..=30).contains(&y), "({x},{y})");
                }
            }
        }
    }

    #[test]
    fn the_clip_and_the_opacity_limit_what_is_drawn() {
        let mut c = Canvas::new(20, 20, [0, 0, 0]);
        c.clip(Some(Rect::new(5.0, 5.0, 10.0, 10.0)));
        c.rect(Rect::new(0.0, 0.0, 20.0, 20.0), [255, 255, 255], 1.0);
        assert_eq!(c.pixels.iter().filter(|p| **p != [0, 0, 0]).count(), 25);
        c.clip(None);
        c.opacity = 0.5;
        c.rect(Rect::new(15.0, 15.0, 17.0, 17.0), [200, 200, 200], 1.0);
        assert_eq!(c.pixels[15 * 20 + 15], [100, 100, 100]);
        c.opacity = 0.0;
        c.round(Rect::new(0.0, 0.0, 4.0, 4.0), 1.0, [9, 9, 9], 1.0);
        assert_eq!(c.pixels[0], [0, 0, 0]);
    }

    #[test]
    fn narrow_and_tiny_shapes_do_not_panic_or_leak() {
        let mut c = Canvas::new(30, 30, [0, 0, 0]);
        c.round(Rect::new(5.0, 5.0, 6.0, 25.0), 9.0, [255; 3], 1.0);
        c.round(Rect::new(10.0, 10.0, 10.0, 12.0), 3.0, [255; 3], 1.0);
        c.disc(20.0, 20.0, 0.4, [255; 3], 1.0);
        c.disc(-5.0, -5.0, 3.0, [255; 3], 1.0);
        c.stroke(Rect::new(0.0, 0.0, 30.0, 30.0), 6.0, 1.0, [255; 3], 1.0);
        c.line((1.0, 1.0), (28.0, 3.0), 2.0, [255; 3], 1.0);
        c.arc(15.0, 15.0, 8.0, 0.0, 3.0, 1.5, [255; 3], 1.0);
        assert!(c.pixels.iter().any(|p| *p != [0, 0, 0]));
    }

    #[test]
    fn text_draws_pixels_and_wrapping_and_fitting_respect_the_width() {
        let mut c = Canvas::new(200, 30, [0, 0, 0]);
        let w = c.text("Moonshine", 4.0, 15.0, 14.0, false, [255; 3], 1.0);
        assert!(w > 20.0);
        assert!(c.pixels.iter().any(|p| *p != [0, 0, 0]));
        let lines = wrap("one two three four five six seven eight nine ten", 13.0, 90.0);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| text_width(l, 13.0, false) <= 90.0 || !l.contains(' ')));
        let cut = fit("A very long label that cannot fit", 13.0, false, 60.0);
        assert!(text_width(&cut, 13.0, false) <= 60.0 + 1.0 && cut.ends_with('…'));
        assert_eq!(fit("Short", 13.0, false, 200.0), "Short");
    }
}
