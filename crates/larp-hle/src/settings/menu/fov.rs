//! The first-person field of view is previewed on the camera while its
//! slider is moved and saved when the value has rested, Enter is pressed or
//! the mouse is let go; Esc takes the preview back.

use super::{State, pick};
use crate::settings::ours;

/// Shows step `index` of option `o` on the camera (only the field of view
/// has a live preview).
pub(super) fn preview(s: &State, o: usize, index: usize) {
    let def = s.opts[o].def;
    if def.target == larp_game::settings::Target::FirstPersonFov {
        ours(def.target, pick(index).map(|i| def.choices[i].value));
    }
}

/// Gives the camera back the value that is saved.
pub(super) fn cancel_preview(s: &State, o: usize) {
    let opt = &s.opts[o];
    if opt.def.target == larp_game::settings::Target::FirstPersonFov {
        ours(opt.def.target, opt.written());
    }
}
