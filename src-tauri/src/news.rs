//! What is new for Start since the owner looked last: the documents that came, with one line of what the archive did
//! with each, and the recurring payments a new statement shows as dearer. Read from the archive each time. When the
//! owner looked last belongs to the computer, so the window says it.

use jiff::{Timestamp, ToSpan};
use rusqlite::{Connection, OptionalExtension};

use crate::days::{german_or_stored, local_day};
use crate::documents::DocumentState;
use crate::recurring::{self, Change, Recurring};
use crate::statements;

/// Without a last look, as after the first start, the news are those of the last week.
const FIRST_LOOK_DAYS: i64 = 7;
/// A price that rose longer than this before its statement came is of the past, as in an import of old statements.
const MAX_DAYS_BEFORE_IT_CAME: i32 = 62;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameIn {
    pub document: i64,
    pub name: String,
    pub state: DocumentState,
    /// What the archive did with it, in German.
    pub line: String,
    /// When it came, as stored.
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dearer {
    pub booking: i64,
    pub name: String,
    /// "seit Oktober 2026 2,00 € mehr".
    pub line: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct News {
    /// How many documents came since.
    pub came: u32,
    /// The last documents, the newest first: those that came since, or without any the last ones before.
    pub documents: Vec<CameIn>,
    pub dearer: Vec<Dearer>,
}

/// The news since `since`, at most `most` documents of them.
pub fn news(
    conn: &Connection,
    now: Timestamp,
    since: Option<Timestamp>,
    most: u32,
) -> rusqlite::Result<News> {
    let since = since.unwrap_or_else(|| {
        now.checked_sub((FIRST_LOOK_DAYS * 24).hours())
            .unwrap_or(now)
    });
    // Seconds and no text: a stored moment with a fraction would sort before one without.
    let came: u32 = conn.query_row(
        "SELECT count(*) FROM documents WHERE unixepoch(imported_at, 'subsec') > ?1",
        [seconds(since)],
        |row| row.get(0),
    )?;
    let shown = if came == 0 { most } else { came.min(most) };
    let documents = last_documents(conn, shown)?;
    Ok(News {
        came,
        documents,
        dearer: dearer(conn, now, since)?,
    })
}

#[allow(clippy::cast_precision_loss)] // The milliseconds of a date lie far below 2^53.
fn seconds(at: Timestamp) -> f64 {
    at.as_millisecond() as f64 / 1000.0
}

fn last_documents(conn: &Connection, most: u32) -> rusqlite::Result<Vec<CameIn>> {
    let read: Vec<(i64, String, String, String, Option<String>)> = conn
        .prepare(
            "SELECT d.id, coalesce(d.name, d.original_name), d.state, d.imported_at,
                (SELECT min(b.day) FROM links l JOIN bookings b ON b.id = l.booking_id WHERE l.document_id = d.id AND l.undone_at IS NULL)
             FROM documents d ORDER BY unixepoch(d.imported_at, 'subsec') DESC, d.id DESC LIMIT ?1",
        )?
        .query_map([most], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    read.into_iter()
        .map(|(document, name, state, at, paid)| {
            let state = DocumentState::from_code(&state);
            Ok(CameIn {
                document,
                name,
                state,
                line: what_was_done(conn, document, state, paid.as_deref())?,
                at,
            })
        })
        .collect()
}

fn what_was_done(
    conn: &Connection,
    document: i64,
    state: DocumentState,
    paid: Option<&str>,
) -> rusqlite::Result<String> {
    Ok(match (state, paid) {
        (DocumentState::Waiting | DocumentState::Held, _) => "wartet auf Prüfung".to_owned(),
        (DocumentState::Open, _) => "wird gelesen".to_owned(),
        (DocumentState::Filed, Some(day)) => format!("bezahlt am {}", german_or_stored(day)),
        (DocumentState::Filed, None) => match statements::difference_of(conn, document)? {
            Some(check) => {
                let bookings = if check.count == 1 {
                    "1 Buchung".to_owned()
                } else {
                    format!("{} Buchungen", check.count)
                };
                let agrees =
                    check.opening.value() + check.bookings.value() == check.closing.value();
                let word = if agrees {
                    "stimmt mit der Bank"
                } else {
                    "stimmt nicht mit der Bank"
                };
                format!("{bookings}, {word}")
            }
            None => "abgelegt".to_owned(),
        },
    })
}

/// The running payments whose amount rose with a booking of a statement that came since.
fn dearer(conn: &Connection, now: Timestamp, since: Timestamp) -> rusqlite::Result<Vec<Dearer>> {
    let today = now.to_zoned_datetime(jiff::tz::TimeZone::system()).date();
    let mut out = Vec::new();
    for run in recurring::found(conn, today)? {
        let Some(change) = run.change.filter(|_| !run.incoming && !run.ended) else {
            continue;
        };
        if change.more_cents <= 0 {
            continue;
        }
        let Some((booking, at)) = changed_by(conn, &run, change)? else {
            continue;
        };
        let of_these_days = local_day(&at)
            .is_some_and(|came| (came - change.day).get_days() <= MAX_DAYS_BEFORE_IT_CAME);
        let is_new = at.parse::<Timestamp>().is_ok_and(|at| at > since);
        if is_new && of_these_days {
            out.push(Dearer {
                booking,
                name: run.name.clone(),
                line: run.change_text().unwrap_or_default(),
            });
        }
    }
    Ok(out)
}

/// The booking that changed the amount, and when its statement came. None for one without a statement.
fn changed_by(
    conn: &Connection,
    run: &Recurring,
    change: Change,
) -> rusqlite::Result<Option<(i64, String)>> {
    let mut statement = conn.prepare_cached(
        "SELECT b.day, d.imported_at FROM bookings b JOIN statements s ON s.id = b.statement_id JOIN documents d ON d.id = s.document_id WHERE b.id = ?1",
    )?;
    // The newest first: a change is among the last payments.
    for booking in run.bookings.iter().rev() {
        let read: Option<(String, String)> = statement
            .query_row([booking], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?;
        if let Some((day, at)) = read
            && day == change.day.to_string()
        {
            return Ok(Some((*booking, at)));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests;
