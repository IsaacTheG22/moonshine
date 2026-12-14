//! The settings window: a retained scene the menu's logic describes
//! ([`Scene`]), animated by its own clock and drawn by the CPU into the
//! picture the present copies (see `overlay`).
//!
//! Nothing runs while nothing moves: a frame is drawn only when the scene
//! changed, a pointer hover changed, or a tween is still travelling, and
//! each present draws at most once. The window has one size at an output
//! and menu size (`layout`); the list scrolls inside it.

mod anim;
mod canvas;
mod icons;
mod layout;
mod model;
mod render;

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

use anim::{Clock, Ease, Tween};
use canvas::Canvas;
use layout::Geo;
pub use model::*;
use render::{RowVis, ToastVis, Vis};

use super::{Picture, Place, take_away};

static ANIMATIONS: AtomicBool = AtomicBool::new(true);
static SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000);
static OPACITY: AtomicU32 = AtomicU32::new(0x3f80_0000);

/// Menu animations on or off (off: reduced motion, changes appear at once).
pub fn ask_menu_animations(on: bool) {
    ANIMATIONS.store(on, Ordering::Relaxed);
}

/// The menu's size relative to its automatic fit, 0.75 to 1.5.
pub fn ask_menu_scale(scale: f32) {
    SCALE.store(scale.clamp(0.75, 1.5).to_bits(), Ordering::Relaxed);
}

/// How solid the menu's surfaces are, 0.6 to 1.
pub fn ask_menu_opacity(opacity: f32) {
    OPACITY.store(opacity.clamp(0.6, 1.0).to_bits(), Ordering::Relaxed);
}

fn menu_scale() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

/// A row's animated values.
struct RowAnim {
    y: Tween,
    alpha: Tween,
    hover: Tween,
    flash: Tween,
    pos: Tween,
    last: Option<Control>,
}

struct ToastAnim {
    text: String,
    kind: ToastKind,
    born: f32,
}

const TOAST_LIFE: f32 = 2.8;

struct Ui {
    scene: Option<Scene>,
    pending: bool,
    clock: Clock,
    idle: bool,
    /// Whether the window is wanted; false while it fades out.
    wanted: bool,
    open: Tween,
    size: (u32, u32),
    s: f32,
    page: Option<usize>,
    page_t: Tween,
    page_dir: f32,
    tab_y: Tween,
    sel_y: Tween,
    sel_h: Tween,
    sel_a: Tween,
    sel_id: Option<u32>,
    detail: Tween,
    rows: HashMap<u32, RowAnim>,
    scroll: Tween,
    goal: f32,
    content_h: f32,
    popup: Tween,
    hover: Hit,
    tab_hover: Option<(usize, Tween)>,
    toasts: Vec<ToastAnim>,
    toast_seq: u64,
    backdrop: Option<((u32, u32), Canvas)>,
    dirty: bool,
    drawn: bool,
    dragging_thumb: bool,
    ambient_at: f32,
    /// The window finished fading out (the present takes it away).
    finished: bool,
}

impl Ui {
    fn new() -> Self {
        Ui {
            scene: None,
            pending: false,
            clock: Clock::default(),
            idle: true,
            wanted: false,
            open: Tween::at(0.0),
            size: (0, 0),
            s: 0.0,
            page: None,
            page_t: Tween::at(1.0),
            page_dir: 1.0,
            tab_y: Tween::at(0.0),
            sel_y: Tween::at(0.0),
            sel_h: Tween::at(0.0),
            sel_a: Tween::at(0.0),
            sel_id: None,
            detail: Tween::at(1.0),
            rows: HashMap::new(),
            scroll: Tween::at(0.0),
            goal: 0.0,
            content_h: 0.0,
            popup: Tween::at(0.0),
            hover: Hit::None,
            tab_hover: None,
            toasts: Vec::new(),
            toast_seq: 0,
            backdrop: None,
            dirty: true,
            drawn: false,
            dragging_thumb: false,
            ambient_at: 0.0,
            finished: false,
        }
    }

    fn dur(&self, secs: f32) -> f32 {
        if ANIMATIONS.load(Ordering::Relaxed) { secs } else { 0.0 }
    }

    fn geo(&self) -> Option<Geo> {
        let scene = self.scene.as_ref()?;
        let (w, h) = layout::panel_size(self.s);
        Some(Geo::new(w, h, scene.detail))
    }

    /// Takes the scene's changes into the tweens.
    fn sync(&mut self, out: (u32, u32)) {
        let Some(scene) = self.scene.take() else { return };
        let now = self.clock.now();
        let s = layout::scale_for(out.0, out.1, menu_scale());
        if (s - self.s).abs() > 1e-4 || out != self.size {
            self.s = s;
            self.size = out;
            self.rows.clear();
            self.backdrop = None;
            self.page = None;
        }
        let (pw, ph) = layout::panel_size(s);
        let geo = Geo::new(pw, ph, scene.detail);
        let (slots, total) = layout::slots(&scene, s);
        let max = layout::max_scroll(total, geo.viewport.h());
        self.content_h = total;
        let first = self.page.is_none();
        let page_changed = self.page != Some(scene.page);
        if page_changed {
            let dir = self.page.map_or(1.0, |p| if scene.page >= p { 1.0 } else { -1.0 });
            self.page_dir = dir;
            self.rows.clear();
            self.page_t.jump(0.0);
            let d = if first { 0.0 } else { self.dur(0.34) };
            self.page_t.go(now, 1.0, d, Ease::OutCubic);
            self.sel_id = None;
            self.scroll.jump(0.0);
            self.goal = 0.0;
            self.page = Some(scene.page);
            let d2 = if first { 0.0 } else { self.dur(0.32) };
            let target = geo.tab(&scene, scene.page).y0;
            if first {
                self.tab_y.jump(target);
            } else {
                self.tab_y.go(now, target, d2, Ease::OutBack);
            }
        }
        // Rows.
        let appear = self.dur(0.24);
        let glide = self.dur(0.26);
        let flash = self.dur(0.7);
        let mut seen = Vec::with_capacity(scene.rows.len());
        for (row, slot) in scene.rows.iter().zip(&slots) {
            let id = row.id();
            seen.push(id);
            let y = slot.y / s;
            let (pos, control) = match row {
                Row::Section { collapsed, .. } => (if *collapsed { 0.0 } else { 1.0 }, None),
                Row::Item(i) => (
                    match &i.control {
                        Control::Toggle(on) => f32::from(u8::from(*on)),
                        Control::Segmented { selected, .. } => *selected as f32,
                        Control::Slider { at, .. } => *at as f32,
                        _ => 0.0,
                    },
                    Some(i.control.clone()),
                ),
            };
            let slider = matches!(row, Row::Item(i) if matches!(i.control, Control::Slider { .. }));
            let pos_dur = if slider { self.dur(0.16) } else { glide };
            let pos_ease = if slider { Ease::OutCubic } else { Ease::OutBack };
            let value_row = matches!(row, Row::Item(i) if !matches!(i.control, Control::Value(_)));
            match self.rows.get_mut(&id) {
                Some(ra) => {
                    ra.y.go(now, y, glide, Ease::OutCubic);
                    ra.pos.go(now, pos, pos_dur, pos_ease);
                    if ra.last.is_some() && ra.last != control && value_row {
                        ra.flash.flash(now, 1.0, 0.0, flash);
                    }
                    ra.last = control;
                }
                None => {
                    let mut ra = RowAnim { y: Tween::at(y), alpha: Tween::at(0.0), hover: Tween::at(0.0), flash: Tween::at(0.0), pos: Tween::at(pos), last: control };
                    ra.alpha.go(now, 1.0, appear, Ease::OutCubic);
                    if appear > 0.0 {
                        // Rows come up a little as they appear.
                        ra.y = Tween::at(y + 6.0);
                        ra.y.go(now, y, appear * 1.4, Ease::OutCubic);
                    } else {
                        ra.alpha.jump(1.0);
                    }
                    self.rows.insert(id, ra);
                }
            }
        }
        self.rows.retain(|id, _| seen.contains(id));
        // Selection: the highlight glides to the row and the list follows.
        let sel = scene.selected.and_then(|i| slots.get(i).map(|sl| (i, *sl)));
        match sel {
            Some((i, slot)) => {
                let id = scene.rows[i].id();
                let (y, h) = (slot.y / s, slot.h / s);
                if self.sel_id.is_none() || page_changed {
                    self.sel_y.jump(y);
                    self.sel_h.jump(h);
                } else {
                    self.sel_y.go(now, y, self.dur(0.22), Ease::OutCubic);
                    self.sel_h.go(now, h, self.dur(0.22), Ease::OutCubic);
                }
                self.sel_a.go(now, 1.0, self.dur(0.18), Ease::OutCubic);
                if self.sel_id != Some(id) {
                    if self.sel_id.is_some() {
                        self.detail.flash(now, 0.0, 1.0, self.dur(0.3));
                    }
                    self.goal = layout::reveal(self.goal, slot, geo.viewport.h(), 14.0 * s, max);
                    self.scroll.go(now, self.goal, self.dur(0.3), Ease::OutQuint);
                    self.sel_id = Some(id);
                }
            }
            None => {
                self.sel_a.go(now, 0.0, self.dur(0.15), Ease::OutCubic);
                self.sel_id = None;
            }
        }
        // The list can end sooner than before (a section collapsed).
        if self.goal > max {
            self.goal = max;
            self.scroll.go(now, max, self.dur(0.25), Ease::OutCubic);
        }
        // The popup.
        self.popup.go(now, if scene.popup.is_some() { 1.0 } else { 0.0 }, self.dur(0.18), Ease::OutCubic);
        // Toasts.
        if let Some(t) = &scene.toast {
            if t.seq != self.toast_seq {
                self.toast_seq = t.seq;
                self.toasts.push(ToastAnim { text: t.text.clone(), kind: t.kind, born: now });
                if self.toasts.len() > 3 {
                    self.toasts.remove(0);
                }
            }
        }
        self.scene = Some(scene);
        self.dirty = true;
    }

    fn any_active(&self, now: f32) -> bool {
        let scene_listening = self.scene.as_ref().is_some_and(|s| s.listening);
        let _ = scene_listening;
        self.open.active(now)
            || self.page_t.active(now)
            || self.tab_y.active(now)
            || self.sel_y.active(now)
            || self.sel_h.active(now)
            || self.sel_a.active(now)
            || self.detail.active(now)
            || self.scroll.active(now)
            || self.popup.active(now)
            || self.tab_hover.as_ref().is_some_and(|(_, t)| t.active(now))
            || self.toasts.iter().any(|t| now - t.born < TOAST_LIFE + 0.4)
            || self.rows.values().any(|r| r.y.active(now) || r.alpha.active(now) || r.hover.active(now) || r.flash.active(now) || r.pos.active(now))
    }

    fn vis(&self, scene: &Scene, geo: &Geo) -> Vis {
        let now = self.clock.now();
        let s = self.s;
        let (slots, _) = layout::slots(scene, s);
        let rows = scene
            .rows
            .iter()
            .zip(&slots)
            .map(|(row, slot)| match self.rows.get(&row.id()) {
                Some(ra) => RowVis { y: ra.y.value(now), alpha: ra.alpha.value(now), hover: ra.hover.value(now), flash: ra.flash.value(now), pos: ra.pos.value(now) },
                None => RowVis { y: slot.y / s, alpha: 1.0, ..RowVis::default() },
            })
            .collect();
        let page_t = self.page_t.value(now);
        let e = Ease::OutCubic.apply(self.open.value(now));
        let toasts = self
            .toasts
            .iter()
            .filter(|t| now - t.born < TOAST_LIFE + 0.35)
            .map(|t| {
                let age = now - t.born;
                let fade_in = (age / 0.22).clamp(0.0, 1.0);
                let fade_out = ((TOAST_LIFE + 0.3 - age) / 0.3).clamp(0.0, 1.0);
                ToastVis { text: t.text.clone(), kind: t.kind, alpha: fade_in.min(fade_out), rise: (1.0 - Ease::OutCubic.apply(fade_in)) * 10.0 * s }
            })
            .collect();
        Vis {
            rows,
            scroll: self.scroll.value(now),
            sel: self.sel_id.map(|_| (self.sel_y.value(now), self.sel_h.value(now), self.sel_a.value(now))),
            tab_y: self.tab_y.value(now),
            tab_hover: self.tab_hover.as_ref().map(|(i, t)| (*i, t.value(now))),
            content_alpha: page_t,
            content_dx: (1.0 - page_t) * 28.0 * s * self.page_dir,
            detail_alpha: self.detail.value(now),
            detail_dy: (1.0 - self.detail.value(now)) * 6.0 * s,
            hover: Some(self.hover),
            toasts,
            open: e,
            opacity: f32::from_bits(OPACITY.load(Ordering::Relaxed)),
            now,
            popup: self.popup.value(now),
            dragging_thumb: self.dragging_thumb,
        }
        .with_geo(geo)
    }
}

impl Vis {
    fn with_geo(self, _geo: &Geo) -> Self {
        self
    }
}

static UI: std::sync::LazyLock<Mutex<Ui>> = std::sync::LazyLock::new(|| Mutex::new(Ui::new()));

fn lock() -> std::sync::MutexGuard<'static, Ui> {
    UI.lock().unwrap_or_else(|e| e.into_inner())
}

impl Ui {
    fn show(&mut self, scene: Scene) {
        if !self.wanted || self.scene.is_none() {
            let now = self.clock.now();
            let d = self.dur(0.24);
            self.open = Tween::at(0.0);
            self.open.go(now, 1.0, d, Ease::OutCubic);
            self.page = None;
            self.rows.clear();
            self.toasts.clear();
            self.toast_seq = scene.toast.as_ref().map_or(0, |t| t.seq);
            self.idle = true;
            self.drawn = false;
        }
        self.wanted = true;
        self.scene = Some(scene);
        self.pending = true;
    }

    /// Starts the fade out; true if it is already done.
    fn hide(&mut self) -> bool {
        if !self.wanted {
            return false;
        }
        self.wanted = false;
        self.dragging_thumb = false;
        let now = self.clock.now();
        let d = self.dur(0.18);
        self.open.go(now, 0.0, d, Ease::OutCubic);
        self.dirty = true;
        self.idle = false;
        d == 0.0
    }

    fn finish(&mut self) {
        self.scene = None;
        self.drawn = false;
        self.wanted = false;
        self.pending = false;
        self.finished = true;
    }
}

/// Shows the window with this scene (the first one opens it).
pub fn set_scene(scene: Scene) {
    lock().show(scene);
    super::mark_shown(Place::Middle);
}

/// Fades the window out; it is taken away when the fade is done.
pub fn close() {
    let done = lock().hide();
    if done {
        lock().finish();
        take_away(Place::Middle);
    }
}

/// Whether the window is wanted open (not fading out).
pub fn is_open() -> bool {
    lock().wanted
}

/// Whether anything moves now: the menu's logic keeps its poll going, and
/// the renderer draws at the display rate, only while this is true.
pub fn animating() -> bool {
    let ui = lock();
    ui.scene.is_some() && (ui.pending || ui.any_active(ui.clock.now()) || ui.dirty)
}

/// What the pointer is over, given the output size and the pointer in
/// 0..1 of the client area; hover animations follow.
pub fn pointer(output: (u32, u32), cursor: [f32; 2]) -> Hit {
    let mut ui = lock();
    let Some(geo) = ui.geo() else { return Hit::None };
    if ui.s <= 0.0 || ui.size != output {
        return Hit::None;
    }
    let (pw, ph) = layout::panel_size(ui.s);
    let (ox, oy) = ((output.0.saturating_sub(pw)) as f32 / 2.0, (output.1.saturating_sub(ph)) as f32 / 2.0);
    let (x, y) = (cursor[0] * output.0 as f32 - ox, cursor[1] * output.1 as f32 - oy);
    let scroll = ui.scroll.value(ui.clock.now());
    let hit = match &ui.scene {
        Some(scene) => layout::hit(scene, &geo, scroll, x, y),
        None => Hit::None,
    };
    set_hover(&mut ui, hit);
    hit
}

fn row_of(hit: Hit) -> Option<usize> {
    match hit {
        Hit::Row(i) | Hit::Toggle(i) | Hit::Segment(i, _) | Hit::Slider(i, _) | Hit::Choice(i) | Hit::Keys(i) | Hit::Button(i) | Hit::Section(i) => Some(i),
        _ => None,
    }
}

fn set_hover(ui: &mut Ui, hit: Hit) {
    if ui.hover == hit {
        return;
    }
    let now = ui.clock.now();
    let d = ui.dur(0.14);
    let id_of = |ui: &Ui, i: usize| ui.scene.as_ref().and_then(|s| s.rows.get(i)).map(|r| r.id());
    if let Some(id) = row_of(ui.hover).and_then(|i| id_of(ui, i)) {
        if let Some(r) = ui.rows.get_mut(&id) {
            r.hover.go(now, 0.0, d, Ease::OutCubic);
        }
    }
    if let Some(id) = row_of(hit).and_then(|i| id_of(ui, i)) {
        if let Some(r) = ui.rows.get_mut(&id) {
            r.hover.go(now, 1.0, d, Ease::OutCubic);
        }
    }
    match (ui.hover, hit) {
        (_, Hit::Tab(i)) => {
            let mut t = match ui.tab_hover.take() {
                Some((j, t)) if j == i => t,
                Some((_, t)) => t,
                None => Tween::at(0.0),
            };
            t.go(now, 1.0, d, Ease::OutCubic);
            ui.tab_hover = Some((i, t));
        }
        (Hit::Tab(_), _) => {
            if let Some((_, t)) = &mut ui.tab_hover {
                t.go(now, 0.0, d, Ease::OutCubic);
            }
        }
        _ => {}
    }
    ui.hover = hit;
    ui.dirty = true;
}

/// Scrolls the list by wheel notches (positive: down), eased.
pub fn scroll_wheel(notches: f32) {
    let mut ui = lock();
    if ui.scene.is_none() {
        return;
    }
    let geo = match ui.geo() {
        Some(g) => g,
        None => return,
    };
    let max = layout::max_scroll(ui.content_h, geo.viewport.h());
    let goal = (ui.goal + notches * 64.0 * ui.s).clamp(0.0, max);
    scroll_to_locked(&mut ui, goal, 0.22);
}

/// Scrolls a page (by 90% of the view), eased.
pub fn scroll_page(direction: i32) {
    let mut ui = lock();
    let Some(geo) = ui.geo() else { return };
    let max = layout::max_scroll(ui.content_h, geo.viewport.h());
    let goal = (ui.goal + direction as f32 * geo.viewport.h() * 0.9).clamp(0.0, max);
    scroll_to_locked(&mut ui, goal, 0.3);
}

/// Scrolls to the top (`false`) or the bottom (`true`).
pub fn scroll_edge(bottom: bool) {
    let mut ui = lock();
    let Some(geo) = ui.geo() else { return };
    let max = layout::max_scroll(ui.content_h, geo.viewport.h());
    scroll_to_locked(&mut ui, if bottom { max } else { 0.0 }, 0.34);
}

fn scroll_to_locked(ui: &mut Ui, goal: f32, secs: f32) {
    let now = ui.clock.now();
    let d = ui.dur(secs);
    ui.goal = goal;
    ui.scroll.go(now, goal, d, Ease::OutQuint);
    ui.dirty = true;
}

/// Drags the scroll bar's thumb to the pointer (`start`: a press began it).
pub fn drag_thumb(output: (u32, u32), cursor: [f32; 2], start: bool, end: bool) {
    let mut ui = lock();
    let Some(geo) = ui.geo() else { return };
    if ui.size != output {
        return;
    }
    if end {
        ui.dragging_thumb = false;
        ui.dirty = true;
        return;
    }
    if start {
        ui.dragging_thumb = true;
    }
    if !ui.dragging_thumb {
        return;
    }
    let (pw, ph) = layout::panel_size(ui.s);
    let oy = (output.1.saturating_sub(ph)) as f32 / 2.0;
    let y = cursor[1] * output.1 as f32 - oy;
    let _ = pw;
    let max = layout::max_scroll(ui.content_h, geo.viewport.h());
    let len = (geo.viewport.h() / ui.content_h * geo.track.h()).max(28.0 * ui.s).min(geo.track.h());
    let goal = layout::scroll_for_thumb(geo.track, len, y - len / 2.0, max);
    ui.goal = goal;
    ui.scroll.jump(goal);
    ui.dirty = true;
}

/// The list's scroll offset in dp and its largest (for tests and the logic).
pub fn scroll_state() -> (f32, f32) {
    let ui = lock();
    let Some(geo) = ui.geo() else { return (0.0, 0.0) };
    let s = ui.s.max(0.01);
    (ui.goal / s, layout::max_scroll(ui.content_h, geo.viewport.h()) / s)
}

/// A drawn window and where to copy it, relative to the output's centre.
pub(crate) struct Frame {
    pub(crate) picture: Picture,
    pub(crate) dy: i32,
}

/// Steps the clock and draws the window if anything changed; `None` leaves
/// what was drawn before in place.
pub(crate) fn frame(output: (u32, u32)) -> Option<Frame> {
    let mut ui = lock();
    let frame = ui.frame_with(output, None);
    let finished = std::mem::take(&mut ui.finished);
    drop(ui);
    if finished {
        take_away(Place::Middle);
    }
    frame
}

impl Ui {
    /// One present's step: `dt` of the clock (None: real time), the scene's
    /// changes taken in, and a picture if anything moved.
    fn frame_with(&mut self, output: (u32, u32), dt: Option<f32>) -> Option<Frame> {
        if self.scene.is_none() && !self.pending {
            return None;
        }
        if self.idle {
            self.clock.rest();
        }
        match dt {
            Some(dt) => {
                self.clock.step(dt);
            }
            None => {
                self.clock.tick(Instant::now());
            }
        }
        if self.pending || self.size != output || self.s <= 0.0 {
            self.pending = false;
            self.sync(output);
        }
        let now = self.clock.now();
        let moving = self.any_active(now);
        if !self.wanted && !self.open.active(now) {
            self.finish();
            return None;
        }
        // Ambient motion (a key being listened for) draws at half rate.
        let ambient = self.scene.as_ref().is_some_and(|s| s.listening || s.rows.iter().any(|r| matches!(r, Row::Item(i) if matches!(i.control, Control::Keys { listening: true, .. }))));
        let ambient_due = ambient && now - self.ambient_at >= 1.0 / 30.0;
        if !(self.dirty || moving || ambient_due || !self.drawn) {
            self.idle = true;
            return None;
        }
        if ambient_due {
            self.ambient_at = now;
        }
        self.idle = false;
        self.dirty = false;
        self.drawn = true;
        let geo = self.geo()?;
        let (w, h) = (geo.w as u32, geo.h as u32);
        if self.backdrop.as_ref().is_none_or(|(size, _)| *size != (w, h)) {
            self.backdrop = Some(((w, h), render::backdrop(w, h)));
        }
        let scene = self.scene.take()?;
        let vis = self.vis(&scene, &geo);
        let e = Ease::OutCubic.apply(self.open.value(now));
        let picture = render::draw(&self.backdrop.as_ref()?.1, &scene, &geo, &vis);
        self.scene = Some(scene);
        Some(Frame { picture, dy: ((1.0 - e) * 14.0 * self.s).round() as i32 })
    }
}

#[cfg(test)]
mod tests;
