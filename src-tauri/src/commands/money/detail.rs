//! What a booking shows when it is opened: the booking itself, the documents that paid it or might, its party over the
//! year, the other half of a move, and the statement only as a reference (`knowledge/decision-views.md`).

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::page::MoveOf;
use super::why_of;
use crate::archive::Opened;
use crate::bookings::detail;
use crate::changes::{Action, Actor, Subject};
use crate::commands::change::{LastChangeRow, last_change_of};
use crate::commands::{CommandError, Reading, read, with_change};
use crate::commands::{OrInternal, id32};
use crate::documents::FileType;
use crate::kinds::Kind;
use crate::money::Cents;
use crate::parties::Scope;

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
    /// "Warum?": the last change of the booking or of its party.
    pub last_change: Option<LastChangeRow>,
}

const LATEST_OF_A_PARTY: u32 = 6;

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
    with_change(&archive, Actor::Window, Action::LinkToBooking, |conn| {
        crate::links::answer(
            conn,
            i64::from(document),
            Some(i64::from(booking)),
            jiff::Timestamp::now(),
        )
        .or_internal()?;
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
    with_change(
        &archive,
        Actor::Window,
        Action::SetNeedsNoDocument,
        |conn| {
            let id = i64::from(booking);
            match scope {
                Scope::Booking => mark_needs_no_document(conn, id, needs)?,
                Scope::Party => mark_party_needs_no_document(conn, id, needs)?,
            }
            detail_of(conn, id)
        },
    )
}

pub fn detail_of(conn: &rusqlite::Connection, booking: i64) -> Result<BookingDetail, CommandError> {
    let head = detail::head(conn, booking).map_err(|error| match error {
        rusqlite::Error::QueryReturnedNoRows => {
            CommandError::not_found("Die Buchung gibt es nicht.")
        }
        _ => CommandError::internal(),
    })?;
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
    let pair = detail::pair(conn, booking).or_internal()?;
    let counterpart = match pair.as_ref().and_then(|pair| pair.other) {
        Some(other) => brief_of(conn, other)?,
        None => None,
    };
    let movement = pair
        .map(|pair| move_of(pair, counterpart.as_ref()))
        .transpose()?;
    let marked = detail::marked(conn, booking).or_internal()?;
    Ok(BookingDetail {
        spending: is_spending(head.cents, movement.as_ref()),
        offers_move: offers_move(statement.as_ref(), movement.as_ref()),
        needs_no_document: marked.needs_no_document,
        party_needs_no_document: marked.party_needs_no_document,
        by_hand: marked.by_hand,
        cents: i32::try_from(head.cents).map_err(|_| CommandError::internal())?,
        category: marked.own_category.map(|id| id32(id)).transpose()?,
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
        last_change: last_change_of(conn, Subject::Booking(booking))?,
    })
}

fn is_spending(cents: i64, movement: Option<&MoveOf>) -> bool {
    cents <= 0 && movement.is_none()
}

fn offers_move(statement: Option<&StatementRef>, movement: Option<&MoveOf>) -> bool {
    statement.is_some() && movement.is_none_or(|movement| movement.other.is_none())
}

fn linked_cards(
    conn: &rusqlite::Connection,
    booking: i64,
) -> Result<Vec<DocumentCard>, CommandError> {
    detail::links(conn, booking)
        .or_internal()?
        .into_iter()
        .map(|link| document_card(conn, Some(link.id), link.document, why_of(&link.rule)))
        .collect()
}

fn candidate_cards(
    conn: &rusqlite::Connection,
    booking: i64,
) -> Result<Vec<DocumentCard>, CommandError> {
    detail::asking_documents(conn, booking)
        .or_internal()?
        .into_iter()
        .map(|document| document_card(conn, None, document, String::new()))
        .collect()
}

fn document_card(
    conn: &rusqlite::Connection,
    link: Option<i64>,
    document: i64,
    why: String,
) -> Result<DocumentCard, CommandError> {
    let card = detail::card(conn, document).or_internal()?;
    Ok(DocumentCard {
        link: link.map(|id| id32(id)).transpose()?,
        document: id32(document)?,
        name: card.name,
        kind: card.kind,
        file_type: FileType::from_code(&card.file_type),
        sender: card.sender,
        number: card.number,
        amount: card.amount.map(|cents| cents.to_string()),
        day: card.day,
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
    let booked = detail::party_year(conn, party.id, year).or_internal()?;
    let latest = detail::latest_of_party(conn, party.id, booking, LATEST_OF_A_PARTY)
        .or_internal()?
        .into_iter()
        .map(brief_row)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(PartyYear {
        party: party.name,
        year,
        count: booked.count,
        sum: Cents::new(booked.sum.abs()).to_string(),
        incoming: booked.sum > 0,
        latest,
    })
}

fn brief_row(brief: detail::Brief) -> Result<BookingBrief, CommandError> {
    Ok(BookingBrief {
        id: id32(brief.id)?,
        account: brief.account,
        day: brief.day,
        amount: Cents::new(brief.cents).to_string(),
        incoming: brief.cents > 0,
    })
}

pub(super) fn brief_of(
    conn: &rusqlite::Connection,
    booking: i64,
) -> Result<Option<BookingBrief>, CommandError> {
    detail::brief(conn, booking)
        .or_internal()?
        .map(brief_row)
        .transpose()
}

fn statement_ref(head: &detail::Head) -> Result<Option<StatementRef>, CommandError> {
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

fn move_of(pair: detail::Pair, counterpart: Option<&BookingBrief>) -> Result<MoveOf, CommandError> {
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
    detail::set_needs_no_document(conn, booking, needs).or_internal()
}

fn mark_party_needs_no_document(
    conn: &rusqlite::Connection,
    booking: i64,
    needs: bool,
) -> Result<(), CommandError> {
    if !detail::set_party_needs_no_document(conn, booking, needs).or_internal()? {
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
