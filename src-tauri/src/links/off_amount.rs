//! A document without a booking of its amount in its days: the bookings a person would look at are asked about,
//! and the one that leaves no doubt is noted for a decision.

use super::bookings::{Booking, Settlement};
use super::open::{Document, Means};
use super::run::{Decided, Pointing, Run, first_candidates};
use super::{RULE_EARLY, RULE_NEAR, forget_question, near, parameters, plus};
use crate::kinds::Kind;

/// What may be asked about a document, one kind of question at a time: the exact amount before the date, then the
/// settlement of the card it names, then a near amount, then the settlements of a card it does not name.
struct Offered<'r> {
    early: Vec<&'r Booking>,
    named_settlement: Option<i64>,
    near: Vec<&'r Booking>,
    unnamed_settlements: Vec<&'r Settlement>,
}

impl Offered<'_> {
    fn candidates(&self) -> Vec<i64> {
        if !self.early.is_empty() {
            first_candidates(self.early.iter().map(|booking| booking.id))
        } else if let Some(settlement) = self.named_settlement {
            vec![settlement]
        } else if !self.near.is_empty() {
            first_candidates(self.near.iter().map(|booking| booking.id))
        } else {
            first_candidates(
                self.unnamed_settlements
                    .iter()
                    .map(|settlement| settlement.id),
            )
        }
    }

    /// One candidate whose payee is the document's is a decision, once the run has shown that no other document
    /// points at the booking: the exact amount before the date, or the one near amount.
    fn the_one_without_doubt(&self, document: &Document) -> Option<(i64, &'static str)> {
        match (
            self.early.as_slice(),
            self.named_settlement,
            self.near.as_slice(),
        ) {
            ([one], _, _) if document.paid_to(one) => Some((one.id, RULE_EARLY)),
            ([], None, [one]) if document.paid_to(one) && !one.settles_a_card() => {
                Some((one.id, RULE_NEAR))
            }
            _ => None,
        }
    }
}

impl Run<'_> {
    pub(super) fn ask_off_the_amount(
        &mut self,
        at: usize,
        document: &Document,
    ) -> rusqlite::Result<()> {
        let offered = Offered {
            early: self.early_of_the_amount(document),
            named_settlement: self.settlement_of_the_named_card(document),
            near: self.near_the_amount(document),
            unnamed_settlements: self.settlements_of_a_card_not_named(document),
        };
        let candidates = offered.candidates();
        let decided = offered
            .the_one_without_doubt(document)
            .map(|(booking, rule)| Decided {
                document: at,
                booking,
                rule,
            });
        // An authorisation asks nothing: its one candidate without doubt is decided as any other, and without one
        // it stays a filed authorisation.
        if document.authorised {
            forget_question(self.conn, document.id)?;
            if let Some(decided) = decided {
                self.pointing.push(Pointing {
                    document: document.id,
                    bookings: vec![decided.booking],
                });
                self.decided.push(decided);
            }
            return Ok(());
        }
        if candidates.is_empty() {
            return forget_question(self.conn, document.id);
        }
        self.decided.extend(decided);
        self.ask(document, candidates)
    }

    /// The bookings of the exact amount up to `EARLY_DAYS` before the date, the nearest to the date first: a card
    /// payment at the counter, the invoice written later.
    fn early_of_the_amount(&self, document: &Document) -> Vec<&Booking> {
        let mut early: Vec<&Booking> = self
            .bookings
            .iter()
            .filter(|booking| {
                document.kind != Kind::Payslip
                    && booking.cents == document.cents
                    && booking.day >= plus(document.on, -parameters::EARLY_DAYS)
                    && booking.day < document.from
                    && booking.can_have_paid(document)
                    && booking.is_asked_about_for(document)
            })
            .collect();
        early.sort_by_key(|booking| (std::cmp::Reverse(booking.day), booking.id));
        early
    }

    /// An invoice that names a credit card: the next settlement of the card that still holds its amount. One
    /// booking of the month for several purchases, so it is asked about, never linked by a rule.
    fn settlement_of_the_named_card(&self, document: &Document) -> Option<i64> {
        self.settlements
            .iter()
            .find(|settlement| {
                document.means == Some(Means::CreditCard)
                    && document.cents < 0
                    && settlement.day >= document.on
                    && settlement.day <= plus(document.on, parameters::SETTLED_WITHIN)
                    && settlement.left >= -document.cents
            })
            .map(|settlement| settlement.id)
    }

    /// The bookings near the amount in the days: a fee, a discount, another currency. The one that names the
    /// document first, then the nearest amount.
    fn near_the_amount(&self, document: &Document) -> Vec<&Booking> {
        let names = |booking: &Booking| {
            document.is_party_of(booking)
                || document.has_a_word_in(booking)
                || (document.by_paypal_mail && booking.is_of_paypal())
        };
        let mut close: Vec<&Booking> = self
            .bookings
            .iter()
            .filter(|booking| {
                near(document.cents, booking.cents)
                    && document.has_in_its_days(booking)
                    && booking.can_have_paid(document)
                    && booking.is_worth_a_look_for(document)
            })
            .collect();
        close.sort_by_key(|booking| {
            (
                !names(booking),
                (booking.cents - document.cents).abs(),
                booking.day,
                booking.id,
            )
        });
        close
    }

    /// An invoice that names no means of payment: a card is charged at the order, so its settlement can lie before
    /// the date. With the day of its order, or once it is old, it is asked against the settlements from that day
    /// (else `SETTLED_BEFORE` days before its date) to `SETTLED_WITHIN` days after its date that still hold its
    /// amount. After the day of the order the first settlement comes first, without it the nearest to the date.
    fn settlements_of_a_card_not_named(&self, document: &Document) -> Vec<&Settlement> {
        let today = self.today();
        let mut unnamed: Vec<&Settlement> = self
            .settlements
            .iter()
            .filter(|settlement| {
                document.kind == Kind::Invoice
                    && !document.credit
                    && document.cents < 0
                    && document.means.is_none()
                    && !self.has_a_partner(document)
                    && (document.ordered.is_some()
                        || plus(document.on, parameters::OLD_AFTER) < today)
                    && settlement.day
                        >= document
                            .ordered
                            .unwrap_or_else(|| plus(document.on, -parameters::SETTLED_BEFORE))
                    && settlement.day <= plus(document.on, parameters::SETTLED_WITHIN)
                    && settlement.left >= -document.cents
            })
            .collect();
        if document.ordered.is_none() {
            unnamed.sort_by_key(|settlement| {
                (
                    (settlement.day - document.on).get_days().abs(),
                    settlement.day,
                    settlement.id,
                )
            });
        }
        unnamed
    }
}
