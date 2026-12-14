//! The list each page shows: section headers and the rows under them, in
//! the order they are drawn (the cursor is an index into it), what kind of
//! control a row gets, and the search over every page.

use super::*;

/// One line of a page's list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Entry {
    /// A section's title; the rows below it up to the next header are its.
    Header(&'static str),
    /// An option of the settings file, by index into the state's.
    Opt(usize),
    /// A row of the Controller or Keyboard pages.
    Ctl(ControlRow),
    /// A preset, by index into [`PRESETS`].
    Preset(usize),
    /// A line of the Info page, by index into [`info_rows`].
    Info(usize),
}

/// The pseudo-page the search results are shown on.
pub(super) const SEARCH_PAGE: usize = PAGE_COUNT;

/// What control an option gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Toggle,
    /// Two to four choices (with the default) side by side.
    Segmented,
    Slider,
    /// A list in a popup.
    Choice,
}

/// The options the Performance page puts first, by key.
const PERF_KEYS: [&str; 9] = [
    "frame_rate",
    "sync_interval",
    "upscaler",
    "upscaler_mode",
    "frame_generation",
    "reflex",
    "texture_detail",
    "vrs_enabled",
    "ray_reconstruction",
];

fn plain_number(text: &str) -> bool {
    text.trim_end_matches(['%', 'x']).parse::<f32>().is_ok()
}

pub(super) fn kind_of(def: &larp_game::settings::Setting) -> Kind {
    if def.target == Target::FirstPersonFov {
        return Kind::Slider;
    }
    let n = def.choices.len();
    if n == 2 && def.choices.iter().any(|c| c.text == "on") && def.choices.iter().any(|c| c.text == "off") {
        return Kind::Toggle;
    }
    if n < 4 {
        return Kind::Segmented;
    }
    if def.choices.iter().all(|c| plain_number(c.text)) {
        return Kind::Slider;
    }
    Kind::Choice
}

/// What a toggle option reads as, for a pick.
pub(super) fn is_on(opt: &Opt, pick: Pick) -> bool {
    match pick {
        Some(i) => opt.def.choices[i].text == "on",
        None => {
            let text = opt.text(None);
            text == "on" || text.contains("(on)")
        }
    }
}

/// The pick that makes a toggle option `on`.
pub(super) fn toggle_pick(def: &larp_game::settings::Setting, on: bool) -> Pick {
    def.choices.iter().position(|c| c.text == if on { "on" } else { "off" })
}

/// The kind of control a row of the Controller or Keyboard page gets.
pub(super) fn control_kind(row: ControlRow) -> Option<Kind> {
    Some(match row {
        ControlRow::AimSensitivity | ControlRow::StickSensitivity | ControlRow::VehicleSensitivity | ControlRow::ZoomSensitivity => Kind::Slider,
        ControlRow::InvertY | ControlRow::KeyboardDriving | ControlRow::NativeActions | ControlRow::FollowLayout | ControlRow::WheelWeaponSwitch => Kind::Toggle,
        ControlRow::SprintMode | ControlRow::VehicleAutoCenter | ControlRow::PromptStyle => Kind::Segmented,
        ControlRow::Bind(_) | ControlRow::ResetDefaults => return None,
    })
}

fn opt_section(page: usize, key: &str) -> &'static str {
    match page {
        0 => match key {
            "resolution" | "display_mode" | "hdr" | "scaling_mode" | "gamma" => "Output",
            "frame_rate" | "desired_fps" | "sync_interval" => "Frame rate",
            "first_person" | "first_person_fov" => "Camera",
            "panel_scale" | "menu_scale" | "menu_animations" | "menu_opacity" => "Menus and overlays",
            "skip_intro" => "Startup",
            _ => "Engine",
        },
        1 => {
            if key.starts_with("upscaler") || key == "ray_reconstruction" {
                "Upscaler"
            } else if key.starts_with("frame_") || key == "reflex" {
                "Frame generation and latency"
            } else {
                "Image quality"
            }
        }
        2 => {
            if key.starts_with("rt_") {
                "Ray tracing"
            } else if key.contains("shadow") {
                "Shadows"
            } else if key.contains("reflection") || key.contains("mirror") || key.contains("water") {
                "Reflections and water"
            } else {
                "Lighting"
            }
        }
        3 => {
            if key.contains("crowd") || key.contains("traffic") || key.contains("population") || key.contains("ped") {
                "Population"
            } else if key.contains("lod") || key.contains("distance") || key.contains("draw") || key.contains("cull") || key.contains("texture") {
                "Detail and distance"
            } else {
                "World"
            }
        }
        _ => {
            if matches!(key, "depth_of_field" | "vignette" | "aim_vignette" | "dark_edges" | "heat_haze") || key.starts_with("motion_blur") || key.starts_with("lens_flares") {
                "Screen effects"
            } else {
                "Surfaces and particles"
            }
        }
    }
}

const SECTION_ORDER: [&[&str]; 5] = [
    &["Output", "Frame rate", "Camera", "Menus and overlays", "Startup", "Engine"],
    &["Upscaler", "Frame generation and latency", "Image quality"],
    &["Shadows", "Ray tracing", "Lighting", "Reflections and water"],
    &["Detail and distance", "Population", "World"],
    &["Screen effects", "Surfaces and particles"],
];

fn control_section(row: ControlRow) -> &'static str {
    match row {
        ControlRow::AimSensitivity | ControlRow::StickSensitivity | ControlRow::InvertY | ControlRow::ZoomSensitivity => "Aiming",
        ControlRow::SprintMode | ControlRow::NativeActions | ControlRow::WheelWeaponSwitch => "On foot",
        ControlRow::KeyboardDriving | ControlRow::VehicleAutoCenter | ControlRow::VehicleSensitivity => "Driving",
        ControlRow::PromptStyle | ControlRow::FollowLayout => "Interface",
        ControlRow::Bind(i) => bind_group(mnk::CONTROLS[i].key),
        ControlRow::ResetDefaults => "Maintenance",
    }
}

/// `rows` under headers, in the order `order` gives (the rest last), the
/// headers of collapsed sections without their rows.
fn grouped<T: Copy>(s: &State, page: usize, order: &[&str], rows: impl IntoIterator<Item = (&'static str, T)>, make: impl Fn(T) -> Entry) -> Vec<Entry> {
    let mut rows: Vec<_> = rows.into_iter().collect();
    rows.sort_by_key(|(name, _)| order.iter().position(|o| o == name).unwrap_or(order.len()));
    let mut out = Vec::new();
    let mut last = "";
    for (name, item) in rows {
        if name != last {
            out.push(Entry::Header(name));
            last = name;
        }
        if !collapsed(s, page, name) {
            out.push(make(item));
        }
    }
    out
}

pub(super) fn collapsed(s: &State, page: usize, name: &str) -> bool {
    if s.menu.unfold.get() {
        return false;
    }
    s.menu.collapsed.iter().any(|(p, n)| *p == page && *n == name)
}

/// The Info page's lines: section, label, what it shows, what it is.
pub(super) fn info_rows(s: &State) -> Vec<(&'static str, String, larp_gpu::overlay::ui::Control, String)> {
    use larp_gpu::overlay::ui::Control;
    let key = |k: &str| Control::Keys { keys: vec![k.to_owned()], listening: false };
    let keys = |ks: &[&str]| Control::Keys { keys: ks.iter().map(|k| (*k).to_owned()).collect(), listening: false };
    let file = |p: &std::path::Path| p.file_name().and_then(|n| n.to_str()).unwrap_or("settings.ini").to_owned();
    vec![
        ("About", "Moonshine".into(), Control::Value(format!("{} pre-release", env!("CARGO_PKG_VERSION"))), "A compatibility layer for the Xbox Series title on Windows with an NVIDIA RTX card. Settings here are saved to settings.ini and bindings.ini.".into()),
        ("Files", "Settings file".into(), Control::Value(file(&s.path)), s.path.display().to_string()),
        (
            "Files",
            "Bindings file".into(),
            Control::Value(mnk::bindings_path().map_or("inactive".to_owned(), |p| file(&p))),
            mnk::bindings_path().map_or("Mouse & Keyboard is disabled (LARP_MNK=0, Enabled=0, or an invalid bindings.ini).".to_owned(), |p| p.display().to_string()),
        ),
        ("Hotkeys", "Open or close this menu".into(), key("F10"), "Works over the game at any time.".into()),
        ("Hotkeys", "Performance overlay".into(), key("F9"), "Frame rate, frame times and memory. Its size is set under Display.".into()),
        ("Hotkeys", "First-person view".into(), key("F7"), "Switches the first-person camera even with the menu closed.".into()),
        ("Hotkeys", "On-foot keys".into(), key("F5"), "Turns the keyboard on-foot and driving keys on or off.".into()),
        ("Hotkeys", "Mouse cursor".into(), key("F6"), "Shows or hides the cursor over the game.".into()),
        ("Hotkeys", "Vehicle auto-center".into(), key("F8"), "Cycles off, auto and on while driving.".into()),
        ("Hotkeys", "Mouse sensitivity".into(), keys(&["[", "]"]), "Lowers and raises the aim sensitivity.".into()),
        ("In this menu", "Search".into(), keys(&["/"]), "Type to filter every setting on every page. Esc clears the search.".into()),
        ("In this menu", "Scroll".into(), keys(&["PgUp", "PgDn"]), "Home and End jump to the ends of the list; the mouse wheel and the scroll bar work too.".into()),
        ("In this menu", "Pages".into(), keys(&["Tab", "LB", "RB"]), "Move between the pages of the sidebar.".into()),
    ]
}

/// The options of the Performance page's live section.
pub(super) fn perf_opts(s: &State) -> Vec<usize> {
    PERF_KEYS.iter().filter_map(|k| s.opts.iter().position(|o| o.def.key == *k && !o.def.at_launch() && !o.def.ini_only())).collect()
}

/// The list of `page` ([`SEARCH_PAGE`] for the search results).
pub(super) fn entries(s: &State, page: usize) -> Vec<Entry> {
    match page {
        0..=4 => {
            let rows = on_page(s, page).into_iter().map(|o| (opt_section(page, s.opts[o].def.key), o));
            grouped(s, page, SECTION_ORDER[page], rows, Entry::Opt)
        }
        PRESETS_PAGE => {
            let mut out = vec![Entry::Header("Ready-made setups")];
            if !collapsed(s, page, "Ready-made setups") {
                out.extend((0..PRESETS.len()).map(Entry::Preset));
            }
            out
        }
        CONTROLS_PAGE => {
            let rows = control_rows(page).into_iter().map(|r| (control_section(r), r));
            grouped(s, page, &["Aiming", "On foot", "Driving", "Interface"], rows, Entry::Ctl)
        }
        KEYBINDS_PAGE => {
            let order: Vec<&str> = BIND_GROUPS.iter().map(|g| g.0).chain(["Other", "Maintenance"]).collect();
            let rows = control_rows(page).into_iter().map(|r| (control_section(r), r));
            grouped(s, page, &order, rows, Entry::Ctl)
        }
        PERF_PAGE => {
            let mut out = vec![Entry::Header("Live tuning")];
            if !collapsed(s, page, "Live tuning") {
                out.extend(perf_opts(s).into_iter().map(Entry::Opt));
            }
            out.push(Entry::Header("Presets"));
            if !collapsed(s, page, "Presets") {
                out.extend((0..PRESETS.len()).map(Entry::Preset));
            }
            out
        }
        INFO_PAGE => {
            let rows = info_rows(s).into_iter().enumerate().map(|(i, r)| (r.0, i));
            grouped(s, page, &["About", "Files", "Hotkeys", "In this menu"], rows, Entry::Info)
        }
        _ => search_entries(s),
    }
}

/// The text of an entry the search looks in: its label and what it says.
pub(super) fn entry_text(s: &State, e: Entry) -> (String, String) {
    match e {
        Entry::Header(name) => (name.to_owned(), String::new()),
        Entry::Opt(o) => (s.opts[o].def.label.to_owned(), format!("{} {}", s.opts[o].def.about, s.opts[o].def.key)),
        Entry::Ctl(row) => {
            let (label, _, _, about) = control_row_view(row);
            (label.to_owned(), about.to_owned())
        }
        Entry::Preset(i) => (PRESETS[i].name.to_owned(), PRESETS[i].about.to_owned()),
        Entry::Info(i) => {
            let r = &info_rows(s)[i];
            (r.1.clone(), r.3.clone())
        }
    }
}

/// How well `query` matches an entry: 0 the label has the whole query, 1 has
/// every word, 2 the words are in the label and what it says; none otherwise.
pub(super) fn score(label: &str, about: &str, section: &str, query: &str) -> Option<u8> {
    let (label, about, section, query) = (label.to_lowercase(), about.to_lowercase(), section.to_lowercase(), query.to_lowercase());
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    if label.contains(query.trim()) {
        return Some(0);
    }
    if words.iter().all(|w| label.contains(w)) {
        return Some(1);
    }
    words.iter().all(|w| label.contains(w) || about.contains(w) || section.contains(w)).then_some(2)
}

/// Where the first word of `query` is in `label`, in characters.
pub(super) fn match_range(label: &str, query: &str) -> Option<(usize, usize)> {
    let (l, q) = (label.to_lowercase(), query.to_lowercase());
    let word = q.split_whitespace().next()?;
    let at = l.find(word)?;
    let from = l[..at].chars().count();
    Some((from, from + word.chars().count()))
}

/// Every setting on every page that the search finds, a header for each page
/// it is from, the best matches first within a page.
pub(super) fn search_entries(s: &State) -> Vec<Entry> {
    let query = s.menu.search.trim();
    let mut out = Vec::new();
    for page in 0..PAGE_COUNT {
        if page == INFO_PAGE || page == PERF_PAGE {
            continue;
        }
        let list: Vec<Entry> = match page {
            0..=4 | PRESETS_PAGE => {
                if page == PRESETS_PAGE {
                    (0..PRESETS.len()).map(Entry::Preset).collect()
                } else {
                    on_page(s, page).into_iter().map(Entry::Opt).collect()
                }
            }
            _ => control_rows(page).into_iter().map(Entry::Ctl).collect(),
        };
        let mut found: Vec<(u8, Entry)> = list
            .into_iter()
            .filter_map(|e| {
                let (label, about) = entry_text(s, e);
                score(&label, &about, PAGE_NAMES[page], query).map(|sc| (sc, e))
            })
            .collect();
        found.sort_by_key(|(sc, _)| *sc);
        if !found.is_empty() {
            out.push(Entry::Header(PAGE_NAMES[page]));
            out.extend(found.into_iter().map(|(_, e)| e));
        }
        if out.len() > 80 {
            break;
        }
    }
    out
}

/// Whether the cursor may rest on entry `i`: a header only when its section
/// is folded away (so it can be opened again), never over rows.
pub(super) fn selectable(list: &[Entry], i: usize) -> bool {
    match list.get(i) {
        Some(Entry::Header(_)) => list.get(i + 1).is_none_or(|n| matches!(n, Entry::Header(_))),
        Some(_) => true,
        None => false,
    }
}

/// The next selectable entry from `from` going `dir` (1 or -1), wrapping.
pub(super) fn step_cursor(list: &[Entry], from: usize, dir: i32) -> usize {
    let n = list.len();
    if n == 0 {
        return 0;
    }
    let mut at = from;
    for _ in 0..n {
        at = (at as i32 + dir).rem_euclid(n as i32) as usize;
        if selectable(list, at) {
            return at;
        }
    }
    from
}

/// The title of the section entry `i` is in.
pub(super) fn section_of(list: &[Entry], i: usize) -> Option<&'static str> {
    list[..=i.min(list.len().saturating_sub(1))].iter().rev().find_map(|e| if let Entry::Header(n) = e { Some(*n) } else { None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_rank_the_label_first_then_the_words_then_the_text() {
        assert_eq!(score("Sun shadow quality", "Quality of the sun's shadows.", "Light", "shadow"), Some(0));
        assert_eq!(score("Sun shadow quality", "", "Light", "quality sun"), Some(1));
        assert_eq!(score("Mirror quality", "Quality of mirror reflections.", "Light", "reflections"), Some(2));
        assert_eq!(score("Mirror quality", "Quality of mirror reflections.", "Light", "quality light"), Some(2));
        assert_eq!(score("Mirror quality", "Quality of mirror reflections.", "Light", "zebra"), None);
        assert_eq!(score("a", "b", "c", "   "), None);
        assert_eq!(score("Horn", "", "Vehicle", "HORN"), Some(0));
    }

    #[test]
    fn the_match_range_marks_the_first_word_in_characters() {
        assert_eq!(match_range("Sun shadow quality", "shadow"), Some((4, 10)));
        assert_eq!(match_range("Sun shadow quality", "QUAL sun"), Some((11, 15)));
        assert_eq!(match_range("Sun", "moon"), None);
    }

    #[test]
    fn the_cursor_skips_headers_over_rows_and_rests_on_folded_ones() {
        let list = [Entry::Header("A"), Entry::Preset(0), Entry::Preset(1), Entry::Header("B"), Entry::Header("C"), Entry::Preset(2)];
        assert!(!selectable(&list, 0));
        assert!(selectable(&list, 1));
        assert!(selectable(&list, 3), "B is folded: nothing under it");
        assert!(!selectable(&list, 4));
        assert_eq!(step_cursor(&list, 1, 1), 2);
        assert_eq!(step_cursor(&list, 2, 1), 3);
        assert_eq!(step_cursor(&list, 3, 1), 5);
        assert_eq!(step_cursor(&list, 5, 1), 1, "it wraps");
        assert_eq!(step_cursor(&list, 1, -1), 5);
        assert_eq!(section_of(&list, 2), Some("A"));
        assert_eq!(section_of(&list, 5), Some("C"));
        assert_eq!(step_cursor(&[], 0, 1), 0);
    }

    #[test]
    fn kinds_follow_the_choices() {
        let find = |k: &str| larp_game::settings::SETTINGS.iter().find(|d| d.key == k).unwrap();
        assert_eq!(kind_of(find("first_person_fov")), Kind::Slider);
        assert_eq!(kind_of(find("menu_animations")), Kind::Toggle);
        assert_eq!(kind_of(find("skip_intro")), Kind::Toggle);
        assert_eq!(kind_of(find("menu_scale")), Kind::Slider);
        assert_eq!(kind_of(find("frame_rate")), Kind::Slider);
        assert_eq!(kind_of(find("reflection_quality")), Kind::Choice);
        for d in larp_game::settings::SETTINGS.iter().filter(|d| !d.at_launch() && !d.ini_only()) {
            // Every option has a control, and toggles can be made on and off.
            if kind_of(d) == Kind::Toggle {
                assert!(toggle_pick(d, true).is_some() && toggle_pick(d, false).is_some(), "{}", d.key);
            }
        }
    }
}
