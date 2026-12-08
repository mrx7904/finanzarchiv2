//! What a booking shows when it is opened: the booking itself, the documents that paid it or might, its party over the
//! year, the other half of a move, and what the owner marked.

use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, params};

use super::{MOVED, OTHER_HALF};
use crate::kinds::Kind;
use crate::money::Cents;

/// A booking with its account, its party and the statement it was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    pub account: String,
    pub day: String,
    pub value_day: Option<String>,
    pub kind: String,
    pub party_id: Option<i64>,
    pub party: Option<String>,
    pub other_side: Option<String>,
    pub purpose: String,
    pub cents: i64,
    /// The document of the statement.
    pub statement: Option<i64>,
    pub page: Option<i64>,
    pub statement_name: Option<String>,
    /// As it is stored.
    pub statement_type: Option<String>,
}

/// `QueryReturnedNoRows` for a booking that does not exist.
pub fn head(conn: &Connection, booking: i64) -> rusqlite::Result<Head> {
    conn.query_row(
        "SELECT a.name, b.day, b.value_day, b.kind, b.party_id, p.name, b.other_side, b.purpose, b.amount_cents,
                    s.document_id, b.page, (SELECT coalesce(d.name, d.original_name) FROM documents d WHERE d.id = s.document_id),
                    (SELECT d.file_type FROM documents d WHERE d.id = s.document_id)
             FROM bookings b JOIN accounts a ON a.id = b.account_id LEFT JOIN parties p ON p.id = b.party_id
             LEFT JOIN statements s ON s.id = b.statement_id WHERE b.id = ?1",
        [booking],
        |row| {
            Ok(Head {
                account: row.get(0)?,
                day: row.get(1)?,
                value_day: row.get(2)?,
                kind: row.get(3)?,
                party_id: row.get(4)?,
                party: row.get(5)?,
                other_side: row.get(6)?,
                purpose: row.get(7)?,
                cents: row.get(8)?,
                statement: row.get(9)?,
                page: row.get(10)?,
                statement_name: row.get(11)?,
                statement_type: row.get(12)?,
            })
        },
    )
}

/// A link of a booking to a document that was not undone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub id: i64,
    pub document: i64,
    pub rule: String,
}

/// In the order they were linked.
pub fn links(conn: &Connection, booking: i64) -> rusqlite::Result<Vec<Link>> {
    conn.prepare("SELECT id, document_id, rule FROM links WHERE booking_id = ?1 AND undone_at IS NULL ORDER BY id")?
        .query_map([booking], |row| {
            Ok(Link {
                id: row.get(0)?,
                document: row.get(1)?,
                rule: row.get(2)?,
            })
        })?
        .collect()
}

/// The documents whose open question in "Prüfen" names the booking among its candidates. A list of candidates that
/// cannot be read is a failure, not an empty list.
pub fn asking_documents(conn: &Connection, booking: i64) -> rusqlite::Result<Vec<i64>> {
    let asking: Vec<(i64, Vec<i64>)> = conn
        .prepare("SELECT document_id, candidates FROM link_questions WHERE answered_at IS NULL")?
        .query_map([], |row| {
            let candidates: String = row.get(1)?;
            let candidates = serde_json::from_str(&candidates).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(1, Type::Text, Box::new(error))
            })?;
            Ok((row.get(0)?, candidates))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(asking
        .into_iter()
        .filter(|(_, candidates)| candidates.contains(&booking))
        .map(|(document, _)| document)
        .collect())
}

/// A document as a booking shows it: of a payslip its employer, period and payout, of any other its sender, number,
/// gross and date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub name: String,
    pub kind: Kind,
    /// As it is stored.
    pub file_type: String,
    pub sender: Option<String>,
    /// The invoice number, or the period of a payslip.
    pub number: Option<String>,
    /// The gross of an invoice or receipt, the payout or else the Netto of a payslip.
    pub amount: Option<Cents>,
    /// ISO day, none where the value is no day.
    pub day: Option<String>,
}

const ISO_DAY_LETTERS: usize = 10;

pub fn card(conn: &Connection, document: i64) -> rusqlite::Result<Card> {
    let (name, kind, file_type): (String, String, String) = conn.query_row(
        "SELECT coalesce(name, original_name), kind, file_type FROM documents WHERE id = ?1",
        [document],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    let kind = Kind::from_code(&kind);
    let chosen = crate::checks::chosen(&crate::checks::values(conn, document)?);
    let text = |field: &str| chosen.get(field).map(|seen| seen.printed.clone());
    let payslip = kind == Kind::Payslip;
    let amount = (if payslip {
        chosen.get("auszahlung").or_else(|| chosen.get("netto"))
    } else {
        chosen.get("gross")
    })
    .and_then(|seen| seen.value.parse::<i64>().ok())
    .map(Cents::new);
    Ok(Card {
        name,
        kind,
        file_type,
        sender: text(if payslip { "employer" } else { "sender" }),
        number: text(if payslip { "period" } else { "invoice_number" }),
        amount,
        day: chosen
            .get(if payslip { "period" } else { "invoice_date" })
            .map(|seen| seen.value.clone())
            .filter(|value| value.len() == ISO_DAY_LETTERS),
    })
}

/// The bookings of a party in a year, moves left out, and what they sum to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartyYear {
    pub count: u32,
    pub sum: i64,
}

pub fn party_year(conn: &Connection, party: i64, year: i32) -> rusqlite::Result<PartyYear> {
    conn.query_row(
        &format!("SELECT count(*), coalesce(sum(b.amount_cents), 0) FROM bookings b WHERE b.party_id = ?1 AND b.replaced_by IS NULL AND substr(b.day, 1, 4) = ?2 AND NOT {MOVED}"),
        params![party, format!("{year:04}")],
        |row| {
            Ok(PartyYear {
                count: row.get(0)?,
                sum: row.get(1)?,
            })
        },
    )
}

/// A booking in brief, as a list beside another booking names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brief {
    pub id: i64,
    pub account: String,
    pub day: String,
    pub cents: i64,
}

const BRIEF: &str = "SELECT b.id, a.name, b.day, b.amount_cents FROM bookings b JOIN accounts a ON a.id = b.account_id";

fn brief_of_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Brief> {
    Ok(Brief {
        id: row.get(0)?,
        account: row.get(1)?,
        day: row.get(2)?,
        cents: row.get(3)?,
    })
}

/// The `count` newest other bookings of the party of `booking`, newest first.
pub fn latest_of_party(
    conn: &Connection,
    party: i64,
    booking: i64,
    count: u32,
) -> rusqlite::Result<Vec<Brief>> {
    conn.prepare(&format!("{BRIEF} WHERE b.party_id = ?1 AND b.id <> ?2 AND b.replaced_by IS NULL ORDER BY b.day DESC, b.id DESC LIMIT {count}"))?
        .query_map(params![party, booking], brief_of_row)?
        .collect()
}

/// None for a booking that does not exist.
pub fn brief(conn: &Connection, booking: i64) -> rusqlite::Result<Option<Brief>> {
    conn.query_row(&format!("{BRIEF} WHERE b.id = ?1"), [booking], brief_of_row)
        .optional()
}

/// The move between own accounts a booking is half of, by the other booking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub id: i64,
    pub rule: String,
    /// `None` for a half alone, whose other half no statement holds yet.
    pub other: Option<i64>,
    /// The other half was made by hand.
    pub made: bool,
}

pub fn pair(conn: &Connection, booking: i64) -> rusqlite::Result<Option<Pair>> {
    conn.query_row(
        &format!(
            "SELECT m.id, m.rule, {OTHER_HALF},
                    (SELECT made_by IS NOT NULL FROM bookings o WHERE o.id = {OTHER_HALF})
             FROM booking_pairs m WHERE (m.out_booking = ?1 OR m.in_booking = ?1) AND m.undone_at IS NULL"
        ),
        [booking],
        |row| {
            Ok(Pair {
                id: row.get(0)?,
                rule: row.get(1)?,
                other: row.get(2)?,
                made: row.get::<_, Option<bool>>(3)?.unwrap_or(false),
            })
        },
    )
    .optional()
}

/// What the owner marked of a booking and its party.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marked {
    /// "Braucht keinen Beleg" of the booking, and of every booking of its party.
    pub needs_no_document: bool,
    pub party_needs_no_document: bool,
    /// Made by the owner and of no statement.
    pub by_hand: bool,
    pub own_category: Option<i64>,
}

pub fn marked(conn: &Connection, booking: i64) -> rusqlite::Result<Marked> {
    conn.query_row(
        "SELECT b.needs_no_document, coalesce(p.needs_no_document, 0), b.made_by IS 'owner' AND b.statement_id IS NULL, b.category_id FROM bookings b LEFT JOIN parties p ON p.id = b.party_id WHERE b.id = ?1",
        [booking],
        |row| {
            Ok(Marked {
                needs_no_document: row.get(0)?,
                party_needs_no_document: row.get(1)?,
                by_hand: row.get(2)?,
                own_category: row.get(3)?,
            })
        },
    )
}

/// "Braucht keinen Beleg" of a booking, and with `needs` false its undoing.
pub fn set_needs_no_document(conn: &Connection, booking: i64, needs: bool) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE bookings SET needs_no_document = ?2 WHERE id = ?1",
        params![booking, needs],
    )
    .map(|_| ())
}

/// "Braucht keinen Beleg" of every booking of the party of a booking. False when the booking has no party.
pub fn set_party_needs_no_document(
    conn: &Connection,
    booking: i64,
    needs: bool,
) -> rusqlite::Result<bool> {
    let changed = conn.execute(
        "UPDATE parties SET needs_no_document = ?2 WHERE id = (SELECT party_id FROM bookings WHERE id = ?1)",
        params![booking, needs],
    )?;
    Ok(changed > 0)
}
