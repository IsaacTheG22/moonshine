//! The menu as the renderer is told of it: a [`Scene`] built from the state
//! (`larp_gpu::overlay::ui`), nothing of how it looks or moves.

use larp_gpu::overlay::ui::{Badge, ChipTone, Control, Header, Hint, Icon, Item, PageInfo, Popup, Row as GRow, Scene, Search, Stats, Toast};

use super::entries::{Entry, Kind, SEARCH_PAGE, collapsed, control_kind, entries, entry_text, info_rows, is_on, kind_of, match_range};
use super::*;

pub(super) fn id_of(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

pub(super) fn pages() -> Vec<PageInfo> {
    const ICONS: [Icon; PAGE_COUNT] = [Icon::Display, Icon::Upscale, Icon::Light, Icon::World, Icon::Effects, Icon::Presets, Icon::Controller, Icon::Keyboard, Icon::Performance, Icon::Info];
    PAGE_NAMES
        .iter()
        .enumerate()
        .map(|(i, name)| PageInfo {
            name: (*name).to_owned(),
            icon: ICONS[i],
            group: match i {
                0 => Some("Graphics".to_owned()),
                PRESETS_PAGE => Some("Profiles".to_owned()),
                CONTROLS_PAGE => Some("Input".to_owned()),
                PERF_PAGE => Some("System".to_owned()),
                _ => None,
            },
        })
        .collect()
}

/// The choices of a popup, as indexes into the option's picks (the title's
/// own first), without the ones the menu leaves out.
pub(super) fn popup_indices(def: &larp_game::settings::Setting) -> Vec<usize> {
    (0..=def.choices.len()).filter(|&i| !hidden(def, i)).collect()
}

fn badge_of(when: When) -> Badge {
    match when {
        When::Now => Badge::Live,
        When::Reset => Badge::Reset,
        When::Start(_) => Badge::NextLaunch,
    }
}

fn applies(when: When) -> &'static str {
    match when {
        When::Now => "At once",
        When::Reset => "At once, resets the frame",
        When::Start(_) => "At the next launch",
    }
}

fn default_text(def: &larp_game::settings::Setting) -> String {
    def.target.layer_default().map_or_else(|| "the title's own".to_owned(), str::to_owned)
}

fn slider_text(opt: &Opt, pick: Pick) -> String {
    match pick {
        None if opt.def.target == Target::FirstPersonFov => "Game default".to_owned(),
        None => "default".to_owned(),
        Some(_) => opt.text(pick),
    }
}

fn opt_item(s: &State, o: usize, query: &str) -> Item {
    let opt = &s.opts[o];
    let def = opt.def;
    let edit = s.menu.edit.filter(|_| s.menu.edit_on == Some(Entry::Opt(o)));
    let current = index(opt.wanted);
    let shown = edit.unwrap_or(current);
    let n = def.choices.len();
    let when = opt.when(s.live);
    let control = if let Some((text, _)) = &opt.env {
        Control::Value(text.clone())
    } else {
        match kind_of(def) {
            Kind::Toggle => Control::Toggle(is_on(opt, pick(shown))),
            Kind::Segmented => Control::Segmented {
                options: (0..=n).map(|i| if i == 0 { "default".to_owned() } else { def.choices[i - 1].text.to_owned() }).collect(),
                selected: shown,
            },
            Kind::Slider => Control::Slider { steps: n + 1, at: shown, text: slider_text(opt, pick(shown)) },
            Kind::Choice => Control::Choice(opt.text(pick(if s.menu.popup { current } else { shown }))),
        }
    };
    let mut facts = vec![("Current".to_owned(), opt.text(opt.wanted)), ("Default".to_owned(), default_text(def)), ("Applies".to_owned(), applies(when).to_owned())];
    let mut note = None;
    match (&opt.env, def.env) {
        (Some((text, _)), Some(var)) => {
            note = Some((format!("Fixed by {var}={text} in the environment; the file's value is not used."), ChipTone::Warn));
        }
        _ => {
            if opt.wanted != opt.running && !matches!(when, When::Now | When::Reset) {
                facts.push(("This run".to_owned(), opt.text(opt.running)));
                note = Some(("Restart the game to apply the new value.".to_owned(), ChipTone::Warn));
            } else {
                let status = super::super::ours_status(def.target);
                if !status.is_empty() {
                    note = Some((status, ChipTone::Neutral));
                }
            }
            if s.manager.is_none() && def.target.in_block() {
                note = Some(("No hooks for this build: the title's settings are not changed.".to_owned(), ChipTone::Warn));
            }
        }
    }
    Item {
        id: id_of(def.key),
        label: def.label.to_owned(),
        control,
        badge: Some(if opt.env.is_some() { Badge::Fixed } else { badge_of(when) }),
        chip: None,
        about: def.about.to_owned(),
        facts,
        note,
        matched: (!query.is_empty()).then(|| match_range(def.label, query)).flatten(),
        locked: opt.env.is_some(),
    }
}

fn binding_keys(text: &str) -> Vec<String> {
    if text.starts_with('(') {
        return Vec::new();
    }
    text.split(", ").map(str::trim).filter(|k| !k.is_empty()).map(str::to_owned).collect()
}

fn ctl_item(s: &State, row: ControlRow, selected: bool, view: usize, query: &str) -> Item {
    let (label, value, when, about) = control_row_view(row);
    let edit = s.menu.edit.filter(|_| s.menu.edit_on == Some(Entry::Ctl(row)));
    let current = control_current_idx(row);
    let shown = edit.unwrap_or(current);
    let n = control_choice_count(row);
    let option = |i: usize| control_choice_text(row, i);
    let mut chip = None;
    let mut facts = Vec::new();
    let mut note = None;
    let control = match row {
        ControlRow::Bind(i) => {
            let m = mnk::CONTROLS[i];
            let listening = selected && s.menu.rebind.is_some_and(|rb| rb.control_idx == i);
            if let Some(clash) = mnk::conflict_for(m.key) {
                chip = Some(("Conflict".to_owned(), ChipTone::Warn));
                note = Some((format!("Conflict: {clash}. Rebind one of them."), ChipTone::Warn));
            } else if view == SEARCH_PAGE {
                chip = Some((bind_group(m.key).to_owned(), ChipTone::Neutral));
            }
            if listening {
                note = Some(("Press any key or Mouse1-5 to bind it. Esc cancels, Delete clears, Home restores the default.".to_owned(), ChipTone::Warn));
            }
            facts = vec![("Current".to_owned(), mnk::format_binding(m.key)), ("Default".to_owned(), mnk::default_binding(m.key)), ("Group".to_owned(), bind_group(m.key).to_owned())];
            Control::Keys { keys: binding_keys(&value), listening }
        }
        ControlRow::ResetDefaults => Control::Button("Reset".to_owned()),
        _ => {
            facts = vec![("Current".to_owned(), value.clone()), ("Applies".to_owned(), if when == "now" { "At once".to_owned() } else { "At the next launch".to_owned() })];
            match control_kind(row) {
                Some(Kind::Toggle) => Control::Toggle(shown != 0),
                Some(Kind::Slider) => Control::Slider { steps: n, at: shown, text: option(shown.min(n.saturating_sub(1))) },
                _ => Control::Segmented { options: (0..n).map(option).collect(), selected: shown },
            }
        }
    };
    Item {
        id: id_of(&format!("{row:?}")),
        label: label.to_owned(),
        control,
        badge: match row {
            ControlRow::Bind(_) | ControlRow::ResetDefaults => None,
            _ => Some(if when == "now" { Badge::Live } else { Badge::NextLaunch }),
        },
        chip,
        about: about.to_owned(),
        facts,
        note,
        matched: (!query.is_empty()).then(|| match_range(label, query)).flatten(),
        locked: false,
    }
}

fn preset_item(s: &State, i: usize) -> Item {
    let preset = &PRESETS[i];
    let changes = preset_changes(s, preset);
    let facts = changes
        .iter()
        .take(5)
        .map(|(o, choice, was)| (s.opts[*o].def.label.to_owned(), format!("{was} → {}", s.opts[*o].def.choices[*choice].text)))
        .collect();
    let more = changes.len().saturating_sub(5);
    Item {
        id: id_of(&format!("preset:{}", preset.name)),
        label: preset.name.to_owned(),
        control: if changes.is_empty() { Control::Value("Already set".to_owned()) } else { Control::Button(format!("Apply {} changes", changes.len())) },
        badge: Some(Badge::Live),
        chip: None,
        about: preset.about.to_owned(),
        facts,
        note: (more > 0).then(|| (format!("and {more} more changes"), ChipTone::Neutral)),
        matched: None,
        locked: false,
    }
}

fn info_item(s: &State, i: usize) -> Item {
    let (_, label, control, about) = info_rows(s).swap_remove(i);
    Item { id: id_of(&format!("info:{label}")), label, control, badge: None, chip: None, about, facts: Vec::new(), note: None, matched: None, locked: false }
}

fn hints(s: &State, view: usize, list: &[Entry], cursor: usize) -> Vec<Hint> {
    let h = |k: &str, l: &str| (k.to_owned(), l.to_owned());
    if s.menu.rebind.is_some() {
        return vec![h("Key", "Bind it"), h("Esc", "Cancel"), h("Del", "Clear"), h("Home", "Default")];
    }
    if s.menu.search_focus {
        return vec![h("Type", "Filter"), h("↑↓", "Results"), h("Enter", "Done"), h("Esc", "Clear")];
    }
    if s.menu.edit.is_some() {
        return vec![h("←→", "Choose"), h("Enter", "Set"), h("Esc", "Cancel")];
    }
    let mut out = vec![h("↑↓", "Move")];
    match list.get(cursor) {
        Some(Entry::Header(_)) => out.push(h("Enter", "Open or fold")),
        Some(Entry::Preset(_)) => out.push(h("Enter", "Apply")),
        Some(Entry::Info(_)) | None => {}
        Some(_) => {
            out.push(h("←→", "Adjust"));
            out.push(h("Enter", "Select"));
        }
    }
    if view != SEARCH_PAGE && matches!(list.get(cursor), Some(Entry::Opt(_) | Entry::Ctl(_))) {
        out.push(h("Space", "Fold"));
    }
    out.push(h("Esc", "Back"));
    out.push(h("Tab", "Next page"));
    out.push(h("/", "Search"));
    out.push(h("PgUp", "Scroll"));
    out
}

pub(super) fn build(s: &State) -> Scene {
    let view = view_page(s);
    let list = entries(s, view);
    let cursor = super::view(s).2;
    let query = s.menu.search.trim().to_owned();
    s.menu.unfold.set(true);
    let full = entries(s, view);
    s.menu.unfold.set(false);
    let mut rows = Vec::with_capacity(list.len());
    for (i, e) in list.iter().enumerate() {
        let selected = i == cursor;
        rows.push(match *e {
            Entry::Header(name) => {
                let count = full.iter().skip_while(|x| **x != Entry::Header(name)).skip(1).take_while(|x| !matches!(x, Entry::Header(_))).count();
                GRow::Section { id: id_of(&format!("sec:{view}:{name}")), title: name.to_owned(), count, collapsed: view != SEARCH_PAGE && collapsed(s, view, name) }
            }
            Entry::Opt(o) => GRow::Item(opt_item(s, o, &query)),
            Entry::Ctl(row) => GRow::Item(ctl_item(s, row, selected, view, &query)),
            Entry::Preset(i) => GRow::Item(preset_item(s, i)),
            Entry::Info(i) => GRow::Item(info_item(s, i)),
        });
    }
    // A popup for the option being chosen from a list.
    let popup = match (s.menu.edit, list.get(cursor)) {
        (Some(e), Some(&Entry::Opt(o))) if s.menu.popup && kind_of(s.opts[o].def) == Kind::Choice && s.opts[o].def.target != Target::FirstPersonFov => {
            let def = s.opts[o].def;
            let indices = popup_indices(def);
            Some(Popup {
                title: def.label.to_owned(),
                options: indices.iter().map(|&i| s.opts[o].text(pick(i))).collect(),
                selected: indices.iter().position(|&i| i == e).unwrap_or(0),
            })
        }
        _ => None,
    };
    let live = overlay::perf::live();
    let stats = Stats { fps: live.fps, history: s.menu.history.iter().copied().collect(), vram: live.vram, ram: live.ram };
    let clashes = if view == KEYBINDS_PAGE { mnk::conflicts().len() } else { 0 };
    let subtitle = if view == SEARCH_PAGE {
        format!("{} results for \"{}\"", list.iter().filter(|e| !matches!(e, Entry::Header(_))).count(), query)
    } else {
        match clashes {
            0 => PAGE_ABOUT[view].to_owned(),
            1 => "1 key is bound to two actions at once; see the Conflict tag.".to_owned(),
            n => format!("{n} keys are bound to two actions at once; see the Conflict tags."),
        }
    };
    let selected = list.get(cursor).filter(|_| crate::settings::menu::entries::selectable(&list, cursor)).map(|_| cursor);
    Scene {
        pages: pages(),
        page: s.menu.page,
        title: if view == SEARCH_PAGE { "Search".to_owned() } else { PAGE_NAMES[view].to_owned() },
        subtitle,
        header: if view == PERF_PAGE { Header::Performance } else { Header::None },
        rows,
        selected,
        detail: view != INFO_PAGE,
        popup,
        hints: hints(s, view, &list, cursor),
        stats,
        search: Search { query: s.menu.search.clone(), focused: s.menu.search_focus, found: list.len() },
        toast: s.menu.toast.clone().map(|(seq, text, kind)| Toast { seq, text, kind }),
        empty: if query.is_empty() { "Nothing here.".to_owned() } else { format!("No settings match \"{query}\".") },
        listening: s.menu.rebind.is_some(),
    }
}

/// The toast's kind for a note's text.
pub(super) fn toast_kind(text: &str) -> larp_gpu::overlay::ui::ToastKind {
    use larp_gpu::overlay::ui::ToastKind;
    let t = text.to_lowercase();
    if t.contains("could not") || t.contains("conflict") || t.contains("fixed by") || t.contains("no hooks") || t.contains("inactive") {
        ToastKind::Warn
    } else if t.contains("applied") || t.contains("bound") || t.contains("reset") || t.contains("cleared") || t.contains("default") || t.contains("->") || t.contains("applies") {
        ToastKind::Ok
    } else {
        ToastKind::Info
    }
}

#[allow(unused)]
fn _entry_text_is_used(s: &State, e: Entry) -> (String, String) {
    entry_text(s, e)
}
