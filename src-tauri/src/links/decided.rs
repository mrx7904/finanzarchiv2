//! After the second pass: the candidates without doubt are linked, and an authorisation takes the final charge of
//! its order.

use rusqlite::{Connection, params};
use serde_json::json;

use super::bookings::Booking;
use super::open::Document;
use super::release::forget_candidate;
use super::run::Run;
use super::{Link, RULE_AUTHORISED, alnum, parameters};

/// The booking of the final receipt of an order, with what that receipt took of it.
struct FinalCharge {
    booking: i64,
    cents: i64,
    receipt: i64,
}

impl Run<'_> {
    /// Every question of the run is known now: a booking that another document points at as well stays a question,
    /// and the owner says which document it paid.
    pub(super) fn link_the_decided(&mut self) -> rusqlite::Result<()> {
        let documents = self.documents;
        for at in 0..self.decided.len() {
            let (booking, rule) = (self.decided[at].booking, self.decided[at].rule);
            let document = &documents[self.decided[at].document];
            let shared = self
                .pointing
                .iter()
                .any(|other| other.document != document.id && other.bookings.contains(&booking));
            let Some((cents, day)) = self.booking(booking).map(|free| (free.cents, free.day))
            else {
                continue;
            };
            if shared || self.is_linked(document) {
                continue;
            }
            // The booking is linked whole, as an answer of the owner links it: what it took is what was paid.
            self.store(&Link {
                document: document.id,
                booking,
                cents,
                rule,
                inputs: json!({ "party": document.party, "cents": document.cents, "booked": cents, "day": day.to_string() }),
            })?;
            self.settle(document.id)?;
            self.take(booking);
            forget_candidate(self.conn, booking)?;
            if self.asked.contains(&document.id) {
                self.questions = self.questions.saturating_sub(1);
            }
        }
        Ok(())
    }

    /// An authorisation and the final charge of its order: the booking of the final receipt that names the same
    /// order, else the one free booking that names its order or its transaction and takes no more than was
    /// authorised. Without either it stays a filed authorisation without a booking, and asks nothing.
    pub(super) fn link_authorisations(&mut self) -> rusqlite::Result<()> {
        let documents = self.documents;
        for document in documents.iter().filter(|document| document.authorised) {
            // One a rule linked has its booking, and the receipt of an invoice shares the booking of its pair.
            if self.is_linked(document) || self.has_a_partner(document) {
                continue;
            }
            if self.take_the_final_charge(document)? {
                continue;
            }
            let Some((booking, cents, day)) = self
                .the_one_naming(document)
                .map(|one| (one.id, one.cents, one.day))
            else {
                continue;
            };
            self.store(&Link {
                document: document.id,
                booking,
                cents,
                rule: RULE_AUTHORISED,
                inputs: json!({ "party": document.party, "authorised": document.cents, "booked": cents, "day": day.to_string() }),
            })?;
            self.linked.push(document.id);
            self.take(booking);
            forget_candidate(self.conn, booking)?;
        }
        Ok(())
    }

    fn take_the_final_charge(&mut self, document: &Document) -> rusqlite::Result<bool> {
        let Some(order) = document
            .order
            .as_deref()
            .filter(|order| alnum(order).len() >= parameters::MIN_ORDER)
        else {
            return Ok(false);
        };
        let Some(charge) = final_charge(self.conn, document, order)? else {
            return Ok(false);
        };
        self.store(&Link {
            document: document.id,
            booking: charge.booking,
            cents: charge.cents,
            rule: RULE_AUTHORISED,
            inputs: json!({ "receipt": charge.receipt, "order": order, "authorised": document.cents }),
        })?;
        self.linked.push(document.id);
        Ok(true)
    }

    fn the_one_naming(&self, document: &Document) -> Option<&Booking> {
        let numbers = document.numbers(parameters::MIN_ORDER);
        let naming: Vec<&Booking> = self
            .bookings
            .iter()
            .filter(|booking| {
                let purpose = alnum(&booking.purpose);
                booking.cents != 0
                    && booking.cents.signum() == document.cents.signum()
                    && booking.cents.abs() <= document.cents.abs()
                    && document.has_in_its_days(booking)
                    && booking.can_have_paid(document)
                    && numbers
                        .iter()
                        .any(|number| purpose.contains(number.as_str()))
            })
            .collect();
        match naming[..] {
            [one] => Some(one),
            _ => None,
        }
    }
}

/// The booking of the final receipt of an authorisation's order: another filed receipt of its party that is no
/// authorisation, names the same order and is linked to one booking.
fn final_charge(
    conn: &Connection,
    document: &Document,
    order: &str,
) -> rusqlite::Result<Option<FinalCharge>> {
    let Some(party) = document.party else {
        return Ok(None);
    };
    let mut found: Vec<FinalCharge> = conn
        .prepare(
            "SELECT DISTINCT l.booking_id, l.cents, d.id FROM field_values v
             JOIN documents d ON d.id = v.document_id AND d.kind = 'receipt' AND d.state = 'filed' AND d.id <> ?1 AND d.party_id = ?2
             JOIN links l ON l.document_id = d.id AND l.undone_at IS NULL AND l.rule <> ?5
             JOIN bookings b ON b.id = l.booking_id AND b.replaced_by IS NULL
             WHERE v.field = 'order_number' AND v.value = ?3
             AND NOT EXISTS (SELECT 1 FROM field_values a WHERE a.document_id = d.id AND a.field = ?4)
             ORDER BY l.id",
        )?
        .query_map(
            params![
                document.id,
                party,
                order,
                crate::readers::paypal::AUTHORISED,
                crate::paid_by::RULE_LINK
            ],
            |row| {
                Ok(FinalCharge {
                    booking: row.get(0)?,
                    cents: row.get(1)?,
                    receipt: row.get(2)?,
                })
            },
        )?
        .collect::<rusqlite::Result<_>>()?;
    Ok(match found.len() {
        1 => found.pop(),
        _ => None,
    })
}
