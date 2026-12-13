//! `LARP_AUTO_SAFE` (on unless `0`): after the card was lost (the host
//! device removed, a TDR), the next run starts with the riskiest options
//! held back, and says so in the log.
//!
//! When the host device is removed (`crate::host::fail`) a marker is left in
//! the pipeline cache's folder. The next run's start ([`start`]) reads and
//! removes it, so the run after that is as asked: the hold is for one run.
//! What is held back:
//! - DLSS frame generation, through `crate::fgguard`, which an automatic
//!   safe start turns on whatever `LARP_FG_SAFE_START` says;
//! - the settings in [`RISKY_SETTINGS`], which the settings layer asks
//!   [`demoted`] about (a run with [`active`] true shows them at their lowest
//!   level in the game; the saved choice is not changed).
//!
//! `LARP_AUTO_SAFE=0` writes and reads nothing.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// The marker's name, in the pipeline cache's folder.
const MARKER: &str = "device-removed.flag";

/// Settings (by their names in `larp_game::settings`) that are shown at their
/// lowest level for the run after the card was lost: ray-traced local
/// shadows and mirror quality, the two the reports of black blocks and
/// coloured outlines point at.
pub const RISKY_SETTINGS: [&str; 2] = ["rt_local_shadows", "mirror_quality"];

/// This run follows a run that lost the card.
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// Whether a switch's value turns the feature off.
fn off(value: Option<&str>) -> bool {
    matches!(value.map(|v| v.trim().to_ascii_lowercase()).as_deref(), Some("0" | "off" | "false" | "no"))
}

/// Whether automatic safe starts are on (the default).
pub(crate) fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !off(std::env::var("LARP_AUTO_SAFE").ok().as_deref()))
}

fn mark(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(MARKER), b"the host device was removed in the last run\n")
}

/// Whether the marker is in `dir`; it is removed either way.
fn take(dir: &Path) -> bool {
    std::fs::remove_file(dir.join(MARKER)).is_ok()
}

/// The host device was removed: marks the cache's folder.
pub(crate) fn removed() {
    if !enabled() {
        return;
    }
    let Some(dir) = crate::pipeline::cache_dir() else { return };
    match mark(dir) {
        Ok(()) => tracing::warn!(
            "auto safe start: the card was lost; the next run starts with frame generation, ray-traced local \
             shadows and mirror quality held back (LARP_AUTO_SAFE=0 turns this off)"
        ),
        Err(e) => tracing::warn!("auto safe start: could not leave the marker in {}: {e}", dir.display()),
    }
}

/// Called once at the start (`crate::dlssfg::prepare`): reads and removes a
/// marker an earlier run left.
pub(crate) fn start() {
    if !enabled() || ACTIVE.load(Relaxed) {
        return;
    }
    let Some(dir) = crate::pipeline::cache_dir() else { return };
    if take(dir) {
        ACTIVE.store(true, Relaxed);
        tracing::warn!(
            "auto safe start: the last run ended with the card lost; this run holds back frame generation and shows \
             ray-traced local shadows and mirror quality at their lowest level. Your saved settings are unchanged \
             and the next run is as asked (LARP_AUTO_SAFE=0 turns this off)"
        );
    }
}

/// This run follows a run that lost the card.
pub fn active() -> bool {
    ACTIVE.load(Relaxed)
}

/// Whether the settings layer should show `setting` at its lowest level in
/// this run.
pub fn demoted(setting: &str) -> bool {
    active() && RISKY_SETTINGS.contains(&setting)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_values() {
        assert!(off(Some("0")) && off(Some(" Off ")) && off(Some("FALSE")));
        assert!(!off(None) && !off(Some("1")) && !off(Some("")) && !off(Some("on")));
    }

    #[test]
    fn marker_is_read_once() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("larp-autosafe-{}", std::process::id()));
        assert!(!take(&dir));
        mark(&dir)?;
        assert!(take(&dir));
        assert!(!take(&dir));
        std::fs::remove_dir_all(&dir)
    }

    #[test]
    fn only_the_risky_settings_are_demoted() {
        assert!(!demoted("rt_local_shadows"), "not active yet");
        ACTIVE.store(true, Relaxed);
        assert!(demoted("rt_local_shadows") && demoted("mirror_quality"));
        assert!(!demoted("texture_quality"));
        ACTIVE.store(false, Relaxed);
    }
}
