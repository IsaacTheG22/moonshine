//! System: checks of the PC that the usual crashes and slowdowns come from
//! (pagefile, NVIDIA shader heap profile, GPU choice, hardware scheduling,
//! driver, game files, remappers and overlays, RAM and disk), each with its
//! fix where one can be applied from here, and the import of saves from a
//! LarpCity install.
//!
//! The graphics preset by VRAM is decided here ([`recommended_preset`]) but
//! applied by the frontend, which owns the launcher config and settings.ini.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::config::Config;

pub(crate) mod shaders;
mod sources;
pub(crate) use crate::platform::checks::*;
pub(crate) use shaders::{
    audit_shader_replace, release_shader_name, resolve_shader_replace_dir,
};
pub(crate) use sources::{SaveSource, find_saves};
include!(concat!(env!("OUT_DIR"), "/shipped_shaders.rs"));

pub(crate) const SHADOW_OD: &str = "nvidia-od/191ecaed66eea3b1.compute.dxil";

// The published v0.7.2 pack is unchanged in v0.7.3. Pin one digest over
// the sorted release manifest (name, NUL, binary SHA-256), including the
// guarded variant. Regenerate with bundled_shader_fingerprint when shipping
// changed replacements. Launcher-only builds never read Cargo's DXC outputs.
const SHADER_PACK_SHA256: &str = "0fa6e8f72eff21e413135767c7817a0e5c7a4218c5299b8c17e45dd4eca0fbd5";

fn shader_fingerprint(dir: &Path, names: &[&str]) -> Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;

    let mut pack = Sha256::new();
    for &name in names {
        let mut file = fs::File::open(dir.join(name)).with_context(|| format!("Missing {name}"))?;
        let len = file.metadata()?.len();
        anyhow::ensure!((1..=16 * 1024 * 1024).contains(&len), "Invalid size for {name}");
        let mut digest = Sha256::new();
        let read = std::io::copy(&mut file.by_ref().take(len + 1), &mut digest)?;
        anyhow::ensure!(read == len, "Incomplete read of {name}");
        pack.update(name.as_bytes());
        pack.update([0]);
        pack.update(digest.finalize());
    }
    Ok(format!("{:x}", pack.finalize()))
}

fn bundled_fingerprint(dir: &Path) -> Result<String> {
    let mut names = RELEASE_SHADERS.to_vec();
    names.push(SHADOW_OD);
    names.sort_unstable();
    shader_fingerprint(dir, &names)
}

// The v0.7.1 updater copied the new DXIL but skipped these declarations.
// Keep this migration limited to the files that updater could have missed.
macro_rules! promoted_sidecars {
    (@file $name:expr) => {
        ($name, include_bytes!(concat!("../../../shaders/replace/", $name)))
    };
    ($($stem:literal),+ $(,)?) => {
        &[$(
            promoted_sidecars!(@file concat!($stem, ".cbvs")),
            promoted_sidecars!(@file concat!($stem, ".srvs")),
            promoted_sidecars!(@file concat!($stem, ".tsrvs")),
            promoted_sidecars!(@file concat!($stem, ".tuavs")),
        )+]
    };
}

const PROMOTED_SIDECARS: &[(&str, &[u8])] = promoted_sidecars!(
    "2dc364df5d3278b8.compute",
    "34fb51b8a0312e82.compute",
    "940c2635dc1312f4.compute",
    "f0c91b4d2578f5bf.compute",
);

fn unlinked_metadata(path: &Path) -> Option<fs::Metadata> {
    let meta = fs::symlink_metadata(path).ok()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return None; // Includes directory junctions.
        }
    }
    (!meta.is_symlink()).then_some(meta)
}

fn restore_promoted_sidecars(dir: &Path) {
    use std::io::{ErrorKind, Write};

    if !unlinked_metadata(dir).is_some_and(|m| m.is_dir()) {
        return;
    }
    for &(name, bytes) in PROMOTED_SIDECARS {
        let dest = dir.join(name);
        if RELEASE_SHADERS.binary_search(&name).is_err()
            || !fs::symlink_metadata(&dest).is_err_and(|e| e.kind() == ErrorKind::NotFound)
            || !unlinked_metadata(&dest.with_extension("dxil")).is_some_and(|m| m.is_file())
        {
            continue;
        }
        // Publish complete bytes only, without replacing a concurrently created
        // file or link. The normal audit below reports any remaining omissions.
        if let Ok(mut file) = tempfile::NamedTempFile::new_in(dir)
            && file.write_all(bytes).is_ok()
        {
            let _ = file.persist_noclobber(dest);
        }
    }
}

pub(crate) fn repair_bundled_promoted_sidecars(config: &Config, root: &Path) {
    let bundled = root.join("shader-replace");
    if config.paths.shader_replace.as_os_str().is_empty() || config.paths.shader_replace == bundled {
        restore_promoted_sidecars(&bundled);
    }
}

// Keep the existing foreign-file cleanup separate. Damaged shipped files
// need to be restored, never offered to the user as safe to delete.
pub(crate) fn check_shader_replace(config: &Config, root: &Path) -> Check {
    if !config.paths.shader_replace.as_os_str().is_empty() {
        return shaders::check_shader_replace(config, root);
    }
    let dir = root.join("shader-replace");
    restore_promoted_sidecars(&dir);
    let mut check = shaders::check_shader_replace(config, root);
    if !dir.is_dir() || check.fix.is_some() || dir.join(".vodka-build").is_dir() {
        return check;
    }
    if check.status != Status::Ok {
        // Distinguish a missing pair from an orphaned declaration.
        if let Some(name) = RELEASE_SHADERS.iter().find(|name| {
            !name.ends_with(".dxil") && dir.join(name).is_file() && !dir.join(name).with_extension("dxil").is_file()
        }) {
            check.detail.push_str(&format!(" Orphaned sidecar {name}."));
        }
        return check;
    }
    let issue = match bundled_fingerprint(&dir) {
        Ok(hash) if hash == SHADER_PACK_SHA256 => {
            if let Some(retired) = SHIPPED_SHADERS.iter().find(|name| {
                RELEASE_SHADERS.binary_search(name).is_err() && dir.join(name).is_file()
            }) {
                check.status = Status::Warn;
                check.detail = format!("Retired shader file {retired} found. Restore shader-replace from the matching release.");
            }
            return check;
        }
        Ok(_) => "One or more files differ from the bundled shader pack.".to_owned(),
        Err(error) => format!("Cannot verify the bundled shader pack ({error})."),
    };
    check.status = Status::Bad;
    check.fix = None;
    check.detail = format!("{issue} Restore the entire shader-replace folder from the matching release.");
    check
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Ok,
    Warn,
    Bad,
    Info,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub id: &'static str,
    pub title: &'static str,
    pub status: Status,
    pub detail: String,
    /// Label of the button that fixes it, when it can be fixed from here.
    pub fix: Option<&'static str>,
    /// The fix asks for administrator rights (one UAC prompt).
    pub admin: bool,
    /// The fix takes effect after a restart of Windows.
    pub reboot: bool,
}

impl Check {
    pub(crate) fn new(
        id: &'static str,
        title: &'static str,
        status: Status,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            id,
            title,
            status,
            detail: detail.into(),
            fix: None,
            admin: false,
            reboot: false,
        }
    }
    pub(crate) fn fix(mut self, label: &'static str, admin: bool, reboot: bool) -> Self {
        if self.status != Status::Ok {
            self.fix = Some(label);
            self.admin = admin;
            self.reboot = reboot;
        }
        self
    }
}

/// Recommended console profile and texture detail for a card with
/// `vram_gb` GB: Series S up to 10 GB, textures two levels down up to 6 GB
/// (suggested, never forced: the Setup tab applies it on request).
pub fn recommended_preset(vram_gb: f64) -> Option<(&'static str, &'static str)> {
    if vram_gb <= 0.0 {
        None
    } else if vram_gb < 7.0 {
        Some(("series-s", "2 levels down"))
    } else if vram_gb < 11.0 {
        Some(("series-s", "default"))
    } else {
        None
    }
}

#[derive(Debug, Default)]
pub(crate) struct Facts {
    #[cfg(windows)]
    pub(crate) gpu: String,
    #[cfg(windows)]
    pub(crate) vendor: u32,
    pub(crate) vram_gb: f64,
    /// NVIDIA's driver version (e.g. 572.16), from the user-mode driver version.
    #[cfg(windows)]
    pub(crate) nvidia_driver: Option<(u32, u32)>,
    /// Hardware (non-software) adapters.
    #[cfg(windows)]
    pub(crate) adapters: usize,
    #[cfg(windows)]
    pub(crate) ram_gb: f64,
}

pub(crate) fn check_preset(facts: &Facts, console: &str, texture: &str) -> Option<Check> {
    let (want_console, want_texture) = recommended_preset(facts.vram_gb)?;
    let title = "Settings for your VRAM";
    let ok = console == want_console && (want_texture == "default" || texture == want_texture);
    let wanted = if want_texture == "default" {
        "Series S".to_owned()
    } else {
        "Series S and Texture Detail −2 levels (fixes textures staying black or blurry on 6 GB cards)".to_owned()
    };
    Some(if ok {
        Check::new("preset", title, Status::Ok, format!("Matches the recommendation for {:.0} GB: {wanted}.", facts.vram_gb))
    } else {
        Check::new("preset", title, Status::Warn, format!("Recommended for {:.0} GB: {wanted}.", facts.vram_gb))
            .fix("Apply recommended", false, false)
    })
}

fn check_nvprofile(facts: &Facts, exe: &Path, root: &Path) -> Option<Check> {
    if facts.vendor != 0x10de || !exe.is_file() {
        return None;
    }
    let title = "NVIDIA shader cache profile";
    let code = command(exe).current_dir(root).arg("nvprofile").status().ok()?.code();
    Some(match code {
        Some(0) => Check::new("nvprofile", title, Status::Ok, "The driver's shader heap is raised for moonshine.exe (fewer 0x887A0005 device resets)."),
        Some(2) => Check::new("nvprofile", title, Status::Warn, "The driver's shader heap is at its default 512 MB: 8 GB cards can hit 0x887A0005 device resets.")
            .fix("Apply NVIDIA profile", true, false),
        _ => Check::new("nvprofile", title, Status::Info, "Could not be checked."),
    })
}

// Registry value names are full executable paths. Let Windows match them
// case-insensitively without a round trip through the console code page.
#[cfg(windows)]
fn gpu_pref_value(exe: &Path) -> Result<String> {
    use windows::Win32::{
        Foundation::ERROR_FILE_NOT_FOUND,
        System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW},
    };
    use windows::core::HSTRING;

    let key = HSTRING::from(GPU_PREFS_SUBKEY);
    let name = HSTRING::from(exe.as_os_str());
    let mut size = 0u32;
    // SAFETY: both names are NUL-terminated. No data buffer on the size query.
    let status = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &key, &name, RRF_RT_REG_SZ, None, None, Some(&mut size))
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(String::new());
    }
    status.ok()?;
    // Allow room for Windows to terminate a stored string missing its final NUL.
    let mut data = vec![0u16; (size as usize).div_ceil(2) + 1];
    size = u32::try_from(std::mem::size_of_val(data.as_slice()))?;
    // SAFETY: size is the writable byte capacity of the UTF-16 buffer.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            &name,
            RRF_RT_REG_SZ,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .ok()?;
    }
    data.truncate(size as usize / 2);
    Ok(String::from_utf16(&data)?.trim_end_matches('\0').to_owned())
}

#[cfg(not(windows))]
fn gpu_pref_value(_exe: &Path) -> Result<String> {
    bail!("GPU preferences are a Windows setting.")
}

fn gpu_preference(field: &str) -> Option<&str> {
    let (key, value) = field.split_once('=')?;
    key.trim().eq_ignore_ascii_case("GpuPreference").then(|| value.trim())
}

// The same REG_SZ can contain other graphics settings for this executable.
#[cfg(any(windows, test))]
fn high_performance_value(current: &str) -> String {
    let mut value = String::from("GpuPreference=2;");
    for field in current.split(';') {
        if !field.trim().is_empty() && gpu_preference(field).is_none() {
            value.push_str(field);
            value.push(';');
        }
    }
    value
}

#[cfg(windows)]
fn set_gpu_pref_high(exe: &Path) -> Result<()> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    use windows::core::HSTRING;

    let value = high_performance_value(&gpu_pref_value(exe)?);
    let data: Vec<u16> = value.encode_utf16().chain([0]).collect();
    let size = u32::try_from(std::mem::size_of_val(data.as_slice()))?;
    // SAFETY: names and REG_SZ are NUL-terminated, and size includes the terminator.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(GPU_PREFS_SUBKEY),
            &HSTRING::from(exe.as_os_str()),
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            size,
        )
        .ok()?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn set_gpu_pref_high(_exe: &Path) -> Result<()> {
    bail!("GPU preferences are a Windows setting.")
}

fn check_gpu_preference(facts: &Facts, exe: &Path) -> Option<Check> {
    if facts.adapters < 2 || !exe.is_file() {
        return None;
    }
    Some(gpu_pref_check(gpu_pref_value(exe).as_deref().ok()))
}

fn gpu_pref_check(value: Option<&str>) -> Check {
    let title = "GPU used by moonshine.exe";
    let Some(value) = value else {
        return Check::new("gpupref", title, Status::Info, "Could not be checked.");
    };
    if value.split(';').find_map(gpu_preference) == Some("2") {
        Check::new("gpupref", title, Status::Ok, "Set to High performance.")
    } else {
        Check::new(
            "gpupref",
            title,
            Status::Warn,
            "This PC has more than one GPU. Windows may run the game on the integrated one (very slow, or 0xC0000409 crashes).",
        )
        .fix("Use High performance GPU", false, false)
    }
}

/// Files of the game dump whose absence the title asserts on.
const GAME_FILES: &[(&str, &str)] = &[
    (
        "appdata0.rpf",
        "appdata0.rpf next to game_scarlett_master.exe",
    ),
    (
        "data/ttdb/graphics/ttdb_graphics.ttpf",
        "data/ttdb/graphics/ttdb_graphics.ttpf",
    ),
];

pub(crate) fn check_game_files(game_dir: &Path) -> Check {
    use crate::config::GAME_EXE;

    let title = "Game files";
    if game_dir.as_os_str().is_empty() {
        return Check::new(
            "gamefiles",
            title,
            Status::Info,
            "Choose the game folder in Settings → Folders first.",
        );
    }
    check_game_executable(&game_dir.join(GAME_EXE))
}

pub(crate) fn check_game_executable(exe: &Path) -> Check {
    use std::io::Read;
    let game_dir = exe.parent().unwrap_or(Path::new(""));
    let title = "Game files";
    let name = exe.file_name().unwrap_or_default().to_string_lossy();
    // Basic DOS header sanity check only. It does not identify supported builds.
    let mut header = [0; 64];
    if fs::File::open(exe)
        .and_then(|mut f| f.read_exact(&mut header))
        .is_err()
        || !header.starts_with(b"MZ")
    {
        return Check::new(
            "gamefiles",
            title,
            Status::Bad,
            format!(
                "Could not read a valid header from {name}. Check the game folder and verify the executable."
            ),
        );
    }
    let missing: Vec<&str> = GAME_FILES.iter().filter(|(p, _)| !game_dir.join(p).is_file()).map(|(_, l)| *l).collect();
    if missing.is_empty() {
        Check::new("gamefiles", title, Status::Ok, "The files the game checks at start are there.")
    } else {
        Check::new("gamefiles", title, Status::Bad, format!("Missing: {}. Re-copy your game dump.", missing.join(", ")))
    }
}

/// Summary of files inside `shader-replace/` compared against Moonshine's own shipped list.
#[derive(Debug, Default)]
pub struct ShaderPackAudit {
    pub moonshine_files: usize,
    release_files: usize,
    /// Shader files and pack markers that are not Moonshine's (see [`release_shader_name`]).
    pub foreign_files: Vec<PathBuf>,
    pub foreign_dxil: usize,
    pub has_victory_marker: bool,
    pub is_source_tree: bool,
}

/// Resolves the active `shader-replace` directory the same way `process.rs` does.
pub fn resolve_shader_replace_dir(config: &Config, root: &Path) -> Option<PathBuf> {
    if !config.paths.shader_replace.as_os_str().is_empty() {
        return config.paths.shader_replace.is_dir().then(|| config.paths.shader_replace.clone());
    }
    let source_shaders = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shaders/replace");
    [root.join("shader-replace"), source_shaders]
        .into_iter()
        .find(|p| p.is_dir())
}

/// Match the shader filenames packaged by scripts/build-release.ps1.
pub(crate) fn release_shader_name(name: &str) -> bool {
    let mut parts = name.split('.');
    let hash = parts.next().unwrap_or_default();
    hash.len() == 16
        && hash.bytes().all(|b| b.is_ascii_hexdigit())
        && matches!(parts.next(), Some("compute" | "pixel" | "vertex" | "mesh"))
        && matches!(parts.next(), Some("dxil" | "views" | "interface"))
        && parts.next().is_none()
}

/// Audits `dir` for foreign shader-pack files (e.g. Victory/ReVictory or LarpCity packs
/// mixed into Moonshine's `shader-replace/`).
pub fn audit_shader_replace(dir: &Path) -> ShaderPackAudit {
    let mut audit = ShaderPackAudit::default();
    let Ok(entries) = fs::read_dir(dir) else {
        return audit;
    };
    let files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    // Dev checkouts pointing directly at `shaders/replace` contain `.hlsl` sources.
    if files.iter().any(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("hlsl"))) {
        audit.is_source_tree = true;
        audit.moonshine_files = files.len();
        return audit;
    }
    for path in files {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if SHIPPED_SHADERS.binary_search(&lower.as_str()).is_ok() {
            audit.moonshine_files += 1;
            if RELEASE_SHADERS.binary_search(&name).is_ok() {
                audit.release_files += 1;
            }
        } else if lower == ".shader-pack-version" || release_shader_name(&lower) {
            if lower == ".shader-pack-version" {
                audit.has_victory_marker = true;
            }
            if lower.ends_with(".dxil") {
                audit.foreign_dxil += 1;
            }
            audit.foreign_files.push(path);
        }
    }
    audit.foreign_files.sort();
    audit
}

fn check_shader_replace(config: &Config, root: &Path) -> Check {
    let title = "Shader replacements";
    let Some(dir) = resolve_shader_replace_dir(config, root) else {
        return Check::new(
            "shaders",
            title,
            Status::Bad,
            "Missing shader-replace folder next to moonshine.exe. Extract the full moonshine-win64.zip archive (including shader-replace) into one folder.",
        );
    };
    let audit = audit_shader_replace(&dir);
    if !audit.foreign_files.is_empty() {
        let n = audit.foreign_files.len();
        let detail = if audit.has_victory_marker {
            format!(
                "Found {n} foreign file(s) in shader-replace (Victory / ReVictory shader pack detected via .shader-pack-version). Foreign shader packs use a different layout and cause missing pipelines / a black 3D world."
            )
        } else if audit.foreign_dxil > 0 {
            format!(
                "Found {n} unrecognized file(s) in shader-replace ({} foreign .dxil). Mixing shader packs from other forks (Victory, LarpCity, etc.) causes missing pipelines and a black 3D world.",
                audit.foreign_dxil
            )
        } else {
            format!(
                "Found {n} unrecognized extra file(s) in shader-replace. Clean them so only Moonshine's shipped shaders remain."
            )
        };
        let status = if audit.has_victory_marker || audit.foreign_dxil > 0 {
            Status::Bad
        } else {
            Status::Warn
        };
        return Check::new("shaders", title, status, detail).fix("Remove foreign shaders", false, false);
    }
    if audit.moonshine_files == 0 && !audit.is_source_tree {
        return Check::new(
            "shaders",
            title,
            Status::Bad,
            "The shader-replace folder has no Moonshine shader files. Re-extract shader-replace from moonshine-win64.zip.",
        );
    }
    if config.paths.shader_replace.as_os_str().is_empty() && !audit.is_source_tree
        && audit.release_files < RELEASE_SHADERS.len()
    {
        let missing = RELEASE_SHADERS.len() - audit.release_files;
        return Check::new(
            "shaders",
            title,
            Status::Warn,
            format!("Incomplete bundled shader pack ({missing} missing). Restore shader-replace from the matching Moonshine release."),
        );
    }
    Check::new(
        "shaders",
        title,
        Status::Ok,
        format!("Clean ({} Moonshine shader files, no foreign shader packs).", audit.moonshine_files),
    )
}

/// Programs that remap controllers (and can swap or double buttons) and
/// overlays that hook the game's presentation.
const REMAPPERS: &[(&str, &str)] = &[
    ("ds4windows.exe", "DS4Windows"),
    ("dsx.exe", "DSX"),
    ("rewasd.exe", "reWASD"),
    ("rewasdengine.exe", "reWASD"),
    ("x360ce.exe", "x360ce"),
    ("joytokey.exe", "JoyToKey"),
    ("antimicrox.exe", "AntiMicroX"),
];
const OVERLAYS: &[(&str, &str)] = &[("rtss.exe", "RivaTuner Statistics Server"), ("msiafterburner.exe", "MSI Afterburner")];

fn running(list: &[(&str, &'static str)], procs: &[String]) -> Vec<&'static str> {
    let mut found: Vec<&'static str> = list.iter().filter(|(exe, _)| procs.iter().any(|p| p == exe)).map(|(_, n)| *n).collect();
    found.dedup();
    found
}

fn check_controllers(procs: &[String]) -> Check {
    let title = "Controller remappers";
    let found = running(REMAPPERS, procs);
    if found.is_empty() {
        Check::new(
            "gamefiles",
            title,
            Status::Ok,
            "None running. If buttons still feel swapped, turn off Steam Input for Moonshine (when added to Steam) and the controller's own remap app (e.g. SCUF).",
        )
    } else {
        Check::new(
            "gamefiles",
            title,
            Status::Warn,
            format!(
                "{} running: it can swap triggers and bumpers or send each button twice. Close it while playing (Moonshine reads Xbox, PlayStation and most pads directly).",
                found.join(", ")
            ),
        )
    }
}

// Setup can fall back to the launcher directory for unrelated checks. Having
// a root directory therefore says nothing about whether the runner is valid.
#[cfg(windows)]
pub(crate) fn setup_runner(exe: &Path) -> Result<&Path> {
    crate::config::validate_path("larpExe", exe)?;
    Ok(exe)
}

#[cfg(windows)]
pub(crate) fn cpu_check(reason: String) -> Check {
    Check::new("cpu", "CPU", Status::Bad, reason)
}

#[cfg(all(test, windows))]
mod tests_contract;

fn check_memory(facts: &Facts, cache_dir: &Path) -> Check {
    let title = "Memory and disk";
    let mut notes = Vec::new();
    let mut status = Status::Ok;
    if facts.ram_gb > 0.0 {
        if facts.ram_gb < 15.0 {
            status = Status::Warn;
            notes.push(format!("{:.0} GB RAM: 16 GB or more is needed; keep the pagefile System Managed and close other apps.", facts.ram_gb));
        } else {
            notes.push(format!("{:.0} GB RAM.", facts.ram_gb));
        }
    }
    if let Some(free) = (!cache_dir.as_os_str().is_empty()).then(|| free_gb(cache_dir)).flatten() {
        if free < 20.0 {
            status = Status::Warn;
            notes.push(format!("Only {free:.0} GB free on the shader cache drive: keep at least 20 GB free."));
        } else {
            notes.push(format!("{free:.0} GB free on the shader cache drive."));
        }
    }
    Check::new("memory", title, status, notes.join(" "))
}

/// Every check, for the launcher's config and the settings it read.
pub fn run_checks(config: &Config, root: &Path, console: &str, texture: &str) -> Vec<Check> {
    let facts = facts();
    let procs = processes();
    let exe = &config.paths.larp_exe;
    let mut checks = vec![check_gpu(&facts)];
    checks.extend(check_driver(&facts));
    checks.extend(check_preset(&facts, console, texture));
    checks.push(check_pagefile(&facts));
    if let Some(reason) = crate::cpu::incompatibility(exe) {
        checks.push(Check::new("cpu", "CPU", Status::Bad, reason));
    } else {
        checks.extend(check_nvprofile(&facts, exe, root));
    }
    checks.extend(check_gpu_preference(&facts, exe));
    checks.extend(check_hags(&facts));
    checks.push(check_game_files(&config.paths.game_dir));
    checks.push(check_shader_replace(config, root));
    checks.push(check_controllers(&procs));
    checks.extend(check_overlays(&procs));
    checks.push(check_memory(&facts, &config.paths.cache_dir));
    checks
}

/// Applies the system fix of check `id` (the preset is the frontend's).
pub fn apply(id: &str, config: &Config, root: &Path) -> Result<String> {
    let exe = &config.paths.larp_exe;
    match id {
        "pagefile" => {
            let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
            elevated_powershell(&format!(
                "Set-ItemProperty -Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management' -Name PagingFiles -Type MultiString -Value '{drive}\\pagefile.sys 0 0'"
            ))?;
            Ok("Pagefile set to System Managed. Restart Windows to apply it.".into())
        }
        "hags" => {
            elevated_powershell(
                "Set-ItemProperty -Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers' -Name HwSchMode -Type DWord -Value 2",
            )?;
            Ok("Hardware-accelerated GPU scheduling turned on. Restart Windows to apply it.".into())
        }
        "nvprofile" => {
            if let Some(reason) = crate::cpu::incompatibility(exe) {
                bail!(reason);
            }
            if crate::process::run_nvprofile_elevated(exe, root) {
                Ok("NVIDIA shader cache profile applied.".into())
            } else {
                bail!("The NVIDIA profile was not applied (administrator approval canceled or failed).")
            }
        }
        "gpupref" => {
            set_gpu_pref_high(exe).context("Windows refused the GPU preference.")?;
            Ok("moonshine.exe now runs on the High performance GPU.".into())
        }
        "shaders" => {
            let dir = resolve_shader_replace_dir(config, root)
                .context("Could not find the shader-replace folder to clean.")?;
            let audit = audit_shader_replace(&dir);
            let mut removed = 0usize;
            for file in &audit.foreign_files {
                fs::remove_file(file)
                    .with_context(|| format!("Removing foreign shader file {}", file.display()))?;
                removed += 1;
            }
            if removed == 0 {
                Ok("shader-replace is already clean.".into())
            } else {
                Ok(format!(
                    "Removed {removed} foreign file(s) from shader-replace. Run Prepare Shaders once if needed."
                ))
            }
        }
        other => bail!("Nothing to apply for {other}"),
    }
}

// ---------------------------------------------------------------------------
// Saves from LarpCity
// ---------------------------------------------------------------------------

use crate::save_import::{TITLE, story_slots};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSource {
    /// The `data` folder holding `7952987A\saves`.
    pub data_dir: PathBuf,
    pub label: String,
    pub chosen: bool,
    /// Story save slots (`SARC*`).
    pub slots: usize,
    /// Newest save, seconds since 1970.
    pub newest: u64,
}

/// LarpCity's data folders: `%LOCALAPPDATA%\larp\data`, the folders its
/// launchers keep beside `larp.exe` under `%LOCALAPPDATA%` (two levels), and
/// `extra` (a folder the user picked). Moonshine's own `current` is left out.
pub fn find_saves(current: &Path, extra: Option<&Path>) -> Vec<SaveSource> {
    let mut candidates: Vec<(PathBuf, String)> = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        candidates.push((local.join("larp").join("data"), "LarpCity (AppData)".into()));
        for entry in fs::read_dir(&local).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !(name.contains("larp") || name.contains("americas") || name.contains("gta")) {
                continue;
            }
            for sub in fs::read_dir(entry.path()).into_iter().flatten().flatten() {
                candidates.push((sub.path().join("data"), entry.file_name().to_string_lossy().into_owned()));
                for deeper in fs::read_dir(sub.path()).into_iter().flatten().flatten() {
                    candidates.push((deeper.path().join("data"), entry.file_name().to_string_lossy().into_owned()));
                }
            }
        }
    }
    collect_sources(current, candidates, extra)
}

fn chosen_data_dirs(folder: &Path) -> impl Iterator<Item = PathBuf> {
    // Import expects the data root even when the picker starts inside the title.
    let title = if folder
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("saves"))
    {
        folder.parent()
    } else {
        Some(folder)
    };
    let data = title
        .filter(|dir| {
            dir.file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case(TITLE))
        })
        .and_then(Path::parent);
    data.into_iter()
        .map(Path::to_owned)
        .chain([folder.to_owned(), folder.join("data")])
}

fn collect_sources(
    current: &Path,
    candidates: Vec<(PathBuf, String)>,
    extra: Option<&Path>,
) -> Vec<SaveSource> {
    // Different data roots can share a title directory through a junction.
    let mut seen = std::collections::HashSet::new();
    if let Ok(saves) = fs::canonicalize(current.join(TITLE).join("saves")) {
        seen.insert(saves);
    }
    let mut found: Vec<SaveSource> = Vec::new();
    // Deduplication keeps the first match, so give the explicit selection priority.
    let chosen = extra
        .into_iter()
        .flat_map(chosen_data_dirs)
        .map(|dir| (dir, "Chosen folder".to_owned(), true));
    let automatic = candidates
        .into_iter()
        .map(|(dir, label)| (dir, label, false));
    for (dir, label, chosen) in chosen.chain(automatic) {
        let saves = dir.join(TITLE).join("saves");
        if !saves.is_dir() {
            continue;
        }
        let Ok(canonical) = fs::canonicalize(&saves) else {
            continue;
        };
        if !seen.insert(canonical) {
            continue;
        }
        let (slots, newest) = story_slots(&saves);
        if slots > 0 {
            found.push(SaveSource {
                data_dir: dir,
                label,
                chosen,
                slots,
                newest,
            });
        }
    }
    found.sort_by(|a, b| b.newest.cmp(&a.newest));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_runner_rejects_invalid_checks_and_fixes() {
        let temp = tempfile::tempdir().unwrap();
        let title = temp.path().join(crate::config::GAME_EXE);
        let launcher = temp.path().join("VODKA-Launcher.exe");
        let missing = temp.path().join("missing.exe");
        fs::write(&title, b"fixture").unwrap();
        fs::write(&launcher, b"fixture").unwrap();

        for exe in [
            title.as_path(),
            launcher.as_path(),
            missing.as_path(),
            Path::new("relative.exe"),
        ] {
            assert!(setup_runner(exe).is_err(), "{}", exe.display());
            for id in ["nvprofile", "gpupref"] {
                assert!(setup_fix(id, exe).is_err(), "{id}: {}", exe.display());
            }
        }
        assert!(matches!(
            setup_fix("pagefile", &title),
            Ok(SetupFix::Pagefile)
        ));
        assert!(matches!(setup_fix("hags", &title), Ok(SetupFix::Hags)));
        assert!(matches!(
            setup_fix("shaders", &title),
            Ok(SetupFix::Shaders)
        ));
    }

    #[test]
    fn setup_runner_allows_a_renamed_runner_beside_the_title() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join(crate::config::GAME_EXE), b"fixture").unwrap();
        let runner = temp.path().join("portable.EXE");
        fs::write(&runner, b"fixture").unwrap();
        let exe = runner.as_path();
        assert_eq!(setup_runner(exe).unwrap(), exe);
        assert!(matches!(setup_fix("nvprofile", exe), Ok(SetupFix::NvProfile(p)) if p == exe));
        assert!(matches!(setup_fix("gpupref", exe), Ok(SetupFix::GpuPref(p)) if p == exe));
    }

    #[test]
    fn pagefile_values_are_read() {
        assert_eq!(parse_pagefile(r"?:\pagefile.sys"), Pagefile::Managed);
        assert_eq!(parse_pagefile(r"C:\pagefile.sys 0 0"), Pagefile::Managed);
        assert_eq!(
            parse_pagefile(r"C:\pagefile.sys 16 4096"),
            Pagefile::Custom(4096)
        );
        assert_eq!(
            parse_pagefile(r"C:\pagefile.sys 1024 2048\0D:\pagefile.sys 8192 32768"),
            Pagefile::Custom(34816)
        );
        assert_eq!(parse_pagefile(""), Pagefile::None);
        // Issue #236: configured non-C: managed pagefile drive is respected instead of assuming C:.
        assert_eq!(
            managed_pagefile_drives(r"g:\pagefile.sys 0 0", None, "C:"),
            vec!["G:"]
        );
        assert_eq!(
            managed_pagefile_drives(
                r"C:\pagefile.sys 1024 2048\0G:\pagefile.sys 0 0",
                None,
                "C:"
            ),
            vec!["G:"]
        );
        assert_eq!(
            managed_pagefile_drives(r"?:\pagefile.sys", Some(r"\??\G:\pagefile.sys"), "C:"),
            vec!["G:"]
        );
        assert_eq!(
            managed_pagefile_drives(r"?:\pagefile.sys", None, "C:"),
            vec!["C:"]
        );
    }

    #[test]
    fn fixed_pagefiles_count_each_path_once_and_saturate() {
        assert_eq!(
            parse_pagefile(r"C:\pagefile.sys 2048 12288\0D:\pagefile.sys 2048 12288"),
            Pagefile::Custom(24576)
        );
        assert_eq!(
            parse_pagefile(r"C:\pagefile.sys 16 4096\0\??\c:\PAGEFILE.SYS 16 2048"),
            Pagefile::Custom(4096)
        );
        assert_eq!(
            parse_pagefile(r"D:\Page Files\one.sys 16 4096\0D:\Page Files\two.sys 16 2048"),
            Pagefile::Custom(6144)
        );
        assert_eq!(
            parse_pagefile(r"C:\pagefile.sys 16 18446744073709551615\0D:\pagefile.sys 16 4096"),
            Pagefile::Custom(u64::MAX)
        );
        assert_eq!(
            parse_pagefile(r"C:\pagefile.sys 16 4096\0D:\pagefile.sys 0 0"),
            Pagefile::Managed
        );
    }

    #[test]
    fn reg_query_output_is_parsed() {
        let data = r"C:\pagefile.sys 16 4096\0D:\pagefile.sys 0 0";
        let text = format!(
            "\r\nHKEY_LOCAL_MACHINE\\SYSTEM\\...\r\n    PagingFiles    REG_MULTI_SZ    {data}\r\n\r\n"
        );
        assert_eq!(parse_reg_value(&text, "PagingFiles").as_deref(), Some(data));
    }

    #[test]
    fn gpu_preference_matches_whole_fields_and_preserves_other_settings() {
        let current = "AutoHDREnable=1;GpuPreference=1;Other=ゲーム;GpuPreference=1;";
        let updated = high_performance_value(current);
        assert_eq!(updated, "GpuPreference=2;AutoHDREnable=1;Other=ゲーム;");
        assert_eq!(high_performance_value(&updated), updated);
        assert_eq!(high_performance_value(""), "GpuPreference=2;");
        for value in [updated.as_str(), "Other=1;gpupreference=2"] {
            let check = gpu_pref_check(Some(value));
            assert_eq!((check.status, check.fix), (Status::Ok, None));
        }
        for value in ["", current, "GpuPreference=20;", "OtherGpuPreference=2;"] {
            let check = gpu_pref_check(Some(value));
            assert_eq!(
                (check.status, check.fix),
                (Status::Warn, Some("Use High performance GPU"))
            );
        }
        let unreadable = gpu_pref_check(None);
        assert_eq!((unreadable.status, unreadable.fix), (Status::Info, None));
    }

    #[test]
    fn only_explicitly_disabled_hags_offers_an_admin_fix() {
        let on = hags_check(Some(2));
        assert_eq!((on.status, on.fix), (Status::Ok, None));
        let off = hags_check(Some(1));
        assert_eq!((off.status, off.fix), (Status::Warn, Some("Turn on")));
        assert!(off.admin && off.reboot);
        for mode in [None, Some(0), Some(3)] {
            let unknown = hags_check(mode);
            assert_eq!((unknown.status, unknown.fix), (Status::Info, None));
            assert!(!unknown.admin && !unknown.reboot);
        }
    }

    #[test]
    fn radeon_does_not_offer_nvidia_fixes() {
        let facts = Facts {
            vendor: 0x1002,
            gpu: "AMD Radeon".into(),
            vram_gb: 12.,
            ..Facts::default()
        };
        let check = check_gpu(&facts);
        assert_eq!(check.status, Status::Info);
        assert!(check.fix.is_none());
        assert!(check_driver(&facts).is_none());
    }

    #[test]
    fn nvidia_versions_come_from_the_umd_version() {
        // 32.0.15.7216
        let umd = (32u64 << 48) | (15 << 16) | 7216;
        assert_eq!(nvidia_version(umd), (572, 16));
        // 32.0.16.2147 → 621.47
        assert_eq!(nvidia_version((32u64 << 48) | (16 << 16) | 2147), (621, 47));
    }

    #[test]
    fn a_turned_off_pagefile_is_read_as_off() {
        // With "No paging file" on every drive PagingFiles is an empty
        // REG_MULTI_SZ, and `reg query` prints no data after the type.
        let text =
            "\r\nHKEY_LOCAL_MACHINE\\SYSTEM\\...\r\n    PagingFiles    REG_MULTI_SZ    \r\n\r\n";
        let data = parse_reg_value(text, "PagingFiles");
        assert_eq!(data.as_deref(), Some(""));
        assert_eq!(parse_pagefile(&data.unwrap()), Pagefile::None);
        // Another value that only starts with the name is not it.
        assert_eq!(
            parse_reg_value("    PagingFilesOld    REG_SZ    x\r\n", "PagingFiles"),
            None
        );
        assert_eq!(
            parse_reg_value(
                "ERROR: The system was unable to find the specified registry key or value.\r\n",
                "PagingFiles"
            ),
            None
        );
    }
}

#[cfg(test)]
mod shared_tests {
    use super::*;

    #[test]
    #[ignore = "requires the compiled shader pack built with the release DXC"]
    fn legacy_updater_repairs_the_release_pack_but_cannot_mask_damaged_dxil() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/shader-replace");
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("shader-replace");
        fs::create_dir_all(dir.join("nvidia-od")).unwrap();
        let mut config = Config::default();
        config.paths.shader_replace.clear();
        let mut skipped = Vec::new();
        for name in RELEASE_SHADERS.iter().copied().chain([SHADOW_OD]) {
            if matches!(name.rsplit('.').next(), Some("dxil" | "views" | "interface")) {
                fs::copy(source.join(name), dir.join(name)).unwrap();
            } else {
                skipped.push(name);
            }
        }
        assert_eq!(skipped.len(), 16);
        assert_eq!(shaders::check_shader_replace(&config, temp.path()).status, Status::Warn);
        let check = check_shader_replace(&config, temp.path());
        assert_eq!(check.status, Status::Ok, "{}", check.detail);
        assert_eq!(bundled_fingerprint(&dir).unwrap(), SHADER_PACK_SHA256);

        for name in &skipped {
            fs::remove_file(dir.join(name)).unwrap();
        }
        let shader = dir.join("2dc364df5d3278b8.compute.dxil");
        fs::write(&shader, b"tampered").unwrap();
        let check = check_shader_replace(&config, temp.path());
        assert_eq!(check.status, Status::Bad);
        assert!(check.detail.contains("differ") && check.fix.is_none());
        assert_eq!(fs::read(shader).unwrap(), b"tampered");
        assert_ne!(bundled_fingerprint(&dir).unwrap(), SHADER_PACK_SHA256);
    }

    #[test]
    fn legacy_updater_repairs_only_missing_paired_bundled_sidecars() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("shader-replace");
        fs::create_dir(&dir).unwrap();
        let mut config = Config::default();
        config.paths.shader_replace = dir.clone();
        let shader = dir.join("2dc364df5d3278b8.compute.dxil");
        let existing = shader.with_extension("cbvs");
        fs::write(&shader, b"shader").unwrap();
        fs::write(&existing, b"keep").unwrap();
        check_shader_replace(&config, temp.path());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);

        config.paths.shader_replace.clear();
        let check = check_shader_replace(&config, temp.path());
        assert_eq!(check.status, Status::Warn);
        assert_eq!(fs::read(&existing).unwrap(), b"keep");
        assert_eq!(fs::read(&shader).unwrap(), b"shader");
        for ext in ["srvs", "tsrvs", "tuavs"] {
            assert!(shader.with_extension(ext).is_file());
        }
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 5);
    }

    #[test]
    #[cfg_attr(windows, ignore = "requires permission to create symbolic links")]
    fn legacy_updater_never_follows_linked_pack_or_shader_paths() {
        #[cfg(unix)]
        use std::os::unix::fs::{symlink as symlink_dir, symlink as symlink_file};
        #[cfg(windows)]
        use std::os::windows::fs::{symlink_dir, symlink_file};

        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("shader-replace");
        let other = temp.path().join("other");
        fs::create_dir(&other).unwrap();
        let shader = "2dc364df5d3278b8.compute.dxil";
        fs::write(other.join(shader), b"shader").unwrap();
        symlink_dir(&other, &dir).unwrap();
        restore_promoted_sidecars(&dir);
        assert_eq!(fs::read_dir(&other).unwrap().count(), 1);

        let real = temp.path().join("real");
        fs::create_dir(&real).unwrap();
        symlink_file(other.join(shader), real.join(shader)).unwrap();
        restore_promoted_sidecars(&real);
        assert_eq!(fs::read_dir(&real).unwrap().count(), 1);
        fs::remove_file(real.join(shader)).unwrap();
        fs::write(real.join(shader), b"shader").unwrap();
        let missing = other.join("missing");
        let sidecar = real.join(shader).with_extension("cbvs");
        symlink_file(&missing, &sidecar).unwrap();
        restore_promoted_sidecars(&real);
        assert_eq!(fs::read_link(sidecar).unwrap(), missing);
        assert!(!missing.exists());
        assert!(real.join(shader).with_extension("srvs").is_file());
    }

    #[test]
    fn fingerprint_binds_names_and_bytes_and_requires_every_member() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let names = ["0123456789abcdef.compute.dxil", "0123456789abcdef.compute.srvs"];
        fs::write(dir.join(names[0]), b"shader").unwrap();
        assert!(shader_fingerprint(dir, &names).is_err());
        fs::write(dir.join(names[1]), b"shift 7").unwrap();
        let expected = shader_fingerprint(dir, &names).unwrap();
        fs::write(dir.join(names[1]), b"shift 6").unwrap();
        assert_ne!(shader_fingerprint(dir, &names).unwrap(), expected);
        fs::write(dir.join(names[1]), b"shift 7").unwrap();
        fs::write(dir.join(names[0]), b"SHADER").unwrap();
        assert_ne!(shader_fingerprint(dir, &names).unwrap(), expected);
        fs::write(dir.join(names[0]), b"").unwrap();
        assert!(shader_fingerprint(dir, &names).is_err());
    }

    #[test]
    fn bundled_integrity_errors_never_offer_cleanup_or_restrict_custom_packs() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("shader-replace");
        fs::create_dir_all(dir.join("nvidia-od")).unwrap();
        let mut config = Config::default();
        config.paths.shader_replace.clear();
        for name in RELEASE_SHADERS.iter().copied().chain([SHADOW_OD]) {
            fs::write(dir.join(name), b"fixture").unwrap();
        }
        let check = check_shader_replace(&config, temp.path());
        assert_eq!(check.status, Status::Bad);
        assert!(check.fix.is_none() && check.detail.contains("differ"));
        fs::remove_file(dir.join(SHADOW_OD)).unwrap();
        assert!(check_shader_replace(&config, temp.path()).detail.contains(SHADOW_OD));
        fs::remove_file(dir.join("2dc364df5d3278b8.compute.dxil")).unwrap();
        let check = check_shader_replace(&config, temp.path());
        assert!(check.detail.contains("Orphaned") && check.fix.is_none());
        config.paths.shader_replace = dir;
        assert_eq!(check_shader_replace(&config, temp.path()).status, Status::Ok);
    }

    #[test]
    #[ignore = "requires the compiled shader pack built with the release DXC"]
    fn bundled_shader_fingerprint() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/shader-replace");
        assert_eq!(bundled_fingerprint(&dir).unwrap(), SHADER_PACK_SHA256);
    }

    #[test]
    fn presets_follow_vram() {
        assert_eq!(recommended_preset(5.9), Some(("series-s", "2 levels down")));
        assert_eq!(recommended_preset(8.0), Some(("series-s", "default")));
        assert_eq!(recommended_preset(10.0), Some(("series-s", "default")));
        assert_eq!(recommended_preset(12.0), None);
        assert_eq!(recommended_preset(0.0), None);
    }

    #[test]
    fn game_files_require_a_readable_dos_header_and_the_startup_files() {
        assert_eq!(check_game_files(Path::new("")).status, Status::Info);
        let temp = tempfile::tempdir().unwrap();
        for (relative, _) in GAME_FILES {
            let file = temp.path().join(relative);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, b"fixture").unwrap();
        }
        let exe = temp.path().join(crate::config::GAME_EXE);
        assert_eq!(check_game_files(temp.path()).status, Status::Bad);
        for invalid in [b"".as_slice(), b"MZ", &[0; 64]] {
            fs::write(&exe, invalid).unwrap();
            assert_eq!(check_game_files(temp.path()).status, Status::Bad);
        }
        let mut header = [0; 64];
        header[..2].copy_from_slice(b"MZ");
        fs::write(exe, header).unwrap();
        assert_eq!(check_game_files(temp.path()).status, Status::Ok);
        fs::remove_file(temp.path().join(GAME_FILES[0].0)).unwrap();
        let missing = check_game_files(temp.path());
        assert_eq!(missing.status, Status::Bad);
        assert!(missing.detail.contains(GAME_FILES[0].1));
    }

    #[test]
    fn radeon_does_not_offer_nvidia_fixes() {
        let facts = Facts { vendor: 0x1002, gpu: "AMD Radeon".into(), vram_gb: 12., ..Facts::default() };
        let check = check_gpu(&facts);
        assert_eq!(check.status, Status::Info);
        assert!(check.fix.is_none());
        assert!(check_driver(&facts).is_none());
    }

    #[test]
    fn nvidia_versions_come_from_the_umd_version() {
        // 32.0.15.7216
        let umd = (32u64 << 48) | (15 << 16) | 7216;
        assert_eq!(nvidia_version(umd), (572, 16));
        // 32.0.16.2147 → 621.47
        assert_eq!(nvidia_version((32u64 << 48) | (16 << 16) | 2147), (621, 47));
    }

    #[test]
    fn chosen_save_folders_resolve_to_the_data_root() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let title = data.join(TITLE);
        let saves = title.join("saves");
        let other = data.join("other");
        let slot = saves.join("profile/game/SARC0001");
        fs::create_dir_all(&slot).unwrap();
        fs::write(slot.join("save"), b"story").unwrap();
        fs::create_dir(&other).unwrap();
        // Supply all candidates here so tests never inspect real AppData.
        let find = |current: &Path, picked: &Path| collect_sources(current, vec![], Some(picked));
        for picked in [temp.path(), &data, &title, &saves] {
            let found = find(&other, picked);
            assert_eq!(found.len(), 1, "{picked:?}");
            assert_eq!(found[0].data_dir, data);
            assert_eq!(found[0].slots, 1);
            assert!(found[0].chosen);
            assert!(find(&data, picked).is_empty());
        }
        assert!(find(&other, &saves.join("profile")).is_empty());
        fs::remove_file(slot.join("save")).unwrap();
        assert!(find(&other, &saves).is_empty());
    }

    #[test]
    fn picker_prefers_a_duplicate_choice_and_never_marks_unrelated_sources() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("automatic");
        let current = root.path().join("current");
        for dir in [&data, &current] {
            let slot = dir.join(TITLE).join("saves/profile/game/SARC0001");
            fs::create_dir_all(&slot).unwrap();
            fs::write(slot.join("save"), b"story").unwrap();
        }
        let find = |picked: &Path| {
            collect_sources(
                &current,
                vec![(data.clone(), "automatic".into())],
                Some(picked),
            )
        };
        let saves = data.join(TITLE).join("saves");
        let duplicate = find(&saves);
        assert_eq!(duplicate.len(), 1);
        assert!(duplicate[0].chosen);
        assert_eq!(duplicate[0].label, "Chosen folder");
        for picked in [
            saves.join("profile"),
            current.join(TITLE).join("saves"),
            root.path().join("missing"),
        ] {
            let sources = find(&picked);
            assert_eq!(sources.len(), 1, "{picked:?}");
            assert_eq!(sources[0].data_dir, data);
            assert!(!sources[0].chosen, "{picked:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn picker_excludes_and_deduplicates_aliased_title_directories() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let alias = temp.path().join("alias");
        let slot = data.join(TITLE).join("saves/profile/game/SARC0001");
        fs::create_dir_all(&slot).unwrap();
        fs::write(slot.join("save"), b"story").unwrap();
        fs::create_dir(&alias).unwrap();
        std::os::unix::fs::symlink(data.join(TITLE), alias.join(TITLE)).unwrap();

        assert!(collect_sources(&data, vec![], Some(&alias)).is_empty());
        let automatic = vec![(data, "automatic".into())];
        let found = collect_sources(&temp.path().join("current"), automatic, Some(&alias));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].data_dir, alias);
        assert!(found[0].chosen);
    }

    use crate::save_import::save_layout;

    #[test]
    fn picker_dates_the_highest_readable_version_without_cleaning_up() {
        let root = tempfile::tempdir().unwrap();
        let a = root.path().join("A");
        let b = root.path().join("B");
        let saves = a.join(TITLE).join("saves");
        let slot = save_layout::container_dir(&saves.join("profile/title"), "SARC0001");
        let other = save_layout::container_dir(&b.join(TITLE).join("saves/profile/title"), "SARC0002");
        let write = |slot: &Path, version: &str, name: &str, blobs: &[&str], seconds: u64| {
            let path = slot.join(version);
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join("0"), b"data").unwrap();
            let file = path.join("manifest");
            fs::write(&file, save_layout::manifest(name, "", blobs)).unwrap();
            let time = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
            fs::File::options()
                .write(true)
                .open(file)
                .unwrap()
                .set_modified(time)
                .unwrap();
        };

        write(&slot, "v1", "SARC0001", &["story"], 100);
        write(&slot, "v2", "SARC0001", &["story", "second"], 300);
        write(&slot, "v3", "SARC0002", &["story"], 400);
        write(&slot, "v4", "SARC0001", &["story"], 500);
        fs::write(slot.join("v4/manifest"), b"torn").unwrap();
        write(&slot, "v05", "SARC0001", &["story"], 600);
        write(&slot, "v6.new", "SARC0001", &["story"], 700);
        write(&other, "v1", "SARC0002", &["story"], 200);

        let sources = || {
            collect_sources(
                root.path(),
                vec![(a.clone(), "A".into()), (b.clone(), "B".into())],
                None,
            )
            .into_iter()
            .map(|s| (s.label, s.newest))
            .collect::<Vec<_>>()
        };
        assert_eq!(sources(), [("B".into(), 200), ("A".into(), 100)]);
        fs::write(slot.join("v2/1"), b"second").unwrap();
        assert_eq!(sources(), [("A".into(), 300), ("B".into(), 200)]);
        write(&slot, "v10", "SARC0001", &["story"], 200);
        assert_eq!(story_slots(&saves), (1, 200));
        for version in ["v1", "v2", "v3", "v4", "v05", "v6.new", "v10"] {
            assert!(slot.join(version).join("0").is_file());
        }
    }

    #[test]
    fn picker_keeps_legacy_blobs_and_skips_empty_or_deleted_slots() {
        let root = tempfile::tempdir().unwrap();
        let game = root.path().join("profile/title");
        let legacy = game.join("SARC0001");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join(".display"), b"label").unwrap();
        fs::write(game.join("SARC0002"), b"not a directory").unwrap();
        fs::create_dir_all(game.join("SARC0003.gone")).unwrap();
        fs::write(game.join("SARC0003.gone/save"), b"deleted").unwrap();
        let torn = save_layout::container_dir(&game, "SARC0004").join("v1");
        fs::create_dir_all(&torn).unwrap();
        fs::write(torn.join("0"), b"no manifest").unwrap();
        assert_eq!(story_slots(root.path()), (0, 0));
        fs::write(legacy.join("old%20save"), b"story").unwrap();
        assert_eq!(story_slots(root.path()).0, 1);
    }


    #[test]
    fn saves_import_keeps_a_backup() {
        let temp = tempfile::tempdir().unwrap();
        let larp = temp.path().join("larp").join("data");
        let game = larp.join(TITLE).join("saves").join("0009000000000001").join("t");
        let slot = save_layout::container_dir(&game, "SARC0001").join("v1");
        fs::create_dir_all(&slot).unwrap();
        fs::write(slot.join("0"), b"save").unwrap();
        fs::write(slot.join("manifest"), save_layout::manifest("SARC0001", "", &["story"])).unwrap();
        let moonshine = temp.path().join("moonshine");
        let own = moonshine.join(TITLE).join("saves").join("old");
        fs::create_dir_all(&own).unwrap();

        // Keep the test independent of any real saves under LOCALAPPDATA.
        let found = collect_sources(&moonshine, vec![(larp.clone(), "fixture".into())], None);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].slots, 1);

        let message = crate::save_import::import_saves(&larp, &moonshine).unwrap();
        assert!(message.contains("Imported 2"), "{message}");
        assert!(moonshine.join(TITLE).join("saves").join("0009000000000001").is_dir());
        let backups = fs::read_dir(moonshine.join(TITLE)).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("saves-backup-")).count();
        assert_eq!(backups, 1);
    }

    #[test]
    fn partial_bundled_shaders_are_reported_without_a_cleanup_action() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("shader-replace");
        fs::create_dir(&dir).unwrap();
        let mut config = Config::default();
        config.paths.shader_replace.clear();
        assert!(!RELEASE_SHADERS.is_empty());
        assert!(!RELEASE_SHADERS.contains(&"64ea0f3428db6a24.pixel.dxil"));
        assert!(SHIPPED_SHADERS.contains(&"6697dff15287e544.compute.dxil"));
        assert!(!RELEASE_SHADERS.contains(&"6697dff15287e544.compute.dxil"));
        for name in RELEASE_SHADERS {
            fs::write(dir.join(name), b"fixture").unwrap();
        }
        assert_eq!(check_shader_replace(&config, temp.path()).status, Status::Ok);
        for name in SHIPPED_SHADERS {
            fs::write(dir.join(name), b"fixture").unwrap();
        }
        assert_eq!(check_shader_replace(&config, temp.path()).status, Status::Ok);

        fs::remove_file(dir.join(RELEASE_SHADERS[0])).unwrap();
        let check = check_shader_replace(&config, temp.path());
        assert_eq!(check.status, Status::Warn);
        assert!(check.detail.contains("1 missing"));
        assert!(check.fix.is_none());

        fs::write(dir.join(RELEASE_SHADERS[0].to_ascii_uppercase()), b"fixture").unwrap();
        let check = check_shader_replace(&config, temp.path());
        assert_eq!(check.status, Status::Warn);
        assert!(check.detail.contains("1 missing"));
        assert!(check.fix.is_none());
    }

    #[test]
    fn shader_replace_audit_flags_and_removes_foreign_packs() {
        assert!(!SHIPPED_SHADERS.is_empty(), "build.rs should populate SHIPPED_SHADERS");
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("shader-replace");
        fs::create_dir_all(&dir).unwrap();
        let shipped = SHIPPED_SHADERS[0];
        fs::write(dir.join(shipped), b"moonshine").unwrap();
        let unrelated = ["moonshine.exe", "launcher-config.json", "readme.txt", "custom.dxil", "user.views", "my.interface", "a53a7977fe762268.compute.dxil.bak"];
        for other in unrelated {
            fs::write(dir.join(other), b"keep").unwrap();
        }

        let mut cfg = Config::default();
        cfg.paths.shader_replace = dir.clone();
        let clean = check_shader_replace(&cfg, temp.path());
        assert_eq!(clean.status, Status::Ok);
        assert!(clean.fix.is_none());

        fs::write(dir.join(".shader-pack-version"), b"1").unwrap();
        fs::write(dir.join("a53a7977fe762268.compute.dxil"), b"foreign").unwrap();
        let dirty = check_shader_replace(&cfg, temp.path());
        assert_eq!(dirty.status, Status::Bad);
        assert_eq!(dirty.fix, Some("Remove foreign shaders"));
        assert!(dirty.detail.contains("Victory"), "{}", dirty.detail);

        let msg = apply("shaders", &cfg, temp.path()).unwrap();
        assert!(msg.contains("Removed 2"), "{msg}");
        assert!(dir.join(shipped).is_file(), "Moonshine's shipped file must remain");
        assert!(!dir.join(".shader-pack-version").exists());
        assert!(!dir.join("a53a7977fe762268.compute.dxil").exists());
        for other in unrelated {
            assert!(dir.join(other).is_file(), "{other} must remain");
        }

        let after = check_shader_replace(&cfg, temp.path());
        assert_eq!(after.status, Status::Ok);
    }

    #[test]
    fn a_turned_off_pagefile_is_read_as_off() {
        // With "No paging file" on every drive PagingFiles is an empty
        // REG_MULTI_SZ, and `reg query` prints no data after the type.
        let text = "\r\nHKEY_LOCAL_MACHINE\\SYSTEM\\...\r\n    PagingFiles    REG_MULTI_SZ    \r\n\r\n";
        let data = parse_reg_value(text, "PagingFiles");
        assert_eq!(data.as_deref(), Some(""));
        assert_eq!(parse_pagefile(&data.unwrap()), Pagefile::None);
        // Another value that only starts with the name is not it.
        assert_eq!(parse_reg_value("    PagingFilesOld    REG_SZ    x\r\n", "PagingFiles"), None);
        assert_eq!(parse_reg_value("ERROR: The system was unable to find the specified registry key or value.\r\n", "PagingFiles"), None);
    }
}
