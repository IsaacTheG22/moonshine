//! `LARP_FG_SAFE_START=1`: a safe way back after the card was lost while
//! DLSS frame generation was making frames.
//!
//! When the host device is removed (`crate::host::fail`) in a run that was
//! generating frames, a marker file is left in the pipeline cache's folder.
//! The next run that finds it, with the same switch on, starts with frame
//! generation held off ([`held`]; `crate::dlssfg` asks for none while it
//! holds) and removes the marker, so the run after that is as asked. What
//! the menu asked for is unchanged: the hold is for one run, and the menu's
//! status line says so. Without the switch nothing is written and nothing is
//! read: the default behaviour is the one there was.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// The environment variable name.
pub(crate) const SWITCH: &str = "LARP_FG_SAFE_START";

/// The marker's name, in the pipeline cache's folder.
const MARKER: &str = "fg-device-removed.flag";

/// Frame generation is held off for this run.
static HELD: AtomicBool = AtomicBool::new(false);

/// Whether a switch's value turns it on.
fn on(value: Option<&str>) -> bool {
    matches!(value.map(|v| v.trim().to_ascii_lowercase()).as_deref(), Some("1" | "on" | "true" | "yes"))
}

fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| on(std::env::var(SWITCH).ok().as_deref()) || crate::autosafe::enabled())
}

/// Leaves the marker in `dir`.
fn mark(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(MARKER), b"the host device was removed while frame generation ran\n")
}

/// Whether the marker is in `dir`; it is removed either way.
fn take(dir: &Path) -> bool {
    std::fs::remove_file(dir.join(MARKER)).is_ok()
}

/// The host device was removed: marks the cache's folder if frames were
/// being generated and the switch is on.
pub(crate) fn removed() {
    if !enabled() || crate::dlssfg::generated_each() == 0 {
        return;
    }
    let Some(dir) = crate::pipeline::cache_dir() else { return };
    match mark(dir) {
        Ok(()) => tracing::warn!("{SWITCH}: marked the run; the next one starts without frame generation"),
        Err(e) => tracing::warn!("{SWITCH}: could not leave the marker in {}: {e}", dir.display()),
    }
}

/// Called once at the start (`crate::dlssfg::prepare`): reads and removes a
/// marker an earlier run left.
pub(crate) fn start() {
    if !enabled() || HELD.load(Relaxed) {
        return;
    }
    let Some(dir) = crate::pipeline::cache_dir() else { return };
    if take(dir) {
        HELD.store(true, Relaxed);
        tracing::warn!(
            "{SWITCH}: the last run ended with the card lost while frames were generated; frame generation stays \
             off for this run"
        );
    }
}

/// Frame generation is held off for this run.
pub(crate) fn held() -> bool {
    HELD.load(Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_values() {
        assert!(on(Some("1")) && on(Some(" On ")) && on(Some("TRUE")));
        assert!(!on(None) && !on(Some("0")) && !on(Some("")) && !on(Some("off")));
    }

    #[test]
    fn marker_is_read_once() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("larp-fgguard-{}", std::process::id()));
        assert!(!take(&dir));
        mark(&dir)?;
        assert!(take(&dir));
        assert!(!take(&dir));
        std::fs::remove_dir_all(&dir)
    }
}
