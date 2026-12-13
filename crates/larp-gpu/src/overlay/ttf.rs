//! Smooth text for the settings menu: the system's Segoe UI, read from the
//! Windows fonts folder when the first panel is drawn, so no font is bundled
//! with Moonshine. Where the files are missing the menu falls back to the
//! overlay's own pixel font (`super::font`) at a matching size.

use std::sync::OnceLock;

use ab_glyph::{Font, FontVec, PxScale, ScaleFont, point};

struct Faces {
    regular: FontVec,
    bold: FontVec,
}

fn load(name: &str) -> Option<FontVec> {
    let root = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    let bytes = std::fs::read(std::path::Path::new(&root).join("Fonts").join(name)).ok()?;
    FontVec::try_from_vec(bytes).ok()
}

fn faces() -> Option<&'static Faces> {
    static FACES: OnceLock<Option<Faces>> = OnceLock::new();
    FACES
        .get_or_init(|| {
            let regular = load("segoeui.ttf")?;
            let bold = load("seguisb.ttf").or_else(|| load("segoeuib.ttf")).or_else(|| load("segoeui.ttf"))?;
            Some(Faces { regular, bold })
        })
        .as_ref()
}

fn pick(f: &Faces, bold: bool) -> &FontVec {
    if bold { &f.bold } else { &f.regular }
}

/// The advance of `text` at `size` pixels.
pub(super) fn width(text: &str, size: f32, bold: bool) -> f32 {
    let Some(f) = faces() else {
        return text.chars().count() as f32 * size * 0.6;
    };
    let font = pick(f, bold).as_scaled(PxScale::from(size));
    let mut at = 0.0;
    let mut before = None;
    for c in text.chars() {
        let id = font.glyph_id(c);
        if let Some(b) = before {
            at += font.kern(b, id);
        }
        at += font.h_advance(id);
        before = Some(id);
    }
    at
}

/// Draws `text` with its left edge at `x` and its baseline at `baseline`,
/// calling `put(x, y, coverage)` for each pixel it touches.
pub(super) fn draw(text: &str, x: f32, baseline: f32, size: f32, bold: bool, mut put: impl FnMut(i32, i32, f32)) {
    let Some(f) = faces() else {
        draw_pixel_font(text, x, baseline, size, &mut put);
        return;
    };
    let font = pick(f, bold);
    let scaled = font.as_scaled(PxScale::from(size));
    let mut at = x;
    let mut before = None;
    for c in text.chars() {
        let id = scaled.glyph_id(c);
        if let Some(b) = before {
            at += scaled.kern(b, id);
        }
        let glyph = id.with_scale_and_position(PxScale::from(size), point(at, baseline));
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            outline.draw(|gx, gy, cover| put(bounds.min.x as i32 + gx as i32, bounds.min.y as i32 + gy as i32, cover));
        }
        at += scaled.h_advance(id);
        before = Some(id);
    }
}

/// The fallback: the pixel font's glyphs scaled to the asked size.
fn draw_pixel_font(text: &str, x: f32, baseline: f32, size: f32, put: &mut impl FnMut(i32, i32, f32)) {
    let k = size * 1.15 / (2 * super::font::HEIGHT) as f32;
    let advance = size * 0.6;
    let top = baseline - 14.0 * k;
    for (n, c) in text.chars().enumerate() {
        if c == ' ' {
            continue;
        }
        let glyph = super::font::glyph(c);
        let left = x + n as f32 * advance;
        let (x1, y1) = ((glyph[0].len() as f32 * k).ceil() as i32, (glyph.len() as f32 * k).ceil() as i32);
        for dy in 0..y1 {
            for dx in 0..x1 {
                let (gx, gy) = ((dx as f32 / k) as usize, (dy as f32 / k) as usize);
                if glyph.get(gy).and_then(|r| r.get(gx)).copied().unwrap_or(false) {
                    put(left as i32 + dx, top as i32 + dy, 1.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_has_width_and_draws_pixels_with_or_without_the_system_font() {
        let narrow = width("Il", 16.0, false);
        let wide = width("Moonshine", 16.0, false);
        assert!(narrow > 0.0 && wide > narrow);
        let mut touched = 0;
        draw("Moonshine", 4.0, 20.0, 16.0, true, |_, _, cover| {
            assert!(cover >= 0.0);
            touched += 1;
        });
        assert!(touched > 20);
    }
}
