//! The log file beside the archive: what went wrong on the owner's computer, to be read afterwards. A line holds
//! the time, the place in the code and what failed, nothing else. What failed is a fixed text of the code
//! (`&'static str`), so no value of the archive, no name of a file or a party, no amount and no text of a document can
//! reach the file (knowledge/conventions.md, "Rust"). At 5 MB the file is moved aside, one older file is kept.
//!
//! The file also says how long a step took: a line `<time> timing <step> ms=<n> <name>=<n> …`, where the
//! step and every name are fixed texts of the code and every value is a number. `measured.rs` reads those lines back.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::panic::Location;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// The word after the time that marks a line as a timing.
pub const TIMING: &str = "timing";

/// A number of a timing line under its fixed name, such as `("bytes", 48211)`.
pub type Number = (&'static str, u64);

pub const FILE: &str = "finanzarchiv.log";
/// The size at which the log is moved aside to `finanzarchiv.log.1`.
pub const MAX_BYTES: u64 = 5 * 1024 * 1024;

/// A log file. The app has one (`to_file`), the tests make their own.
pub struct Log {
    path: PathBuf,
    max_bytes: u64,
    writing: Mutex<()>,
}

impl Log {
    pub fn new(path: PathBuf, max_bytes: u64) -> Self {
        Self {
            path,
            max_bytes,
            writing: Mutex::new(()),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// One line: the time, the place and what failed, `kind` when the error has one worth telling.
    pub fn write(&self, place: &Location<'_>, what: &'static str, kind: Option<&'static str>) {
        let file = place.file().replace('\\', "/");
        let kind = kind.map(|kind| format!(" ({kind})")).unwrap_or_default();
        self.append(&format!(
            "{} {file}:{} {what}{kind}\n",
            jiff::Timestamp::now(),
            place.line()
        ));
    }

    /// One line of a timing: the time it ended, the fixed name of the step, how long it took in milliseconds
    /// and its numbers. The types leave no way for a text of the archive into the line.
    pub fn write_timing(&self, step: &'static str, took: Duration, numbers: &[Number]) {
        let mut line = format!(
            "{} {TIMING} {step} ms={}",
            jiff::Timestamp::now(),
            took.as_millis()
        );
        for (name, number) in numbers {
            line.push_str(&format!(" {name}={number}"));
        }
        line.push('\n');
        self.append(&line);
    }

    fn append(&self, line: &str) {
        let Ok(_writing) = self.writing.lock() else {
            return;
        };
        // A log that cannot be moved aside or written must never stop the app.
        if fs::metadata(&self.path).is_ok_and(|meta| meta.len() >= self.max_bytes) {
            let older = self.path.with_extension("log.1");
            let _ = fs::remove_file(&older);
            let _ = fs::rename(&self.path, &older);
        }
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

/// The log of the app beside the archive in `folder`, set once at start: a second call changes nothing, and
/// without the folder nothing is logged.
pub fn to_file(folder: &Path) {
    let _ = fs::create_dir_all(folder);
    let _ = LOG.set(Log::new(folder.join(FILE), MAX_BYTES));
}

/// `None` before `to_file`.
pub fn file() -> Option<PathBuf> {
    LOG.get().map(|log| log.path().to_path_buf())
}

/// Logs what failed, with the place that called this.
#[track_caller]
pub fn problem(what: &'static str) {
    #[cfg(test)]
    told::note(what);
    if let Some(log) = LOG.get() {
        log.write(Location::caller(), what, None);
    }
}

/// Something failed with a kind worth telling, such as "database" or "not found".
#[track_caller]
pub fn problem_of(what: &'static str, kind: &'static str) {
    #[cfg(test)]
    told::note(what);
    if let Some(log) = LOG.get() {
        log.write(Location::caller(), what, Some(kind));
    }
}

/// Logs how long a step took, under its fixed name.
pub fn timing(step: &'static str, took: Duration) {
    timing_of(step, took, &[]);
}

/// How long a step took, with its numbers: counts, bytes, pages. Never a value of the archive.
pub fn timing_of(step: &'static str, took: Duration, numbers: &[Number]) {
    if let Some(log) = LOG.get() {
        log.write_timing(step, took, numbers);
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

/// A seam of the tests: what this thread told as a problem, so a test sees that a failure reached the log. Per
/// thread, since the tests run side by side.
#[cfg(test)]
pub mod told {
    use std::cell::RefCell;

    thread_local! {
        static TOLD: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }

    pub(super) fn note(what: &'static str) {
        TOLD.with(|told| told.borrow_mut().push(what));
    }

    /// What this thread told since the last call. The list starts anew.
    pub fn taken() -> Vec<&'static str> {
        TOLD.with(|told| told.borrow_mut().drain(..).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_holds_the_time_the_place_and_what_failed_and_no_value() {
        let dir = tempfile::tempdir().unwrap();
        let log = Log::new(dir.path().join(FILE), MAX_BYTES);
        // The values of a document must never reach the log.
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
    fn a_timing_line_holds_its_fixed_name_and_numbers_and_no_other_text() {
        let dir = tempfile::tempdir().unwrap();
        let log = Log::new(dir.path().join(FILE), MAX_BYTES);
        log.write_timing(
            "mail.fetch",
            Duration::from_millis(312),
            &[("bytes", 48_211)],
        );
        log.write_timing("mail.heads", Duration::from_micros(900), &[]);
        let text = fs::read_to_string(log.path()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        let words: Vec<&str> = lines[0].split(' ').collect();
        assert!(words[0].parse::<jiff::Timestamp>().is_ok(), "{}", lines[0]);
        assert_eq!(
            words[1..],
            ["timing", "mail.fetch", "ms=312", "bytes=48211"]
        );
        assert!(
            lines[1].ends_with(" timing mail.heads ms=0"),
            "{}",
            lines[1]
        );
        // Whatever a step logs: after the time stand the mark, the name of the step and pairs of a name and a
        // number, and the names are of the code (lower case letters, digits, dots and underscores).
        let of_code = |name: &str| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_')
        };
        for line in lines {
            let mut words = line.split(' ').skip(1);
            assert_eq!(words.next(), Some(TIMING));
            assert!(words.next().is_some_and(of_code), "{line}");
            for pair in words {
                let (name, number) = pair.split_once('=').unwrap();
                assert!(of_code(name), "{line}");
                assert!(number.parse::<u64>().is_ok(), "{line}");
            }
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
