//! What a booking shows when it is opened: the booking itself, the documents that paid it or might, its party over the
//! year, the other half of a move, and the statement only as a reference (`knowledge/decision-views.md`).

use std::sync::{Arc, Mutex};

use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use specta::Type;
use tauri::State;

use super::page::MoveOf;
use super::scope::Scope;
use super::{MOVED, OTHER_HALF, database, id32, why_of};
use crate::archive::Opened;
use crate::commands::{CommandError, Reading, read, with_ready};
use crate::documents::FileType;
use crate::kinds::Kind;
use crate::money::Cents;

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentCard {
    /// The link to undo, none for a candidate not linked yet.
    pub link: Option<u32>,
    pub document: u32,
    pub name: String,
    pub kind: Kind,
    /// Null for a type this version does not know.
    pub file_type: Option<FileType>,
    pub sender: Option<String>,
    /// The invoice number, or the period of a payslip.
    pub number: Option<String>,
    /// The gross of an invoice or receipt, the Netto of a payslip, as "1.234,56 €".
    pub amount: Option<String>,
    /// ISO day.
    pub day: Option<String>,
    /// Why it is linked, empty for a candidate.
    pub why: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BookingBrief {
    pub id: u32,
    pub account: String,
    pub day: String,
    pub amount: String,
    pub incoming: bool,
}

/// The bookings of one party in the year of a booking.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PartyYear {
    pub party: String,
    pub year: i32,
    pub count: u32,
    /// Money in minus money out in that year, moves left out, as "1.234,56 €".
    pub sum: String,
    pub incoming: bool,
    /// Up to six other bookings of the party, newest first.
    pub latest: Vec<BookingBrief>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StatementRef {
    pub document: u32,
    pub name: String,
    pub page: Option<u32>,
    /// A CSV export the window shows as a table, else a page. Null for a type this version does not know.
    pub file_type: Option<FileType>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BookingDetail {
    pub id: u32,
    pub account: String,
    pub day: String,
    pub value_day: Option<String>,
    pub kind: String,
    pub party: Option<String>,
    pub other_side: Option<String>,
    pub purpose: String,
    pub incoming: bool,
    pub amount: String,
    pub documents: Vec<DocumentCard>,
    /// Documents whose question in "Prüfen" names this booking among its candidates.
    pub candidates: Vec<DocumentCard>,
    pub party_year: Option<PartyYear>,
    pub movement: Option<MoveOf>,
    pub counterpart: Option<BookingBrief>,
    pub statement: Option<StatementRef>,
    /// "Braucht keinen Beleg" of the booking, and of every booking of its party.
    pub needs_no_document: bool,
    pub party_needs_no_document: bool,
    /// Money out that is no move between own accounts, which asks for a document.
    pub spending: bool,
    /// "Umbuchung nach …": a booking of a statement whose other side no own account books yet.
    pub offers_move: bool,
    /// A booking by hand, which the owner may change and remove, with its whole cents and its own category.
    pub by_hand: bool,
    pub cents: i32,
    pub category: Option<u32>,
}

const LATEST_OF_A_PARTY: u32 = 6;

const ISO_DAY_LETTERS: usize = 10;

#[tauri::command(async)]
#[specta::specta]
pub fn booking_detail(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, Reading>,
    booking: u32,
) -> Result<BookingDetail, CommandError> {
    read(&reading, &archive, |conn| {
        detail_of(conn, i64::from(booking))
    })
}

/// The owner links a candidate document to the booking, as the answer of its question in "Prüfen".
#[tauri::command(async)]
#[specta::specta]
pub fn link_to_booking(
    archive: State<'_, Arc<Mutex<Opened>>>,
    booking: u32,
    document: u32,
) -> Result<BookingDetail, CommandError> {
    with_ready(&archive, |conn| {
        crate::links::answer(
            conn,
            i64::from(document),
            Some(i64::from(booking)),
            jiff::Timestamp::now(),
        )
        .map_err(database)?;
        detail_of(conn, i64::from(booking))
    })
}

/// "Braucht keinen Beleg", for the booking or for every booking of its party, and with `needs` false its undoing.
/// Refused for a party where the booking has none.
#[tauri::command(async)]
#[specta::specta]
pub fn set_needs_no_document(
    archive: State<'_, Arc<Mutex<Opened>>>,
    booking: u32,
    scope: Scope,
    needs: bool,
) -> Result<BookingDetail, CommandError> {
    with_ready(&archive, |conn| {
        let id = i64::from(booking);
        match scope {
            Scope::Booking => mark_needs_no_document(conn, id, needs)?,
            Scope::Party => mark_party_needs_no_document(conn, id, needs)?,
        }
        detail_of(conn, id)
    })
}

pub fn detail_of(conn: &rusqlite::Connection, booking: i64) -> Result<BookingDetail, CommandError> {
    let head = head_of(conn, booking)?;
    let statement = statement_ref(&head)?;
    let documents = linked_cards(conn, booking)?;
    let candidates = candidate_cards(conn, booking)?;
    let party_year = match (head.party_id, head.party) {
        (Some(party_id), Some(party)) => Some(party_year(
            conn,
            booking,
            Party {
                id: party_id,
                name: party,
            },
            &head.day,
        )?),
        _ => None,
    };
    let pair = pair_of(conn, booking)?;
    let counterpart = match pair.as_ref().and_then(|pair| pair.other) {
        Some(other) => brief_of(conn, other)?,
        None => None,
    };
    let movement = pair
        .map(|pair| move_of(pair, counterpart.as_ref()))
        .transpose()?;
    let marked = marked_of(conn, booking)?;
    Ok(BookingDetail {
        spending: is_spending(head.cents, movement.as_ref()),
        offers_move: offers_move(statement.as_ref(), movement.as_ref()),
        needs_no_document: marked.needs_no_document,
        party_needs_no_document: marked.party_needs_no_document,
        by_hand: marked.by_hand,
        cents: i32::try_from(head.cents).map_err(|_| CommandError::internal())?,
        category: marked.own_category.map(id32).transpose()?,
        id: id32(booking)?,
        account: head.account,
        day: head.day,
        value_day: head.value_day,
        kind: head.kind,
        party: party_year.as_ref().map(|year| year.party.clone()),
        other_side: head.other_side,
        purpose: head.purpose,
        incoming: head.cents > 0,
        amount: Cents::new(head.cents).to_string(),
        documents,
        candidates,
        party_year,
        movement,
        counterpart,
        statement,
    })
}

fn is_spending(cents: i64, movement: Option<&MoveOf>) -> bool {
    cents <= 0 && movement.is_none()
}

fn offers_move(statement: Option<&StatementRef>, movement: Option<&MoveOf>) -> bool {
    statement.is_some() && movement.is_none_or(|movement| movement.other.is_none())
}

struct Head {
    account: String,
    day: String,
    value_day: Option<String>,
    kind: String,
    party_id: Option<i64>,
    party: Option<String>,
    other_side: Option<String>,
    purpose: String,
    cents: i64,
    statement: Option<i64>,
    page: Option<i64>,
    statement_name: Option<String>,
    statement_type: Option<String>,
}

fn head_of(conn: &rusqlite::Connection, booking: i64) -> Result<Head, CommandError> {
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
    .map_err(|error| match error {
        rusqlite::Error::QueryReturnedNoRows => CommandError::not_found("Die Buchung gibt es nicht."),
        other => database(other),
    })
}

fn linked_cards(
    conn: &rusqlite::Connection,
    booking: i64,
) -> Result<Vec<DocumentCard>, CommandError> {
    let linked: Vec<(i64, i64, String)> = conn
        .prepare("SELECT id, document_id, rule FROM links WHERE booking_id = ?1 AND undone_at IS NULL ORDER BY id")
        .map_err(database)?
        .query_map([booking], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .map_err(database)?
        .collect::<rusqlite::Result<_>>()
        .map_err(database)?;
    linked
        .into_iter()
        .map(|(link, document, rule)| document_card(conn, Some(link), document, why_of(&rule)))
        .collect()
}

fn candidate_cards(
    conn: &rusqlite::Connection,
    booking: i64,
) -> Result<Vec<DocumentCard>, CommandError> {
    let asking: Vec<(i64, String)> = conn
        .prepare("SELECT document_id, candidates FROM link_questions WHERE answered_at IS NULL")
        .map_err(database)?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(database)?
        .collect::<rusqlite::Result<_>>()
        .map_err(database)?;
    let mut cards = Vec::new();
    for (document, candidates) in asking {
        let candidates: Vec<i64> =
            serde_json::from_str(&candidates).map_err(|_| CommandError::internal())?;
        if candidates.contains(&booking) {
            cards.push(document_card(conn, None, document, String::new())?);
        }
    }
    Ok(cards)
}

fn document_card(
    conn: &rusqlite::Connection,
    link: Option<i64>,
    document: i64,
    why: String,
) -> Result<DocumentCard, CommandError> {
    let (name, kind, file_type): (String, String, String) = conn
        .query_row(
            "SELECT coalesce(name, original_name), kind, file_type FROM documents WHERE id = ?1",
            [document],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(database)?;
    let kind = Kind::from_code(&kind);
    let chosen = crate::checks::chosen(&crate::checks::values(conn, document).map_err(database)?);
    let text = |field: &str| chosen.get(field).map(|seen| seen.printed.clone());
    let payslip = kind == Kind::Payslip;
    let amount = (if payslip {
        chosen.get("auszahlung").or_else(|| chosen.get("netto"))
    } else {
        chosen.get("gross")
    })
    .and_then(|seen| seen.value.parse::<i64>().ok())
    .map(|cents| Cents::new(cents).to_string());
    Ok(DocumentCard {
        link: link.map(id32).transpose()?,
        document: id32(document)?,
        name,
        kind,
        file_type: FileType::from_code(&file_type),
        sender: text(if payslip { "employer" } else { "sender" }),
        number: text(if payslip { "period" } else { "invoice_number" }),
        amount,
        day: chosen
            .get(if payslip { "period" } else { "invoice_date" })
            .map(|seen| seen.value.clone())
            .filter(|value| value.len() == ISO_DAY_LETTERS),
        why,
    })
}

struct Party {
    id: i64,
    name: String,
}

fn party_year(
    conn: &rusqlite::Connection,
    booking: i64,
    party: Party,
    day: &str,
) -> Result<PartyYear, CommandError> {
    let year: i32 = day
        .get(..4)
        .and_then(|year| year.parse().ok())
        .ok_or_else(CommandError::internal)?;
    let (count, sum): (u32, i64) = conn
        .query_row(
            &format!("SELECT count(*), coalesce(sum(b.amount_cents), 0) FROM bookings b WHERE b.party_id = ?1 AND b.replaced_by IS NULL AND substr(b.day, 1, 4) = ?2 AND NOT {MOVED}"),
            params![party.id, format!("{year:04}")],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(database)?;
    let latest = conn
        .prepare(&format!("{BRIEF} WHERE b.party_id = ?1 AND b.id <> ?2 AND b.replaced_by IS NULL ORDER BY b.day DESC, b.id DESC LIMIT {LATEST_OF_A_PARTY}"))
        .map_err(database)?
        .query_map(params![party.id, booking], stored_brief)
        .map_err(database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(database)?
        .into_iter()
        .map(brief_row)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(PartyYear {
        party: party.name,
        year,
        count,
        sum: Cents::new(sum.abs()).to_string(),
        incoming: sum > 0,
        latest,
    })
}

const BRIEF: &str = "SELECT b.id, a.name, b.day, b.amount_cents FROM bookings b JOIN accounts a ON a.id = b.account_id";

struct StoredBrief {
    id: i64,
    account: String,
    day: String,
    cents: i64,
}

fn stored_brief(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredBrief> {
    Ok(StoredBrief {
        id: row.get(0)?,
        account: row.get(1)?,
        day: row.get(2)?,
        cents: row.get(3)?,
    })
}

fn brief_row(stored: StoredBrief) -> Result<BookingBrief, CommandError> {
    Ok(BookingBrief {
        id: id32(stored.id)?,
        account: stored.account,
        day: stored.day,
        amount: Cents::new(stored.cents).to_string(),
        incoming: stored.cents > 0,
    })
}

pub(super) fn brief_of(
    conn: &rusqlite::Connection,
    booking: i64,
) -> Result<Option<BookingBrief>, CommandError> {
    conn.query_row(&format!("{BRIEF} WHERE b.id = ?1"), [booking], stored_brief)
        .optional()
        .map_err(database)?
        .map(brief_row)
        .transpose()
}

struct Pair {
    id: i64,
    rule: String,
    /// `None` for a half alone, whose other half no statement holds yet.
    other: Option<i64>,
    made: bool,
}

fn pair_of(conn: &rusqlite::Connection, booking: i64) -> Result<Option<Pair>, CommandError> {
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
    .map_err(database)
}

struct Marked {
    needs_no_document: bool,
    party_needs_no_document: bool,
    by_hand: bool,
    own_category: Option<i64>,
}

fn marked_of(conn: &rusqlite::Connection, booking: i64) -> Result<Marked, CommandError> {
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
    .map_err(database)
}

fn statement_ref(head: &Head) -> Result<Option<StatementRef>, CommandError> {
    let (Some(document), Some(name)) = (head.statement, head.statement_name.clone()) else {
        return Ok(None);
    };
    Ok(Some(StatementRef {
        document: id32(document)?,
        name,
        // A page is a small number above zero.
        page: head.page.and_then(|page| u32::try_from(page).ok()),
        file_type: head.statement_type.as_deref().and_then(FileType::from_code),
    }))
}

fn move_of(pair: Pair, counterpart: Option<&BookingBrief>) -> Result<MoveOf, CommandError> {
    Ok(MoveOf {
        pair: id32(pair.id)?,
        why: why_of(&pair.rule),
        other: counterpart.map(|other| other.account.clone()),
        made: pair.made,
    })
}

fn mark_needs_no_document(
    conn: &rusqlite::Connection,
    booking: i64,
    needs: bool,
) -> Result<(), CommandError> {
    conn.execute(
        "UPDATE bookings SET needs_no_document = ?2 WHERE id = ?1",
        params![booking, needs],
    )
    .map(|_| ())
    .map_err(database)
}

fn mark_party_needs_no_document(
    conn: &rusqlite::Connection,
    booking: i64,
    needs: bool,
) -> Result<(), CommandError> {
    let changed = conn
        .execute(
            "UPDATE parties SET needs_no_document = ?2 WHERE id = (SELECT party_id FROM bookings WHERE id = ?1)",
            params![booking, needs],
        )
        .map_err(database)?;
    if changed == 0 {
        return Err(CommandError::refused(
            "Die Buchung hat keinen Partner.".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(other: Option<&str>) -> MoveOf {
        MoveOf {
            pair: 1,
            why: "Umbuchung".into(),
            other: other.map(str::to_owned),
            made: false,
        }
    }

    #[test]
    fn a_booking_is_spending_when_money_goes_out_and_it_is_no_move() {
        assert!(is_spending(-500, None));
        assert!(is_spending(0, None));
        assert!(!is_spending(500, None));
        assert!(!is_spending(-500, Some(&moved(Some("Tagesgeld")))));
    }

    #[test]
    fn a_move_is_offered_for_a_booking_of_a_statement_whose_other_side_is_not_booked() {
        let statement = StatementRef {
            document: 3,
            name: "Kontoauszug".into(),
            page: None,
            file_type: Some(FileType::Pdf),
        };
        assert!(offers_move(Some(&statement), None));
        assert!(offers_move(Some(&statement), Some(&moved(None))));
        assert!(!offers_move(
            Some(&statement),
            Some(&moved(Some("Bargeld")))
        ));
        assert!(!offers_move(None, None));
    }
}
