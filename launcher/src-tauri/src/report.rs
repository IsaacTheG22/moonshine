//! "Prepare logs to report": one zip with the launcher and play logs, the
//! game's crash log and a short system note, for a bug report. Nothing is
//! sent anywhere: the zip is written into the logs folder and the folder is
//! opened by the caller. The user's Windows name is replaced in what is copied.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

use anyhow::{Context, Result};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

/// The most one file adds (the tail is kept), and the most files taken from the logs folder.
const MAX_FILE: u64 = 8 * 1024 * 1024;
const MAX_FILES: usize = 12;

/// `text` with every occurrence of `user` (the Windows account name) replaced.
pub fn redact(text: &str, user: &str) -> String {
    if user.len() < 3 {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let (lower, needle) = (text.to_ascii_lowercase(), user.to_ascii_lowercase());
    let mut at = 0;
    while let Some(i) = lower[at..].find(&needle) {
        out.push_str(&text[at..at + i]);
        out.push_str("<user>");
        at += i + needle.len();
    }
    out.push_str(&text[at..]);
    out
}

fn tail(path: &Path) -> Option<Vec<u8>> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len > MAX_FILE {
        use std::io::{Seek, SeekFrom};
        file.seek(SeekFrom::Start(len - MAX_FILE)).ok()?;
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The newest `.log` and `.txt` files of `logs` (not earlier reports), newest first.
fn recent(logs: &Path) -> Vec<(PathBuf, SystemTime)> {
    let mut files: Vec<_> = fs::read_dir(logs)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            (name.ends_with(".log") || name.ends_with(".txt")) && !name.starts_with("moonshine-report")
        })
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            meta.is_file().then(|| (e.path(), meta.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
        })
        .collect();
    files.sort_by(|a, b| b.1.cmp(&a.1));
    files.truncate(MAX_FILES);
    files
}

/// Writes the report to `out`: the logs of `logs`, each `extra` file that exists (name in the zip, path),
/// and `note` as `system.txt`. Returns how many files were put in.
pub fn write_report(out: &Path, logs: &Path, extra: &[(&str, PathBuf)], note: &str, user: &str) -> Result<usize> {
    let file = File::create(out).with_context(|| format!("Creating {}", out.display()))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut count = 0;
    let put = |zip: &mut ZipWriter<File>, name: &str, bytes: &[u8]| -> Result<()> {
        zip.start_file(name, options)?;
        zip.write_all(redact(&String::from_utf8_lossy(bytes), user).as_bytes())?;
        Ok(())
    };
    put(&mut zip, "system.txt", note.as_bytes())?;
    count += 1;
    for (path, _) in recent(logs) {
        if let (Some(name), Some(bytes)) = (path.file_name().and_then(|n| n.to_str()), tail(&path)) {
            put(&mut zip, name, &bytes)?;
            count += 1;
        }
    }
    for (name, path) in extra {
        if let Some(bytes) = tail(path) {
            put(&mut zip, name, &bytes)?;
            count += 1;
        }
    }
    zip.finish()?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_replaces_the_account_name_in_any_case() {
        assert_eq!(redact(r"C:\Users\Isaac\x and c:\users\ISAAC\y", "isaac"), r"C:\Users\<user>\x and c:\users\<user>\y");
        assert_eq!(redact("abc", "ab"), "abc");
        assert_eq!(redact("nothing here", "isaac"), "nothing here");
    }

    #[test]
    fn a_report_holds_the_logs_the_extras_and_the_note_but_not_older_reports() {
        let dir = tempfile::tempdir().unwrap();
        let logs = dir.path().join("logs");
        fs::create_dir_all(&logs).unwrap();
        fs::write(logs.join("launcher.log"), r"opened C:\Users\bob\game").unwrap();
        fs::write(logs.join("play.log"), "play").unwrap();
        fs::write(logs.join("moonshine-report-1.zip"), "old").unwrap();
        fs::write(logs.join("notes.txt"), "n").unwrap();
        let crash = dir.path().join("crashes.log");
        fs::write(&crash, "crash").unwrap();
        let out = dir.path().join("r.zip");
        let n = write_report(&out, &logs, &[("crashes.log", crash), ("missing.log", dir.path().join("none"))], "note", "bob").unwrap();
        assert_eq!(n, 5);
        let mut zip = zip::ZipArchive::new(File::open(&out).unwrap()).unwrap();
        let mut names: Vec<_> = zip.file_names().map(str::to_owned).collect();
        names.sort();
        assert_eq!(names, ["crashes.log", "launcher.log", "notes.txt", "play.log", "system.txt"]);
        let mut text = String::new();
        zip.by_name("launcher.log").unwrap().read_to_string(&mut text).unwrap();
        assert!(text.contains(r"C:\Users\<user>\game") && !text.contains("bob"));
    }
}
