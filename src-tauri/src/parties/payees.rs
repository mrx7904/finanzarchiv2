//! The payee a booking names: a payment service paid someone else, and that payee is the party.

use std::sync::LazyLock;

use jiff::Timestamp;
use regex::Regex;
use rusqlite::{Connection, OptionalExtension, params};

use super::{SEPA_KEYS, is_reference, party_of};
use crate::fixed::pattern;

static PAYEE_BEFORE: LazyLock<Regex> = LazyLock::new(|| pattern(r"\.\s+([^,.\s][^,]*?),\s*Ihr\b"));

/// The bank wraps a purpose at a fixed width and so may split a word ("Ihr Einka uf bei"): each
/// letter of the three words may stand apart from the next by one space.
static PAYEE_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)\bI ?h ?r\s+E ?i ?n ?k ?a ?u ?f\s+b ?e ?i\s+(.+?)(?:\s+(?:EREF|MREF|CRED|IBAN|BIC)\b|$)",
    )
});

/// The shop of a card payment a payment service took at the till, as the bank prints it:
/// "Beispiel Bar/Beispielstr. 1/Koeln/DE 02.04.2026 um 01:06:50 Uhr …", and abroad with the time
/// of the place: "Beispiel Shop/BEISPIELSTADT/NL/1 30.01.2026 / 12:31 Ortszeit …".
static PAYEE_AT_TILL: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"^\s*([^/]+?)\s*/.*\b\d{2}\.\d{2}\.\d{4}\s+(?:um\s+|/\s*)\d{2}:\d{2}")
});

/// The shop a card paid over PayPal, named after the service by the card: "VISA PAYPAL *BEISPIEL".
static PAYEE_AFTER_STAR: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)\bpaypal\s*\*\s*(\S.*)$"));

/// The payee of a booking of a payment service, as its bank prints it: "… .PP/. Beispiel Musik,
/// Ihr Einkauf bei Beispiel Musik EREF: …", the shop at the till of a card payment over a payment
/// service and the shop after "PAYPAL *" of a card. `None` for a booking of anyone else.
pub fn payee_of(other_side: &str, purpose: &str) -> Option<String> {
    // The settlement of a credit card is the sum of its purchases, never the bank's fee, and a fee
    // of the bank booked beside a purchase is no part of the shop.
    if card_settlement(purpose) {
        return Some(CARD_SETTLEMENT.to_owned());
    }
    if bank_fee(purpose) {
        return Some(BANK_FEE.to_owned());
    }
    if !crate::categorize::payment_service(other_side) {
        return None;
    }
    let found = PAYEE_BEFORE
        .captures(purpose)
        .or_else(|| PAYEE_AFTER.captures(purpose))
        .map(|found| name_before_references(&found[1]).to_owned())
        .or_else(|| {
            PAYEE_AT_TILL
                .captures(purpose)
                .or_else(|| PAYEE_AFTER_STAR.captures(other_side))
                .map(|found| found[1].trim().to_owned())
        })?;
    (found.chars().any(char::is_alphabetic)
        && !is_reference(&found)
        && !crate::categorize::payment_service(&found))
    .then_some(found)
}

/// The bookings of a payment service that were given the service as their party get their payee,
/// once. Returns how many.
pub fn payees(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let bookings: Vec<(i64, String, String)> = conn
        .prepare(
            "SELECT b.id, coalesce(b.other_side, ''), b.purpose FROM bookings b JOIN parties p ON p.id = b.party_id
             WHERE b.other_side IS NOT NULL AND b.category_id IS NULL",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut moved = 0;
    for (id, other_side, purpose) in bookings {
        let Some(payee) = payee_of(&other_side, &purpose) else {
            // A booking that holds a SEPA reference as its payee goes back to its other side.
            let on_reference: Option<String> = conn
                .query_row(
                    "SELECT p.name FROM bookings b JOIN parties p ON p.id = b.party_id WHERE b.id = ?1",
                    [id],
                    |row| row.get(0),
                )
                .optional()?;
            if on_reference.is_some_and(|name| is_reference(&name))
                && let Some(party) = party_of(conn, &other_side, None, now)?
            {
                moved += conn.execute(
                    "UPDATE bookings SET party_id = ?2 WHERE id = ?1",
                    params![id, party],
                )?;
            }
            continue;
        };
        let Some(party) = party_of(conn, &payee, None, now)? else {
            continue;
        };
        moved += conn.execute(
            "UPDATE bookings SET party_id = ?2 WHERE id = ?1 AND party_id IS NOT ?2",
            params![id, party],
        )?;
    }
    Ok(moved)
}

/// Whether a purpose settles a credit card: "MASTERCARD Abrechnung", "Kreditkartenabrechnung".
pub fn card_settlement(purpose: &str) -> bool {
    let lower = purpose.to_lowercase();
    [
        "mastercard abrechnung",
        "visa abrechnung",
        "kreditkartenabrechnung",
        "abrechnung kreditkarte",
        "kreditkarten-abrechnung",
    ]
    .iter()
    .any(|words| lower.contains(words))
}

/// Whether a purpose is a fee of the bank: "AUSLANDSEINSATZENTGELT VISA CARD", "Kontoführungsentgelt".
fn bank_fee(purpose: &str) -> bool {
    let lower = purpose.to_lowercase();
    [
        "auslandseinsatzentgelt",
        "fremdwährungsentgelt",
        "fremdwaehrungsentgelt",
        "kontoführungsentgelt",
        "kontofuehrungsentgelt",
        "kartenentgelt",
        "abschlussentgelt",
    ]
    .iter()
    .any(|words| lower.contains(words))
}

/// The party of every settlement of a credit card: no shop and no fee, so it has no category.
pub const CARD_SETTLEMENT: &str = "Kreditkartenabrechnung";

/// The party of every fee a bank books on its own, beside the purchase it charges for.
pub const BANK_FEE: &str = "Bankentgelt";

/// The shop a PayPal booking names after "Ihr Einkauf bei". `None` when the purpose prints the
/// words without a name.
pub fn bought_at(purpose: &str) -> Option<String> {
    let found = PAYEE_AFTER.captures(purpose)?;
    let named = name_before_references(&found[1]);
    (named.chars().any(char::is_alphabetic) && !is_reference(named)).then(|| named.to_owned())
}

/// A purpose without the payee's name runs on into the SEPA references: the name ends before the
/// first of them, without the signs a bank cuts it off with.
fn name_before_references(text: &str) -> &str {
    let named = SEPA_KEYS
        .iter()
        .filter_map(|key| text.find(key))
        .min()
        .map_or(text, |at| &text[..at]);
    named.trim().trim_end_matches(['…', '.', ',']).trim()
}

/// A booking of a payment service whose purpose names no payee takes the party of the invoice or
/// receipt linked to it: a PayPal mail names its seller, and its seller's invoice paid by
/// the same booking does too. Only when the linked documents name one party, the seller's invoice
/// before the PayPal mail paired with it, and only a booking without a category of its own. Once
/// at each start. Returns how many moved.
pub fn payees_by_documents(conn: &Connection) -> rusqlite::Result<usize> {
    let bookings: Vec<(i64, String)> = conn
        .prepare(
            "SELECT b.id, p.name FROM bookings b JOIN parties p ON p.id = b.party_id
             WHERE b.category_id IS NULL AND b.replaced_by IS NULL
               AND EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL)",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut moved = 0;
    for (booking, name) in bookings {
        if !crate::categorize::payment_service(&name) {
            continue;
        }
        if let Some(party) = the_one_seller(&sellers_linked_to(conn, booking)?) {
            moved += conn.execute(
                "UPDATE bookings SET party_id = ?2 WHERE id = ?1 AND party_id IS NOT ?2",
                params![booking, party],
            )?;
        }
    }
    Ok(moved)
}

/// The party of a document linked to a booking.
struct Seller {
    party: i64,
    name: String,
    /// Whether the document is a PayPal mail paired with an invoice.
    paired: bool,
}

fn sellers_linked_to(conn: &Connection, booking: i64) -> rusqlite::Result<Vec<Seller>> {
    conn.prepare(
        "SELECT DISTINCT d.party_id, q.name,
                    EXISTS (SELECT 1 FROM receipts_of r WHERE r.receipt_id = d.id AND r.undone_at IS NULL)
                 FROM links l JOIN documents d ON d.id = l.document_id JOIN parties q ON q.id = d.party_id
                 WHERE l.booking_id = ?1 AND l.undone_at IS NULL AND d.kind IN ('invoice', 'receipt')",
    )?
    .query_map([booking], |row| {
        Ok(Seller {
            party: row.get(0)?,
            name: row.get(1)?,
            paired: row.get(2)?,
        })
    })?
    .collect()
}

/// The party the documents name when they name one: of the documents that are no paired PayPal
/// mail, else of all. A payment service is no seller.
fn the_one_seller(sellers: &[Seller]) -> Option<i64> {
    let named: Vec<&Seller> = sellers
        .iter()
        .filter(|seller| !crate::categorize::payment_service(&seller.name))
        .collect();
    let mut parties: Vec<i64> = named
        .iter()
        .filter(|seller| !seller.paired)
        .map(|seller| seller.party)
        .collect();
    if parties.is_empty() {
        parties = named.iter().map(|seller| seller.party).collect();
    }
    parties.sort_unstable();
    parties.dedup();
    match parties[..] {
        [party] => Some(party),
        _ => None,
    }
}
