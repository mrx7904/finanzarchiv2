//! The bookings the rules may link, and the settlements of credit cards.

use jiff::civil::Date;
use rusqlite::Connection;

use super::open::{Document, Means};
use super::{day, parameters};

const PAYPAL: &str = "paypal";

/// A booking the rules may link: not replaced, no move, not linked yet.
#[derive(Clone)]
pub(super) struct Booking {
    pub id: i64,
    pub day: Date,
    pub cents: i64,
    pub party: Option<i64>,
    /// The other side and the purpose, as one text.
    pub purpose: String,
    /// What the bank calls the booking: "Kartenzahlung", "Lastschrift".
    pub kind: String,
    /// The shop a PayPal booking names after "Ihr Einkauf bei": its payee.
    pub bought_at: Option<String>,
}

impl Booking {
    /// Whether a PayPal booking names a payee that is not the document's: the rule of the one PayPal booking
    /// leaves it to the document it names. A document that names no sender cannot be told from the payee and is
    /// left as it was.
    pub(super) fn names_another(&self, document: &Document) -> bool {
        self.is_of_paypal()
            && self
                .bought_at
                .as_deref()
                .is_some_and(|name| !document.named_by(self.party, name))
            && !(document.sender.is_empty() && document.party.is_none())
    }

    pub(super) fn is_of_paypal(&self) -> bool {
        self.purpose.to_lowercase().contains(PAYPAL)
    }

    /// Whether the booking is the settlement of a credit card: it names no payee, it holds many.
    pub(super) fn settles_a_card(&self) -> bool {
        crate::parties::card_settlement(&self.purpose)
    }

    /// Paid by card at a till or in a shop. A card behind PayPal ("VISA PAYPAL *…") is PayPal's.
    fn is_by_card(&self) -> bool {
        if self.is_of_paypal() {
            return false;
        }
        let text = format!("{} {}", self.kind, self.purpose).to_lowercase();
        parameters::CARD_PARTS
            .iter()
            .any(|part| text.contains(part))
            || text
                .split(|c: char| !c.is_alphanumeric())
                .any(|word| parameters::CARD_WORDS.contains(&word))
    }

    /// Whether the booking can have paid a document by the means the document names: an invoice that names a card
    /// takes no booking of PayPal, one that names PayPal no booking by card.
    pub(super) fn can_have_paid(&self, document: &Document) -> bool {
        match document.means {
            Some(Means::CreditCard | Means::Card) => !self.is_of_paypal(),
            Some(Means::PayPal) => !self.is_by_card(),
            None => true,
        }
    }

    /// Whether the booking, of another amount or of another day, is one to ask a document about. A document paid
    /// over PayPal is asked only about a booking of PayPal or one that names it: the bank books every payment over
    /// PayPal as PayPal's.
    pub(super) fn is_asked_about_for(&self, document: &Document) -> bool {
        document.means != Some(Means::PayPal) || self.is_of_paypal() || document.named_in(self)
    }

    /// Whether the booking, near a document's amount, is one a person would look at: it names the document, or it
    /// is a booking of PayPal for a document paid over PayPal that names no other payee, or the settlement of a
    /// card, which names nobody. A booking of another payee that happens to lie near the amount is none.
    pub(super) fn is_worth_a_look_for(&self, document: &Document) -> bool {
        document.named_in(self)
            || (document.means == Some(Means::PayPal)
                && self.is_of_paypal()
                && !self.names_another(document))
            || (document.means != Some(Means::PayPal) && self.settles_a_card())
    }
}

/// In a fixed order, which the candidates of a question keep.
pub(super) fn free_bookings(conn: &Connection) -> rusqlite::Result<Vec<Booking>> {
    struct Row {
        id: i64,
        day: String,
        cents: i64,
        party: Option<i64>,
        purpose: String,
        other_side: Option<String>,
        kind: String,
    }
    let rows: Vec<Row> = conn
        .prepare(
            "SELECT id, day, amount_cents, party_id, purpose, other_side, kind FROM bookings b WHERE replaced_by IS NULL AND (made_by IS NULL OR made_by = 'owner')
             AND NOT EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM booking_pairs p WHERE (p.out_booking = b.id OR p.in_booking = b.id) AND p.undone_at IS NULL)",
        )?
        .query_map([], |row| {
            Ok(Row {
                id: row.get(0)?,
                day: row.get(1)?,
                cents: row.get(2)?,
                party: row.get(3)?,
                purpose: row.get(4)?,
                other_side: row.get(5)?,
                kind: row.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut bookings: Vec<Booking> = rows
        .into_iter()
        .filter_map(|row| {
            Some(Booking {
                id: row.id,
                day: day(&row.day)?,
                cents: row.cents,
                party: row.party,
                bought_at: crate::parties::bought_at(&row.purpose),
                purpose: format!("{} {}", row.other_side.unwrap_or_default(), row.purpose),
                kind: row.kind,
            })
        })
        .collect();
    bookings.sort_by_key(|booking| (booking.day, booking.id));
    Ok(bookings)
}

/// A settlement of a credit card with what no document took of it yet: one booking of the month for several
/// purchases, so several documents may each take a part of it.
pub(super) struct Settlement {
    pub id: i64,
    pub day: Date,
    pub left: i64,
}

/// The settlements of credit cards that count, by day.
pub(super) fn settlements(conn: &Connection) -> rusqlite::Result<Vec<Settlement>> {
    struct Row {
        id: i64,
        day: String,
        taken_from_the_account: i64,
        purpose: String,
        other_side: Option<String>,
        taken_by_documents: i64,
    }
    let rows: Vec<Row> = conn
        .prepare(
            "SELECT b.id, b.day, -b.amount_cents, b.purpose, b.other_side,
                    coalesce((SELECT sum(abs(l.cents)) FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL), 0)
             FROM bookings b WHERE b.amount_cents < 0 AND b.replaced_by IS NULL AND (b.made_by IS NULL OR b.made_by = 'owner')
             AND NOT EXISTS (SELECT 1 FROM booking_pairs p WHERE (p.out_booking = b.id OR p.in_booking = b.id) AND p.undone_at IS NULL)
             ORDER BY b.day, b.id",
        )?
        .query_map([], |row| {
            Ok(Row {
                id: row.get(0)?,
                day: row.get(1)?,
                taken_from_the_account: row.get(2)?,
                purpose: row.get(3)?,
                other_side: row.get(4)?,
                taken_by_documents: row.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter(|row| {
            crate::parties::card_settlement(&format!(
                "{} {}",
                row.other_side.as_deref().unwrap_or_default(),
                row.purpose
            ))
        })
        .filter_map(|row| {
            Some(Settlement {
                id: row.id,
                day: day(&row.day)?,
                left: row.taken_from_the_account - row.taken_by_documents,
            })
        })
        .collect())
}
