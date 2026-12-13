//! The settings menu's look: a dark card with a brand mark and tab pills in
//! a header, rounded selection, smooth text, status chips, a slider with a
//! knob, and key caps for the hints. It draws the same [`Panel`] the grid
//! look does (rows of spans at grid columns), reading what each span is from
//! its column and tone, so the menu's code and its hit-testing do not
//! change. Pixels are display values, one `[u8; 3]` each, like the grid look.

use super::{Band, CELL_W, Look, Panel, Picture, Tone, blend, palette, row_height, size, tone, top, ttf};

/// The grid column the menu's rows put their status chips at (`settings::menu`).
const WHEN_AT: u16 = 60;

struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<[u8; 3]>,
}

impl Canvas {
    fn put(&mut self, x: i32, y: i32, colour: [u8; 3], alpha: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 || alpha <= 0.0 {
            return;
        }
        let at = (y as u32 * self.width + x as u32) as usize;
        self.pixels[at] = blend(self.pixels[at], colour, alpha.min(1.0));
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, colour: [u8; 3]) {
        let (x0, x1) = (x0.round() as i32, x1.round() as i32);
        for y in y0.round() as i32..y1.round() as i32 {
            for x in x0..x1 {
                self.put(x, y, colour, 1.0);
            }
        }
    }

    /// A rounded rectangle, its edge smoothed by how much of each pixel it covers.
    fn round(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, colour: [u8; 3], alpha: f32) {
        let r = radius.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let (hx, hy) = ((x1 - x0) / 2.0 - r, (y1 - y0) / 2.0 - r);
        for y in y0.floor() as i32 - 1..y1.ceil() as i32 + 1 {
            for x in x0.floor() as i32 - 1..x1.ceil() as i32 + 1 {
                let (qx, qy) = ((x as f32 + 0.5 - cx).abs() - hx, (y as f32 + 0.5 - cy).abs() - hy);
                let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
                self.put(x, y, colour, (0.5 - d).clamp(0.0, 1.0) * alpha);
            }
        }
    }

    fn disc(&mut self, cx: f32, cy: f32, r: f32, colour: [u8; 3]) {
        self.round(cx - r, cy - r, cx + r, cy + r, r, colour, 1.0);
    }

    /// Text with its left edge at `x`, centred on `cy` by its capitals.
    fn text(&mut self, text: &str, x: f32, cy: f32, size: f32, bold: bool, colour: [u8; 3]) {
        let baseline = cy + size * 0.36;
        let (w, h) = (self.width, self.height);
        let pixels = &mut self.pixels;
        ttf::draw(text, x, baseline, size, bold, |px, py, cover| {
            if px >= 0 && py >= 0 && (px as u32) < w && (py as u32) < h && cover > 0.0 {
                let at = (py as u32 * w + px as u32) as usize;
                pixels[at] = blend(pixels[at], colour, cover.min(1.0));
            }
        });
    }
}

fn is_status(text: &str) -> bool {
    matches!(text, "now" | "now, resets" | "next start" | "environment" | "listening" | "rebind")
}

pub(super) fn raster(panel: &Panel, look: Look) -> Picture {
    let p = palette();
    let sc = look.scale;
    let (w, h) = size(panel, &look);
    let (width, height) = (((w as f32 * sc).round() as u32).max(1), ((h as f32 * sc).round() as u32).max(1));
    let mut c = Canvas { width, height, pixels: Vec::with_capacity((width * height) as usize) };
    for y in 0..height {
        let shade = blend(p.bg_elevated, p.bg, (y as f32 / height as f32).sqrt());
        c.pixels.extend(std::iter::repeat_n(shade, width as usize));
    }
    let one = sc.max(1.0);
    // The edge, and a line of the accent fading across the top.
    c.rect(0.0, 0.0, width as f32, one, p.border_strong);
    c.rect(0.0, height as f32 - one, width as f32, height as f32, p.border_strong);
    c.rect(0.0, 0.0, one, height as f32, p.border_strong);
    c.rect(width as f32 - one, 0.0, width as f32, height as f32, p.border_strong);
    for x in 0..width {
        let fade = blend(p.accent, p.border_strong, (x as f32 / width as f32).powf(0.7));
        c.rect(x as f32, one, x as f32 + 1.0, one + 2.0 * sc, fade);
    }

    let margin = look.margin as f32;
    let col_x = |col: u16| (margin + f32::from(col) * CELL_W as f32) * sc;
    let right = (w as f32 - margin) * sc;
    let mut y = top(panel, &look) as f32;
    for row in &panel.rows {
        let rh = row_height(&row.band, &look) as f32;
        let (y0, y1, cy) = (y * sc, (y + rh) * sc, (y + rh / 2.0) * sc);
        match &row.band {
            Band::Title => {
                c.rect(one, y0 + 2.0 * sc, width as f32 - one, y1, p.bg_elevated);
                c.rect(one, y1 - one, width as f32 - one, y1, p.border);
                header(&mut c, row, margin * sc, cy, sc, right);
            }
            Band::Rule => {
                let line = (y + rh / 2.0) * sc;
                c.rect(margin * sc, line, right, line + one, p.border);
            }
            Band::Bars(bars) => {
                let (left, base) = (margin, y + rh - 1.0);
                c.rect(left * sc, base * sc, right, y1, p.border);
                let shown = bars.len().min(((w as f32 - 2.0 * margin) / 3.0) as usize);
                let mut x = w as f32 - margin - shown as f32 * 3.0;
                for &(tall, t) in &bars[bars.len() - shown..] {
                    let bar = (f32::from(tall) * (rh - 2.0) / 255.0).max(if tall > 0 { 1.0 } else { 0.0 });
                    c.round(x * sc, (base - bar) * sc, (x + 2.0) * sc, base * sc, sc, tone(t), 1.0);
                    x += 3.0;
                }
            }
            Band::Meter { parts, mark, thick } => {
                let (left, thickness) = (margin * sc, (f32::from(*thick) + 1.0) * sc);
                let (t0, t1) = (y0 + sc, y0 + sc + thickness);
                c.round(left, t0, right, t1, thickness / 2.0, p.surface_hover, 1.0);
                let along = |at: u64| left + (right - left) * at as f32 / f32::from(u16::MAX);
                let mut at = 0u64;
                for &(len, colour) in parts {
                    let next = (at + u64::from(len)).min(u64::from(u16::MAX));
                    c.round(along(at), t0, along(next), t1, thickness / 2.0, colour, 1.0);
                    at = next;
                }
                if let Some(mark) = mark {
                    let x = along(u64::from(*mark));
                    c.rect(x, y0, x + one, y1, p.fg);
                }
            }
            Band::Hints => hints(&mut c, row, margin * sc, cy, sc, right),
            Band::Stats => stats(&mut c, row, &col_x, cy, sc),
            Band::Plain | Band::Head | Band::Selected | Band::Slider { .. } => {
                let selected = matches!(row.band, Band::Selected | Band::Slider { selected: true, .. });
                if selected {
                    let inset = margin / 2.0 * sc;
                    c.round(inset, y0 + sc, width as f32 - inset, y1 - sc, 8.0 * sc, p.selected_band(), 1.0);
                    c.round(inset + 3.0 * sc, y0 + 7.0 * sc, inset + 6.0 * sc, y1 - 7.0 * sc, 1.5 * sc, p.accent, 1.0);
                }
                if let Band::Slider { start, end, mark, .. } = row.band {
                    let (left, stop) = (col_x(start), col_x(end));
                    let knob = left + (stop - left) * f32::from(mark) / f32::from(u16::MAX);
                    c.round(left, cy - 2.0 * sc, stop, cy + 2.0 * sc, 2.0 * sc, p.border_strong, 1.0);
                    c.round(left, cy - 2.0 * sc, knob, cy + 2.0 * sc, 2.0 * sc, p.accent, 1.0);
                    c.disc(knob, cy, 9.0 * sc, p.accent);
                    c.disc(knob, cy, 6.5 * sc, p.fg);
                }
                let mut chip_right = right - 4.0 * sc;
                for span in &row.spans {
                    let colour = tone(span.tone);
                    if span.column >= WHEN_AT && (is_status(&span.text) || span.tone == Tone::Chip) {
                        let size = 12.0 * sc;
                        let tw = ttf::width(&span.text, size, true);
                        let (cw, ch) = (tw + 20.0 * sc, 22.0 * sc);
                        let neutral = matches!(span.tone, Tone::Dim | Tone::Chip);
                        let fill = if neutral { p.surface_hover } else { blend(p.surface, colour, 0.22) };
                        c.round(chip_right - cw, cy - ch / 2.0, chip_right, cy + ch / 2.0, ch / 2.0, fill, 1.0);
                        c.text(&span.text, chip_right - cw + 10.0 * sc, cy, size, true, colour);
                        chip_right -= cw + 8.0 * sc;
                    } else if span.tone == Tone::Keys {
                        keys(&mut c, &span.text, col_x(span.column), cy, sc);
                    } else if span.column >= WHEN_AT + 6 && span.tone == Tone::Dim {
                        // The "n/m" counter, against the right edge.
                        let size = 13.0 * sc;
                        c.text(&span.text, right - ttf::width(&span.text, size, false) - 4.0 * sc, cy, size, false, colour);
                    } else {
                        let body = span.column <= 1;
                        let strong = matches!(span.tone, Tone::Value) || (span.tone == Tone::Heading && span.column > 1);
                        let (size, bold) = if span.tone == Tone::Heading && body {
                            (18.0, true)
                        } else if span.tone == Tone::Dim && body {
                            (13.5, false)
                        } else if body {
                            (14.0, false)
                        } else {
                            (15.0, strong)
                        };
                        c.text(&span.text, col_x(span.column), cy, size * sc, bold, colour);
                    }
                }
            }
        }
        y += rh;
    }
    Picture { width, height, pixels: c.pixels }
}

/// The header: a crescent, the name, and a pill for each tab (the active
/// one, whose span's tone is `Value`, filled).
fn header(c: &mut Canvas, row: &super::Row, left: f32, cy: f32, sc: f32, right: f32) {
    let p = palette();
    let mark = left + 11.0 * sc;
    c.disc(mark, cy, 11.0 * sc, p.accent);
    c.disc(mark + 5.5 * sc, cy - 4.0 * sc, 9.5 * sc, p.bg_elevated);
    let mut x = left + 32.0 * sc;
    let mut spans = row.spans.iter();
    if let Some(brand) = spans.next() {
        let size = 19.0 * sc;
        c.text(&brand.text, x, cy, size, true, p.fg);
        x += ttf::width(&brand.text, size, true) + 30.0 * sc;
    }
    let tabs: Vec<_> = spans.collect();
    let size = 14.0 * sc;
    let widths = |pad: f32| tabs.iter().map(|t| ttf::width(t.text.trim(), size, true) + 2.0 * pad * sc).sum::<f32>() + 4.0 * sc * tabs.len() as f32;
    let pad = if x + widths(13.0) <= right { 13.0 } else { 8.0 };
    for tab in tabs {
        let text = tab.text.trim();
        let active = tab.tone == Tone::Value;
        let tw = ttf::width(text, size, true);
        let (pw, ph) = (tw + 2.0 * pad * sc, 30.0 * sc);
        if active {
            c.round(x, cy - ph / 2.0, x + pw, cy + ph / 2.0, ph / 2.0, blend(p.bg_elevated, p.accent, 0.22), 1.0);
        }
        c.text(text, x + pad * sc, cy, size, active, if active { p.accent } else { p.fg_muted });
        x += pw + 4.0 * sc;
    }
}

/// A line of hints as key caps: each run of three spaces ends a hint, the
/// first word of which is the key.
fn hints(c: &mut Canvas, row: &super::Row, left: f32, cy: f32, sc: f32, right: f32) {
    let p = palette();
    let Some(span) = row.spans.first() else { return };
    let mut x = left;
    for part in span.text.split("   ").map(str::trim).filter(|s| !s.is_empty()) {
        let (key, label) = part.split_once(' ').unwrap_or((part, ""));
        let ks = 12.0 * sc;
        let kw = ttf::width(key, ks, true) + 16.0 * sc;
        let kh = 22.0 * sc;
        c.round(x, cy - kh / 2.0, x + kw, cy + kh / 2.0, 6.0 * sc, p.border_strong, 1.0);
        c.round(x + sc, cy - kh / 2.0 + sc, x + kw - sc, cy + kh / 2.0 - sc, 5.0 * sc, p.surface_hover, 1.0);
        c.text(key, x + 8.0 * sc, cy, ks, true, p.fg);
        x += kw + 7.0 * sc;
        let ls = 13.0 * sc;
        c.text(label, x, cy, ls, false, p.fg_muted);
        x += ttf::width(label, ls, false) + 20.0 * sc;
    }
    let tag = concat!("Moonshine ", env!("CARGO_PKG_VERSION"), " pre-release");
    let ts = 12.0 * sc;
    if x + ttf::width(tag, ts, false) + 24.0 * sc < right {
        c.text(tag, right - ttf::width(tag, ts, false) - 4.0 * sc, cy, ts, false, p.fg_subtle);
    }
}

/// Key caps for a list of keys (`W, Shift`); nothing bound is plain dim text.
fn keys(c: &mut Canvas, list: &str, left: f32, cy: f32, sc: f32) {
    let p = palette();
    let mut x = left;
    if list.starts_with('(') {
        c.text("Not bound", x, cy, 14.0 * sc, false, p.fg_subtle);
        return;
    }
    for key in list.split(", ").map(str::trim).filter(|k| !k.is_empty()) {
        let size = 13.0 * sc;
        let (kw, kh) = (ttf::width(key, size, true) + 18.0 * sc, 24.0 * sc);
        c.round(x, cy - kh / 2.0, x + kw, cy + kh / 2.0, 6.0 * sc, p.border_strong, 1.0);
        c.round(x + sc, cy - kh / 2.0 + sc, x + kw - sc, cy + kh / 2.0 - 2.0 * sc, 5.0 * sc, p.surface_hover, 1.0);
        c.text(key, x + 9.0 * sc, cy - sc, size, true, p.fg);
        x += kw + 6.0 * sc;
    }
}

/// The figures strip: a tile for each span, its label above its value.
fn stats(c: &mut Canvas, row: &super::Row, col_x: &dyn Fn(u16) -> f32, cy: f32, sc: f32) {
    for span in &row.spans {
        let (label, value) = span.text.split_once('\t').unwrap_or(("", &span.text));
        let x = col_x(span.column);
        c.text(&label.to_uppercase(), x, cy - 10.0 * sc, 10.5 * sc, true, palette().fg_subtle);
        c.text(value, x, cy + 7.0 * sc, 17.0 * sc, true, tone(span.tone));
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Look, Row, Span};
    use super::*;

    fn span(column: u16, text: &str, tone: Tone) -> Span {
        Span { column, text: text.into(), tone }
    }

    #[test]
    fn a_menu_panel_draws_header_rows_chips_and_hints() {
        let rows = vec![
            Row { band: Band::Title, spans: vec![span(1, "Moonshine", Tone::Heading), span(12, "Display", Tone::Value), span(20, "Light", Tone::Dim)] },
            Row { band: Band::Selected, spans: vec![span(2, "Sun shadow quality", Tone::Heading), span(34, "medium", Tone::Value), span(60, "now", Tone::Now)] },
            Row { band: Band::Plain, spans: vec![span(2, "Mirror quality", Tone::Text), span(34, "high", Tone::Value), span(60, "next start", Tone::Later)] },
            Row { band: Band::Rule, spans: vec![] },
            Row { band: Band::Hints, spans: vec![span(1, "Up/Down move   A/Enter change", Tone::Dim)] },
        ];
        let panel = Panel { columns: 76, rows };
        let look = Look::menu(1);
        let image = raster(&panel, look);
        let (w, h) = size(&panel, &look);
        assert_eq!((image.width, image.height), (w, h));
        let p = palette();
        let has = |colour: [u8; 3]| image.pixels.contains(&colour);
        assert!(has(p.accent), "the crescent and the active tab use the accent");
        assert!(has(p.selected_band()), "the cursor row is filled");
        // Text is smoothed: more than one shade of the heading colour's blend exists.
        let shades: std::collections::HashSet<_> = image.pixels.iter().copied().collect();
        assert!(shades.len() > 40, "{} shades", shades.len());
    }

    /// Writes a preview of a menu-like panel as a PPM to `$LARP_PREVIEW`.
    #[test]
    #[ignore]
    fn preview() {
        let Some(path) = std::env::var_os("LARP_PREVIEW") else { return };
        let mut rows = vec![Row {
            band: Band::Title,
            spans: ["Display", "Upscale", "Light", "World", "FX", "Presets", "Controls", "Keybinds"]
                .iter()
                .enumerate()
                .scan(12u16, |col, (i, n)| {
                    let at = *col;
                    *col += n.len() as u16 + 2;
                    Some(span(at, n, if i == 2 { Tone::Value } else { Tone::Dim }))
                })
                .fold(vec![span(1, "Moonshine", Tone::Heading)], |mut v, x| {
                    v.push(x);
                    v
                }),
        }];
        rows.push(Row { band: Band::Stats, spans: vec![span(2, "Frame rate\t42 fps", Tone::Heading), span(16, "Video memory\t11.2 / 14.9 GB", Tone::Value), span(36, "System memory\t18.4 GB", Tone::Text)] });
        rows.push(Row { band: Band::Meter { parts: vec![(49000, [90, 200, 150])], mark: None, thick: 2 }, spans: vec![] });
        rows.push(Row { band: Band::Plain, spans: vec![span(1, "Shadows, ray tracing, lighting and reflections.", Tone::Dim), span(66, "1/28", Tone::Dim)] });
        rows.push(Row { band: Band::Rule, spans: vec![] });
        let items = [("Sun shadow quality", "medium", "now, resets", Tone::Now), ("Global illumination quality", "title (medium)", "now, resets", Tone::Now), ("Lighting quality", "high", "now", Tone::Now), ("Reflection quality", "high", "next start", Tone::Later), ("Ray-traced sun shadows", "title (low)", "now", Tone::Now), ("Ray-traced moving shadows", "off", "now", Tone::Now)];
        for (i, (l, v, w, t)) in items.iter().enumerate() {
            rows.push(Row {
                band: if i == 1 { Band::Selected } else { Band::Plain },
                spans: vec![span(2, l, if i == 1 { Tone::Heading } else { Tone::Text }), span(34, v, Tone::Value), span(60, w, *t)],
            });
        }
        rows.push(Row { band: Band::Plain, spans: vec![span(2, "Weapon wheel", Tone::Text), span(34, "Tab, Mouse4", Tone::Keys), span(60, "Combat", Tone::Chip)] });
        rows.push(Row { band: Band::Plain, spans: vec![span(2, "Horn", Tone::Text), span(34, "(unbound)", Tone::Keys), span(60, "Vehicle", Tone::Chip)] });
        rows.push(Row { band: Band::Slider { selected: false, start: 34, end: 57, mark: 30000 }, spans: vec![span(2, "First-person FOV", Tone::Text), span(21, "default", Tone::Value), span(60, "[Reset]", Tone::Dim), span(70, "now", Tone::Now)] });
        rows.push(Row { band: Band::Rule, spans: vec![] });
        rows.push(Row { band: Band::Plain, spans: vec![span(1, "Quality of the sun's shadows.", Tone::Text)] });
        rows.push(Row { band: Band::Plain, spans: vec![span(1, "Takes effect at once: the title makes its renderer's resources again.", Tone::Now)] });
        rows.push(Row { band: Band::Rule, spans: vec![] });
        rows.push(Row { band: Band::Hints, spans: vec![span(1, "Up/Down move   Left/Right page   A/Enter change   B/Esc close   F10 hide", Tone::Dim)] });
        let image = raster(&Panel { columns: 76, rows }, Look::menu(2));
        let mut out = format!("P6\n{} {}\n255\n", image.width, image.height).into_bytes();
        for p in &image.pixels {
            out.extend_from_slice(p);
        }
        std::fs::write(path, out).unwrap();
    }
}
