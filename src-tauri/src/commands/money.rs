//! The commands of "Konten" and "Umsätze" (#26): the accounts with their balance against the bank,
//! the bookings with their party, category, documents and moves, and the categories.

use std::sync::{Arc, Mutex};

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

use super::CommandError;
use crate::archive::Opened;
use crate::money::Cents;

fn with_ready<T>(
    archive: &Mutex<Opened>,
    run: impl FnOnce(&rusqlite::Connection) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    let opened = crate::archive::lock(archive);
    let Opened::Ready(ready) = &*opened else {
        return Err(CommandError::archive_not_ready());
    };
    run(ready.connection())
}

fn database(_: rusqlite::Error) -> CommandError {
    CommandError::internal()
}

fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).map_err(|_| CommandError::internal())
}

/// A depot as Konten shows it (#160): "eingezahlt" and "Wert" with the day of the value. `balance` of its account is
/// the value plus what was paid in or taken out after its day.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DepotRow {
    /// The opening and every deposit and withdrawal, as "1.234,56 €".
    pub paid_in: String,
    /// The last value the owner entered, none before the first.
    pub value: Option<String>,
    /// Its ISO day and whole cents, for "Wert am …" to start from.
    pub value_day: Option<String>,
    pub value_cents: Option<i32>,
}

/// An account as "Konten" shows it.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountRow {
    pub id: u32,
    pub name: String,
    pub iban: Option<String>,
    /// The balance after every booking read, as "1.234,56 €".
    pub balance: Option<String>,
    /// The bank's last printed balance and its day (ISO).
    pub bank_balance: Option<String>,
    pub bank_day: Option<String>,
    /// What does not match, in German.
    pub findings: Vec<String>,
    /// A statement is missing between two others, so "Start" names the account without reading the sentences (#59).
    pub missing_statement: bool,
    /// An account without statements, which takes bookings by hand (#68).
    pub by_hand: bool,
    /// The kind of the account and the statements it expects, as "Kontoart …" chooses them (#159): the codes of
    /// `account_kind_options`.
    pub kind: String,
    pub expects: String,
    /// For a depot kept by hand (#160): what was paid in and what the owner says it is worth, kept apart.
    pub depot: Option<DepotRow>,
    /// Whether the owner may set its opening balance: its statements give none, or the owner set it (#68).
    pub opening_free: bool,
    /// The opening the owner set, for "Startsaldo …" to start from (#127): ISO day and whole cents.
    pub opening_day: Option<String>,
    pub opening_cents: Option<i32>,
}

#[tauri::command(async)]
#[specta::specta]
pub fn list_accounts(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
) -> Result<Vec<AccountRow>, CommandError> {
    super::read(&reading, &archive, |conn| {
        // After every booking read, whatever day it is.
        let listed =
            crate::accounts::list(conn, jiff::civil::date(9999, 12, 31)).map_err(database)?;
        listed
            .into_iter()
            .map(|account| {
                let opening = crate::accounts::opening(conn, account.id).map_err(database)?;
                let owners = opening.filter(|opening| opening.by_owner);
                let (kind, expects) =
                    crate::accounts::kinds::of(conn, account.id).map_err(database)?;
                let depot = crate::depot::of(conn, account.id, jiff::civil::date(9999, 12, 31))
                    .map_err(database)?
                    .map(|depot| {
                        Ok::<_, CommandError>(DepotRow {
                            paid_in: depot.paid_in.to_string(),
                            value: depot.value.map(|(_, cents)| cents.to_string()),
                            value_day: depot.value.map(|(day, _)| day.to_string()),
                            value_cents: depot
                                .value
                                .map(|(_, cents)| i32::try_from(cents.value()))
                                .transpose()
                                .map_err(|_| CommandError::internal())?,
                        })
                    })
                    .transpose()?;
                Ok(AccountRow {
                    depot,
                    kind: kind.code().to_owned(),
                    expects: expects.code().to_owned(),
                    id: id32(account.id)?,
                    name: account.name,
                    iban: account.iban,
                    balance: account.balance.map(|cents| cents.to_string()),
                    bank_balance: account.bank_balance.map(|(_, cents)| cents.to_string()),
                    bank_day: account.bank_balance.map(|(day, _)| day.to_string()),
                    missing_statement: account
                        .findings
                        .iter()
                        .any(crate::accounts::Finding::is_gap),
                    findings: account
                        .findings
                        .iter()
                        .map(crate::accounts::Finding::sentence)
                        .collect(),
                    by_hand: crate::hand::is_by_hand(conn, account.id).map_err(database)?,
                    opening_free: opening.is_none_or(|opening| opening.by_owner),
                    opening_day: owners.map(|opening| opening.day.to_string()),
                    opening_cents: owners
                        .map(|opening| i32::try_from(opening.balance.value()))
                        .transpose()
                        .map_err(|_| CommandError::internal())?,
                })
            })
            .collect()
    })
}

/// What "Umsätze" asks for: one account or all, a period, a category, a text in party or purpose.
#[derive(Debug, Clone, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BookingFilter {
    pub account: Option<u32>,
    /// ISO days, both included.
    pub from: Option<String>,
    pub to: Option<String>,
    pub category: Option<u32>,
    pub text: Option<String>,
    pub offset: u32,
    pub limit: u32,
    /// A booking a jump leads to (#58): the page starts a little before it, wherever it stands, and `offset` is ignored.
    pub around: Option<u32>,
    /// "in" and "out" as "Auswertungen" counts them (a refund lowers the spending), "moves" for the moves between own
    /// accounts (#64).
    pub direction: Option<String>,
    /// Only the bookings without a category, their own or their party's.
    pub without_category: Option<bool>,
    /// The bookings of one party, as a figure of "Auswertungen" sums them (#65); 0 for those without a party, which no
    /// party id is.
    pub party: Option<u32>,
    /// Only these bookings, such as those a savings hint rests on (#65).
    pub bookings: Option<Vec<u32>>,
    /// "with" a linked document, or "without" one (#63): a spending that is no move and that the owner did not mark
    /// as needing none, itself or by its party.
    pub document: Option<String>,
    /// The spending of every category but these, and of none, as the group "Übrige" of a chart of "Auswertungen" sums
    /// it (#86).
    pub except_categories: Option<Vec<u32>>,
}

/// A document linked to a booking, with the link's rule for "Warum?".
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LinkedDocument {
    pub link: u32,
    pub document: u32,
    pub name: String,
    /// A mail has no page to show, its text stands in its place (#158).
    pub file_type: String,
    pub why: String,
}

/// A move a booking is half of.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MoveOf {
    pub pair: u32,
    pub why: String,
    /// The other account, by name.
    pub other: Option<String>,
    pub made: bool,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BookingRow {
    pub id: u32,
    pub account: String,
    pub day: String,
    pub party: Option<String>,
    pub other_side: Option<String>,
    pub purpose: String,
    pub kind: String,
    /// Money in, not out. The amount itself is the formatted text, cents never cross as a float.
    pub incoming: bool,
    pub amount: String,
    pub category: Option<u32>,
    /// Whether the category is the party's, not the booking's own.
    pub category_by_party: bool,
    pub documents: Vec<LinkedDocument>,
    pub movement: Option<MoveOf>,
    /// The statement document it was read from, and the page of its line.
    pub statement: Option<u32>,
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BookingPage {
    pub rows: Vec<BookingRow>,
    /// Where `rows` start in the whole list, so a page around a booking can load the newer rows too (#58).
    pub offset: u32,
    /// The booking of `around` is not in the list, because it no longer exists or the filter leaves it out.
    pub missing: bool,
    pub total: u32,
    /// Money in and out of the bookings found, moves left out.
    pub income: String,
    pub spending: String,
}

/// A booking as the query reads it: id, account, day, party, other side, purpose, kind, cents, own
/// category, the party's category, statement document, page.
type RawBooking = (
    i64,
    String,
    String,
    Option<String>,
    Option<String>,
    String,
    String,
    i64,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
);

/// The German sentence of a rule, for "Warum?", from the one table of `joined::why`.
fn why(rule: &str) -> String {
    crate::joined::why(rule).to_owned()
}

#[tauri::command(async)]
#[specta::specta]
pub fn list_bookings(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    filter: BookingFilter,
) -> Result<BookingPage, CommandError> {
    super::read(&reading, &archive, |conn| bookings_page(conn, &filter))
}

/// A booking as a source or an entry names it (#58): its party, or the other side, and its day, "Beispiel Markt · 03.11.2026".
/// A booking that no longer exists reads "Buchung".
pub fn booking_line(conn: &rusqlite::Connection, booking: i64) -> Result<String, CommandError> {
    let found: Option<(Option<String>, Option<String>, String)> = conn
        .query_row(
            "SELECT p.name, b.other_side, b.day FROM bookings b LEFT JOIN parties p ON p.id = b.party_id WHERE b.id = ?1",
            [booking],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(database)?;
    Ok(match found {
        None => "Buchung".to_owned(),
        Some((party, other, day)) => {
            let day = day
                .parse::<jiff::civil::Date>()
                .map_or(day.clone(), |day| day.strftime("%d.%m.%Y").to_string());
            match party.or(other) {
                Some(who) => format!("{who} · {day}"),
                None => day,
            }
        }
    })
}

/// A document as a source or an entry names it (#58): its name, or "Dokument" when it no longer exists.
pub fn document_line(conn: &rusqlite::Connection, document: i64) -> Result<String, CommandError> {
    Ok(conn
        .query_row(
            "SELECT coalesce(name, original_name) FROM documents WHERE id = ?1",
            [document],
            |row| row.get(0),
        )
        .optional()
        .map_err(database)?
        .unwrap_or_else(|| "Dokument".to_owned()))
}

/// How many rows stand above the booking a jump leads to, so it is seen with what came before it.
const AROUND_BEFORE: u32 = 20;

/// The bookings a filter of "Umsätze" finds: the tables, the condition and its twelve values, so a page, the heads of
/// its months and its days count the same bookings (#64, #87).
pub(crate) const FILTER_JOINED: &str = "FROM bookings b LEFT JOIN parties p ON p.id = b.party_id LEFT JOIN categories c ON c.id = iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))";
pub(crate) const FILTER_CONDITION: &str = "b.replaced_by IS NULL
             AND (?1 IS NULL OR b.account_id = ?1)
             AND (?2 IS NULL OR b.day >= ?2) AND (?3 IS NULL OR b.day <= ?3)
             AND (?4 IS NULL OR iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)) = ?4)
             AND (?5 IS NULL OR b.other_side LIKE ?5 OR b.purpose LIKE ?5 OR p.name LIKE ?5 OR abs(b.amount_cents) = ?8)
             AND (?6 IS NULL
                  OR (?6 = 'moves' AND EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL))
                  OR (?6 IN ('in', 'out')
                      AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
                      AND (CASE WHEN b.amount_cents >= 0 THEN coalesce(c.direction, '') <> 'out' ELSE coalesce(c.direction, '') = 'in' END) = (?6 = 'in')))
             AND (coalesce(?7, 0) = 0 OR iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)) IS NULL)
             AND (?9 IS NULL
                  OR (?9 = 'with' AND EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL))
                  OR (?9 = 'without' AND b.amount_cents < 0
                      AND NOT EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL)
                      AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
                      AND b.needs_no_document = 0 AND coalesce(p.needs_no_document, 0) = 0))
             AND (?10 IS NULL OR (?10 = 0 AND b.party_id IS NULL) OR b.party_id = ?10)
             AND (?11 IS NULL OR b.id IN (SELECT value FROM json_each(?11)))
             AND (?12 IS NULL OR iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)) IS NULL
                  OR iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)) NOT IN (SELECT value FROM json_each(?12)))";

/// The values of `FILTER_CONDITION`, `?1` to `?12`.
pub(crate) fn filter_values(filter: &BookingFilter) -> Vec<rusqlite::types::Value> {
    use rusqlite::types::Value;
    let text = filter
        .text
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(|text| format!("%{}%", text.replace('%', "")));
    // An amount typed into the search finds the bookings of that amount, in or out (#64).
    let amount = filter
        .text
        .as_deref()
        .map(str::trim)
        .and_then(|text| Cents::parse_de(text.trim_end_matches('€').trim()).ok())
        .map(|cents| cents.value().abs());
    let only = filter
        .bookings
        .as_ref()
        .map(|ids| serde_json::to_string(ids).unwrap_or_else(|_| "[]".into()));
    let except = filter
        .except_categories
        .as_ref()
        .map(|ids| serde_json::to_string(ids).unwrap_or_else(|_| "[]".into()));
    let int = |value: Option<i64>| value.map_or(Value::Null, Value::Integer);
    let text_value = |value: Option<String>| value.map_or(Value::Null, Value::Text);
    vec![
        int(filter.account.map(i64::from)),
        text_value(filter.from.clone()),
        text_value(filter.to.clone()),
        int(filter.category.map(i64::from)),
        text_value(text),
        text_value(filter.direction.clone()),
        int(filter.without_category.map(i64::from)),
        int(amount),
        text_value(filter.document.clone()),
        int(filter.party.map(i64::from)),
        text_value(only),
        text_value(except),
    ]
}

/// A page of "Umsätze", newest first.
pub fn bookings_page(
    conn: &rusqlite::Connection,
    filter: &BookingFilter,
) -> Result<BookingPage, CommandError> {
    {
        let joined = FILTER_JOINED;
        let condition = FILTER_CONDITION;
        let values = filter_values(filter);
        let args = || rusqlite::params_from_iter(values.iter());
        let (total, income, spending): (u32, i64, i64) = conn
            .query_row(
                &format!(
                    "SELECT count(*),
                        coalesce(sum(CASE WHEN b.amount_cents > 0 AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL) THEN b.amount_cents END), 0),
                        coalesce(sum(CASE WHEN b.amount_cents < 0 AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL) THEN b.amount_cents END), 0)
                     {joined} WHERE {condition}"
                ),
                args(),
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(database)?;
        let limit = filter.limit.clamp(1, 500);
        let (offset, missing) = match filter.around {
            None => (filter.offset, false),
            Some(booking) => {
                let at: Option<(String, i64)> = conn
                    .query_row(
                        &format!("SELECT b.day, b.id {joined} WHERE {condition} AND b.id = ?13"),
                        rusqlite::params_from_iter(
                            values
                                .iter()
                                .cloned()
                                .chain([rusqlite::types::Value::Integer(i64::from(booking))]),
                        ),
                        |row| Ok((row.get(0)?, row.get(1)?)),
                    )
                    .optional()
                    .map_err(database)?;
                match at {
                    None => (0, true),
                    Some((day, id)) => {
                        let before: u32 = conn
                            .query_row(
                                &format!("SELECT count(*) {joined} WHERE {condition} AND (b.day > ?13 OR (b.day = ?13 AND b.id > ?14))"),
                                rusqlite::params_from_iter(values.iter().cloned().chain([rusqlite::types::Value::Text(day), rusqlite::types::Value::Integer(id)])),
                                |row| row.get(0),
                            )
                            .map_err(database)?;
                        (before.saturating_sub(AROUND_BEFORE), false)
                    }
                }
            }
        };
        let rows: Vec<RawBooking> = conn
            .prepare(&format!(
                "SELECT b.id, a.name, b.day, p.name, b.other_side, b.purpose, b.kind, b.amount_cents, b.category_id, iif(b.no_category, NULL, p.category_id), s.document_id, b.page
                 FROM bookings b JOIN accounts a ON a.id = b.account_id LEFT JOIN parties p ON p.id = b.party_id
                 LEFT JOIN categories c ON c.id = iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))
                 LEFT JOIN statements s ON s.id = b.statement_id
                 WHERE {condition} ORDER BY b.day DESC, b.id DESC LIMIT {limit} OFFSET {offset}"
            ))
            .map_err(database)?
            .query_map(args(), |row| {
                Ok((
                    row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?,
                    row.get(6)?, row.get(7)?, row.get(8)?, row.get(9)?, row.get(10)?, row.get(11)?,
                ))
            })
            .map_err(database)?
            .collect::<rusqlite::Result<_>>()
            .map_err(database)?;
        let mut out = Vec::new();
        for (
            id,
            account,
            day,
            party,
            other_side,
            purpose,
            kind,
            cents,
            own_category,
            party_category,
            statement,
            page,
        ) in rows
        {
            let documents = conn
                .prepare(
                    "SELECT l.id, l.document_id, coalesce(d.name, d.original_name), l.rule, d.file_type FROM links l JOIN documents d ON d.id = l.document_id
                     WHERE l.booking_id = ?1 AND l.undone_at IS NULL ORDER BY l.id",
                )
                .map_err(database)?
                .query_map([id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?, row.get::<_, String>(4)?)))
                .map_err(database)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(database)?
                .into_iter()
                .map(|(link, document, name, rule, file_type)| Ok(LinkedDocument { link: id32(link)?, document: id32(document)?, name, file_type, why: why(&rule) }))
                .collect::<Result<Vec<_>, CommandError>>()?;
            let movement = conn
                .query_row(
                    "SELECT m.id, m.rule, (SELECT a.name FROM bookings o JOIN accounts a ON a.id = o.account_id
                        WHERE o.id = CASE WHEN m.out_booking = ?1 THEN m.in_booking ELSE m.out_booking END),
                        (SELECT made_by IS NOT NULL FROM bookings o WHERE o.id = CASE WHEN m.out_booking = ?1 THEN m.in_booking ELSE m.out_booking END)
                     FROM booking_pairs m WHERE (m.out_booking = ?1 OR m.in_booking = ?1) AND m.undone_at IS NULL",
                    [id],
                    |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?, row.get::<_, Option<String>>(2)?, row.get::<_, Option<bool>>(3)?)),
                )
                .ok()
                .map(|(pair, rule, other, made)| Ok::<_, CommandError>(MoveOf { pair: id32(pair)?, why: why(&rule), other, made: made.unwrap_or(false) }))
                .transpose()?;
            out.push(BookingRow {
                id: id32(id)?,
                account,
                day,
                party,
                other_side,
                purpose,
                kind,
                incoming: cents > 0,
                amount: Cents::new(cents).to_string(),
                category: own_category.or(party_category).map(id32).transpose()?,
                category_by_party: own_category.is_none() && party_category.is_some(),
                documents,
                movement,
                statement: statement.map(id32).transpose()?,
                page: page.and_then(|page| u32::try_from(page).ok()),
            });
        }
        Ok(BookingPage {
            rows: out,
            offset,
            missing,
            total,
            income: Cents::new(income).to_string(),
            spending: Cents::new(spending).to_string(),
        })
    }
}

/// An order as "Bestellungen" shows it (#32).
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OrderRow {
    pub id: u32,
    pub shop: String,
    pub number: String,
    /// ISO day of the order mail.
    pub day: Option<String>,
    pub total: Option<String>,
    pub invoice: Option<u32>,
    pub invoice_name: Option<String>,
    /// The owner said it needs no invoice (#46).
    pub no_invoice: bool,
}

#[tauri::command(async)]
#[specta::specta]
pub fn list_orders(archive: State<'_, Arc<Mutex<Opened>>>) -> Result<Vec<OrderRow>, CommandError> {
    with_ready(&archive, |conn| {
        crate::orders::list(conn)
            .map_err(database)?
            .into_iter()
            .map(|order| {
                Ok(OrderRow {
                    id: id32(order.id)?,
                    shop: order.shop,
                    number: order.number,
                    day: order.day,
                    total: order.total.map(|cents| cents.to_string()),
                    invoice: order
                        .invoice
                        .as_ref()
                        .map(|(id, _)| id32(*id))
                        .transpose()?,
                    invoice_name: order.invoice.map(|(_, name)| name),
                    no_invoice: order.no_invoice,
                })
            })
            .collect()
    })
}

/// A document as the detail of a booking shows it: what it is and what was read from it.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentCard {
    /// The link, 0 for a candidate not linked yet.
    pub link: u32,
    pub document: u32,
    pub name: String,
    pub kind: String,
    pub file_type: String,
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

/// Another booking of the same party.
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

/// The statement a booking was read from.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StatementRef {
    pub document: u32,
    pub name: String,
    pub page: Option<u32>,
    /// "pdf", or "csv" for an export the window shows as a table (#102).
    pub file_type: String,
}

/// What a booking shows when it is opened (#26, the owner's word of 2026-11-26): the booking
/// itself, the documents that paid it or might, the party over the year, the other half of a move,
/// and the statement only as a reference.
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
    /// "Braucht keinen Beleg" of the booking, and of every booking of its party (#63).
    pub needs_no_document: bool,
    pub party_needs_no_document: bool,
    /// A booking by hand, which the owner may change and remove (#68), with its whole cents and its own category.
    pub by_hand: bool,
    pub cents: i32,
    pub category: Option<u32>,
}

fn card(
    conn: &rusqlite::Connection,
    link: i64,
    document: i64,
    why_text: String,
) -> Result<DocumentCard, CommandError> {
    let (name, kind, file_type): (String, String, String) = conn
        .query_row(
            "SELECT coalesce(name, original_name), kind, file_type FROM documents WHERE id = ?1",
            [document],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(database)?;
    let chosen = crate::checks::chosen(&crate::checks::values(conn, document).map_err(database)?);
    let text = |field: &str| chosen.get(field).map(|seen| seen.printed.clone());
    let payslip = kind == "payslip";
    let amount = (if payslip {
        chosen.get("auszahlung").or_else(|| chosen.get("netto"))
    } else {
        chosen.get("gross")
    })
    .and_then(|seen| seen.value.parse::<i64>().ok())
    .map(|cents| Cents::new(cents).to_string());
    Ok(DocumentCard {
        link: id32(link)?,
        document: id32(document)?,
        name,
        kind,
        file_type,
        sender: text(if payslip { "employer" } else { "sender" }),
        number: text(if payslip { "period" } else { "invoice_number" }),
        amount,
        day: chosen
            .get(if payslip { "period" } else { "invoice_date" })
            .map(|seen| seen.value.clone())
            .filter(|value| value.len() == 10),
        why: why_text,
    })
}

const MOVED: &str = "EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)";

fn brief(row: &rusqlite::Row<'_>) -> rusqlite::Result<(i64, String, String, i64)> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
}

fn to_brief(
    (id, account, day, cents): (i64, String, String, i64),
) -> Result<BookingBrief, CommandError> {
    Ok(BookingBrief {
        id: id32(id)?,
        account,
        day,
        amount: Cents::new(cents).to_string(),
        incoming: cents > 0,
    })
}

/// The detail of one booking.
pub fn detail_of(conn: &rusqlite::Connection, booking: i64) -> Result<BookingDetail, CommandError> {
    type Head = (
        String,
        String,
        Option<String>,
        String,
        Option<i64>,
        Option<String>,
        Option<String>,
        String,
        i64,
        Option<i64>,
        Option<i64>,
        Option<String>,
        Option<String>,
    );
    let (account, day, value_day, kind, party_id, party, other_side, purpose, cents, statement, page, statement_name, statement_type): Head = conn
        .query_row(
            "SELECT a.name, b.day, b.value_day, b.kind, b.party_id, p.name, b.other_side, b.purpose, b.amount_cents,
                    s.document_id, b.page, (SELECT coalesce(d.name, d.original_name) FROM documents d WHERE d.id = s.document_id),
                    (SELECT d.file_type FROM documents d WHERE d.id = s.document_id)
             FROM bookings b JOIN accounts a ON a.id = b.account_id LEFT JOIN parties p ON p.id = b.party_id
             LEFT JOIN statements s ON s.id = b.statement_id WHERE b.id = ?1",
            [booking],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?, row.get(7)?, row.get(8)?, row.get(9)?, row.get(10)?, row.get(11)?, row.get(12)?)),
        )
        .map_err(|_| CommandError::not_found())?;
    let linked: Vec<(i64, i64, String)> = conn
        .prepare("SELECT id, document_id, rule FROM links WHERE booking_id = ?1 AND undone_at IS NULL ORDER BY id")
        .map_err(database)?
        .query_map([booking], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .map_err(database)?
        .collect::<rusqlite::Result<_>>()
        .map_err(database)?;
    let documents = linked
        .into_iter()
        .map(|(link, document, rule)| card(conn, link, document, why(&rule)))
        .collect::<Result<Vec<_>, _>>()?;
    let asking: Vec<(i64, String)> = conn
        .prepare("SELECT document_id, candidates FROM link_questions WHERE answered_at IS NULL")
        .map_err(database)?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(database)?
        .collect::<rusqlite::Result<_>>()
        .map_err(database)?;
    let candidates = asking
        .into_iter()
        .filter(|(_, list)| {
            serde_json::from_str::<Vec<i64>>(list)
                .unwrap_or_default()
                .contains(&booking)
        })
        .map(|(document, _)| card(conn, 0, document, String::new()))
        .collect::<Result<Vec<_>, _>>()?;
    let year: i32 = day.get(..4).and_then(|year| year.parse().ok()).unwrap_or(0);
    let party_year = match (party_id, party) {
        (Some(party_id), Some(party)) => {
            let (count, sum): (u32, i64) = conn
                .query_row(
                    &format!("SELECT count(*), coalesce(sum(b.amount_cents), 0) FROM bookings b WHERE b.party_id = ?1 AND b.replaced_by IS NULL AND substr(b.day, 1, 4) = ?2 AND NOT {MOVED}"),
                    params![party_id, format!("{year:04}")],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(database)?;
            let latest = conn
                .prepare("SELECT b.id, a.name, b.day, b.amount_cents FROM bookings b JOIN accounts a ON a.id = b.account_id WHERE b.party_id = ?1 AND b.id <> ?2 AND b.replaced_by IS NULL ORDER BY b.day DESC, b.id DESC LIMIT 6")
                .map_err(database)?
                .query_map(params![party_id, booking], brief)
                .map_err(database)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(database)?
                .into_iter()
                .map(to_brief)
                .collect::<Result<Vec<_>, _>>()?;
            Some(PartyYear {
                party,
                year,
                count,
                sum: Cents::new(sum.abs()).to_string(),
                incoming: sum > 0,
                latest,
            })
        }
        _ => None,
    };
    let pair: Option<(i64, String, i64, bool)> = conn
        .query_row(
            "SELECT m.id, m.rule, CASE WHEN m.out_booking = ?1 THEN m.in_booking ELSE m.out_booking END,
                    (SELECT made_by IS NOT NULL FROM bookings o WHERE o.id = CASE WHEN m.out_booking = ?1 THEN m.in_booking ELSE m.out_booking END)
             FROM booking_pairs m WHERE (m.out_booking = ?1 OR m.in_booking = ?1) AND m.undone_at IS NULL",
            [booking],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get::<_, Option<bool>>(3)?.unwrap_or(false))),
        )
        .ok();
    let counterpart = match &pair {
        Some((_, _, other, _)) => conn
            .query_row(
                "SELECT b.id, a.name, b.day, b.amount_cents FROM bookings b JOIN accounts a ON a.id = b.account_id WHERE b.id = ?1",
                [other],
                brief,
            )
            .ok()
            .map(to_brief)
            .transpose()?,
        None => None,
    };
    let movement = pair
        .map(|(pair, rule, _, made)| {
            Ok::<_, CommandError>(MoveOf {
                pair: id32(pair)?,
                why: why(&rule),
                other: counterpart.as_ref().map(|other| other.account.clone()),
                made,
            })
        })
        .transpose()?;
    let (needs_no_document, party_needs_no_document, by_hand, own_category): (bool, bool, bool, Option<i64>) = conn
        .query_row(
            "SELECT b.needs_no_document, coalesce(p.needs_no_document, 0), b.made_by IS 'owner' AND b.statement_id IS NULL, b.category_id FROM bookings b LEFT JOIN parties p ON p.id = b.party_id WHERE b.id = ?1",
            [booking],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .map_err(database)?;
    Ok(BookingDetail {
        needs_no_document,
        party_needs_no_document,
        by_hand,
        cents: i32::try_from(cents).map_err(|_| CommandError::internal())?,
        category: own_category.map(id32).transpose()?,
        id: id32(booking)?,
        account,
        day,
        value_day,
        kind,
        party: party_year.as_ref().map(|year| year.party.clone()),
        other_side,
        purpose,
        incoming: cents > 0,
        amount: Cents::new(cents).to_string(),
        documents,
        candidates,
        party_year,
        movement,
        counterpart,
        statement: match (statement, statement_name) {
            (Some(document), Some(name)) => Some(StatementRef {
                document: id32(document)?,
                name,
                page: page.and_then(|page| u32::try_from(page).ok()),
                file_type: statement_type.unwrap_or_default(),
            }),
            _ => None,
        },
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn booking_detail(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    booking: u32,
) -> Result<BookingDetail, CommandError> {
    super::read(&reading, &archive, |conn| {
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

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CategoryRow {
    pub id: u32,
    pub name: String,
    /// "in" or "out".
    pub direction: String,
}

fn categories_of(conn: &rusqlite::Connection) -> Result<Vec<CategoryRow>, CommandError> {
    conn.prepare("SELECT id, name, direction FROM categories ORDER BY direction, position, id")
        .map_err(database)?
        .query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get(1)?, row.get(2)?))
        })
        .map_err(database)?
        .map(|row| {
            let (id, name, direction) = row.map_err(database)?;
            Ok(CategoryRow {
                id: id32(id)?,
                name,
                direction,
            })
        })
        .collect()
}

fn refused(error: crate::parties::CategoryError) -> CommandError {
    match error {
        crate::parties::CategoryError::Database(_) => CommandError::internal(),
        other => CommandError::refused(other.to_string()),
    }
}

#[tauri::command(async)]
#[specta::specta]
pub fn list_categories(
    archive: State<'_, Arc<Mutex<Opened>>>,
) -> Result<Vec<CategoryRow>, CommandError> {
    with_ready(&archive, categories_of)
}

#[tauri::command(async)]
#[specta::specta]
pub fn add_category(
    archive: State<'_, Arc<Mutex<Opened>>>,
    name: String,
    direction: String,
) -> Result<Vec<CategoryRow>, CommandError> {
    with_ready(&archive, |conn| {
        crate::parties::add_category(conn, &name, &direction).map_err(refused)?;
        categories_of(conn)
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn rename_category(
    archive: State<'_, Arc<Mutex<Opened>>>,
    category: u32,
    name: String,
) -> Result<Vec<CategoryRow>, CommandError> {
    with_ready(&archive, |conn| {
        crate::parties::rename_category(conn, i64::from(category), &name).map_err(refused)?;
        categories_of(conn)
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn remove_category(
    archive: State<'_, Arc<Mutex<Opened>>>,
    category: u32,
) -> Result<Vec<CategoryRow>, CommandError> {
    with_ready(&archive, |conn| {
        crate::parties::remove_category(conn, i64::from(category)).map_err(refused)?;
        categories_of(conn)
    })
}

/// The owner's category for a booking, or with `for_party` for all of its party ("Für alle von …").
#[tauri::command(async)]
#[specta::specta]
pub fn choose_category(
    archive: State<'_, Arc<Mutex<Opened>>>,
    booking: u32,
    category: Option<u32>,
    for_party: bool,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        crate::parties::choose_category(
            conn,
            i64::from(booking),
            category.map(i64::from),
            for_party,
            jiff::Timestamp::now(),
        )
        .map_err(database)
    })
}

/// "Rückgängig" for a link of a document to a booking.
#[tauri::command(async)]
#[specta::specta]
pub fn undo_link(archive: State<'_, Arc<Mutex<Opened>>>, link: u32) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        crate::links::undo(conn, i64::from(link), jiff::Timestamp::now())
            .map(|_| ())
            .map_err(database)
    })
}

/// "Rückgängig" for a move between own accounts.
#[tauri::command(async)]
#[specta::specta]
pub fn undo_move(archive: State<'_, Arc<Mutex<Opened>>>, pair: u32) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        crate::moves::undo(conn, i64::from(pair), jiff::Timestamp::now())
            .map(|_| ())
            .map_err(database)
    })
}

pub mod months;

#[tauri::command(async)]
#[specta::specta]
pub fn list_booking_months(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    filter: BookingFilter,
    anchor: Option<String>,
    count: u32,
) -> Result<months::BookingMonths, CommandError> {
    super::read(&reading, &archive, |conn| {
        months::booking_months(conn, &filter, anchor, count)
    })
}

#[cfg(test)]
mod tests;

/// "Konto umbenennen …" (#48).
#[tauri::command(async)]
#[specta::specta]
pub fn rename_account(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    name: String,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        crate::accounts::rename(conn, i64::from(account), &name).map_err(|error| match error {
            crate::accounts::RenameError::Database(_) => CommandError::internal(),
            other => CommandError::refused(other.to_string()),
        })
    })
}

/// A choice of "Kontoart …": its code and its German word.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KindChoice {
    pub code: String,
    pub label: String,
    /// For a kind: the rhythm it expects until the owner says otherwise. None for a rhythm.
    pub expects: Option<String>,
}

/// The kinds of accounts and the rhythms of statements "Kontoart …" offers (#159).
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KindOptions {
    pub kinds: Vec<KindChoice>,
    pub rhythms: Vec<KindChoice>,
}

pub fn kind_options() -> KindOptions {
    use crate::accounts::kinds::{Expects, Kind};
    KindOptions {
        kinds: Kind::ALL
            .into_iter()
            .map(|kind| KindChoice {
                code: kind.code().to_owned(),
                label: kind.label().to_owned(),
                expects: Some(kind.default_expects().code().to_owned()),
            })
            .collect(),
        rhythms: Expects::ALL
            .into_iter()
            .map(|expects| KindChoice {
                code: expects.code().to_owned(),
                label: expects.label().to_owned(),
                expects: None,
            })
            .collect(),
    }
}

/// The kinds and rhythms of "Kontoart …" with the rhythm each kind starts with (#159).
#[tauri::command(async)]
#[specta::specta]
pub fn account_kind_options() -> Result<KindOptions, CommandError> {
    Ok(kind_options())
}

/// "Kontoart …" (#159): the kind of an account and the statements it expects, by their codes.
#[tauri::command(async)]
#[specta::specta]
pub fn set_account_kind(
    archive: State<'_, Arc<Mutex<Opened>>>,
    account: u32,
    kind: String,
    expects: String,
) -> Result<(), CommandError> {
    use crate::accounts::kinds::{self, Expects, Kind};
    let (Some(kind), Some(expects)) = (Kind::parse(&kind), Expects::parse(&expects)) else {
        return Err(CommandError::refused(
            "Diese Kontoart gibt es nicht.".to_owned(),
        ));
    };
    with_ready(&archive, |conn| {
        match kinds::set(conn, i64::from(account), kind, expects) {
            Ok(true) => Ok(()),
            Ok(false) => Err(CommandError::refused("Nicht gefunden.".to_owned())),
            Err(_) => Err(CommandError::internal()),
        }
    })
}

/// "Braucht keinen Beleg" (#63), for the booking or for every booking of its party, and its undoing.
#[tauri::command(async)]
#[specta::specta]
pub fn set_needs_no_document(
    archive: State<'_, Arc<Mutex<Opened>>>,
    booking: u32,
    party: bool,
    needs: bool,
) -> Result<BookingDetail, CommandError> {
    with_ready(&archive, |conn| {
        let booking = i64::from(booking);
        if party {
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
        } else {
            conn.execute(
                "UPDATE bookings SET needs_no_document = ?2 WHERE id = ?1",
                params![booking, needs],
            )
            .map_err(database)?;
        }
        detail_of(conn, booking)
    })
}
