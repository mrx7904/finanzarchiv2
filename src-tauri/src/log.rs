//! The log file beside the archive (#70): what went wrong on the owner's computer, to be read afterwards. A line holds
//! the time, the place in the code and what failed, nothing else. What failed is a fixed text of the code
//! (`&'static str`), so no value of the archive, no name of a file or a party, no amount and no text of a document can
//! reach the file (knowledge/conventions.md, "Rust"). At 5 MB the file is moved aside, one older file is kept.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::panic::Location;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub const FILE: &str = "finanzarchiv.log";
/// The size at which the log is moved aside to `finanzarchiv.log.1`.
pub const MOST_BYTES: u64 = 5 * 1024 * 1024;

/// A log file. The app has one (`to_file`), the tests make their own.
pub struct Log {
    path: PathBuf,
    most: u64,
    writing: Mutex<()>,
}

impl Log {
    pub fn new(path: PathBuf, most: u64) -> Self {
        Self {
            path,
            most,
            writing: Mutex::new(()),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// One line: the time, the place and what failed, `kind` when the error has one worth telling.
    pub fn write(&self, place: &Location<'_>, what: &'static str, kind: Option<&'static str>) {
        let Ok(_writing) = self.writing.lock() else {
            return;
        };
        if fs::metadata(&self.path).is_ok_and(|meta| meta.len() >= self.most) {
            let older = self.path.with_extension("log.1");
            let _ = fs::remove_file(&older);
            let _ = fs::rename(&self.path, &older);
        }
        let file = place.file().replace('\\', "/");
        let line = match kind {
            Some(kind) => format!(
                "{} {file}:{} {what} ({kind})\n",
                jiff::Timestamp::now(),
                place.line()
            ),
            None => format!(
                "{} {file}:{} {what}\n",
                jiff::Timestamp::now(),
                place.line()
            ),
        };
        // A log that cannot be written must never stop the app.
        if let Ok(mut out) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let _ = out.write_all(line.as_bytes());
        }
    }
}

static LOG: OnceLock<Log> = OnceLock::new();

/// The log of the app beside the archive in `folder`, set once at start.
pub fn to_file(folder: &Path) {
    let _ = fs::create_dir_all(folder);
    let _ = LOG.set(Log::new(folder.join(FILE), MOST_BYTES));
}

/// Where the log of the app is, once it was set.
pub fn file() -> Option<PathBuf> {
    LOG.get().map(|log| log.path().to_path_buf())
}

/// Something failed: logged with the place that called this.
#[track_caller]
pub fn problem(what: &'static str) {
    if let Some(log) = LOG.get() {
        log.write(Location::caller(), what, None);
    }
}

/// Something failed with a kind worth telling, such as "database" or "not found".
#[track_caller]
pub fn problem_of(what: &'static str, kind: &'static str) {
    if let Some(log) = LOG.get() {
        log.write(Location::caller(), what, Some(kind));
    }
}

/// A panic anywhere is logged with its place, never with its message, which could carry a value.
pub fn on_panic() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let (Some(log), Some(place)) = (LOG.get(), info.location()) {
            log.write(place, "Ein Teil des Kerns brach ab", None);
        }
        before(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_holds_the_time_the_place_and_what_failed_and_no_value() {
        let dir = tempfile::tempdir().unwrap();
        let log = Log::new(dir.path().join(FILE), MOST_BYTES);
        // An invented document whose values must never reach the log.
        let name = "Rechnung Beispiel Musik 2026-03.pdf";
        let amount = "119,00 €";
        let party = "Beispiel Musik GmbH";
        log.write(
            Location::caller(),
            "Ein Dokument ließ sich nicht lesen",
            Some("database"),
        );
        let text = fs::read_to_string(log.path()).unwrap();
        assert!(text.contains("src/log.rs:"), "{text}");
        assert!(text.contains("Ein Dokument ließ sich nicht lesen (database)"));
        for value in [name, amount, party] {
            assert!(!text.contains(value));
        }
    }

    #[test]
    fn the_log_is_moved_aside_at_its_size_and_one_older_file_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let log = Log::new(dir.path().join(FILE), 200);
        for _ in 0..30 {
            log.write(Location::caller(), "Etwas schlug fehl", None);
        }
        let current = fs::metadata(log.path()).unwrap().len();
        let older = dir.path().join("finanzarchiv.log.1");
        assert!(current < 200 + 120, "{current}");
        assert!(older.exists());
        assert!(!dir.path().join("finanzarchiv.log.2").exists());
        assert!(fs::metadata(older).unwrap().len() >= 200);
    }
}
