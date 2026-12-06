//! Whether a document is the double of another, or a part of a whole.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};

use super::{DUPLICATE, Judged, Outcome, Seen, cents, chosen_of};
use crate::kinds::Kind;

impl Judged<'_> {
    pub(super) fn double(&self, amountless: bool) -> rusqlite::Result<Outcome> {
        let outcome = |passed, detail: String| Outcome::of(DUPLICATE, None, passed, detail);
        let Some(key) = identity(self.kind, &self.chosen) else {
            return Ok(if amountless {
                // The same mail is known by its content.
                outcome(true, "Ohne Betrag zählt kein Geld doppelt.".into())
            } else {
                outcome(
                    false,
                    "Ohne Absender, Nummer oder Datum lässt sich ein Doppel nicht ausschließen."
                        .into(),
                )
            });
        };
        if duplicate_of(self.conn, self.document, self.kind, &key)?.is_some() {
            return Ok(outcome(
                false,
                "Ein anderes Dokument hat denselben Absender, dieselbe Nummer und denselben Betrag."
                    .into(),
            ));
        }
        Ok(match whole_of(self.conn, self.document)? {
            Some(whole) => outcome(true, part_detail(self.conn, whole)?),
            None => outcome(true, "Kein anderes Dokument gleicht ihm.".into()),
        })
    }
}

fn folded(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The keys under which two documents are the same: sender, number and gross of an invoice (the date instead of a
/// missing number), employer and month of a payslip.
fn identity(kind: Kind, chosen: &BTreeMap<String, Seen>) -> Option<Vec<String>> {
    let get = |field: &str| chosen.get(field).map(|seen| folded(&seen.value));
    match kind {
        Kind::Invoice | Kind::Receipt => {
            let second = get("invoice_number").or_else(|| get("invoice_date"))?;
            Some(vec![get("sender")?, second, get("gross")?])
        }
        Kind::Payslip => Some(vec![get("employer")?, get("period")?]),
        _ => None,
    }
}

/// Another document of the same kind with the same identity, if there is one. How long the search took goes to
/// the log.
fn duplicate_of(
    conn: &Connection,
    document: i64,
    kind: Kind,
    key: &[String],
) -> rusqlite::Result<Option<i64>> {
    let since = std::time::Instant::now();
    let others: Vec<i64> = conn
        .prepare("SELECT id FROM documents WHERE id <> ?1 AND kind = ?2 ORDER BY id")?
        .query_map(params![document, kind.code()], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    // More documents than the type holds are logged as its most.
    let compared = u64::try_from(others.len()).unwrap_or(u64::MAX);
    let mut same = None;
    for other in others {
        if identity(kind, &chosen_of(conn, other)?).as_deref() == Some(key) {
            same = Some(other);
            break;
        }
    }
    crate::log::timing_of("check.duplicate", since.elapsed(), &[("others", compared)]);
    Ok(same)
}

/// The invoice a document is a part of: the whole of a ride and its tip took this invoice's booking and one more,
/// so the two invoices name one payment and its money counts once, in its bookings.
pub fn whole_of(conn: &Connection, document: i64) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT document_id FROM links WHERE undone_at IS NULL AND rule = ?1 AND json_extract(inputs, '$.whole_of') = ?2
         ORDER BY id LIMIT 1",
        params![crate::links::RULE_PARTS, document],
        |row| row.get(0),
    )
    .optional()
}

/// What the duplicate check says of a document that is a part of a whole.
fn part_detail(conn: &Connection, whole: i64) -> rusqlite::Result<String> {
    let name: String = conn.query_row(
        "SELECT coalesce(name, original_name) FROM documents WHERE id = ?1",
        [whole],
        |row| row.get(0),
    )?;
    let gross = cents(&chosen_of(conn, whole)?, "gross")
        .map(|gross| format!(" über {gross}"))
        .unwrap_or_default();
    Ok(format!(
        "Kein Doppel, aber Teil der Rechnung „{name}“{gross}. Das Geld zählt einmal."
    ))
}

/// The duplicate check of a filed part names its whole as soon as the rules found it, without waiting for the next
/// time the document is checked.
pub fn name_part(conn: &Connection, document: i64) -> rusqlite::Result<()> {
    if let Some(whole) = whole_of(conn, document)? {
        conn.execute(
            "UPDATE field_checks SET detail = ?3 WHERE document_id = ?1 AND check_id = ?2 AND passed = 1",
            params![document, DUPLICATE, part_detail(conn, whole)?],
        )?;
    }
    Ok(())
}
