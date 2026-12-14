//! The menu's icons, drawn from lines, arcs and discs on the canvas (no
//! images are bundled). Each is designed on a 24-unit square and drawn at
//! `size` pixels centred on `(cx, cy)`.

use super::canvas::{Canvas, Rect, Rgb};
use super::model::Icon;

pub(crate) fn draw(c: &mut Canvas, icon: Icon, cx: f32, cy: f32, size: f32, colour: Rgb, alpha: f32) {
    let u = size / 24.0;
    let p = |x: f32, y: f32| (cx + (x - 12.0) * u, cy + (y - 12.0) * u);
    let w = (1.7 * u).max(1.2);
    let line = |c: &mut Canvas, a: (f32, f32), b: (f32, f32)| c.line(p(a.0, a.1), p(b.0, b.1), w, colour, alpha);
    let rr = |c: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        let (a, b) = (p(x0, y0), p(x1, y1));
        c.stroke(Rect::new(a.0, a.1, b.0, b.1), r * u, w, colour, alpha);
    };
    match icon {
        Icon::Display => {
            rr(c, 3.0, 4.5, 21.0, 16.5, 2.5);
            line(c, (9.0, 20.5), (15.0, 20.5));
            line(c, (12.0, 16.5), (12.0, 20.5));
        }
        Icon::Upscale => {
            // Two nested frames with an arrow out of the small one.
            rr(c, 3.0, 11.0, 12.0, 21.0, 2.0);
            line(c, (10.0, 14.0), (20.5, 3.5));
            line(c, (14.0, 3.5), (20.5, 3.5));
            line(c, (20.5, 3.5), (20.5, 10.0));
        }
        Icon::Light => {
            let (x, y) = p(12.0, 12.0);
            c.ring(x, y, 4.4 * u, w, colour, alpha);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (s, co) = a.sin_cos();
                c.line((x + 7.4 * u * co, y + 7.4 * u * s), (x + 10.2 * u * co, y + 10.2 * u * s), w, colour, alpha);
            }
        }
        Icon::World => {
            let (x, y) = p(12.0, 12.0);
            c.ring(x, y, 9.0 * u, w, colour, alpha);
            c.line(p(3.0, 12.0), p(21.0, 12.0), w * 0.85, colour, alpha);
            c.arc(x, y, 9.0 * u, -1.1, 1.1, w * 0.85, colour, alpha);
            c.arc(x + 0.0, y, 9.0 * u, std::f32::consts::PI - 1.1, std::f32::consts::PI + 1.1, w * 0.85, colour, alpha);
            // Meridian: an ellipse approximated by two arcs.
            c.arc(x - 9.0 * u, y, 9.0 * u, -0.9, 0.9, w * 0.85, colour, alpha);
            c.arc(x + 9.0 * u, y, 9.0 * u, std::f32::consts::PI - 0.9, std::f32::consts::PI + 0.9, w * 0.85, colour, alpha);
        }
        Icon::Effects => {
            // A four-point sparkle and two small ones.
            let star = |c: &mut Canvas, x: f32, y: f32, r: f32| {
                let (x, y) = p(x, y);
                let r = r * u;
                c.poly(&[(x, y - r), (x + r * 0.28, y - r * 0.28), (x + r, y), (x + r * 0.28, y + r * 0.28), (x, y + r), (x - r * 0.28, y + r * 0.28), (x - r, y), (x - r * 0.28, y - r * 0.28), (x, y - r)], w * 0.9, colour, alpha);
            };
            star(c, 10.5, 13.5, 8.0);
            star(c, 19.0, 5.5, 3.2);
            star(c, 19.5, 18.5, 2.4);
        }
        Icon::Presets => {
            // Three sliders.
            for (y, k) in [(6.0, 8.0), (12.0, 16.0), (18.0, 11.0)] {
                line(c, (3.5, y), (20.5, y));
                let (x, yy) = p(k, y);
                c.disc(x, yy, 3.1 * u, colour, alpha);
            }
        }
        Icon::Controller => {
            let (a, b) = (p(3.0, 7.0), p(21.0, 18.0));
            c.stroke(Rect::new(a.0, a.1, b.0, b.1), 6.5 * u, w, colour, alpha);
            line(c, (8.0, 10.5), (8.0, 14.5));
            line(c, (6.0, 12.5), (10.0, 12.5));
            let (x, y) = p(15.5, 11.2);
            c.disc(x, y, 1.1 * u, colour, alpha);
            let (x, y) = p(17.8, 13.8);
            c.disc(x, y, 1.1 * u, colour, alpha);
        }
        Icon::Keyboard => {
            rr(c, 2.5, 6.0, 21.5, 18.0, 2.5);
            for x in [6.5, 10.0, 13.5, 17.0] {
                let (px, py) = p(x, 10.0);
                c.disc(px, py, 0.9 * u, colour, alpha);
            }
            for x in [8.0, 11.5, 15.0] {
                let (px, py) = p(x, 13.5);
                c.disc(px, py, 0.9 * u, colour, alpha);
            }
            line(c, (8.0, 16.2), (16.0, 16.2));
        }
        Icon::Performance => {
            // A gauge: an arc with a needle.
            let (x, y) = p(12.0, 14.0);
            c.arc(x, y, 9.0 * u, std::f32::consts::PI * 0.88, std::f32::consts::PI * 2.12, w, colour, alpha);
            c.line((x, y), (x + 4.6 * u, y - 5.2 * u), w, colour, alpha);
            c.disc(x, y, 1.6 * u, colour, alpha);
        }
        Icon::Info => {
            let (x, y) = p(12.0, 12.0);
            c.ring(x, y, 9.2 * u, w, colour, alpha);
            line(c, (12.0, 11.0), (12.0, 17.0));
            let (dx, dy) = p(12.0, 7.6);
            c.disc(dx, dy, 1.2 * u, colour, alpha);
        }
        Icon::Search => {
            let (x, y) = p(10.5, 10.5);
            c.ring(x, y, 6.2 * u, w, colour, alpha);
            line(c, (15.2, 15.2), (21.0, 21.0));
        }
    }
}

/// The Moonshine mark: a disc with a bite out of it.
pub(crate) fn mark(c: &mut Canvas, cx: f32, cy: f32, r: f32, colour: Rgb, cut: Rgb) {
    c.disc(cx, cy, r, colour, 1.0);
    let saved = c.opacity;
    c.opacity = 1.0;
    c.disc(cx + r * 0.46, cy - r * 0.34, r * 0.84, cut, 1.0);
    c.opacity = saved;
}

/// A chevron pointing right (`open` 0) to down (`open` 1).
pub(crate) fn chevron(c: &mut Canvas, cx: f32, cy: f32, size: f32, open: f32, colour: Rgb, alpha: f32) {
    let a = open * std::f32::consts::FRAC_PI_2;
    let (s, co) = a.sin_cos();
    let pts = [(-0.3, -0.5), (0.3, 0.0), (-0.3, 0.5)].map(|(x, y): (f32, f32)| (cx + (x * co - y * s) * size, cy + (x * s + y * co) * size));
    c.poly(&pts, (size * 0.18).max(1.3), colour, alpha);
}
