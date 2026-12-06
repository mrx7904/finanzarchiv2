//! The second pass: the amount with the party in the days, or a payslip's Netto from its employer. Where no rule
//! is sure, the owner is asked.

use jiff::civil::Date;
use serde_json::json;

use super::bookings::Booking;
use super::open::Document;
use super::run::{Run, first_candidates};
use super::{
    Link, RULE_AMOUNT_NAME, RULE_NEAREST, RULE_PAIR, RULE_PARTY_AMOUNT, RULE_PAYPAL, RULE_PAYSLIP,
    forget_question, parameters,
};
use crate::kinds::Kind;

/// The booking a rule is sure of.
struct Sure {
    booking: i64,
    day: Date,
    rule: &'static str,
}

impl<'a> Run<'a> {
    pub(super) fn link_by_amount(&mut self) -> rusqlite::Result<()> {
        let documents = self.documents;
        for (at, document) in documents.iter().enumerate() {
            if !self.is_linked(document) {
                self.link_or_ask(at, document)?;
            }
        }
        Ok(())
    }

    fn link_or_ask(&mut self, at: usize, document: &'a Document) -> rusqlite::Result<()> {
        // An invoice paid by its receipts takes no booking of its own amount: that would be another payment.
        if self.is_paid_by_its_receipts(document) || self.waits_for_its_receipt(document) {
            return forget_question(self.conn, document.id);
        }
        let of_the_amount = self.of_the_amount_in_the_days(document);
        let sure = sure_among(document, &of_the_amount);
        let candidates = first_candidates(of_the_amount.iter().map(|booking| booking.id));
        if let Some(sure) = sure {
            return self.link_the_sure(document, &sure);
        }
        if self.link_in_parts(document)? {
            return Ok(());
        }
        // A pair is one payment, so it is one question: the other document of the pair is asked already, and takes
        // this one along once the owner answered.
        if self
            .partner
            .get(&document.id)
            .is_some_and(|other| self.asked.contains(other))
        {
            return forget_question(self.conn, document.id);
        }
        if candidates.is_empty() {
            return self.ask_off_the_amount(at, document);
        }
        // A receipt that only authorises an amount is no payment to ask about: where no rule is sure of its
        // booking it stays a filed authorisation, and the final charge of its order is looked for later.
        if document.authorised {
            return forget_question(self.conn, document.id);
        }
        self.ask(document, candidates)
    }

    /// The invoice of a pair whose receipt shows another amount waits for its receipt: the receipt is what was
    /// paid, and the invoice's own amount would find next month's booking.
    fn waits_for_its_receipt(&self, document: &Document) -> bool {
        document.kind == Kind::Invoice
            && self
                .partner
                .get(&document.id)
                .and_then(|other| self.documents.iter().find(|open| open.id == *other))
                .is_some_and(|receipt| {
                    receipt.kind == Kind::Receipt && receipt.cents != document.cents
                })
    }

    fn of_the_amount_in_the_days(&self, document: &Document) -> Vec<&Booking> {
        self.bookings
            .iter()
            .filter(|booking| {
                booking.cents == document.cents
                    && document.has_in_its_days(booking)
                    && booking.can_have_paid(document)
                    && !self.is_nearer_to_another(booking, document)
            })
            .collect()
    }

    /// The nearer document wins: a booking that another open document of the same party and amount could take as
    /// well, and whose date lies nearer to it, is left to that one. This month's booking of a subscription goes to
    /// this month's invoice, and last month's invoice looks further.
    fn is_nearer_to_another(&self, booking: &Booking, document: &Document) -> bool {
        let own = (booking.day - document.on).get_days().abs();
        self.documents.iter().any(|other| {
            other.id != document.id
                && other.cents == document.cents
                && !self.is_linked(other)
                && self.partner.get(&document.id) != Some(&other.id)
                && !self.is_paid_by_its_receipts(other)
                && document.same_party(other)
                && other.has_in_its_days(booking)
                && booking.can_have_paid(other)
                && (booking.day - other.on).get_days().abs() < own
        })
    }

    fn link_the_sure(&mut self, document: &Document, sure: &Sure) -> rusqlite::Result<()> {
        self.store(&Link {
            document: document.id,
            booking: sure.booking,
            cents: document.cents,
            rule: sure.rule,
            inputs: json!({ "party": document.party, "cents": document.cents, "day": sure.day.to_string() }),
        })?;
        self.settle(document.id)?;
        // The other of an invoice and its receipt was paid by the same booking.
        if let Some(&other) = self.partner.get(&document.id)
            && !self.linked.contains(&other)
            && self.documents.iter().any(|open| open.id == other)
        {
            self.store(&Link {
                document: other,
                booking: sure.booking,
                cents: document.cents,
                rule: RULE_PAIR,
                inputs: json!({ "pair": document.id }),
            })?;
            self.settle(other)?;
        }
        self.take(sure.booking);
        Ok(())
    }
}

/// The rules of the exact amount, the surest first: the one booking of the party, the one that names the sender,
/// the nearest of several, the one PayPal booking of a PayPal receipt.
fn sure_among(document: &Document, of_the_amount: &[&Booking]) -> Option<Sure> {
    let of_the_party: Vec<&Booking> = of_the_amount
        .iter()
        .copied()
        .filter(|booking| document.is_party_of(booking))
        .collect();
    let naming_the_sender: Vec<&Booking> = of_the_amount
        .iter()
        .copied()
        .filter(|booking| document.has_a_word_in(booking))
        .collect();
    let sure = |booking: &Booking, rule| Sure {
        booking: booking.id,
        day: booking.day,
        rule,
    };
    match (of_the_party.as_slice(), naming_the_sender.as_slice()) {
        ([one], _) if document.kind == Kind::Payslip => Some(sure(one, RULE_PAYSLIP)),
        ([one], _) => Some(sure(one, RULE_PARTY_AMOUNT)),
        ([], [one]) => Some(sure(one, RULE_AMOUNT_NAME)),
        _ => None,
    }
    .or_else(|| nearest_by_far(document, &of_the_party).map(|one| sure(one, RULE_NEAREST)))
    .or_else(|| nearest_by_far(document, &naming_the_sender).map(|one| sure(one, RULE_NEAREST)))
    .or_else(|| the_one_of_paypal(document, of_the_amount).map(|one| sure(one, RULE_PAYPAL)))
}

/// The nearest to the document's date of several bookings, when the next lies `NEAREST_GAP` days further or more.
fn nearest_by_far<'b>(document: &Document, named: &[&'b Booking]) -> Option<&'b Booking> {
    if named.len() < 2 || document.kind == Kind::Payslip {
        return None;
    }
    let mut by_distance: Vec<(i32, &Booking)> = named
        .iter()
        .map(|booking| ((booking.day - document.on).get_days().abs(), *booking))
        .collect();
    by_distance.sort_by_key(|(distance, _)| *distance);
    let [(first, one), (second, _), ..] = by_distance[..] else {
        return None;
    };
    (second - first >= parameters::NEAREST_GAP).then_some(one)
}

/// A PayPal receipt and the one PayPal booking of its amount in its days. A booking that names its payee ("Ihr
/// Einkauf bei …") is taken only by a document of that party or name.
fn the_one_of_paypal<'b>(
    document: &Document,
    of_the_amount: &[&'b Booking],
) -> Option<&'b Booking> {
    let of_paypal: Vec<&Booking> = of_the_amount
        .iter()
        .copied()
        .filter(|booking| {
            document.by_paypal_mail && booking.is_of_paypal() && !booking.names_another(document)
        })
        .collect();
    match of_paypal[..] {
        [one] => Some(one),
        _ => None,
    }
}
