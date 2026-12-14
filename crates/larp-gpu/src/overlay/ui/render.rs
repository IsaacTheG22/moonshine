//! Draws a [`Scene`] and the animated values of the moment (a [`Vis`]) into
//! a picture. The static backdrop (surfaces, borders, the sidebar and
//! footer plates) is drawn once per size and kept; each frame starts from a
//! copy of it and draws only the moving parts over it.

use super::super::{OverlayPalette, Picture, blend, palette};
use super::canvas::{Canvas, Rect, Rgb, fit, text_width, wrap};
use super::icons;
use super::layout::{self, Geo, Parts, Slot};
use super::model::*;

/// What is animated, at one instant. Row values are in dp.
#[derive(Debug, Clone, Default)]
pub(crate) struct RowVis {
    pub(crate) y: f32,
    pub(crate) alpha: f32,
    pub(crate) hover: f32,
    pub(crate) flash: f32,
    /// A toggle's 0..1, a segmented control's fractional index, a slider's
    /// fractional step, a section's chevron (1 open).
    pub(crate) pos: f32,
}

#[derive(Debug, Clone)]
pub(crate) struct ToastVis {
    pub(crate) text: String,
    pub(crate) kind: ToastKind,
    pub(crate) alpha: f32,
    pub(crate) rise: f32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Vis {
    pub(crate) rows: Vec<RowVis>,
    pub(crate) scroll: f32,
    /// The selection highlight: top and height in dp, and its alpha.
    pub(crate) sel: Option<(f32, f32, f32)>,
    /// The active tab's pill: top in pixels of the window.
    pub(crate) tab_y: f32,
    pub(crate) tab_hover: Option<(usize, f32)>,
    pub(crate) content_alpha: f32,
    pub(crate) content_dx: f32,
    pub(crate) detail_alpha: f32,
    pub(crate) detail_dy: f32,
    pub(crate) hover: Option<Hit>,
    pub(crate) toasts: Vec<ToastVis>,
    /// The window's own fade: 0 hidden, 1 shown.
    pub(crate) open: f32,
    pub(crate) opacity: f32,
    pub(crate) now: f32,
    pub(crate) popup: f32,
    pub(crate) dragging_thumb: bool,
}

pub(crate) struct Tokens {
    p: OverlayPalette,
    card: Rgb,
    card_hover: Rgb,
    plate: Rgb,
    ok: Rgb,
    warn: Rgb,
}

pub(crate) fn tokens() -> Tokens {
    let p = *palette();
    Tokens {
        card: blend(p.bg_elevated, p.surface, 0.75),
        card_hover: blend(p.surface, p.surface_hover, 0.8),
        plate: blend(p.bg, [0, 0, 0], 0.35),
        ok: p.ok,
        warn: p.warn,
        p,
    }
}

/// The panel's colour at height `y` of `h`, for what fades into it.
fn bg_at(t: &Tokens, y: f32, h: f32) -> Rgb {
    blend(blend(t.p.bg_elevated, t.p.accent, 0.035), t.p.bg, (y / h).clamp(0.0, 1.0).sqrt())
}

/// The backdrop: everything that does not move or change with the scene.
pub(crate) fn backdrop(w: u32, h: u32) -> Canvas {
    let t = tokens();
    let geo = Geo::new(w, h, true);
    let s = geo.s;
    let (fw, fh) = (w as f32, h as f32);
    let mut c = Canvas::new(w, h, t.p.border_strong);
    let panel = Rect::new(0.0, 0.0, fw, fh);
    let inner = panel.inset(s.max(1.0));
    // The glass: a vertical gradient, with a faint accent haze at the top.
    let saved = c.clip(Some(inner));
    for y in inner.y0 as i32..inner.y1 as i32 {
        c.rect(Rect::new(inner.x0, y as f32, inner.x1, y as f32 + 1.0), bg_at(&t, y as f32, fh), 1.0);
    }
    // Plates: header, sidebar, footer, status strip.
    c.rect(geo.sidebar, t.plate, 0.55);
    c.rect(Rect::new(geo.sidebar.x1 - s.max(1.0), geo.sidebar.y0, geo.sidebar.x1, geo.sidebar.y1), t.p.border, 1.0);
    c.rect(geo.header, blend(t.p.bg_elevated, t.p.accent, 0.04), 0.6);
    c.rect(Rect::new(0.0, geo.header.y1 - s.max(1.0), fw, geo.header.y1), t.p.border, 1.0);
    c.rect(Rect::new(0.0, geo.footer.y0, fw, geo.footer.y1), t.plate, 0.35);
    c.rect(Rect::new(0.0, geo.footer.y0, fw, geo.footer.y0 + s.max(1.0)), t.p.border, 1.0);
    c.rect(Rect::new(0.0, geo.status.y0, fw, geo.status.y1), t.plate, 0.75);
    c.rect(Rect::new(0.0, geo.status.y0, fw, geo.status.y0 + s.max(1.0)), t.p.border, 1.0);
    c.restore_clip(saved);
    // A bright hairline along the top edge: light catching the glass.
    c.rect(Rect::new(layout::RADIUS * s, s.max(1.0), fw - layout::RADIUS * s, s.max(1.0) * 2.0), blend(t.p.border_strong, t.p.fg, 0.25), 0.5);
    // The outline, rounded.
    c.stroke(panel, layout::RADIUS * s, s.max(1.0) * 1.6, t.p.border_strong, 1.0);
    c
}

pub(crate) fn draw(base: &Canvas, scene: &Scene, geo: &Geo, vis: &Vis) -> Picture {
    let t = tokens();
    let mut c = Canvas::from_pixels(base.width, base.height, base.pixels.clone());
    c.opacity = vis.open.clamp(0.0, 1.0);
    header(&mut c, &t, geo, scene);
    sidebar(&mut c, &t, geo, scene, vis);
    page_head(&mut c, &t, geo, scene, vis);
    content(&mut c, &t, geo, scene, vis);
    if let Some(r) = geo.detail {
        detail(&mut c, &t, r, geo, scene, vis);
    }
    footer(&mut c, &t, geo, scene);
    status(&mut c, &t, geo, scene);
    if scene.popup.is_some() || vis.popup > 0.01 {
        popup(&mut c, &t, geo, scene, vis);
    }
    for (n, toast) in vis.toasts.iter().enumerate() {
        toast_pill(&mut c, &t, geo, toast, n);
    }
    c.opacity = 1.0;
    Picture { width: c.width, height: c.height, pixels: c.pixels, corner: (layout::RADIUS * geo.s).round() as u32 }
}

#[allow(clippy::too_many_arguments)]
fn chip(c: &mut Canvas, t: &Tokens, x: f32, cy: f32, text: &str, tone: ChipTone, s: f32, alpha: f32) -> f32 {
    let size = 10.5 * s;
    let col = match tone {
        ChipTone::Neutral => t.p.fg_muted,
        ChipTone::Warn => t.warn,
        ChipTone::Ok => t.ok,
    };
    let w = text_width(text, size, true) + 14.0 * s;
    let r = Rect::new(x, cy - 9.0 * s, x + w, cy + 9.0 * s);
    c.round(r, 9.0 * s, blend(t.p.surface, col, if tone == ChipTone::Neutral { 0.10 } else { 0.18 }), alpha);
    c.text(text, x + 7.0 * s, cy, size, true, col, alpha);
    w
}

fn header(c: &mut Canvas, t: &Tokens, geo: &Geo, scene: &Scene) {
    let s = geo.s;
    let cy = geo.header.cy();
    icons::mark(c, (layout::PAD + 14.0) * s, cy, 12.0 * s, t.p.accent, blend(bg_at(t, cy, geo.h), t.p.bg_elevated, 0.3));
    let x = (layout::PAD + 36.0) * s;
    let w = c.text("Moonshine", x, cy - 1.0 * s, 17.0 * s, true, t.p.fg, 1.0);
    c.text("Settings", x + w + 10.0 * s, cy, 12.5 * s, false, t.p.fg_subtle, 1.0);
    // Search.
    let r = geo.search;
    let focused = scene.search.focused;
    c.round(r, r.h() / 2.0, t.p.surface, 0.9);
    c.stroke(r, r.h() / 2.0, s.max(1.0), if focused { t.p.accent } else { t.p.border_strong }, if focused { 0.95 } else { 0.8 });
    icons::draw(c, Icon::Search, r.x0 + 18.0 * s, r.cy(), 16.0 * s, if focused { t.p.accent } else { t.p.fg_subtle }, 1.0);
    let tx = r.x0 + 34.0 * s;
    let room = r.x1 - tx - 14.0 * s;
    if scene.search.query.is_empty() {
        if focused {
            c.text("Type to search…", tx + 3.0 * s, r.cy(), 13.0 * s, false, t.p.fg_subtle, 1.0);
            c.rect(Rect::new(tx - 1.0 * s, r.cy() - 8.0 * s, tx + 0.5 * s, r.cy() + 8.0 * s), t.p.accent, 1.0);
        } else {
            c.text("Search settings", tx, r.cy(), 13.0 * s, false, t.p.fg_subtle, 1.0);
            let cap = Rect::new(r.x1 - 30.0 * s, r.cy() - 10.0 * s, r.x1 - 10.0 * s, r.cy() + 10.0 * s);
            c.round(cap, 5.0 * s, t.p.surface_hover, 1.0);
            c.text_centered("/", cap.cx(), cap.cy(), 11.0 * s, true, t.p.fg_muted, 1.0);
        }
    } else {
        let q = fit(&scene.search.query, 13.0 * s, false, room);
        let w = c.text(&q, tx, r.cy(), 13.0 * s, false, t.p.fg, 1.0);
        if focused {
            c.rect(Rect::new(tx + w + 1.0 * s, r.cy() - 8.0 * s, tx + w + 2.5 * s, r.cy() + 8.0 * s), t.p.accent, 1.0);
        }
    }
    // Close.
    let r = geo.close;
    c.round(r, r.h() / 2.0, t.p.surface, 0.8);
    let (cx, cy) = (r.cx(), r.cy());
    let d = 4.5 * s;
    c.line((cx - d, cy - d), (cx + d, cy + d), 1.6 * s, t.p.fg_muted, 1.0);
    c.line((cx - d, cy + d), (cx + d, cy - d), 1.6 * s, t.p.fg_muted, 1.0);
}

fn sidebar(c: &mut Canvas, t: &Tokens, geo: &Geo, scene: &Scene, vis: &Vis) {
    let s = geo.s;
    for (i, page) in scene.pages.iter().enumerate() {
        if let Some(group) = &page.group {
            let y = geo.group_label(scene, i) + 2.0 * s;
            c.text(&group.to_uppercase(), geo.sidebar.x0 + 20.0 * s, y + 6.0 * s, 10.0 * s, true, t.p.fg_subtle, 0.9);
        }
    }
    if let Some((i, a)) = vis.tab_hover {
        if i != scene.page {
            c.round(geo.tab(scene, i), 10.0 * s, t.p.surface_hover, 0.55 * a);
        }
    }
    // The sliding pill of the active page.
    let active = geo.tab(scene, scene.page);
    let pill = Rect::new(active.x0, vis.tab_y, active.x1, vis.tab_y + active.h());
    c.round(pill, 10.0 * s, blend(t.p.surface, t.p.accent, 0.22), 1.0);
    c.round(Rect::new(pill.x0 + 1.0 * s, pill.cy() - 9.0 * s, pill.x0 + 4.0 * s, pill.cy() + 9.0 * s), 1.5 * s, t.p.accent, 1.0);
    for (i, page) in scene.pages.iter().enumerate() {
        let r = geo.tab(scene, i);
        // The label turns bright as the pill reaches it.
        let near = (1.0 - ((vis.tab_y - r.y0).abs() / r.h())).clamp(0.0, 1.0);
        let col = blend(t.p.fg_muted, t.p.fg, near);
        let icon = blend(t.p.fg_subtle, t.p.accent, near);
        icons::draw(c, page.icon, r.x0 + 22.0 * s, r.cy(), 18.0 * s, icon, 1.0);
        c.text(&page.name, r.x0 + 40.0 * s, r.cy(), 13.5 * s, near > 0.5, col, 1.0);
    }
}

fn page_head(c: &mut Canvas, t: &Tokens, geo: &Geo, scene: &Scene, vis: &Vis) {
    let s = geo.s;
    let r = geo.page_head;
    let a = vis.content_alpha;
    let dx = vis.content_dx * 0.5;
    let title = if scene.search.query.is_empty() { scene.title.clone() } else { "Search".into() };
    let w = c.text(&title, r.x0 + dx, r.y0 + 26.0 * s, 20.0 * s, true, t.p.fg, a);
    let n = scene.rows.iter().filter(|r| matches!(r, Row::Item(_))).count();
    if n > 0 {
        let label = if scene.search.query.is_empty() { format!("{n}") } else { format!("{n} found") };
        chip(c, t, r.x0 + dx + w + 10.0 * s, r.y0 + 26.0 * s, &label, ChipTone::Neutral, s, a);
    }
    let sub = fit(&scene.subtitle, 12.5 * s, false, r.w() - 8.0 * s);
    c.text(&sub, r.x0 + dx, r.y0 + 48.0 * s, 12.5 * s, false, t.p.fg_muted, a);
}

fn content(c: &mut Canvas, t: &Tokens, geo: &Geo, scene: &Scene, vis: &Vis) {
    let s = geo.s;
    let saved = c.clip(Some(geo.viewport));
    let (slots, total) = layout::slots(scene, s);
    let a = vis.content_alpha;
    let dx = vis.content_dx;
    let shift = |r: Rect| r.offset(dx, 0.0);
    if scene.header == Header::Performance {
        let top = geo.viewport.y0 + 8.0 * s - vis.scroll;
        perf_card(c, t, shift(Rect::new(geo.column.x0, top, geo.column.x1, top + layout::PERF_CARD_H * s)), s, &scene.stats, a);
    }
    if scene.rows.is_empty() {
        let (cx, cy) = (geo.column.cx() + dx, geo.viewport.cy());
        icons::draw(c, Icon::Search, cx, cy - 22.0 * s, 32.0 * s, t.p.fg_subtle, a * 0.8);
        c.text_centered(&scene.empty, cx, cy + 18.0 * s, 13.5 * s, false, t.p.fg_muted, a);
    }
    // Cards, then the selection that glides under the text, then contents.
    let mut cards: Vec<Option<Rect>> = Vec::with_capacity(scene.rows.len());
    for (i, row) in scene.rows.iter().enumerate() {
        let rv = vis.rows.get(i).cloned().unwrap_or_default();
        let slot = Slot { y: rv.y * s, h: slots[i].h };
        let r = shift(layout::card(geo, slot, vis.scroll));
        if r.y1 < geo.viewport.y0 || r.y0 > geo.viewport.y1 {
            cards.push(None);
            continue;
        }
        cards.push(Some(r));
        if let Row::Item(_) = row {
            let base = blend(t.card, t.card_hover, rv.hover);
            c.round(r, 12.0 * s, base, (0.55 + 0.45 * vis.opacity) * rv.alpha * a);
            c.stroke(r, 12.0 * s, s.max(1.0), t.p.border, (0.55 + 0.4 * rv.hover) * rv.alpha * a);
            if rv.flash > 0.01 {
                c.round(r, 12.0 * s, t.p.accent, 0.20 * rv.flash * a);
            }
        }
    }
    if let Some((y, h, sa)) = vis.sel {
        let r = shift(Rect::new(geo.column.x0, geo.viewport.y0 + y * s - vis.scroll, geo.column.x1, geo.viewport.y0 + (y + h) * s - vis.scroll));
        c.round(r, 12.0 * s, t.p.accent, 0.13 * sa * a);
        c.stroke(r, 12.0 * s, 1.4 * s.max(0.8), t.p.accent, 0.75 * sa * a);
        c.round(Rect::new(r.x0 + 1.5 * s, r.cy() - 10.0 * s, r.x0 + 4.5 * s, r.cy() + 10.0 * s), 1.5 * s, t.p.accent, sa * a);
    }
    for (i, row) in scene.rows.iter().enumerate() {
        let Some(r) = cards[i] else { continue };
        let rv = vis.rows.get(i).cloned().unwrap_or_default();
        let selected = scene.selected == Some(i);
        match row {
            Row::Section { title, count, .. } => section(c, t, r, title, *count, rv.pos, s, rv.alpha * a, vis.hover == Some(Hit::Section(i))),
            Row::Item(item) => item_row(c, t, r, item, &rv, selected, s, rv.alpha * a, scene.listening && selected, vis.now),
        }
    }
    // Fade at the edges where the list continues.
    let max = layout::max_scroll(total, geo.viewport.h());
    if max > 0.5 {
        let depth = 22.0 * s;
        if vis.scroll > 1.0 {
            let k = (vis.scroll / (24.0 * s)).min(1.0);
            c.fade_edge(Rect::new(geo.viewport.x0, geo.viewport.y0, geo.viewport.x1, geo.viewport.y0 + depth), true, depth, bg_at(t, geo.viewport.y0, geo.h), 0.92 * k);
        }
        if vis.scroll < max - 1.0 {
            let k = ((max - vis.scroll) / (24.0 * s)).min(1.0);
            c.fade_edge(Rect::new(geo.viewport.x0, geo.viewport.y1 - depth, geo.viewport.x1, geo.viewport.y1), false, depth, bg_at(t, geo.viewport.y1, geo.h), 0.92 * k);
        }
    }
    c.restore_clip(saved);
    // The scroll bar: a rounded track and a thumb sized from the content.
    if let Some(th) = layout::thumb(geo.track, vis.scroll, total, geo.viewport.h(), s) {
        c.round(geo.track, geo.track.w() / 2.0, t.p.surface_hover, 0.55);
        let hot = vis.dragging_thumb || matches!(vis.hover, Some(Hit::Scrollbar { .. }));
        c.round(th, th.w() / 2.0, if hot { t.p.accent } else { t.p.border_strong }, 1.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn section(c: &mut Canvas, t: &Tokens, r: Rect, title: &str, count: usize, open: f32, s: f32, a: f32, hover: bool) {
    let cy = r.cy() + 2.0 * s;
    if hover {
        c.round(r, 8.0 * s, t.p.surface_hover, 0.35 * a);
    }
    icons::chevron(c, r.x0 + 14.0 * s, cy, 10.0 * s, open, t.p.fg_muted, a);
    let w = c.text(&title.to_uppercase(), r.x0 + 28.0 * s, cy, 11.0 * s, true, t.p.fg_muted, a);
    c.text(&format!("{count}"), r.x0 + 28.0 * s + w + 8.0 * s, cy, 11.0 * s, false, t.p.fg_subtle, a);
    c.rect(Rect::new(r.x0 + 36.0 * s + w + 28.0 * s, cy, r.x1 - 6.0 * s, cy + s.max(1.0)), t.p.border, 0.9 * a);
}

#[allow(clippy::too_many_arguments)]
fn item_row(c: &mut Canvas, t: &Tokens, r: Rect, item: &Item, rv: &RowVis, selected: bool, s: f32, a: f32, listening: bool, now: f32) {
    let p = layout::parts(r, &item.control, s);
    let control_x0 = match &p {
        Parts::Toggle(q) | Parts::Choice(q) | Parts::Keys(q) | Parts::Button(q) | Parts::Value(q) => q.x0,
        Parts::Segments(_, q) => q.x0,
        Parts::Slider { value, .. } => value.x0,
    };
    let dim = if item.locked { 0.55 } else { 1.0 };
    let label_x = r.x0 + 16.0 * s;
    let size = 14.0 * s;
    let mut room = control_x0 - label_x - 12.0 * s;
    let mut tags: Vec<(String, ChipTone)> = Vec::new();
    if let Some(b) = item.badge.filter(|b| !matches!(b, Badge::Live | Badge::Reset)) {
        tags.push((b.text().to_owned(), ChipTone::Warn));
    }
    if let Some(ch) = &item.chip {
        tags.push(ch.clone());
    }
    let label = fit(&item.label, size, false, room.max(40.0 * s));
    if let Some((from, to)) = item.matched {
        let pre: String = label.chars().take(from).collect();
        let hit: String = label.chars().skip(from).take(to.saturating_sub(from)).collect();
        let x = label_x + text_width(&pre, size, false);
        let w = text_width(&hit, size, false);
        c.round(Rect::new(x - 2.0 * s, r.cy() - 10.0 * s, x + w + 2.0 * s, r.cy() + 10.0 * s), 4.0 * s, t.p.accent, 0.30 * a);
    }
    let col = blend(t.p.text(), t.p.fg, if selected { 1.0 } else { rv.hover });
    let lw = c.text(&label, label_x, r.cy(), size, selected, col, a * dim);
    room -= lw;
    let mut x = label_x + lw + 10.0 * s;
    for (text, tone) in tags {
        let w = text_width(&text, 10.5 * s, true) + 14.0 * s;
        if room > w + 8.0 * s {
            chip(c, t, x, r.cy(), &text, tone, s, a);
            x += w + 6.0 * s;
            room -= w + 6.0 * s;
        } else if tone == ChipTone::Warn {
            // No room for the words: a dot says it, and the detail pane has them.
            c.disc(x + 3.0 * s, r.cy() - 1.0 * s, 3.2 * s, t.warn, a);
            x += 12.0 * s;
        }
    }
    let ca = a * dim;
    match (&item.control, p) {
        (Control::Toggle(_), Parts::Toggle(q)) => {
            let on = rv.pos.clamp(-0.1, 1.1);
            let k = on.clamp(0.0, 1.0);
            c.round(q, q.h() / 2.0, blend(t.p.surface_hover, t.p.accent, k), ca);
            c.stroke(q, q.h() / 2.0, s.max(1.0), blend(t.p.border_strong, t.p.accent, k), 0.9 * ca);
            let kr = q.h() / 2.0 - 3.5 * s;
            let kx = q.x0 + q.h() / 2.0 + (q.w() - q.h()) * on;
            c.disc(kx, q.cy() + 0.8 * s, kr + 0.8 * s, [0, 0, 0], 0.18 * ca);
            c.disc(kx, q.cy(), kr, blend(t.p.fg_muted, [255, 255, 255], k), ca);
        }
        (Control::Segmented { options, .. }, Parts::Segments(rects, frame)) => {
            c.round(frame, frame.h() / 2.0, t.plate, 0.8 * ca);
            c.stroke(frame, frame.h() / 2.0, s.max(1.0), t.p.border, ca);
            if let Some(first) = rects.first() {
                let seg = first.w();
                let x = first.x0 + seg * rv.pos.clamp(-0.2, rects.len() as f32 - 0.8);
                c.round(Rect::new(x, first.y0, x + seg, first.y1), first.h() / 2.0, t.p.accent, ca);
            }
            for (i, (o, q)) in options.iter().zip(&rects).enumerate() {
                let near = (1.0 - (rv.pos - i as f32).abs()).clamp(0.0, 1.0);
                let txt = fit(o, layout::TEXT_CONTROL * s, true, q.w() - 8.0 * s);
                c.text_centered(&txt, q.cx(), q.cy(), layout::TEXT_CONTROL * s, true, blend(t.p.fg_muted, t.p.bg, near), ca);
            }
        }
        (Control::Slider { steps, text, .. }, Parts::Slider { track, value }) => {
            let f = if *steps > 1 { (rv.pos / (*steps - 1) as f32).clamp(0.0, 1.0) } else { 0.0 };
            c.round(track, 2.0 * s, t.p.border_strong, ca);
            let kx = track.x0 + track.w() * f;
            c.round(Rect::new(track.x0, track.y0, kx.max(track.x0 + 1.0), track.y1), 2.0 * s, t.p.accent, ca);
            let active = selected || rv.hover > 0.3;
            c.text_right(text, value.x1, value.cy(), 12.5 * s, true, if active { t.p.fg } else { t.p.fg_muted }, ca);
            c.disc(kx, track.cy() + 0.8 * s, 8.5 * s, [0, 0, 0], 0.22 * ca);
            c.disc(kx, track.cy(), 8.0 * s, t.p.accent, ca);
            c.disc(kx, track.cy(), 5.2 * s, [255, 255, 255], ca);
            if active {
                let tw = text_width(text, 11.5 * s, true) + 16.0 * s;
                let b = Rect::new(kx - tw / 2.0, track.cy() - 34.0 * s, kx + tw / 2.0, track.cy() - 14.0 * s);
                let b = if b.x1 > r.x1 - 4.0 * s { b.offset(r.x1 - 4.0 * s - b.x1, 0.0) } else { b };
                c.round(b, 7.0 * s, t.p.accent, 0.95 * ca);
                c.text_centered(text, b.cx(), b.cy(), 11.5 * s, true, t.p.bg, ca);
                for i in 0..4 {
                    let w = (4 - i) as f32 * 1.4 * s;
                    c.rect(Rect::new(kx - w, b.y1 + i as f32 * s - 0.5, kx + w, b.y1 + i as f32 * s + 0.5), t.p.accent, 0.95 * ca);
                }
            }
        }
        (Control::Choice(text), Parts::Choice(q)) => {
            c.round(q, q.h() / 2.0, blend(t.p.surface, t.p.surface_hover, rv.hover), ca);
            c.stroke(q, q.h() / 2.0, s.max(1.0), if selected { t.p.accent } else { t.p.border_strong }, 0.9 * ca);
            let txt = fit(text, layout::TEXT_CONTROL * s, true, q.w() - 40.0 * s);
            c.text(&txt, q.x0 + 14.0 * s, q.cy(), layout::TEXT_CONTROL * s, true, t.p.fg, ca);
            icons::chevron(c, q.x1 - 16.0 * s, q.cy(), 9.0 * s, 1.0, t.p.fg_muted, ca);
        }
        (Control::Keys { keys, listening: own }, Parts::Keys(q)) => {
            if *own || listening {
                let pulse = 0.55 + 0.45 * (now * 5.0).sin().abs();
                c.round(q, q.h() / 2.0, blend(t.p.surface, t.p.accent, 0.16 * pulse), ca);
                c.stroke(q, q.h() / 2.0, 1.4 * s.max(0.8), t.p.accent, pulse * ca);
                c.text_centered("Press a key…", q.cx(), q.cy(), 12.0 * s, true, t.p.accent, ca);
            } else if keys.is_empty() {
                c.text_right("Not bound", q.x1, q.cy(), 12.0 * s, false, t.p.fg_subtle, ca);
            } else {
                let mut x = q.x0;
                for k in keys {
                    let w = text_width(k, 12.0 * s, true) + 22.0 * s;
                    let cap = Rect::new(x, q.cy() - 12.0 * s, x + w, q.cy() + 12.0 * s);
                    c.round(cap.offset(0.0, 1.6 * s), 7.0 * s, t.p.border_strong, ca);
                    c.round(cap, 7.0 * s, t.p.surface_hover, ca);
                    c.text_centered(k, cap.cx(), cap.cy(), 12.0 * s, true, t.p.fg, ca);
                    x += w + 6.0 * s;
                }
            }
        }
        (Control::Button(text), Parts::Button(q)) => {
            c.round(q, q.h() / 2.0, t.p.accent, (0.12 + 0.2 * rv.hover + if selected { 0.08 } else { 0.0 }) * ca);
            c.stroke(q, q.h() / 2.0, s.max(1.0), t.p.accent, 0.8 * ca);
            c.text_centered(text, q.cx(), q.cy(), layout::TEXT_CONTROL * s, true, t.p.accent, ca);
        }
        (Control::Value(text), Parts::Value(q)) => {
            c.text_right(&fit(text, 13.0 * s, false, q.w()), q.x1, q.cy(), 13.0 * s, false, t.p.fg_muted, ca);
        }
        _ => {}
    }
}

fn perf_card(c: &mut Canvas, t: &Tokens, r: Rect, s: f32, stats: &Stats, a: f32) {
    c.round(r, 14.0 * s, t.card, 0.9 * a);
    c.stroke(r, 14.0 * s, s.max(1.0), t.p.border, a);
    let fps = stats.fps.map_or("–".to_owned(), |f| format!("{f:.0}"));
    c.text(&fps, r.x0 + 20.0 * s, r.y0 + 38.0 * s, 36.0 * s, true, t.p.fg, a);
    c.text("frames per second", r.x0 + 20.0 * s, r.y0 + 66.0 * s, 11.5 * s, false, t.p.fg_muted, a);
    if let Some(f) = stats.fps.filter(|f| *f > 0.0) {
        c.text(&format!("{:.1} ms per frame", 1000.0 / f), r.x0 + 20.0 * s, r.y0 + 84.0 * s, 11.5 * s, false, t.p.fg_subtle, a);
    }
    let graph = Rect::new(r.x0 + 188.0 * s, r.y0 + 18.0 * s, r.x1 - 20.0 * s, r.y0 + 92.0 * s);
    sparkline(c, t, graph, &stats.history, s, a, true);
    let bar_y = r.y0 + 124.0 * s;
    let label = |c: &mut Canvas, y: f32, name: &str, value: &str, frac: Option<f32>, hot: bool| {
        c.text(name, r.x0 + 20.0 * s, y, 11.5 * s, true, t.p.fg_muted, a);
        c.text_right(value, r.x1 - 20.0 * s, y, 11.5 * s, false, t.p.fg, a);
        if let Some(f) = frac {
            let tr = Rect::new(r.x0 + 124.0 * s, y - 3.0 * s, r.x1 - 168.0 * s, y + 3.0 * s);
            c.round(tr, 3.0 * s, t.p.surface_hover, a);
            c.round(Rect::new(tr.x0, tr.y0, tr.x0 + tr.w() * f.clamp(0.02, 1.0), tr.y1), 3.0 * s, if hot { t.warn } else { t.p.accent }, a);
        }
    };
    let gb = |b: u64| b as f64 / (1u64 << 30) as f64;
    match stats.vram {
        Some((used, budget)) if budget > 0 => {
            let f = used as f32 / budget as f32;
            label(c, bar_y, "Video memory", &format!("{:.1} / {:.1} GB", gb(used), gb(budget)), Some(f), f > 0.9);
        }
        _ => label(c, bar_y, "Video memory", "–", None, false),
    }
    label(c, bar_y + 26.0 * s, "System memory", &format!("{:.1} GB", gb(stats.ram)), None, false);
}

/// A line graph of `values`, filled under, newest at the right.
fn sparkline(c: &mut Canvas, t: &Tokens, r: Rect, values: &[f32], s: f32, a: f32, grid: bool) {
    if grid {
        for i in 0..4 {
            let y = r.y0 + r.h() * i as f32 / 3.0;
            c.rect(Rect::new(r.x0, y, r.x1, y + s.max(1.0)), t.p.border, 0.7 * a);
        }
    }
    if values.len() < 2 {
        return;
    }
    let max = values.iter().copied().fold(1.0f32, f32::max) * 1.15;
    let n = values.len();
    let pt = |i: usize, v: f32| (r.x0 + r.w() * i as f32 / (n - 1) as f32, r.y1 - r.h() * (v / max).clamp(0.0, 1.0));
    for i in 0..n - 1 {
        let (x, y) = pt(i, values[i]);
        let x1 = pt(i + 1, 0.0).0;
        c.rect(Rect::new(x, y, x1.max(x + 1.0), r.y1), t.p.accent, 0.10 * a);
    }
    let pts: Vec<_> = values.iter().enumerate().map(|(i, v)| pt(i, *v)).collect();
    c.poly(&pts, 1.8 * s.max(0.8), t.p.accent, a);
}

fn detail(c: &mut Canvas, t: &Tokens, r: Rect, geo: &Geo, scene: &Scene, vis: &Vis) {
    let s = geo.s;
    c.round(r, 16.0 * s, t.card, (0.55 + 0.45 * vis.opacity) * 0.9);
    c.stroke(r, 16.0 * s, s.max(1.0), t.p.border, 1.0);
    let a = vis.detail_alpha;
    let Some(Row::Item(item)) = scene.selected.and_then(|i| scene.rows.get(i)) else {
        c.text_centered("Select a setting", r.cx(), r.cy(), 13.0 * s, false, t.p.fg_subtle, 0.8);
        return;
    };
    let saved = c.clip(Some(r.inset(1.0)));
    let x = r.x0 + 18.0 * s;
    let w = r.w() - 36.0 * s;
    let mut y = r.y0 + 22.0 * s + vis.detail_dy;
    c.text("SELECTED SETTING", x, y, 9.5 * s, true, t.p.fg_subtle, a);
    y += 22.0 * s;
    for line in wrap(&item.label, 16.5 * s, w).iter().take(2) {
        c.text(line, x, y, 16.5 * s, true, t.p.fg, a);
        y += 22.0 * s;
    }
    y += 2.0 * s;
    if let Some(b) = item.badge {
        let tone = match b {
            Badge::Live | Badge::Reset => ChipTone::Ok,
            _ => ChipTone::Warn,
        };
        chip(c, t, x, y + 2.0 * s, b.text(), tone, s, a);
        y += 22.0 * s;
    }
    y += 8.0 * s;
    let art = Rect::new(x, y, x + w, y + 68.0 * s);
    c.round(art, 12.0 * s, t.plate, 0.7 * a);
    c.stroke(art, 12.0 * s, s.max(1.0), t.p.border, a);
    illustration(c, t, art, &item.control, s, a, vis.now);
    y = art.y1 + 20.0 * s;
    let lines = wrap(&item.about, 12.5 * s, w);
    let facts_h = (item.facts.len() as f32) * 26.0 * s + if item.note.is_some() { 64.0 * s } else { 0.0 };
    let max_lines = (((r.y1 - y - facts_h - 18.0 * s) / (18.0 * s)).floor().max(1.0)) as usize;
    for (n, line) in lines.iter().enumerate() {
        if n + 1 == max_lines && lines.len() > max_lines {
            c.text(&format!("{}…", line.trim_end_matches('.')), x, y, 12.5 * s, false, t.p.fg_muted, a);
            y += 18.0 * s;
            break;
        }
        c.text(line, x, y, 12.5 * s, false, t.p.fg_muted, a);
        y += 18.0 * s;
        if n + 1 >= max_lines {
            break;
        }
    }
    y += 12.0 * s;
    for (name, value) in &item.facts {
        c.rect(Rect::new(x, y - 13.0 * s, x + w, y - 13.0 * s + s.max(1.0)), t.p.border, 0.9 * a);
        c.text(name, x, y, 11.5 * s, false, t.p.fg_subtle, a);
        let v = fit(value, 12.0 * s, true, w * 0.66);
        c.text_right(&v, x + w, y, 12.0 * s, true, t.p.fg, a);
        y += 26.0 * s;
    }
    if let Some((note, tone)) = &item.note {
        let col = match tone {
            ChipTone::Neutral => t.p.fg_muted,
            ChipTone::Warn => t.warn,
            ChipTone::Ok => t.ok,
        };
        y += 2.0 * s;
        for line in wrap(note, 11.5 * s, w).iter().take(4) {
            c.text(line, x, y, 11.5 * s, false, col, a);
            y += 16.0 * s;
        }
    }
    c.restore_clip(saved);
}

fn illustration(c: &mut Canvas, t: &Tokens, r: Rect, control: &Control, s: f32, a: f32, now: f32) {
    let (cx, cy) = (r.cx(), r.cy());
    match control {
        Control::Toggle(on) => {
            let q = Rect::new(cx - 30.0 * s, cy - 16.0 * s, cx + 30.0 * s, cy + 16.0 * s);
            c.round(q, 16.0 * s, if *on { t.p.accent } else { t.p.surface_hover }, a);
            let kx = if *on { q.x1 - 16.0 * s } else { q.x0 + 16.0 * s };
            c.disc(kx, cy, 11.0 * s, if *on { [255, 255, 255] } else { t.p.fg_muted }, a);
        }
        Control::Segmented { options, selected } => levels(c, t, r, options.len(), *selected, s, a),
        Control::Slider { steps, at, .. } => {
            let n = (*steps).min(12);
            levels(c, t, r, n, *at * n.saturating_sub(1) / steps.saturating_sub(1).max(1), s, a);
        }
        Control::Choice(_) => {
            for i in 0..3 {
                let y = cy + (i as f32 - 1.0) * 11.0 * s;
                c.round(Rect::new(cx - 34.0 * s, y - 3.5 * s, cx + 34.0 * s - i as f32 * 14.0 * s, y + 3.5 * s), 3.5 * s, if i == 1 { t.p.accent } else { t.p.border_strong }, a);
            }
        }
        Control::Keys { keys, listening } => {
            let label = if *listening { "…".to_owned() } else { keys.first().cloned().unwrap_or_else(|| "–".into()) };
            let w = (text_width(&label, 15.0 * s, true) + 30.0 * s).max(44.0 * s);
            let cap = Rect::new(cx - w / 2.0, cy - 17.0 * s, cx + w / 2.0, cy + 17.0 * s);
            let pulse = if *listening { 0.5 + 0.5 * (now * 5.0).sin().abs() } else { 0.0 };
            c.round(cap.offset(0.0, 3.0 * s), 9.0 * s, t.p.border_strong, a);
            c.round(cap, 9.0 * s, blend(t.p.surface_hover, t.p.accent, 0.4 * pulse), a);
            c.text_centered(&label, cap.cx(), cap.cy(), 15.0 * s, true, t.p.fg, a);
        }
        Control::Button(_) => icons::draw(c, Icon::Presets, cx, cy, 32.0 * s, t.p.accent, a),
        Control::Value(_) => icons::draw(c, Icon::Info, cx, cy, 30.0 * s, t.p.fg_subtle, a),
    }
}

/// Rising bars, up to the selected one in the accent.
fn levels(c: &mut Canvas, t: &Tokens, r: Rect, n: usize, selected: usize, s: f32, a: f32) {
    let n = n.clamp(1, 12);
    let bw = ((r.w() - 48.0 * s) / (n as f32 * 1.6)).min(14.0 * s);
    let gap = bw * 0.6;
    let total = bw * n as f32 + gap * (n as f32 - 1.0);
    let x0 = r.cx() - total / 2.0;
    for i in 0..n {
        let h = (14.0 + 30.0 * (i as f32 + 1.0) / n as f32) * s;
        let x = x0 + i as f32 * (bw + gap);
        let on = i <= selected;
        c.round(Rect::new(x, r.cy() + 24.0 * s - h, x + bw, r.cy() + 24.0 * s), (bw / 2.0).min(3.0 * s), if on { t.p.accent } else { t.p.border_strong }, if on { a } else { 0.8 * a });
    }
}

fn footer(c: &mut Canvas, t: &Tokens, geo: &Geo, scene: &Scene) {
    let s = geo.s;
    let cy = geo.footer.cy();
    let tag = concat!("Moonshine ", env!("CARGO_PKG_VERSION"));
    let tag_w = text_width(tag, 11.0 * s, false);
    let mut x = layout::PAD * s;
    for (key, label) in &scene.hints {
        let ks = 11.0 * s;
        let kw = (text_width(key, ks, true) + 14.0 * s).max(22.0 * s);
        let lw = text_width(label, 12.0 * s, false);
        if x + kw + 6.0 * s + lw > geo.w - tag_w - 32.0 * s {
            break;
        }
        let cap = Rect::new(x, cy - 10.0 * s, x + kw, cy + 10.0 * s);
        c.round(cap.offset(0.0, 1.4 * s), 6.0 * s, t.p.border_strong, 1.0);
        c.round(cap, 6.0 * s, t.p.surface_hover, 1.0);
        c.text_centered(key, cap.cx(), cap.cy(), ks, true, t.p.fg, 1.0);
        c.text(label, cap.x1 + 6.0 * s, cy, 12.0 * s, false, t.p.fg_muted, 1.0);
        x = cap.x1 + 6.0 * s + lw + 18.0 * s;
    }
    c.text_right(tag, geo.w - layout::PAD * s, cy, 11.0 * s, false, t.p.fg_subtle, 1.0);
}

fn status(c: &mut Canvas, t: &Tokens, geo: &Geo, scene: &Scene) {
    let s = geo.s;
    let r = geo.status;
    let cy = r.cy() + 1.0 * s;
    let st = &scene.stats;
    let mut x = layout::PAD * s;
    let fps = st.fps.map_or("–".to_owned(), |f| format!("{f:.0}"));
    let w = c.text(&fps, x, cy, 13.0 * s, true, t.p.fg, 1.0);
    c.text("fps", x + w + 4.0 * s, cy, 10.5 * s, false, t.p.fg_subtle, 1.0);
    x += w + 32.0 * s;
    let spark = Rect::new(x, r.y0 + 9.0 * s, x + 96.0 * s, r.y1 - 7.0 * s);
    sparkline(c, t, spark, &st.history, s * 0.8, 1.0, false);
    x = spark.x1 + 28.0 * s;
    let gb = |b: u64| b as f64 / (1u64 << 30) as f64;
    c.text("VRAM", x, cy, 10.5 * s, true, t.p.fg_subtle, 1.0);
    x += 38.0 * s;
    let bar = Rect::new(x, cy - 3.0 * s, x + 84.0 * s, cy + 3.0 * s);
    c.round(bar, 3.0 * s, t.p.surface_hover, 1.0);
    let text = match st.vram {
        Some((used, budget)) if budget > 0 => {
            let f = (used as f32 / budget as f32).clamp(0.02, 1.0);
            c.round(Rect::new(bar.x0, bar.y0, bar.x0 + bar.w() * f, bar.y1), 3.0 * s, if f > 0.9 { t.warn } else { t.p.accent }, 1.0);
            format!("{:.1}/{:.1} GB", gb(used), gb(budget))
        }
        _ => "–".to_owned(),
    };
    let w = c.text(&text, bar.x1 + 8.0 * s, cy, 11.0 * s, false, t.p.fg_muted, 1.0);
    x = bar.x1 + 8.0 * s + w + 28.0 * s;
    c.text("RAM", x, cy, 10.5 * s, true, t.p.fg_subtle, 1.0);
    c.text(&format!("{:.1} GB", gb(st.ram)), x + 32.0 * s, cy, 11.0 * s, false, t.p.fg_muted, 1.0);
}

fn popup(c: &mut Canvas, t: &Tokens, geo: &Geo, scene: &Scene, vis: &Vis) {
    let s = geo.s;
    let a = vis.popup.clamp(0.0, 1.0);
    let saved = c.clip(Some(Rect::new(geo.sidebar.x0, geo.header.y1, geo.w, geo.footer.y0)));
    c.rect(Rect::new(0.0, geo.header.y1, geo.w, geo.footer.y0), [0, 0, 0], 0.5 * a);
    c.restore_clip(saved);
    let Some(p) = &scene.popup else { return };
    let (card, shown, first, rh) = layout::popup(geo, p.options.len(), p.selected, s);
    let card = card.offset(0.0, (1.0 - a) * 8.0 * s);
    c.shadow(card, 16.0 * s, 18.0 * s, 6.0 * s, 0.5 * a);
    c.round(card, 16.0 * s, blend(t.p.bg_elevated, t.p.surface, 0.9), a);
    c.stroke(card, 16.0 * s, s.max(1.0), t.p.border_strong, a);
    c.text(&fit(&p.title, 14.0 * s, true, card.w() - 90.0 * s), card.x0 + 20.0 * s, card.y0 + 26.0 * s, 14.0 * s, true, t.p.fg, a);
    c.text_right(&format!("{}/{}", p.selected + 1, p.options.len()), card.x1 - 20.0 * s, card.y0 + 26.0 * s, 11.0 * s, false, t.p.fg_subtle, a);
    for n in 0..shown {
        let i = first + n;
        let rr = Rect::new(card.x0 + 10.0 * s, card.y0 + 52.0 * s + rh * n as f32, card.x1 - 10.0 * s, card.y0 + 52.0 * s + rh * (n + 1) as f32 - 2.0 * s);
        let sel = i == p.selected;
        if sel {
            c.round(rr, 10.0 * s, t.p.accent, 0.16 * a);
            c.stroke(rr, 10.0 * s, s.max(1.0), t.p.accent, 0.7 * a);
        } else if vis.hover == Some(Hit::PopupOption(i)) {
            c.round(rr, 10.0 * s, t.p.surface_hover, 0.6 * a);
        }
        c.text(&fit(&p.options[i], 13.5 * s, sel, rr.w() - 44.0 * s), rr.x0 + 14.0 * s, rr.cy(), 13.5 * s, sel, if sel { t.p.fg } else { t.p.fg_muted }, a);
        if sel {
            c.poly(&[(rr.x1 - 24.0 * s, rr.cy()), (rr.x1 - 19.0 * s, rr.cy() + 4.5 * s), (rr.x1 - 11.0 * s, rr.cy() - 5.0 * s)], 1.8 * s, t.p.accent, a);
        }
    }
    if p.options.len() > shown {
        let track = Rect::new(card.x1 - 7.0 * s, card.y0 + 56.0 * s, card.x1 - 4.0 * s, card.y0 + 52.0 * s + rh * shown as f32 - 4.0 * s);
        let len = track.h() * shown as f32 / p.options.len() as f32;
        let top = track.y0 + (track.h() - len) * first as f32 / (p.options.len() - shown) as f32;
        c.round(Rect::new(track.x0, top, track.x1, top + len), 1.5 * s, t.p.border_strong, a);
    }
}

fn toast_pill(c: &mut Canvas, t: &Tokens, geo: &Geo, toast: &ToastVis, n: usize) {
    let s = geo.s;
    let col = match toast.kind {
        ToastKind::Info => t.p.accent,
        ToastKind::Ok => t.ok,
        ToastKind::Warn => t.warn,
    };
    let text = fit(&toast.text, 13.0 * s, true, geo.w * 0.6);
    let w = text_width(&text, 13.0 * s, true) + 52.0 * s;
    let y1 = geo.footer.y0 - (12.0 + n as f32 * 44.0) * s + toast.rise;
    let cx = geo.viewport.cx();
    let r = Rect::new(cx - w / 2.0, y1 - 36.0 * s, cx + w / 2.0, y1);
    let a = toast.alpha;
    c.shadow(r, 18.0 * s, 12.0 * s, 4.0 * s, 0.55 * a);
    c.round(r, 18.0 * s, blend(t.p.bg_elevated, t.p.surface_hover, 0.8), a);
    c.stroke(r, 18.0 * s, s.max(1.0), blend(t.p.border_strong, col, 0.6), a);
    c.disc(r.x0 + 18.0 * s, r.cy(), 4.0 * s, col, a);
    c.text(&text, r.x0 + 32.0 * s, r.cy(), 13.0 * s, true, t.p.fg, a);
}
