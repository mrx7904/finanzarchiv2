//! Bank statements read by code: the account, the period, both balances and every
//! booking, proved by the balance (old balance plus the bookings is the new one to the cent). The
//! layouts are named by their form, never by a bank (knowledge/decision-statements.md).

pub mod csv_table;
pub mod layout_a;

pub mod layout_b;

pub mod overlap;
mod rebook;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};

use crate::money::Cents;
use crate::readers::{Input, Line, Normalized, Reader, Value};
use rebook::{rebook, same_bookings};

const IBAN_TAIL: usize = 4;

const OF_STATEMENT: &str = "(SELECT id FROM bookings WHERE statement_id = ?1)";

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

/// `None` when no layout recognizes the lines.
pub fn read(lines: &[Line]) -> Option<Statement> {
    layout_a::read(lines).or_else(|| layout_b::read(lines))
}

/// Reads the values of a statement the checks and the name need.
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

/// Stores what code read of a statement document, in place of an earlier reading: its account,
/// the statement and its bookings. A document that reads as no statement loses an earlier reading.
/// Read again for the same account, the statement keeps its row and its head is written anew.
/// Bookings that read as before stay with what hangs on them, changed ones hand it over.
pub fn store(
    conn: &Connection,
    document: i64,
    lines: &[Line],
    now: Timestamp,
) -> rusqlite::Result<Option<i64>> {
    let Some(read) = Summed::read(lines) else {
        forget(conn, document)?;
        return Ok(None);
    };
    let statement = &read.statement;
    let account = account_of(conn, &statement.iban, statement.bank.as_deref(), now)?;
    let id = match earlier(conn, document)? {
        Some(earlier) if earlier.account == account => {
            read.write_head(conn, earlier.id, now)?;
            if !same_bookings(conn, earlier.id, statement)? {
                rebook(conn, earlier.id, account, statement)?;
            }
            earlier.id
        }
        _ => {
            forget(conn, document)?;
            let id = read.insert(conn, document, account, now)?;
            insert_bookings(conn, id, account, statement)?;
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

/// Removes what was read of a document as a statement, when it is no statement any more.
pub fn forget(conn: &Connection, document: i64) -> rusqlite::Result<()> {
    let earlier = earlier(conn, document)?;
    if let Some(earlier) = &earlier {
        hand_back_to_twins(conn, earlier.id)?;
        release(conn, earlier.id)?;
        drop_bookings(conn, OF_STATEMENT, earlier.id)?;
    }
    conn.execute("DELETE FROM statements WHERE document_id = ?1", [document])?;
    if let Some(earlier) = earlier {
        overlap::join(conn, earlier.account)?;
        crate::accounts::refresh_opening(conn, earlier.account)?;
    }
    Ok(())
}

/// The balance check of a statement as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BalanceCheck {
    pub opening: Cents,
    /// The sum of the bookings.
    pub bookings: Cents,
    pub closing: Cents,
    /// How many bookings there are.
    pub count: i64,
}

/// `None` when no statement was read of the document.
pub fn difference_of(conn: &Connection, document: i64) -> rusqlite::Result<Option<BalanceCheck>> {
    conn.query_row(
        "SELECT opening_cents, bookings_cents, closing_cents, (SELECT count(*) FROM bookings b WHERE b.statement_id = s.id)
         FROM statements s WHERE document_id = ?1",
        [document],
        |row| {
            Ok(BalanceCheck {
                opening: Cents::new(row.get(0)?),
                bookings: Cents::new(row.get(1)?),
                closing: Cents::new(row.get(2)?),
                count: row.get(3)?,
            })
        },
    )
    .optional()
}

/// The account of an IBAN, made the first time a statement of it is read. A bank stored with the
/// letters of a text layer spaced apart is cleaned, and the account's name with it unless the
/// owner renamed it.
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

/// The name an account gets by itself: its bank and the end of its IBAN.
fn account_name(iban: &str, bank: Option<&str>) -> String {
    let letters: Vec<char> = iban.chars().collect();
    let tail: String = letters[letters.len().saturating_sub(IBAN_TAIL)..]
        .iter()
        .collect();
    match bank {
        Some(bank) => format!("{} …{tail}", crate::naming::without_legal_form(bank)),
        None => format!("Konto …{tail}"),
    }
}

/// A statement with the sum of its bookings, which fits.
struct Summed {
    statement: Statement,
    sum: Cents,
}

impl Summed {
    fn read(lines: &[Line]) -> Option<Self> {
        let statement = read(lines)?;
        let sum = statement.bookings_sum()?;
        Some(Self { statement, sum })
    }

    fn write_head(&self, conn: &Connection, id: i64, now: Timestamp) -> rusqlite::Result<()> {
        let statement = &self.statement;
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
                self.sum.value(),
                now.to_string()
            ],
        )?;
        Ok(())
    }

    /// Returns the id of the statement.
    fn insert(
        &self,
        conn: &Connection,
        document: i64,
        account: i64,
        now: Timestamp,
    ) -> rusqlite::Result<i64> {
        let statement = &self.statement;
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
                self.sum.value(),
                now.to_string()
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }
}

/// The statement read of a document before.
struct Earlier {
    id: i64,
    account: i64,
}

fn earlier(conn: &Connection, document: i64) -> rusqlite::Result<Option<Earlier>> {
    conn.query_row(
        "SELECT id, account_id FROM statements WHERE document_id = ?1",
        [document],
        |row| {
            Ok(Earlier {
                id: row.get(0)?,
                account: row.get(1)?,
            })
        },
    )
    .optional()
}

fn insert_bookings(
    conn: &Connection,
    statement_id: i64,
    account: i64,
    statement: &Statement,
) -> rusqlite::Result<()> {
    let mut insert = conn.prepare(
        "INSERT INTO bookings (account_id, statement_id, position, day, value_day, amount_cents, kind, other_side, purpose, page, left, bottom, right, top)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
    )?;
    for (position, booking) in statement.bookings.iter().enumerate() {
        insert.execute(params![
            account,
            statement_id,
            // No statement holds more bookings than the type is wide.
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
    }
    Ok(())
}

/// The bookings go, and before them what refers to them: their links (found again by the rules),
/// the moves they are half of with the halves the app made for them, the bookings in the owner's
/// corrections and their tax assignments. The bookings are given as a subquery of their ids with
/// `?1`.
fn drop_bookings(conn: &Connection, of: &str, key: i64) -> rusqlite::Result<()> {
    conn.execute(
        &format!("DELETE FROM links WHERE booking_id IN {of}"),
        [key],
    )?;
    crate::moves::detach_pairs(conn, of, key)?;
    for sql in [
        "UPDATE corrections SET booking_id = NULL WHERE booking_id IN {of}",
        "DELETE FROM tax_assignments WHERE booking_id IN {of}",
        "DELETE FROM bookings WHERE id IN {of}",
    ] {
        conn.execute(&sql.replace("{of}", of), [key])?;
    }
    Ok(())
}

/// What hangs on the bookings of a statement about to go goes back to a twin of an older statement
/// that gave way to it, so it is not lost with them.
fn hand_back_to_twins(conn: &Connection, statement: i64) -> rusqlite::Result<()> {
    let counting: Vec<i64> = conn
        .prepare("SELECT id FROM bookings WHERE statement_id = ?1 AND replaced_by IS NULL")?
        .query_map([statement], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for booking in counting {
        if let Some(twin) = older_twin(conn, booking)? {
            overlap::hand_back(conn, booking, twin)?;
        }
    }
    Ok(())
}

/// The booking of an older statement that gave way to this one, of several the newest.
fn older_twin(conn: &Connection, booking: i64) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT o.id FROM bookings o JOIN statements s ON s.id = o.statement_id
                 WHERE o.replaced_by = ?1 AND o.id <> ?1 ORDER BY s.closing_day DESC, s.id DESC LIMIT 1",
        [booking],
        |row| row.get(0),
    )
    .optional()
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

#[cfg(test)]
mod tests;
