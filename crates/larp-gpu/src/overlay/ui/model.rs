//! What the menu's logic hands the renderer: a [`Scene`], a description of
//! the whole window as it stands (pages, rows and their controls, the
//! detail of the selected row, hints, live figures), and nothing about how
//! it is drawn or animated. The renderer diffs one scene against the last
//! and animates what changed.

/// The vector icons of the sidebar and elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Display,
    Upscale,
    Light,
    World,
    Effects,
    Presets,
    Controller,
    Keyboard,
    Performance,
    Info,
    Search,
}

/// A sidebar entry.
#[derive(Debug, Clone, PartialEq)]
pub struct PageInfo {
    pub name: String,
    pub icon: Icon,
    /// The label of the group this entry starts, if it does.
    pub group: Option<String>,
}

/// When a change reaches the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Badge {
    Live,
    /// Live, by the title's frame reset.
    Reset,
    NextLaunch,
    Restart,
    /// Fixed by the environment.
    Fixed,
}

impl Badge {
    pub fn text(self) -> &'static str {
        match self {
            Badge::Live => "Live",
            Badge::Reset => "Live, resets frame",
            Badge::NextLaunch => "Next launch",
            Badge::Restart => "Restart required",
            Badge::Fixed => "Set by environment",
        }
    }
}

/// The colour of a chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipTone {
    Neutral,
    Warn,
    Ok,
}

/// The control a row has.
#[derive(Debug, Clone, PartialEq)]
pub enum Control {
    Toggle(bool),
    /// Two to four choices side by side.
    Segmented { options: Vec<String>, selected: usize },
    /// Steps along a track; `text` is what the value bubble says.
    Slider { steps: usize, at: usize, text: String },
    /// A list to pick from, opened as a popup: the value shown.
    Choice(String),
    /// Key caps of a binding; `listening` while it waits for a key.
    Keys { keys: Vec<String>, listening: bool },
    Button(String),
    /// A read-only value.
    Value(String),
}

/// One setting's row.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Stable across scenes (animation state is kept by it).
    pub id: u32,
    pub label: String,
    pub control: Control,
    pub badge: Option<Badge>,
    pub chip: Option<(String, ChipTone)>,
    /// What it does.
    pub about: String,
    /// `(name, value)` lines of the detail pane: current, default...
    pub facts: Vec<(String, String)>,
    /// A note under the facts (a warning, "This run: ...").
    pub note: Option<(String, ChipTone)>,
    /// Characters of the label matched by the search, to highlight.
    pub matched: Option<(usize, usize)>,
    /// Drawn dimmed and not changeable.
    pub locked: bool,
}

/// A row of the list.
#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    Section { id: u32, title: String, count: usize, collapsed: bool },
    Item(Item),
}

impl Row {
    pub fn id(&self) -> u32 {
        match self {
            Row::Section { id, .. } => *id,
            Row::Item(i) => i.id,
        }
    }
}

/// A list opened over the content to pick from.
#[derive(Debug, Clone, PartialEq)]
pub struct Popup {
    pub title: String,
    pub options: Vec<String>,
    pub selected: usize,
}

/// A line of the footer: a key and what it does.
pub type Hint = (String, String);

/// Live figures for the status strip and the Performance page.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stats {
    pub fps: Option<f32>,
    /// Shown frames a second, oldest first (up to about 90 samples).
    pub history: Vec<f32>,
    pub vram: Option<(u64, u64)>,
    pub ram: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Ok,
    Warn,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    /// A new number is a new toast.
    pub seq: u64,
    pub text: String,
    pub kind: ToastKind,
}

/// The search field.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Search {
    pub query: String,
    pub focused: bool,
    /// Matches, while a query is set.
    pub found: usize,
}

/// A drawing at the top of the list that is not a row (the Performance
/// page's live card).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Header {
    None,
    Performance,
}

/// The whole window.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub pages: Vec<PageInfo>,
    pub page: usize,
    pub title: String,
    pub subtitle: String,
    pub header: Header,
    pub rows: Vec<Row>,
    /// The selected row (an index into `rows`).
    pub selected: Option<usize>,
    /// Shown with the detail pane on the right.
    pub detail: bool,
    pub popup: Option<Popup>,
    pub hints: Vec<Hint>,
    pub stats: Stats,
    pub search: Search,
    pub toast: Option<Toast>,
    /// Shown when the page has no rows (an empty search).
    pub empty: String,
    /// Pulses the control of the selected row: it waits for input.
    pub listening: bool,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            pages: Vec::new(),
            page: 0,
            title: String::new(),
            subtitle: String::new(),
            header: Header::None,
            rows: Vec::new(),
            selected: None,
            detail: true,
            popup: None,
            hints: Vec::new(),
            stats: Stats::default(),
            search: Search::default(),
            toast: None,
            empty: String::new(),
            listening: false,
        }
    }
}

/// What the pointer is over; the menu's logic turns it into actions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    None,
    /// The panel, nothing in particular.
    Panel,
    Tab(usize),
    Search,
    Row(usize),
    Section(usize),
    Toggle(usize),
    Segment(usize, usize),
    /// A slider's step, by the pointer's place on the track.
    Slider(usize, usize),
    Choice(usize),
    Keys(usize),
    Button(usize),
    /// The scroll bar: the thumb (false: the track) and where along it, 0..1.
    Scrollbar { thumb: bool, at: f32 },
    PopupOption(usize),
    /// Outside an open popup.
    PopupAway,
    Close,
}
