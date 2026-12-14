//! Catching up: documents an older version of the checks decided, or never checked, are checked again.

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

use super::{DEDUCTIONS, RULE_STATEMENT, SUM, decide, payslip_adds_up_by_code};

/// Once: the payslips that wait are checked again with the sum of the code's values, and a deduction only the
/// model gave beside a sum the code's values make is taken away. A slip the owner holds stays. Returns how many
/// were opened again.
pub fn recheck_payslips_once(conn: &Connection) -> rusqlite::Result<usize> {
    const DONE: &str = "checks.payslips_by_code";
    let done: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [DONE], |row| {
            row.get(0)
        })
        .optional()?;
    if done.is_some() {
        return Ok(0);
    }
    let payslips: Vec<i64> = conn
        .prepare("SELECT id FROM documents WHERE kind = 'payslip'")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut opened = 0;
    for document in payslips {
        if !payslip_adds_up_by_code(conn, document)? {
            continue;
        }
        drop_guessed_deductions(conn, document)?;
        opened += conn.execute(
            "UPDATE documents SET state = 'open' WHERE id = ?1 AND state = 'waiting'
             AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = ?1 AND v.reader = 'owner' AND v.field = 'hold' AND v.value = '1')",
            [document],
        )?;
    }
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, '1') ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        [DONE],
    )?;
    Ok(opened)
}

/// The deductions only the model gave, where neither the code nor the owner gave them, go.
fn drop_guessed_deductions(conn: &Connection, payslip: i64) -> rusqlite::Result<()> {
    for field in DEDUCTIONS {
        let by_code: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM field_values WHERE document_id = ?1 AND field = ?2 AND (reader LIKE 'code:%' OR reader = 'owner'))",
            params![payslip, field],
            |row| row.get(0),
        )?;
        if !by_code {
            conn.execute(
                "DELETE FROM field_values WHERE document_id = ?1 AND field = ?2 AND reader LIKE 'model:%'",
                params![payslip, field],
            )?;
        }
    }
    Ok(())
}

/// The statements filed without checks (`file.statement:1`) are checked again once their bookings are read: the
/// old decision is marked undone, which the check `check:undone` does not count, and the document waits for a job
/// at the stage `read`. Returns how many.
pub fn supersede_statement_rule(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let tx = conn.unchecked_transaction()?;
    let documents: Vec<i64> = tx
        .prepare(
            "SELECT DISTINCT document_id FROM decisions WHERE rule = ?1 AND undone_at IS NULL",
        )?
        .query_map([RULE_STATEMENT], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute(
        "UPDATE decisions SET undone_at = ?2 WHERE rule = ?1 AND undone_at IS NULL",
        params![RULE_STATEMENT, now.to_string()],
    )?;
    for document in &documents {
        tx.execute(
            "UPDATE documents SET state = 'open' WHERE id = ?1",
            [document],
        )?;
    }
    tx.commit()?;
    Ok(documents.len())
}

/// The waiting documents whose sum failed only for want of a tax are decided again: a net equal to the gross needs
/// none. A document the owner holds is left. Returns how many were filed.
pub fn recheck_missing_tax(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let documents: Vec<i64> = conn
        .prepare(
            "SELECT DISTINCT c.document_id FROM field_checks c JOIN documents d ON d.id = c.document_id
             WHERE d.state = 'waiting' AND c.check_id = ?1 AND c.passed = 0 AND c.detail LIKE 'Netto oder Steuer fehlt%'
             AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.reader = 'owner' AND v.field = 'hold' AND v.value = '1')
             AND NOT EXISTS (SELECT 1 FROM intake_jobs j WHERE j.document_id = d.id AND j.stage NOT IN ('filed', 'waiting', 'failed'))",
        )?
        .query_map([SUM], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut filed = 0;
    for document in documents {
        if decide(conn, document, now)?.filed() {
            filed += 1;
        }
    }
    Ok(filed)
}

/// The documents of an older archive that were never checked get a job at the stage `read`, so the model reads
/// what code left and the checks decide. Returns how many.
pub fn requeue_unchecked(
    conn: &Connection,
    root: &std::path::Path,
    now: Timestamp,
) -> rusqlite::Result<usize> {
    // Read inside the change, so every document read still has its row when its job is written: the foreign key of
    // the job refuses one that is gone.
    let tx = conn.unchecked_transaction()?;
    let documents: Vec<(i64, String)> = tx
        .prepare(
            "SELECT id, original_name FROM documents d WHERE state = 'open' AND text_state IS NOT NULL
             AND NOT EXISTS (SELECT 1 FROM intake_jobs j WHERE j.document_id = d.id AND j.stage NOT IN ('filed', 'waiting', 'failed'))",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, name) in &documents {
        let (path, _) = crate::documents::stored_of(&tx, root, *id)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let path = path.to_string_lossy().into_owned();
        tx.execute(
            // `known` is 1: a document read again does not count as taken in today.
            "INSERT INTO intake_jobs (source, path, name, stage, document_id, known, created_at, updated_at) VALUES ('dialog', ?1, ?2, 'read', ?3, 1, ?4, ?4)",
            params![path, name, id, now.to_string()],
        )?;
    }
    tx.commit()?;
    Ok(documents.len())
}

#[cfg(test)]
mod tests;
