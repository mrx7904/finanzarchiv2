//! Bank statements read by code (FA-25, #20): the account, the period, both balances and every
//! booking, proved by the balance (old balance plus the bookings is the new one to the cent). The
//! layouts are named by their form, never by a bank (knowledge/decision-statements.md).

pub mod layout_a;
pub mod layout_b;
pub mod overlap;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};

use crate::money::Cents;
use crate::readers::{Input, Line, Normalized, Reader, Value};

/// One booking as the statement prints it, with the line it starts on.
#[derive(Debug, Clone, PartialEq)]
pub struct Booking {
    pub day: Date,
    pub value_day: Option<Date>,
    /// Money in positive, money out negative.
    pub amount: Cents,
    pub kind: String,
    pub other_side: Option<String>,
    pub purpose: String,
    pub line: Line,
}

/// What code read of a statement.
#[derive(Debug, Clone, PartialEq)]
pub struct Statement {
    pub layout: &'static str,
    /// The first line of the first page, where the bank stands. Read at run time, never named in code.
    pub bank: Option<String>,
    pub iban: String,
    pub number: Option<String>,
    pub opening_day: Date,
    pub closing_day: Date,
    pub opening: Cents,
    pub closing: Cents,
    pub bookings: Vec<Booking>,
}

impl Statement {
    /// The sum of the bookings, `None` when it does not fit.
    pub fn bookings_sum(&self) -> Option<Cents> {
        self.bookings
            .iter()
            .try_fold(Cents::ZERO, |sum, booking| sum.checked_add(booking.amount))
    }

    /// Old balance plus the bookings minus the new balance: zero when the statement adds up.
    pub fn difference(&self) -> Option<Cents> {
        self.opening
            .checked_add(self.bookings_sum()?)?
            .checked_sub(self.closing)
    }
}

/// Reads the lines with every layout that recognizes them.
pub fn read(lines: &[Line]) -> Option<Statement> {
    layout_a::read(lines).or_else(|| layout_b::read(lines))
}

/// The values of a statement for the checks and the name: bank, IBAN, number, period, balances.
pub struct StatementCode;

impl Reader for StatementCode {
    fn name(&self) -> String {
        format!("code:{}", crate::readers::READERS_VERSION)
    }

    fn read(&self, input: &Input) -> Vec<Value> {
        let Some(statement) = read(&input.lines) else {
            return Vec::new();
        };
        let Some(first) = input.lines.first() else {
            return Vec::new();
        };
        let text = |field: &'static str, value: String| {
            Value::on(field, value.clone(), Normalized::Text(value), first)
        };
        let mut values = vec![
            text("iban", statement.iban.clone()),
            Value::on(
                "period_from",
                statement.opening_day.to_string(),
                Normalized::Date(statement.opening_day),
                first,
            ),
            Value::on(
                "period_to",
                statement.closing_day.to_string(),
                Normalized::Date(statement.closing_day),
                first,
            ),
            Value::on(
                "opening",
                statement.opening.to_string(),
                Normalized::Cents(statement.opening),
                first,
            ),
            Value::on(
                "closing",
                statement.closing.to_string(),
                Normalized::Cents(statement.closing),
                first,
            ),
        ];
        if let Some(bank) = &statement.bank {
            values.push(text("sender", bank.clone()));
        }
        if let Some(number) = &statement.number {
            values.push(text("statement_number", number.clone()));
        }
        values
    }
}

/// The name an account gets from its bank and the end of its IBAN.
fn account_name(iban: &str, bank: Option<&str>) -> String {
    let tail: String = iban
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    match bank {
        Some(bank) => format!("{} …{tail}", crate::naming::without_legal_form(bank)),
        None => format!("Konto …{tail}"),
    }
}

/// The account of an IBAN, made the first time a statement of it is read. A bank an older reader
/// read uncleaned (#110: the letters of a text layer spaced apart) is cleaned, and the account's
/// name with it unless the owner renamed it.
pub fn account_of(
    conn: &Connection,
    iban: &str,
    bank: Option<&str>,
    now: Timestamp,
) -> rusqlite::Result<i64> {
    if let Some((id, stored, name)) = conn
        .query_row(
            "SELECT id, bank, name FROM accounts WHERE iban = ?1",
            [iban],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()?
    {
        if let Some(bank) = bank
            && let Some(stored) = stored.as_deref()
            && stored != bank
            && crate::readers::name::clean(stored) == bank
        {
            let name = if name == account_name(iban, Some(stored)) {
                account_name(iban, Some(bank))
            } else {
                name
            };
            conn.execute(
                "UPDATE accounts SET bank = ?2, name = ?3 WHERE id = ?1",
                params![id, bank, name],
            )?;
        }
        return Ok(id);
    }
    let name = account_name(iban, bank);
    conn.execute(
        "INSERT INTO accounts (iban, bank, name, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![iban, bank, name, now.to_string()],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Stores what code read of a statement document, in place of an earlier reading: its account,
/// the statement and its bookings. A document that reads as no statement loses an earlier reading.
/// Read again for the same account, the statement keeps its row and its head is written anew (#126);
/// bookings that read as before stay with what hangs on them (#32), changed ones hand it over.
pub fn store(
    conn: &Connection,
    document: i64,
    lines: &[Line],
    now: Timestamp,
) -> rusqlite::Result<Option<i64>> {
    let Some((statement, sum)) =
        read(lines).and_then(|statement| statement.bookings_sum().map(|sum| (statement, sum)))
    else {
        forget(conn, document)?;
        return Ok(None);
    };
    let account = account_of(conn, &statement.iban, statement.bank.as_deref(), now)?;
    let earlier: Option<(i64, i64)> = conn
        .query_row(
            "SELECT id, account_id FROM statements WHERE document_id = ?1",
            [document],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let id = match earlier {
        Some((id, was)) if was == account => {
            conn.execute(
                "UPDATE statements SET layout = ?2, number = ?3, opening_day = ?4, closing_day = ?5, opening_cents = ?6,
                 closing_cents = ?7, bookings_cents = ?8, read_at = ?9 WHERE id = ?1",
                params![
                    id,
                    statement.layout,
                    statement.number,
                    statement.opening_day.to_string(),
                    statement.closing_day.to_string(),
                    statement.opening.value(),
                    statement.closing.value(),
                    sum.value(),
                    now.to_string()
                ],
            )?;
            if !same_bookings(conn, id, &statement)? {
                rebook(conn, id, account, &statement)?;
            }
            id
        }
        _ => {
            forget(conn, document)?;
            conn.execute(
                "INSERT INTO statements (document_id, account_id, layout, number, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    document,
                    account,
                    statement.layout,
                    statement.number,
                    statement.opening_day.to_string(),
                    statement.closing_day.to_string(),
                    statement.opening.value(),
                    statement.closing.value(),
                    sum.value(),
                    now.to_string()
                ],
            )?;
            let id = conn.last_insert_rowid();
            insert_bookings(conn, id, account, &statement)?;
            id
        }
    };
    overlap::join(conn, account)?;
    crate::accounts::refresh_opening(conn, account)?;
    crate::moves::give_way(
        conn,
        account,
        &statement.opening_day.to_string(),
        &statement.closing_day.to_string(),
    )?;
    Ok(Some(id))
}

fn insert_bookings(
    conn: &Connection,
    statement_id: i64,
    account: i64,
    statement: &Statement,
) -> rusqlite::Result<Vec<i64>> {
    let mut insert = conn.prepare(
        "INSERT INTO bookings (account_id, statement_id, position, day, value_day, amount_cents, kind, other_side, purpose, page, left, bottom, right, top)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
    )?;
    let mut ids = Vec::new();
    for (position, booking) in statement.bookings.iter().enumerate() {
        insert.execute(params![
            account,
            statement_id,
            i64::try_from(position).unwrap_or(i64::MAX),
            booking.day.to_string(),
            booking.value_day.map(|day| day.to_string()),
            booking.amount.value(),
            booking.kind,
            booking.other_side,
            booking.purpose,
            booking.line.page,
            booking.line.left,
            booking.line.bottom,
            booking.line.right,
            booking.line.top
        ])?;
        ids.push(conn.last_insert_rowid());
    }
    Ok(ids)
}

/// Whether the stored bookings of a statement are the ones read now, position by position: day,
/// amount, kind, other side and purpose.
fn same_bookings(conn: &Connection, id: i64, statement: &Statement) -> rusqlite::Result<bool> {
    let rows: Vec<(String, i64, String, Option<String>, String)> = conn
        .prepare("SELECT day, amount_cents, kind, other_side, purpose FROM bookings WHERE statement_id = ?1 ORDER BY position")?
        .query_map([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows.len() == statement.bookings.len()
        && rows.iter().zip(&statement.bookings).all(
            |((day, cents, kind, other, purpose), booking)| {
                *day == booking.day.to_string()
                    && *cents == booking.amount.value()
                    && *kind == booking.kind
                    && *other == booking.other_side
                    && *purpose == booking.purpose
            },
        ))
}

/// The old bookings of a statement being booked anew, marked by a negative position.
const OLD_OF: &str = "(SELECT id FROM bookings WHERE statement_id = ?1 AND position < 0)";

/// Books a statement read again with changed bookings (#126): the new bookings come in beside the old,
/// each old booking hands what hangs on it (the owner's category and "Braucht keinen Beleg", links,
/// moves, corrections, tax assignments) to its new one (the same day and amount, the same text
/// first, pair by pair), open questions of "Zahlung zuordnen" follow, and then the old ones go.
fn rebook(conn: &Connection, id: i64, account: i64, statement: &Statement) -> rusqlite::Result<()> {
    type Row = (i64, String, i64, Option<String>, String);
    let rows = |sql: &str| -> rusqlite::Result<Vec<Row>> {
        conn.prepare(sql)?
            .query_map([id], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })?
            .collect()
    };
    conn.execute(
        "UPDATE bookings SET position = -1 - position WHERE statement_id = ?1",
        [id],
    )?;
    let old = rows(
        "SELECT id, day, amount_cents, other_side, purpose FROM bookings WHERE statement_id = ?1 AND position < 0 ORDER BY position DESC",
    )?;
    insert_bookings(conn, id, account, statement)?;
    let new = rows(
        "SELECT id, day, amount_cents, other_side, purpose FROM bookings WHERE statement_id = ?1 AND position >= 0 ORDER BY position",
    )?;
    let mut map: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    let mut taken: std::collections::HashSet<i64> = std::collections::HashSet::new();
    for same_text in [true, false] {
        for (from, day, cents, other, purpose) in &old {
            if map.contains_key(from) {
                continue;
            }
            if let Some((to, ..)) = new.iter().find(|(to, d, c, o, p)| {
                !taken.contains(to)
                    && d == day
                    && c == cents
                    && (!same_text || (o == other && p == purpose))
            }) {
                taken.insert(*to);
                map.insert(*from, *to);
            }
        }
    }
    // An old booking with no new one hands what it held back to the older twin that gave way to it (#151), as `forget`
    // does, before that twin counts again.
    for (from, ..) in old.iter().filter(|row| !map.contains_key(&row.0)) {
        let twin: Option<i64> = conn
            .query_row(
                "SELECT o.id FROM bookings o JOIN statements s ON s.id = o.statement_id
                 WHERE o.replaced_by = ?1 AND o.id <> ?1 ORDER BY s.closing_day DESC, s.id DESC LIMIT 1",
                [from],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(twin) = twin {
            overlap::hand_over_as(conn, *from, twin, true)?;
        }
    }
    // What points at an old booking from another counts again until the join of the account.
    conn.execute(
        &format!("UPDATE bookings SET replaced_by = NULL WHERE replaced_by IN {OLD_OF}"),
        [id],
    )?;
    for (from, to) in &map {
        overlap::hand_over(conn, *from, *to)?;
    }
    follow_questions(conn, &map, &old.iter().map(|row| row.0).collect())?;
    conn.execute(
        &format!("DELETE FROM links WHERE booking_id IN {OLD_OF}"),
        [id],
    )?;
    crate::moves::detach_pairs(conn, OLD_OF, id)?;
    for sql in [
        "UPDATE corrections SET booking_id = NULL WHERE booking_id IN {of}",
        "DELETE FROM tax_assignments WHERE booking_id IN {of}",
        "DELETE FROM bookings WHERE id IN {of}",
    ] {
        conn.execute(&sql.replace("{of}", OLD_OF), [id])?;
    }
    Ok(())
}

/// Open questions of "Zahlung zuordnen" offer the new bookings in place of the old (#126); a question
/// left with no booking goes, so the rules look at its document again.
fn follow_questions(
    conn: &Connection,
    map: &std::collections::HashMap<i64, i64>,
    old: &std::collections::HashSet<i64>,
) -> rusqlite::Result<()> {
    let questions: Vec<(i64, String)> = conn
        .prepare("SELECT document_id, candidates FROM link_questions WHERE answered_at IS NULL")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (document, candidates) in questions {
        let ids: Vec<i64> = serde_json::from_str(&candidates).unwrap_or_default();
        if !ids.iter().any(|id| old.contains(id)) {
            continue;
        }
        let followed: Vec<i64> = ids
            .iter()
            .filter_map(|id| {
                if old.contains(id) {
                    map.get(id).copied()
                } else {
                    Some(*id)
                }
            })
            .collect();
        if followed.is_empty() {
            conn.execute(
                "DELETE FROM link_questions WHERE document_id = ?1",
                [document],
            )?;
        } else {
            conn.execute(
                "UPDATE link_questions SET candidates = ?2 WHERE document_id = ?1",
                params![document, serde_json::json!(followed).to_string()],
            )?;
        }
    }
    Ok(())
}

/// What refers to the bookings of a statement goes before they do: their links (found again by
/// the rules), the moves they are half of with the halves the app made for them (#125), and the
/// bookings in the owner's corrections.
fn detach(conn: &Connection, statement: i64) -> rusqlite::Result<()> {
    let of = "(SELECT id FROM bookings WHERE statement_id = ?1)";
    conn.execute(
        &format!("DELETE FROM links WHERE booking_id IN {of}"),
        [statement],
    )?;
    crate::moves::detach_pairs(conn, of, statement)?;
    conn.execute(
        &format!("UPDATE corrections SET booking_id = NULL WHERE booking_id IN {of}"),
        [statement],
    )?;
    Ok(())
}

/// What hangs on the bookings of a statement about to go goes back to a twin of an older statement
/// that gave way to it, the newest such one, so it is not lost with them (#122).
fn hand_back(conn: &Connection, statement: i64) -> rusqlite::Result<()> {
    let back: Vec<(i64, i64)> = conn
        .prepare(
            "SELECT b.id, (SELECT o.id FROM bookings o JOIN statements s ON s.id = o.statement_id
                           WHERE o.replaced_by = b.id AND o.id <> b.id ORDER BY s.closing_day DESC, s.id DESC LIMIT 1)
             FROM bookings b WHERE b.statement_id = ?1 AND b.replaced_by IS NULL",
        )?
        .query_map([statement], |row| Ok((row.get(0)?, row.get::<_, Option<i64>>(1)?)))?
        .filter_map(|row| row.map(|(from, to)| to.map(|to| (from, to))).transpose())
        .collect::<rusqlite::Result<_>>()?;
    for (from, to) in back {
        overlap::hand_over_as(conn, from, to, true)?;
    }
    Ok(())
}

/// The bookings another statement replaced by one of this statement count again, before this
/// statement's bookings go.
fn release(conn: &Connection, statement: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE bookings SET replaced_by = NULL WHERE replaced_by IN (SELECT id FROM bookings WHERE statement_id = ?1)",
        [statement],
    )?;
    Ok(())
}

/// Removes what was read of a document as a statement, when it is no statement any more.
pub fn forget(conn: &Connection, document: i64) -> rusqlite::Result<()> {
    let earlier: Option<i64> = conn
        .query_row(
            "SELECT id FROM statements WHERE document_id = ?1",
            [document],
            |row| row.get(0),
        )
        .optional()?;
    let account: Option<i64> = conn
        .query_row(
            "SELECT account_id FROM statements WHERE document_id = ?1",
            [document],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(earlier) = earlier {
        hand_back(conn, earlier)?;
        release(conn, earlier)?;
        detach(conn, earlier)?;
    }
    conn.execute(
        "DELETE FROM tax_assignments WHERE booking_id IN (SELECT b.id FROM bookings b JOIN statements s ON s.id = b.statement_id WHERE s.document_id = ?1)",
        [document],
    )?;
    conn.execute(
        "DELETE FROM bookings WHERE statement_id IN (SELECT id FROM statements WHERE document_id = ?1)",
        [document],
    )?;
    conn.execute("DELETE FROM statements WHERE document_id = ?1", [document])?;
    if let Some(account) = account {
        overlap::join(conn, account)?;
        crate::accounts::refresh_opening(conn, account)?;
    }
    Ok(())
}

/// The balance check of a statement as stored: `None` when no statement was read of the document,
/// else the difference of old balance plus bookings and the new balance.
pub fn difference_of(
    conn: &Connection,
    document: i64,
) -> rusqlite::Result<Option<(Cents, Cents, Cents, i64)>> {
    conn.query_row(
        "SELECT opening_cents, bookings_cents, closing_cents, (SELECT count(*) FROM bookings b WHERE b.statement_id = s.id)
         FROM statements s WHERE document_id = ?1",
        [document],
        |row| {
            Ok((
                Cents::new(row.get(0)?),
                Cents::new(row.get(1)?),
                Cents::new(row.get(2)?),
                row.get(3)?,
            ))
        },
    )
    .optional()
}

#[cfg(test)]
mod tests;
