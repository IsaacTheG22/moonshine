//! The mouse in the menu: the cursor over the window and the left button,
//! polled with the rest of the input (the title is given no mouse while the
//! menu is open, so this reads the system's own state), and the wheel as
//! handed to [`super::wheel`].

use std::sync::atomic::Ordering;

use larp_gpu::overlay::ui::Hit;
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

use super::{Entry, State, WHEEL, apply_control_choice, begin_edit, cancel_edit, close, commit_edit, go_page, overlay, toggle_fold, view};
use crate::settings::RUN_OUTPUT;
use crate::modules::gameinput::mnk;

/// What a press that is still held does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    Thumb,
    Slider,
}

#[derive(Default)]
pub(super) struct Pointer {
    /// The left button at the last poll; `None` until the first.
    down: Option<bool>,
    drag: Option<Drag>,
}

/// The cursor in 0..1 of the title's client area, if the title has the focus.
fn cursor() -> Option<[f32; 2]> {
    let mut pid = 0;
    let mut point = POINT::default();
    let mut rect = RECT::default();
    // SAFETY: query only the foreground client of this process. All output
    // pointers refer to stack storage valid for the duration of each call.
    unsafe {
        let hwnd = wm::GetForegroundWindow();
        if hwnd.is_null()
            || wm::GetWindowThreadProcessId(hwnd, &mut pid) == 0
            || pid != std::process::id()
            || wm::GetClientRect(hwnd, &mut rect) == 0
            || rect.right <= 0
            || rect.bottom <= 0
            || wm::GetCursorPos(&mut point) == 0
            || ScreenToClient(hwnd, &mut point) == 0
        {
            return None;
        }
    }
    Some([point.x as f32 / rect.right as f32, point.y as f32 / rect.bottom as f32])
}

/// Reads the wheel, the cursor and the button; returns whether the menu's
/// state changed (so it is drawn anew).
pub(super) fn poll(s: &mut State) -> bool {
    let notches = WHEEL.swap(0, Ordering::AcqRel);
    if notches != 0 {
        overlay::ui::scroll_wheel(-(notches as f32) / 120.0);
    }
    if !mnk::enabled() {
        return false;
    }
    // SAFETY: read the held bit of the left button, never the press latch.
    let down = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON)) } < 0;
    let output = RUN_OUTPUT.lock().unwrap_or_else(|e| e.into_inner()).size;
    let Some(at) = cursor() else {
        s.menu.pointer.down = Some(down);
        s.menu.pointer.drag = None;
        return false;
    };
    let hit = overlay::ui::pointer(output, at);
    // A button already down as the menu opened is not a click.
    let was = s.menu.pointer.down.replace(down).unwrap_or(down);
    step(s, hit, was, down, output, at)
}

/// One poll's worth of mouse, given what the pointer is over (separate from
/// the Win32 reads so it can be tested).
pub(super) fn step(s: &mut State, hit: Hit, was: bool, down: bool, output: (u32, u32), at: [f32; 2]) -> bool {
    let mut changed = false;
    if down && !was {
        changed |= press(s, hit, output, at);
    } else if down {
        changed |= hold(s, hit, output, at);
    }
    if !down && was {
        changed |= release(s, output, at);
    }
    changed
}

/// Index of `hit`'s row in the page on view.
fn select(s: &mut State, row: usize) {
    let (page, list, _) = view(s);
    if row < list.len() {
        s.menu.cursor[page] = row;
    }
}

fn press(s: &mut State, hit: Hit, output: (u32, u32), at: [f32; 2]) -> bool {
    if s.menu.rebind.is_some() {
        return false;
    }
    // A popup takes the press whatever it is on.
    if s.menu.edit.is_some() && s.menu.popup {
        match hit {
            Hit::PopupOption(k) => {
                let (_, list, cur) = view(s);
                if let (Some(Entry::Opt(o)), Some(on)) = (list.get(cur).copied(), s.menu.edit_on) {
                    let indices = super::scene::popup_indices(s.opts[o].def);
                    if let (Some(&i), true) = (indices.get(k), on == Entry::Opt(o)) {
                        s.menu.edit = Some(i);
                        commit_edit(s);
                    }
                }
            }
            _ => cancel_edit(s),
        }
        return true;
    }
    // A value still being changed in place is saved by the press.
    if s.menu.edit.is_some() && !matches!(hit, Hit::Slider(..)) {
        commit_edit(s);
    }
    match hit {
        Hit::Close => close(s),
        Hit::Tab(i) => go_page(s, i),
        Hit::Search => s.menu.search_focus = true,
        Hit::Section(i) => {
            select(s, i);
            let (page, list, _) = view(s);
            if let Some(Entry::Header(name)) = list.get(i).copied() {
                toggle_fold(s, page, name);
            }
        }
        Hit::Row(i) => select(s, i),
        Hit::Toggle(i) | Hit::Choice(i) | Hit::Keys(i) | Hit::Button(i) => {
            select(s, i);
            let (page, list, _) = view(s);
            if let Some(&entry) = list.get(i) {
                super::activate(s, page, entry);
            }
        }
        Hit::Segment(i, k) => {
            select(s, i);
            let (_, list, _) = view(s);
            match list.get(i).copied() {
                Some(Entry::Opt(o)) => {
                    if s.opts[o].env.is_none() {
                        super::change(s, o, super::pick(k));
                    }
                }
                Some(Entry::Ctl(row)) if mnk::enabled() => apply_control_choice(s, row, k),
                _ => {}
            }
        }
        Hit::Slider(i, k) => {
            select(s, i);
            let (_, list, _) = view(s);
            if let Some(&entry) = list.get(i) {
                if matches!(entry, Entry::Opt(o) if s.opts[o].env.is_some()) {
                    return true;
                }
                begin_edit(s, entry, k, false);
                s.menu.settle = None;
                s.menu.pointer.drag = Some(Drag::Slider);
            }
        }
        Hit::Scrollbar { thumb, at: along } => {
            if thumb {
                s.menu.pointer.drag = Some(Drag::Thumb);
                overlay::ui::drag_thumb(output, at, true, false);
            } else {
                let (goal, max) = overlay::ui::scroll_state();
                let fraction = if max > 0.0 { goal / max } else { 0.0 };
                overlay::ui::scroll_page(if along > fraction { 1 } else { -1 });
            }
        }
        Hit::PopupOption(_) | Hit::PopupAway | Hit::Panel | Hit::None => {}
    }
    true
}

fn hold(s: &mut State, hit: Hit, output: (u32, u32), at: [f32; 2]) -> bool {
    match s.menu.pointer.drag {
        Some(Drag::Thumb) => {
            overlay::ui::drag_thumb(output, at, false, false);
            false
        }
        Some(Drag::Slider) => {
            if let (Hit::Slider(_, k), Some(entry)) = (hit, s.menu.edit_on) {
                if s.menu.edit != Some(k) {
                    begin_edit(s, entry, k, false);
                    s.menu.settle = None;
                    return true;
                }
            }
            false
        }
        None => false,
    }
}

fn release(s: &mut State, output: (u32, u32), at: [f32; 2]) -> bool {
    match s.menu.pointer.drag.take() {
        Some(Drag::Thumb) => {
            overlay::ui::drag_thumb(output, at, false, true);
            false
        }
        Some(Drag::Slider) => {
            commit_edit(s);
            true
        }
        None => false,
    }
}
