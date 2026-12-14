//! Where everything is. All sizes are design units ("dp") times one scale;
//! the window is one fixed size at a given output and menu size (never
//! changed by the page, a row or a state), and the list scrolls inside it.
//! The same functions place what is drawn and what the pointer hits.

use super::canvas::{Rect, text_width};
use super::model::{Control, Hit, Row, Scene};

/// The design size of the window, in dp (a grid of 4 and 8).
pub(crate) const PANEL_W: f32 = 880.0;
pub(crate) const PANEL_H: f32 = 660.0;
pub(crate) const HEADER_H: f32 = 56.0;
pub(crate) const FOOTER_H: f32 = 40.0;
pub(crate) const STATUS_H: f32 = 32.0;
pub(crate) const SIDEBAR_W: f32 = 168.0;
pub(crate) const DETAIL_W: f32 = 232.0;
pub(crate) const PAGE_HEAD_H: f32 = 64.0;
pub(crate) const PAD: f32 = 16.0;
pub(crate) const ROW_H: f32 = 52.0;
pub(crate) const ROW_GAP: f32 = 4.0;
pub(crate) const SECTION_H: f32 = 28.0;
pub(crate) const SECTION_GAP: f32 = 12.0;
pub(crate) const PERF_CARD_H: f32 = 184.0;
pub(crate) const TAB_H: f32 = 36.0;
pub(crate) const TAB_GAP: f32 = 4.0;
pub(crate) const GROUP_H: f32 = 28.0;
pub(crate) const SCROLL_W: f32 = 6.0;
pub(crate) const RADIUS: f32 = 20.0;

/// The window's scale (pixels per dp) for an output and the menu size
/// setting: 70% of the output's height before the setting, never more than
/// fits.
pub(crate) fn scale_for(out_w: u32, out_h: u32, menu_scale: f32) -> f32 {
    let s = out_h as f32 * 0.70 / PANEL_H * menu_scale.clamp(0.75, 1.5);
    s.min(out_w as f32 * 0.96 / PANEL_W).min(out_h as f32 * 0.96 / PANEL_H).max(0.4)
}

/// The window's size in pixels.
pub(crate) fn panel_size(s: f32) -> (u32, u32) {
    ((PANEL_W * s).round() as u32, (PANEL_H * s).round() as u32)
}

/// The fixed regions of the window, in the window's pixels.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Geo {
    pub(crate) s: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
    pub(crate) header: Rect,
    pub(crate) sidebar: Rect,
    pub(crate) footer: Rect,
    pub(crate) status: Rect,
    pub(crate) page_head: Rect,
    /// The scrolling region, and the column the rows are in inside it.
    pub(crate) viewport: Rect,
    pub(crate) column: Rect,
    pub(crate) track: Rect,
    pub(crate) detail: Option<Rect>,
    pub(crate) search: Rect,
    pub(crate) close: Rect,
}

impl Geo {
    pub(crate) fn new(w: u32, h: u32, detail: bool) -> Geo {
        let (w, h) = (w as f32, h as f32);
        let s = w / PANEL_W;
        let header = Rect::new(0.0, 0.0, w, HEADER_H * s);
        let status = Rect::new(0.0, h - STATUS_H * s, w, h);
        let footer = Rect::new(0.0, status.y0 - FOOTER_H * s, w, status.y0);
        let sidebar = Rect::new(0.0, header.y1, SIDEBAR_W * s, footer.y0);
        let main = Rect::new(sidebar.x1, header.y1, w, footer.y0);
        let detail_r = detail.then(|| Rect::new(w - (DETAIL_W + PAD) * s, main.y0 + PAD * s, w - PAD * s, main.y1 - PAD * s));
        let col_x1 = detail_r.map_or(w, |d| d.x0);
        let page_head = Rect::new(main.x0 + PAD * s, main.y0, col_x1 - PAD * s * if detail { 0.5 } else { 1.0 }, main.y0 + PAGE_HEAD_H * s);
        let viewport = Rect::new(main.x0, page_head.y1, col_x1, main.y1);
        let track = Rect::new(viewport.x1 - (PAD * 0.5 + SCROLL_W) * s, viewport.y0 + 4.0 * s, viewport.x1 - PAD * 0.5 * s, viewport.y1 - 8.0 * s);
        let column = Rect::new(viewport.x0 + PAD * s, viewport.y0, track.x0 - 8.0 * s, viewport.y1);
        let close = Rect::new(w - (PAD + 28.0) * s, (HEADER_H - 28.0) / 2.0 * s, w - PAD * s, (HEADER_H + 28.0) / 2.0 * s);
        let search = Rect::new(close.x0 - (8.0 + 236.0) * s, (HEADER_H - 34.0) / 2.0 * s, close.x0 - 8.0 * s, (HEADER_H + 34.0) / 2.0 * s);
        Geo { s, w, h, header, sidebar, footer, status, page_head, viewport, column, track, detail: detail_r, search, close }
    }

    /// The sidebar entry `i` (with `groups` group labels above it).
    pub(crate) fn tab(&self, scene: &Scene, i: usize) -> Rect {
        let mut y = self.sidebar.y0 + 12.0 * self.s;
        for (n, page) in scene.pages.iter().enumerate() {
            if page.group.is_some() {
                y += GROUP_H * self.s * if n == 0 { 0.9 } else { 1.0 };
            }
            if n == i {
                return Rect::new(self.sidebar.x0 + 8.0 * self.s, y, self.sidebar.x1 - 8.0 * self.s, y + TAB_H * self.s);
            }
            y += (TAB_H + TAB_GAP) * self.s;
        }
        Rect::default()
    }

    /// The label of a group, if the entry `i` starts one: its place.
    pub(crate) fn group_label(&self, scene: &Scene, i: usize) -> f32 {
        self.tab(scene, i).y0 - GROUP_H * self.s * 0.5 - 2.0 * self.s
    }
}

/// A row's place in content space (from the viewport's top) and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Slot {
    pub(crate) y: f32,
    pub(crate) h: f32,
}

/// The place of every row, in pixels from the top of the list, and the
/// list's total height. A header card (the Performance page) comes first.
pub(crate) fn slots(scene: &Scene, s: f32) -> (Vec<Slot>, f32) {
    let mut y = 8.0 * s;
    if scene.header == super::model::Header::Performance {
        y += (PERF_CARD_H + 8.0) * s;
    }
    let mut out = Vec::with_capacity(scene.rows.len());
    for row in &scene.rows {
        match row {
            Row::Section { .. } => {
                if !out.is_empty() {
                    y += SECTION_GAP * s - ROW_GAP * s;
                }
                out.push(Slot { y, h: SECTION_H * s });
                y += (SECTION_H + ROW_GAP) * s;
            }
            Row::Item(_) => {
                out.push(Slot { y, h: ROW_H * s });
                y += (ROW_H + ROW_GAP) * s;
            }
        }
    }
    (out, y + 12.0 * s)
}

/// The most the list can scroll.
pub(crate) fn max_scroll(content_h: f32, viewport_h: f32) -> f32 {
    (content_h - viewport_h).max(0.0)
}

/// The scroll offset that shows `slot` with `margin` around it, from where
/// it is now.
pub(crate) fn reveal(scroll: f32, slot: Slot, viewport_h: f32, margin: f32, max: f32) -> f32 {
    let mut at = scroll;
    if slot.y - margin < at {
        at = slot.y - margin;
    } else if slot.y + slot.h + margin > at + viewport_h {
        at = slot.y + slot.h + margin - viewport_h;
    }
    at.clamp(0.0, max)
}

/// The scroll bar's thumb for a scroll offset, if the list overflows.
pub(crate) fn thumb(track: Rect, scroll: f32, content_h: f32, viewport_h: f32, s: f32) -> Option<Rect> {
    let max = max_scroll(content_h, viewport_h);
    if max <= 0.5 {
        return None;
    }
    let len = (viewport_h / content_h * track.h()).max(28.0 * s).min(track.h());
    let top = track.y0 + (track.h() - len) * (scroll / max).clamp(0.0, 1.0);
    Some(Rect::new(track.x0, top, track.x1, top + len))
}

/// The scroll offset for the thumb's top edge at `y` (the inverse of [`thumb`]).
pub(crate) fn scroll_for_thumb(track: Rect, thumb_len: f32, y: f32, max: f32) -> f32 {
    let room = (track.h() - thumb_len).max(1.0);
    ((y - track.y0) / room).clamp(0.0, 1.0) * max
}

/// A row card inside the column, from its slot and the scroll offset.
pub(crate) fn card(geo: &Geo, slot: Slot, scroll: f32) -> Rect {
    let top = geo.viewport.y0 + slot.y - scroll;
    Rect::new(geo.column.x0, top, geo.column.x1, top + slot.h)
}

/// The parts of a control, placed in a row card.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Parts {
    Toggle(Rect),
    Segments(Vec<Rect>, Rect),
    Slider { track: Rect, value: Rect },
    Choice(Rect),
    Keys(Rect),
    Button(Rect),
    Value(Rect),
}

pub(crate) const TEXT_CONTROL: f32 = 12.5;

/// Places `control` against the right edge of `card`.
pub(crate) fn parts(card: Rect, control: &Control, s: f32) -> Parts {
    let right = card.x1 - 14.0 * s;
    let cy = card.cy();
    match control {
        Control::Toggle(_) => Parts::Toggle(Rect::new(right - 44.0 * s, cy - 12.0 * s, right, cy + 12.0 * s)),
        Control::Segmented { options, .. } => {
            let widest = options.iter().map(|o| text_width(o, TEXT_CONTROL * s, true)).fold(0.0, f32::max);
            let seg = (widest + 24.0 * s).max(52.0 * s);
            let room = card.w() * 0.62;
            let seg = seg.min(room / options.len().max(1) as f32);
            let total = seg * options.len() as f32;
            let x0 = right - total;
            let rects = (0..options.len()).map(|i| Rect::new(x0 + seg * i as f32, cy - 14.0 * s, x0 + seg * (i + 1) as f32, cy + 14.0 * s)).collect();
            Parts::Segments(rects, Rect::new(x0 - 3.0 * s, cy - 17.0 * s, right + 3.0 * s, cy + 17.0 * s))
        }
        Control::Slider { .. } => {
            let track = Rect::new(right - 128.0 * s, cy - 2.0 * s, right - 6.0 * s, cy + 2.0 * s);
            Parts::Slider { track, value: Rect::new(track.x0 - 8.0 * s - 72.0 * s, cy - 10.0 * s, track.x0 - 8.0 * s, cy + 10.0 * s) }
        }
        Control::Choice(text) => {
            let w = (text_width(text, TEXT_CONTROL * s, true) + 44.0 * s).clamp(80.0 * s, card.w() * 0.5);
            Parts::Choice(Rect::new(right - w, cy - 15.0 * s, right, cy + 15.0 * s))
        }
        Control::Keys { keys, listening } => {
            let w = if *listening {
                128.0 * s
            } else if keys.is_empty() {
                text_width("Not bound", 12.0 * s, false) + 8.0 * s
            } else {
                keys.iter().map(|k| text_width(k, 12.0 * s, true) + 22.0 * s + 6.0 * s).sum::<f32>() - 6.0 * s
            };
            Parts::Keys(Rect::new((right - w).max(card.x0 + card.w() * 0.35), cy - 14.0 * s, right, cy + 14.0 * s))
        }
        Control::Button(text) => {
            let w = text_width(text, TEXT_CONTROL * s, true) + 32.0 * s;
            Parts::Button(Rect::new(right - w, cy - 15.0 * s, right, cy + 15.0 * s))
        }
        Control::Value(text) => {
            let w = text_width(text, 13.0 * s, false).min(card.w() * 0.6);
            Parts::Value(Rect::new(right - w, cy - 10.0 * s, right, cy + 10.0 * s))
        }
    }
}

/// The popup's card and its option rows (first, count shown, row height).
pub(crate) fn popup(geo: &Geo, options: usize, selected: usize, s: f32) -> (Rect, usize, usize, f32) {
    let rh = 36.0 * s;
    let shown = options.clamp(1, 8);
    let first = if selected >= shown { selected + 1 - shown } else { 0 }.min(options.saturating_sub(shown));
    let w = 304.0 * s;
    let h = 52.0 * s + rh * shown as f32 + 12.0 * s;
    let cx = geo.viewport.cx();
    let cy = geo.viewport.cy().min(geo.viewport.y0 + h / 2.0 + 24.0 * s).max(geo.viewport.y0 + h / 2.0);
    (Rect::new(cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0), shown, first, rh)
}

/// What is at `(x, y)` of the window (pixels), given the scene and the list's
/// scroll offset.
pub(crate) fn hit(scene: &Scene, geo: &Geo, scroll: f32, x: f32, y: f32) -> Hit {
    let s = geo.s;
    if x < 0.0 || y < 0.0 || x >= geo.w || y >= geo.h {
        return Hit::None;
    }
    if let Some(p) = &scene.popup {
        let (card, shown, first, rh) = popup(geo, p.options.len(), p.selected, s);
        if !card.contains(x, y) {
            return Hit::PopupAway;
        }
        let top = card.y0 + 52.0 * s;
        if y >= top {
            let n = ((y - top) / rh) as usize;
            if n < shown {
                return Hit::PopupOption(first + n);
            }
        }
        return Hit::Panel;
    }
    if geo.close.contains(x, y) {
        return Hit::Close;
    }
    if geo.search.contains(x, y) {
        return Hit::Search;
    }
    for i in 0..scene.pages.len() {
        if geo.tab(scene, i).contains(x, y) {
            return Hit::Tab(i);
        }
    }
    let (slots, content_h) = slots(scene, s);
    if let Some(t) = thumb(geo.track, scroll, content_h, geo.viewport.h(), s) {
        let grab = Rect::new(geo.track.x0 - 6.0 * s, geo.track.y0, geo.track.x1 + 6.0 * s, geo.track.y1);
        if grab.contains(x, y) {
            let max = max_scroll(content_h, geo.viewport.h());
            let at = ((y - geo.track.y0) / geo.track.h()).clamp(0.0, 1.0);
            let _ = max;
            return Hit::Scrollbar { thumb: t.y0 <= y && y < t.y1, at };
        }
    }
    if geo.viewport.contains(x, y) {
        for (i, (row, slot)) in scene.rows.iter().zip(&slots).enumerate() {
            let c = card(geo, *slot, scroll);
            if y < c.y0 || y >= c.y1 || x < c.x0 || x >= c.x1 {
                continue;
            }
            return match row {
                Row::Section { .. } => Hit::Section(i),
                Row::Item(item) => match parts(c, &item.control, s) {
                    Parts::Toggle(r) if r.inset(-6.0 * s).contains(x, y) => Hit::Toggle(i),
                    Parts::Segments(rects, _) => rects.iter().position(|r| x >= r.x0 && x < r.x1 && y >= c.y0).map_or(Hit::Row(i), |n| Hit::Segment(i, n)),
                    Parts::Slider { track, .. } if x >= track.x0 - 10.0 * s => {
                        let steps = if let Control::Slider { steps, .. } = &item.control { *steps } else { 1 };
                        let f = ((x - track.x0) / track.w()).clamp(0.0, 1.0);
                        Hit::Slider(i, (f * steps.saturating_sub(1) as f32).round() as usize)
                    }
                    Parts::Choice(r) if r.contains(x, y) => Hit::Choice(i),
                    Parts::Keys(r) if r.inset(-4.0 * s).contains(x, y) => Hit::Keys(i),
                    Parts::Button(r) if r.contains(x, y) => Hit::Button(i),
                    _ => Hit::Row(i),
                },
            };
        }
        return Hit::Panel;
    }
    Hit::Panel
}

#[cfg(test)]
mod tests {
    use super::super::model::*;
    use super::*;

    fn item(id: u32, control: Control) -> Row {
        Row::Item(Item {
            id,
            label: format!("Setting {id}"),
            control,
            badge: None,
            chip: None,
            about: String::new(),
            facts: Vec::new(),
            note: None,
            matched: None,
            locked: false,
        })
    }

    fn scene(rows: Vec<Row>, detail: bool) -> Scene {
        let pages = (0..10).map(|i| PageInfo { name: format!("Page {i}"), icon: Icon::Display, group: (i % 4 == 0).then(|| format!("Group {i}")) }).collect();
        Scene { pages, rows, detail, ..Scene::default() }
    }

    #[test]
    fn the_window_size_depends_on_the_output_and_menu_size_alone() {
        for (w, h) in [(1280u32, 720u32), (1920, 1080), (2560, 1440), (3840, 2160), (3440, 1440)] {
            let a = scale_for(w, h, 1.0);
            let (pw, ph) = panel_size(a);
            assert!(pw <= w && ph <= h, "{w}x{h}");
            assert!((ph as f32 / h as f32 - 0.70).abs() < 0.02, "{w}x{h}: {ph}");
            assert!(scale_for(w, h, 1.5) >= a && scale_for(w, h, 0.75) < a);
            // Never bigger than the output, however large the setting.
            let (bw, bh) = panel_size(scale_for(w, h, 1.5));
            assert!(bw <= w && bh <= h);
        }
        assert!(scale_for(300, 200, 1.0) >= 0.4);
    }

    #[test]
    fn regions_are_the_same_for_every_page_and_row_count() {
        let (w, h) = panel_size(scale_for(1920, 1080, 1.0));
        let few = Geo::new(w, h, true);
        let many = Geo::new(w, h, true);
        assert_eq!(few, many);
        let r = [few.header, few.sidebar, few.footer, few.status, few.viewport];
        for rect in r {
            assert!(rect.x0 >= 0.0 && rect.y0 >= 0.0 && rect.x1 <= few.w + 0.01 && rect.y1 <= few.h + 0.01);
        }
        assert!(few.viewport.h() > 300.0 * few.s, "the list has room: {}", few.viewport.h() / few.s);
        assert!(few.detail.is_some() && Geo::new(w, h, false).detail.is_none());
        // The tabs fit in the sidebar with every group label.
        let sc = scene(Vec::new(), true);
        let last = few.tab(&sc, 9);
        assert!(last.y1 <= few.sidebar.y1, "{} > {}", last.y1, few.sidebar.y1);
    }

    #[test]
    fn scroll_maths_reveal_clamp_and_thumb_agree() {
        let sc = scene((0..30).map(|i| item(i, Control::Toggle(false))).collect(), true);
        let (w, h) = panel_size(1.0);
        let geo = Geo::new(w, h, true);
        let (slots, total) = slots(&sc, geo.s);
        assert_eq!(slots.len(), 30);
        assert!(slots.windows(2).all(|p| p[1].y >= p[0].y + p[0].h));
        let max = max_scroll(total, geo.viewport.h());
        assert!(max > 0.0);
        assert_eq!(max_scroll(10.0, 100.0), 0.0);
        // Revealing the last row scrolls to the end, the first back to the top.
        let down = reveal(0.0, slots[29], geo.viewport.h(), 8.0, max);
        assert!(down > 0.0 && down <= max && slots[29].y + slots[29].h <= down + geo.viewport.h());
        assert_eq!(reveal(down, slots[0], geo.viewport.h(), 8.0, max), 0.0);
        // A row already in view does not scroll.
        assert_eq!(reveal(0.0, slots[1], geo.viewport.h(), 8.0, max), 0.0);
        // The thumb sits at the top, the bottom, and scales with the content.
        let top = thumb(geo.track, 0.0, total, geo.viewport.h(), geo.s).unwrap();
        let bottom = thumb(geo.track, max, total, geo.viewport.h(), geo.s).unwrap();
        assert!((top.y0 - geo.track.y0).abs() < 0.01 && (bottom.y1 - geo.track.y1).abs() < 0.01);
        assert!(top.h() < geo.track.h() && top.h() >= 28.0 * geo.s);
        assert!(thumb(geo.track, 0.0, 10.0, geo.viewport.h(), geo.s).is_none());
        // Dragging the thumb maps back to the offset.
        for f in [0.0, 0.3, 0.77, 1.0] {
            let at = f * max;
            let t = thumb(geo.track, at, total, geo.viewport.h(), geo.s).unwrap();
            assert!((scroll_for_thumb(geo.track, t.h(), t.y0, max) - at).abs() < 0.5);
        }
    }

    #[test]
    fn every_control_can_be_hit_where_it_is_drawn() {
        let controls = vec![
            Control::Toggle(true),
            Control::Segmented { options: vec!["low".into(), "medium".into(), "high".into(), "ultra".into()], selected: 1 },
            Control::Slider { steps: 9, at: 3, text: "40".into() },
            Control::Choice("title (medium)".into()),
            Control::Keys { keys: vec!["W".into(), "Shift".into()], listening: false },
            Control::Button("Apply".into()),
            Control::Value("v1".into()),
        ];
        let mut rows = vec![Row::Section { id: 99, title: "Group".into(), count: 7, collapsed: false }];
        rows.extend(controls.iter().cloned().enumerate().map(|(i, c)| item(i as u32, c)));
        let sc = scene(rows, true);
        for (w, h) in [panel_size(0.6), panel_size(1.0), panel_size(2.0)] {
            let geo = Geo::new(w, h, true);
            let (slots, _) = slots(&sc, geo.s);
            for (i, row) in sc.rows.iter().enumerate() {
                let c = card(&geo, slots[i], 0.0);
                assert!(c.y1 <= geo.viewport.y1, "row {i} is in view for the test");
                match row {
                    Row::Section { .. } => assert_eq!(hit(&sc, &geo, 0.0, c.cx(), c.cy()), Hit::Section(i)),
                    Row::Item(item) => {
                        assert_eq!(hit(&sc, &geo, 0.0, c.x0 + 4.0, c.cy()), Hit::Row(i), "the label side is the row");
                        match parts(c, &item.control, geo.s) {
                            Parts::Toggle(r) => assert_eq!(hit(&sc, &geo, 0.0, r.cx(), r.cy()), Hit::Toggle(i)),
                            Parts::Segments(rects, _) => {
                                for (n, r) in rects.iter().enumerate() {
                                    assert_eq!(hit(&sc, &geo, 0.0, r.cx(), r.cy()), Hit::Segment(i, n));
                                }
                            }
                            Parts::Slider { track, .. } => {
                                assert_eq!(hit(&sc, &geo, 0.0, track.x0 + 0.0001, track.cy()), Hit::Slider(i, 0));
                                assert_eq!(hit(&sc, &geo, 0.0, track.x1 - 0.0001, track.cy()), Hit::Slider(i, 8));
                                assert_eq!(hit(&sc, &geo, 0.0, track.cx(), track.cy()), Hit::Slider(i, 4));
                            }
                            Parts::Choice(r) => assert_eq!(hit(&sc, &geo, 0.0, r.cx(), r.cy()), Hit::Choice(i)),
                            Parts::Keys(r) => assert_eq!(hit(&sc, &geo, 0.0, r.cx(), r.cy()), Hit::Keys(i)),
                            Parts::Button(r) => assert_eq!(hit(&sc, &geo, 0.0, r.cx(), r.cy()), Hit::Button(i)),
                            Parts::Value(r) => assert_eq!(hit(&sc, &geo, 0.0, r.cx(), r.cy()), Hit::Row(i)),
                        }
                    }
                }
            }
            for i in 0..sc.pages.len() {
                let t = geo.tab(&sc, i);
                assert_eq!(hit(&sc, &geo, 0.0, t.cx(), t.cy()), Hit::Tab(i));
            }
            assert_eq!(hit(&sc, &geo, 0.0, geo.search.cx(), geo.search.cy()), Hit::Search);
            assert_eq!(hit(&sc, &geo, 0.0, geo.close.cx(), geo.close.cy()), Hit::Close);
            assert_eq!(hit(&sc, &geo, 0.0, -1.0, 4.0), Hit::None);
            assert_eq!(hit(&sc, &geo, 0.0, geo.w + 1.0, 4.0), Hit::None);
        }
    }

    #[test]
    fn the_scroll_bar_and_the_popup_are_hit() {
        let mut sc = scene((0..40).map(|i| item(i, Control::Toggle(false))).collect(), true);
        let (w, h) = panel_size(1.0);
        let geo = Geo::new(w, h, true);
        let (_, total) = slots(&sc, geo.s);
        let t = thumb(geo.track, 0.0, total, geo.viewport.h(), geo.s).unwrap();
        assert_eq!(hit(&sc, &geo, 0.0, t.cx(), t.cy()), Hit::Scrollbar { thumb: true, at: (t.cy() - geo.track.y0) / geo.track.h() });
        assert!(matches!(hit(&sc, &geo, 0.0, t.cx(), geo.track.y1 - 2.0), Hit::Scrollbar { thumb: false, .. }));
        sc.popup = Some(Popup { title: "Pick".into(), options: (0..12).map(|i| format!("o{i}")).collect(), selected: 10 });
        let (card, shown, first, rh) = popup(&geo, 12, 10, geo.s);
        assert_eq!(shown, 8);
        assert!(first <= 10 && 10 < first + shown, "the selection is in the shown window");
        assert!(card.y0 >= geo.viewport.y0 - 1.0 && card.y1 <= geo.h);
        for n in 0..shown {
            let y = card.y0 + 52.0 * geo.s + rh * (n as f32 + 0.5);
            assert_eq!(hit(&sc, &geo, 0.0, card.cx(), y), Hit::PopupOption(first + n));
        }
        assert_eq!(hit(&sc, &geo, 0.0, 2.0, 2.0), Hit::PopupAway);
        // A popup of two options is small.
        let (small, shown, _, _) = popup(&geo, 2, 0, geo.s);
        assert_eq!(shown, 2);
        assert!(small.h() < card.h());
    }
}
