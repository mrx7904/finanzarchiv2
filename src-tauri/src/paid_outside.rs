//! An invoice paid from an account the archive has no statements of: a credit card without statements, an
//! account at another bank. The owner says so at the open invoice, no rule does. The invoice then counts as paid, and
//! its amount as spending of the owner on the day of the invoice, since no booking of the archive carries it
//! (knowledge/decision-payments.md, "What the open invoices showed").

use std::collections::HashMap;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use crate::invoices::date_of;

pub const RULE: &str = "paid-outside.owner:1";

/// German, for the owner.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("Diese Rechnung ist schon bezahlt oder keine abgelegte Rechnung mit Betrag.")]
    Invoice,
}

#[derive(Debug, thiserror::Error)]
pub enum MarkError {
    #[error(transparent)]
    Refused(#[from] Refused),
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

/// It must be a filed invoice with a gross that nothing paid yet, neither a booking, a receipt, another person nor this decision, and no credit note. The
/// row keeps the gross and the day of the invoice as they stand now, which the evaluations count. Returns the gross.
pub fn mark(conn: &Connection, document: i64, now: Timestamp) -> Result<i64, MarkError> {
    let tx = conn.unchecked_transaction()?;
    let imported: Option<String> = tx
        .query_row(
            "SELECT imported_at FROM documents d WHERE d.id = ?1 AND d.kind = 'invoice' AND d.state = 'filed'
             AND NOT EXISTS (SELECT 1 FROM links l WHERE l.document_id = d.id AND l.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM receipts_of r WHERE r.invoice_id = d.id AND r.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM paid_by o WHERE o.document_id = d.id AND o.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM paid_outside o WHERE o.document_id = d.id AND o.undone_at IS NULL)",
            [document],
            |row| row.get(0),
        )
        .optional()?;
    let Some(imported) = imported else {
        return Err(Refused::Invoice.into());
    };
    let chosen = crate::checks::chosen_of(&tx, document)?;
    let get = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
    let gross = get("gross")
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|gross| *gross > 0);
    let dated = get("invoice_date")
        .and_then(|value| date_of(&value))
        .or_else(|| date_of(&imported));
    let (Some(gross), Some(dated), false) = (
        gross,
        dated,
        chosen.contains_key(crate::readers::means::CREDIT_NOTE),
    ) else {
        return Err(Refused::Invoice.into());
    };
    tx.execute(
        "INSERT INTO paid_outside (document_id, cents, day, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            document,
            gross,
            dated.to_string(),
            RULE,
            json!({ "gross": gross, "day": dated.to_string() }).to_string(),
            now.to_string()
        ],
    )?;
    crate::links::forget_question(&tx, document)?;
    tx.commit()?;
    Ok(gross)
}

/// "Rückgängig". The undone decision stays, as every decision does. Returns whether there was one.
pub fn undo(conn: &Connection, document: i64, now: Timestamp) -> rusqlite::Result<bool> {
    let changed = conn.execute(
        "UPDATE paid_outside SET undone_at = ?2 WHERE document_id = ?1 AND undone_at IS NULL",
        params![document, now.to_string()],
    )?;
    Ok(changed > 0)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marked {
    /// The day of the invoice, on which its amount counts as spending.
    pub day: Option<Date>,
    /// The gross as it stood when the owner decided.
    pub cents: i64,
    pub decided_at: String,
}

/// By document.
pub fn marked(conn: &Connection) -> rusqlite::Result<HashMap<i64, Marked>> {
    let rows: Vec<(i64, String, i64, String)> = conn
        .prepare(
            "SELECT document_id, day, cents, decided_at FROM paid_outside WHERE undone_at IS NULL",
        )?
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .map(|(document, on, cents, decided_at)| {
            (
                document,
                Marked {
                    day: date_of(&on),
                    cents,
                    decided_at,
                },
            )
        })
        .collect())
}

#[cfg(test)]
mod tests;
