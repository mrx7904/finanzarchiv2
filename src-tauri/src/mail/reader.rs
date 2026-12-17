//! The mailboxes are read in the background: a round at start and every 15 minutes, one
//! mailbox after the other. A mail looked at is a row of `mail_messages`, its PDFs wait in
//! `Mail-Eingang` beside the archive until the intake took them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

pub use super::hints::{HINT_SIGNAL, apply_hints, hint_for, replace_mail_pdfs};
use super::round::{self, Looked, Place};
use super::secrets::Secrets;
use super::{MailError, MailboxError};
use crate::archive::Opened;
use crate::changes::Action;
use crate::documents::Source;
use crate::intake::Intake;
use crate::kinds::Kind;
use crate::ollama::LocalModel;

/// The folder beside the archive where the files of mails wait for the intake.
pub const STAGING: &str = "Mail-Eingang";
/// The folder of the staged files of a mail is named by this many letters of the hash of the mail.
pub const FOLDER_LETTERS: usize = 16;
const EVERY: Duration = Duration::from_secs(15 * 60);
const FIRST_AFTER: Duration = Duration::from_secs(60);
/// The longest a round may read one mailbox, the local model included. What it noted stays taken.
const ROUND_LIMIT: Duration = Duration::from_secs(20 * 60);
const CONNECT_LIMIT: Duration = Duration::from_secs(30);

/// A lock of its own that a panic poisoned is skipped: what it guards is a count of the running app.
pub struct Reader {
    archive: Arc<Mutex<Opened>>,
    intake: Arc<Intake>,
    model: Option<Arc<dyn LocalModel>>,
    secrets: Box<dyn Secrets>,
    busy: AtomicBool,
    waits: Waits,
    /// In how many rounds the model failed on a mail, by its hash, while the app runs.
    failures: Mutex<HashMap<String, u32>>,
}

/// How a mailbox's turn in a round ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Read {
    /// Every new mail was looked at.
    Through,
    /// The round's time ran out after some mails. The next round goes on where this one stopped.
    Cut,
}

impl Reader {
    pub fn new(
        archive: Arc<Mutex<Opened>>,
        intake: Arc<Intake>,
        model: Option<Arc<dyn LocalModel>>,
        secrets: Box<dyn Secrets>,
    ) -> Arc<Self> {
        Arc::new(Self {
            archive,
            intake,
            model,
            secrets,
            busy: AtomicBool::new(false),
            waits: Waits::default(),
            failures: Mutex::default(),
        })
    }

    /// A round after `FIRST_AFTER`, then one every `EVERY`.
    pub fn start(self: &Arc<Self>) {
        let me = Arc::clone(self);
        std::thread::spawn(move || {
            std::thread::sleep(FIRST_AFTER);
            loop {
                // A panic ends the round, not the reading of mail. It is logged by the hook.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| me.round()));
                std::thread::sleep(EVERY);
            }
        });
    }

    /// Reads every mailbox once. Returns `false` when a round was running already.
    pub fn round(&self) -> bool {
        if self.busy.swap(true, Ordering::SeqCst) {
            return false;
        }
        // Not busy any more however the round ends, also by a panic.
        struct Done<'a>(&'a AtomicBool);
        impl Drop for Done<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::SeqCst);
            }
        }
        let _done = Done(&self.busy);
        // The model stays loaded between the mails of the round and gets its short time back after it.
        let _work = crate::ollama::at_work(self.model.as_ref());
        // What a round cannot tidy, the next round tries again: the files wait, nothing is lost.
        if self.with_archive(tidy).is_none() {
            crate::log::problem("Mail-Eingang ließ sich nicht aufräumen");
        }
        let Some(mailboxes) = self.with_archive(|conn, _| super::list(conn)) else {
            crate::log::problem("Die Postfächer ließen sich nicht lesen");
            return true;
        };
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            crate::log::problem("Die Runde durch die Postfächer ließ sich nicht beginnen");
            return true;
        };
        for mailbox in mailboxes {
            self.waits.forget();
            let outcome = runtime.block_on(self.read_one(mailbox.id, &mailbox.address));
            self.waits.log();
            self.tell(mailbox.id, &outcome);
        }
        true
    }

    /// Writes how the turn of a mailbox ended where the owner sees the mailbox. What cannot be written is told in
    /// the log, since the mailbox is where the owner would see it.
    fn tell(&self, mailbox: i64, outcome: &Result<Read, MailboxError>) {
        let through = matches!(outcome, Ok(Read::Through));
        let problem = outcome.as_ref().err().map(ToString::to_string);
        let written = self.with_archive(|conn, _| {
            conn.execute(
                "UPDATE mailboxes SET problem = ?2, checked_at = ?3, read_at = CASE WHEN ?4 THEN ?3 ELSE read_at END WHERE id = ?1",
                params![mailbox, problem, Timestamp::now().to_string(), through],
            )
        });
        if written.is_none() {
            crate::log::problem("Der Stand eines Postfachs ließ sich nicht schreiben");
        }
    }

    async fn read_one(&self, id: i64, address: &str) -> Result<Read, MailboxError> {
        let password = self
            .secrets
            .get(address)
            .map_err(|_| MailboxError::KeychainRefused)?
            .ok_or(MailboxError::NoPassword)?;
        let place = self
            .with_archive(|conn, _| place_of(conn, id))
            .ok_or(MailboxError::Database)?;
        let since = since_at(Timestamp::now(), &jiff::tz::TimeZone::system());
        let looked_before = self.looked_at(id);
        let mut ledger = ArchiveLedger {
            reader: self,
            mailbox: id,
        };
        let stream = tokio::time::timeout(CONNECT_LIMIT, super::connect_gmail())
            .await
            .map_err(|_| MailError::Timeout)??;
        // A half-open connection would block the read for good, and every later round with it.
        let Ok(read) = tokio::time::timeout(
            ROUND_LIMIT,
            round::read(
                stream,
                address,
                &password,
                &place,
                since,
                self.model.as_deref(),
                &mut ledger,
            ),
        )
        .await
        else {
            // A first round through a year of mail takes longer than the limit: when it got on, it is no problem,
            // the next round goes on from the batch it reached. The place stays before a mail that waits for the
            // model alone, so mails looked at count too.
            let reached = self
                .with_archive(|conn, _| place_of(conn, id))
                .unwrap_or_default();
            let looked = self.looked_at(id);
            return if reached != place || looked != looked_before {
                Ok(Read::Cut)
            } else {
                Err(MailError::Timeout.into())
            };
        };
        let (left, _) = read?;
        // A place that cannot be kept is kept by the next round, which passes the mails of this one as known.
        let _ = self.with_archive(|conn, _| keep_place(conn, id, &left));
        Ok(Read::Through)
    }

    /// How many mails of a mailbox were looked at so far, `None` where the archive does not say.
    fn looked_at(&self, mailbox: i64) -> Option<u32> {
        self.with_archive(|conn, _| totals(conn, mailbox))
            .map(|totals| totals.looked)
    }

    /// Runs `run` on the archive with the staging folder beside it. `None` while the archive is not open, and for a
    /// query that failed: every caller says beside its call what it takes that for.
    fn with_archive<T>(
        &self,
        run: impl FnOnce(&Connection, &Path) -> rusqlite::Result<T>,
    ) -> Option<T> {
        let asked = std::time::Instant::now();
        let guard = crate::archive::lock(&self.archive);
        self.waits.count(asked.elapsed());
        let Opened::Ready(ready) = &*guard else {
            return None;
        };
        let staging = ready
            .path()
            .parent()
            .map_or_else(|| PathBuf::from(STAGING), |dir| dir.join(STAGING));
        run(ready.connection(), &staging).ok()
    }
}

/// The day a first round reaches back to from `now`: `round::REACH_DAYS` before the owner's day in `zone`, never the
/// day of UTC (`knowledge/conventions.md`, "The owner's day").
fn since_at(now: Timestamp, zone: &jiff::tz::TimeZone) -> jiff::civil::Date {
    let today = now.to_zoned_datetime(zone.clone()).date();
    today
        .checked_sub(jiff::Span::new().days(round::REACH_DAYS))
        .unwrap_or(today)
}

/// How long the round of a mailbox waited for the archive, how often it asked for it and how often the wait was over
/// `archive::SLOW_LOCK`.
#[derive(Default)]
struct Waits {
    micros: AtomicU64,
    asked: AtomicU64,
    slow: AtomicU64,
}

impl Waits {
    fn count(&self, waited: Duration) {
        self.micros.fetch_add(
            u64::try_from(waited.as_micros()).unwrap_or(u64::MAX),
            Ordering::Relaxed,
        );
        self.asked.fetch_add(1, Ordering::Relaxed);
        if waited > crate::archive::SLOW_LOCK {
            self.slow.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// The count starts anew before a mailbox is read.
    fn forget(&self) {
        self.taken();
    }

    /// One line of the log, and the count starts anew.
    fn log(&self) {
        let [micros, asked, slow] = self.taken();
        crate::log::timing_of(
            "mail.lock",
            Duration::from_micros(micros),
            &[("asked", asked), ("slow", slow)],
        );
    }

    fn taken(&self) -> [u64; 3] {
        [&self.micros, &self.asked, &self.slow].map(|count| count.swap(0, Ordering::Relaxed))
    }
}

/// The ledger of a round in the archive: what it knows and where a mail looked at goes.
struct ArchiveLedger<'a> {
    reader: &'a Reader,
    mailbox: i64,
}

impl round::Ledger for ArchiveLedger<'_> {
    fn known(&self, hash: &str) -> Result<bool, MailError> {
        self.reader
            .with_archive(|conn, _| is_known(conn, hash))
            .ok_or(MailError::Archive)
    }

    fn paid_before(&self, code: &str) -> Result<bool, MailError> {
        self.reader
            .with_archive(|conn, _| paid_before(conn, code))
            .ok_or(MailError::Archive)
    }

    fn orders_read(&self, hash: &str) -> Result<bool, MailError> {
        self.reader
            .with_archive(|conn, _| orders_read(conn, hash))
            .ok_or(MailError::Archive)
    }

    fn failed(&mut self, hash: &str) -> u32 {
        let Ok(mut failures) = self.reader.failures.lock() else {
            return 1;
        };
        let count = failures.entry(hash.to_owned()).or_default();
        *count += 1;
        *count
    }

    fn note(&mut self, looked: &Looked) -> Result<(), MailError> {
        if let Ok(mut failures) = self.reader.failures.lock() {
            failures.remove(&looked.hash);
        }
        let mailbox = self.mailbox;
        let kept = self.reader.with_archive(|conn, staging| {
            Ok(keep(conn, staging, mailbox, looked, Timestamp::now()))
        });
        match kept {
            Some(Ok(paths)) => {
                if !paths.is_empty() {
                    self.reader.intake.wake();
                }
                Ok(())
            }
            _ => {
                crate::log::problem("Eine Mail ließ sich nicht übernehmen");
                Err(MailError::Archive)
            }
        }
    }

    fn note_orders(&mut self, hash: &str, orders: &[crate::orders::Order]) {
        // Orders that cannot be kept are read again by the next round: the mail does not count as read for them.
        let _ = self
            .reader
            .with_archive(|conn, _| crate::orders::note(conn, hash, orders, Timestamp::now()));
    }

    fn reached(&mut self, place: &Place) {
        let mailbox = self.mailbox;
        // A place that cannot be kept costs the next round the heads of this batch, which it passes as known.
        let _ = self
            .reader
            .with_archive(|conn, _| keep_place(conn, mailbox, place));
    }
}

pub fn place_of(conn: &Connection, id: i64) -> rusqlite::Result<Place> {
    conn.query_row(
        "SELECT folder, uid_validity, last_uid FROM mailboxes WHERE id = ?1",
        [id],
        |row| {
            Ok(Place {
                folder: row.get(0)?,
                uid_validity: row.get(1)?,
                last_uid: row.get(2)?,
            })
        },
    )
}

fn keep_place(conn: &Connection, mailbox: i64, place: &Place) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE mailboxes SET folder = ?2, uid_validity = ?3, last_uid = ?4 WHERE id = ?1",
        params![mailbox, place.folder, place.uid_validity, place.last_uid],
    )
}

pub fn is_known(conn: &Connection, hash: &str) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM mail_messages WHERE message_hash = ?1",
            [hash],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Why a mail was not kept.
#[derive(Debug, thiserror::Error)]
pub enum KeepError {
    #[error("Mail-Eingang: Datei")]
    Staging(#[from] std::io::Error),
    #[error("Mail-Eingang: Datenbank")]
    Database(#[from] rusqlite::Error),
}

/// Writes the files of a mail to the staging folder and keeps the mail with its orders and the jobs of its files, in
/// one change of the rule `mail.kept`. Returns their paths. The files go to the intake at once: a mail kept is known
/// and never looked at again, so it must not be kept without them. A mail not kept is looked at again by the next
/// round, and `tidy` removes what was staged of it.
pub fn keep(
    conn: &Connection,
    staging: &Path,
    mailbox: i64,
    looked: &Looked,
    now: Timestamp,
) -> Result<Vec<PathBuf>, KeepError> {
    let paths = stage_files(staging, looked)?;
    crate::changes::by_rule(conn, Action::NoteMail, Action::NoteMail.code(), |conn| {
        crate::documents::in_savepoint(conn, || {
            conn.execute(
                "INSERT INTO mail_messages (mailbox_id, message_hash, received_at, looked_at, verdict, taken, kind, paypal_code)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) ON CONFLICT (message_hash) DO NOTHING",
                params![
                    mailbox,
                    looked.hash,
                    looked.received_at,
                    now.to_string(),
                    looked.verdict,
                    i64::try_from(paths.len()).unwrap_or(0),
                    looked.kind.map(Kind::code),
                    looked.paypal_code
                ],
            )?;
            crate::orders::note(conn, &looked.hash, &looked.orders, now)?;
            crate::intake::jobs::enqueue(conn, &paths, Source::Mail, now)
        })
    })?;
    Ok(paths)
}

/// Writes the files of a mail into its folder of the staging folder, a name taken there with a number before it.
fn stage_files(staging: &Path, looked: &Looked) -> std::io::Result<Vec<PathBuf>> {
    if looked.files.is_empty() {
        return Ok(Vec::new());
    }
    let dir = staging.join(&looked.hash[..FOLDER_LETTERS]);
    std::fs::create_dir_all(&dir)?;
    let mut paths = Vec::new();
    for (name, bytes) in &looked.files {
        let path = free_path(&dir, name);
        std::fs::write(&path, bytes)?;
        paths.push(path);
    }
    Ok(paths)
}

fn free_path(dir: &Path, name: &str) -> PathBuf {
    let mut path = dir.join(name);
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{n} {name}"));
        n += 1;
    }
    path
}

/// Removes the staged files the intake took already (every job past `queued`), and empty folders.
pub fn tidy(conn: &Connection, staging: &Path) -> rusqlite::Result<()> {
    let Ok(dirs) = std::fs::read_dir(staging) else {
        return Ok(());
    };
    let mut waiting =
        conn.prepare("SELECT 1 FROM intake_jobs WHERE path = ?1 AND stage = 'queued' LIMIT 1")?;
    for dir in dirs.flatten() {
        let Ok(files) = std::fs::read_dir(dir.path()) else {
            continue;
        };
        for file in files.flatten() {
            let path = file.path();
            if waiting
                .query_row([path.to_string_lossy()], |_| Ok(()))
                .optional()?
                .is_none()
            {
                // What cannot be removed now is tried again by the next round.
                let _ = std::fs::remove_file(&path);
            }
        }
        // Only an empty folder goes: the system refuses to remove one that still holds a file.
        let _ = std::fs::remove_dir(dir.path());
    }
    Ok(())
}

pub fn paid_before(conn: &Connection, code: &str) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM mail_messages WHERE paypal_code = ?1 AND taken > 0 LIMIT 1",
            [code],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Whether the orders of a mail were read. A mail that was never looked at has none to read.
pub fn orders_read(conn: &Connection, hash: &str) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            "SELECT orders_read FROM mail_messages WHERE message_hash = ?1",
            [hash],
            |row| row.get::<_, bool>(0),
        )
        .optional()?
        .unwrap_or(true))
}

/// What a mailbox gave so far: how many mails were looked at and how many of them taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    pub looked: u32,
    pub taken: u32,
}

pub fn totals(conn: &Connection, mailbox: i64) -> rusqlite::Result<Totals> {
    conn.query_row(
        "SELECT count(*), count(*) FILTER (WHERE taken > 0) FROM mail_messages WHERE mailbox_id = ?1",
        [mailbox],
        |row| {
            Ok(Totals {
                looked: row.get(0)?,
                taken: row.get(1)?,
            })
        },
    )
}

#[cfg(test)]
mod tests;
