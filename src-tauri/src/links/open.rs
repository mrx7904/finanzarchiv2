//! What a document without a link brings to the rules.

use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::Connection;

use super::bookings::Booking;
use super::{PAYPAL, alnum, day, parameters, plus};
use crate::checks::Seen;
use crate::kinds::Kind;
use crate::readers::means;

/// The means of payment a document names, as far as a rule asks for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Means {
    PayPal,
    /// A card settled once a month.
    CreditCard,
    /// Any other card, or a wallet that stands for one.
    Card,
}

pub(super) struct Document {
    pub id: i64,
    pub kind: Kind,
    pub party: Option<i64>,
    /// The amount its booking has: money out is below zero.
    pub cents: i64,
    pub number: Option<String>,
    /// The order number, which a shop's booking names in place of the invoice's.
    pub order: Option<String>,
    /// The words of the sender's or employer's name that may tell its bookings.
    pub words: Vec<String>,
    /// The day of the document: an invoice's date, a payslip's last day of its month.
    pub on: Date,
    /// Paid over PayPal, as its mail says.
    pub by_paypal_mail: bool,
    /// The means of payment it names: a PayPal mail's is PayPal.
    pub means: Option<Means>,
    /// A credit note: money that comes in, and no invoice to pay in parts.
    pub credit: bool,
    /// The sender as the document names it, empty when it names none.
    pub sender: String,
    /// The day of the order an invoice names, never after its date.
    pub ordered: Option<Date>,
    /// A receipt that only authorises an amount: linked where a rule is sure, never asked about.
    pub authorised: bool,
    pub from: Date,
    pub until: Date,
}

impl Document {
    pub(super) fn payee(&self) -> Payee<'_> {
        Payee {
            party: self.party,
            sender: &self.sender,
            words: &self.words,
        }
    }

    pub(super) fn named_by(&self, party: Option<i64>, name: &str) -> bool {
        self.payee().is_named_by(party, name)
    }

    pub(super) fn is_party_of(&self, booking: &Booking) -> bool {
        self.party.is_some() && booking.party == self.party
    }

    pub(super) fn has_a_word_in(&self, booking: &Booking) -> bool {
        let text = alnum(&booking.purpose);
        self.words.iter().any(|word| text.contains(&alnum(word)))
    }

    /// Whether the payee of a booking is the document's own: the booking's party is its party, or the shop a
    /// PayPal booking names after "Ihr Einkauf bei" is its sender, one name in the other. A word of the sender
    /// somewhere in the purpose is not enough to decide by: "Apple Pay" stands in the purpose of every purchase
    /// with that wallet. A PayPal mail that names no payee, only PayPal, has none to compare.
    pub(super) fn paid_to(&self, booking: &Booking) -> bool {
        if self.sender.to_lowercase().contains(PAYPAL) {
            return false;
        }
        self.is_party_of(booking)
            || booking
                .bought_at
                .as_deref()
                .is_some_and(|name| crate::payments::names_match(name, &self.sender))
    }

    /// Whether a booking names the document, enough to ask about it: its payee is the document's, or a word of the
    /// sender stands in its purpose, the names of wallets left out.
    pub(super) fn named_in(&self, booking: &Booking) -> bool {
        self.paid_to(booking) || self.named_by(booking.party, &without_wallets(&booking.purpose))
    }

    pub(super) fn same_party(&self, other: &Document) -> bool {
        (self.party.is_some() && self.party == other.party)
            || crate::payments::names_match(&self.sender, &other.sender)
    }

    pub(super) fn has_in_its_days(&self, booking: &Booking) -> bool {
        booking.day >= self.from && booking.day <= self.until
    }

    /// The numbers a purpose may name the document by, folded, those shorter than `min_letters` left out.
    pub(super) fn numbers(&self, min_letters: usize) -> Vec<String> {
        [&self.number, &self.order]
            .into_iter()
            .flatten()
            .map(|number| alnum(number))
            .filter(|number| number.len() >= min_letters)
            .collect()
    }
}

/// Who a document names as the one it pays: its party, its sender and the words of the sender that tell it.
pub(super) struct Payee<'a> {
    pub party: Option<i64>,
    pub sender: &'a str,
    pub words: &'a [String],
}

impl Payee<'_> {
    /// Whether a booking names this payee by its party or by the name it prints: the party is the same, or a word
    /// of the sender stands in the name, or the whole folded sender does.
    pub(super) fn is_named_by(&self, party: Option<i64>, name: &str) -> bool {
        if self.party.is_some() && self.party == party {
            return true;
        }
        let text = alnum(name);
        let folded = crate::parties::fold(self.sender);
        self.words.iter().any(|word| text.contains(&alnum(word)))
            || (folded.chars().count() >= parameters::MIN_WORD
                && crate::parties::fold(name).contains(folded.as_str()))
    }
}

/// A purpose without the names of the wallets a card was held to the till with: they name no payee.
fn without_wallets(purpose: &str) -> String {
    parameters::WALLETS
        .iter()
        .fold(purpose.to_lowercase(), |text, wallet| {
            text.replace(*wallet, " ")
        })
}

/// The words of a sender's or employer's name that may tell its bookings: long enough, no legal form, no word of
/// a payment service.
pub(super) fn words_of(sender: &str) -> Vec<String> {
    crate::naming::without_legal_form(sender)
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= parameters::MIN_WORD)
        .filter(|word| !parameters::COMMON_WORDS.contains(word))
        .map(str::to_owned)
        .collect()
}

/// The filed invoices, receipts and payslips without a link whose question the owner has not answered (an
/// answered question, or a link undone, leaves a document to the owner), with what the rules need. A question
/// still open is decided again. In a fixed order: of two documents of one amount the earlier takes the booking, at
/// every pass.
pub(super) fn open_documents(conn: &Connection) -> rusqlite::Result<Vec<Document>> {
    let rows: Vec<(i64, String, Option<i64>)> = conn
        .prepare(
            "SELECT id, kind, party_id FROM documents d WHERE state = 'filed' AND kind IN ('invoice', 'receipt', 'payslip')
             AND NOT EXISTS (SELECT 1 FROM links l WHERE l.document_id = d.id AND l.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM paid_by o WHERE o.document_id = d.id AND o.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM paid_outside o WHERE o.document_id = d.id AND o.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM link_questions q WHERE q.document_id = d.id AND q.answered_at IS NOT NULL)",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut documents = Vec::new();
    for (id, kind, party) in rows {
        let filed = Filed {
            id,
            kind: Kind::from_code(&kind),
            party,
            chosen: crate::checks::chosen_of(conn, id)?,
        };
        documents.extend(if filed.kind == Kind::Payslip {
            filed.as_payslip()
        } else {
            filed.as_invoice_or_receipt()
        });
    }
    documents.sort_by_key(|document| (document.on, document.id));
    Ok(documents)
}

/// A filed document as the archive holds it, before the rules know what to look for.
struct Filed {
    id: i64,
    kind: Kind,
    party: Option<i64>,
    chosen: BTreeMap<String, Seen>,
}

impl Filed {
    fn get(&self, field: &str) -> Option<String> {
        self.chosen.get(field).map(|seen| seen.value.clone())
    }

    fn sender(&self) -> String {
        self.get("sender")
            .or_else(|| self.get("employer"))
            .unwrap_or_default()
    }

    /// None where the payout, else the Netto, or the month is missing.
    fn as_payslip(&self) -> Option<Document> {
        let cents = self
            .get("auszahlung")
            .or_else(|| self.get("netto"))
            .and_then(|cents| cents.parse().ok())?;
        let first = day(&format!("{}-01", self.get("period")?))?;
        let last = first.last_of_month();
        let sender = self.sender();
        Some(Document {
            id: self.id,
            kind: self.kind,
            party: self.party,
            cents,
            number: None,
            order: None,
            words: words_of(&sender),
            on: last,
            by_paypal_mail: false,
            means: None,
            credit: false,
            sender,
            ordered: None,
            authorised: false,
            from: first,
            until: plus(last, parameters::SALARY_DAYS_AFTER_MONTH),
        })
    }

    /// None where the gross or the date is missing, and for a receipt paid from PayPal's balance: it takes no
    /// booking of a bank. It stands for the payment itself, and next month's booking of the same amount belongs to
    /// next month's invoice.
    fn as_invoice_or_receipt(&self) -> Option<Document> {
        let gross = self.get("gross")?.parse::<i64>().ok()?;
        let issued = self.get("invoice_date").and_then(|date| day(&date))?;
        let due = self
            .get("due_date")
            .and_then(|date| day(&date))
            .unwrap_or(issued);
        if self.get(means::PAID_FROM).as_deref() == Some(means::BALANCE) {
            return None;
        }
        let by_paypal_mail = self.get(crate::readers::paypal::VIA).is_some();
        let credit = self.kind == Kind::Invoice && self.get(means::CREDIT_NOTE).is_some();
        let long_enough = |number: &String| alnum(number).len() >= parameters::MIN_NUMBER;
        let sender = self.sender();
        Some(Document {
            id: self.id,
            kind: self.kind,
            party: self.party,
            // An invoice is paid by money out, a credit note by money in.
            cents: if credit { gross.abs() } else { -gross },
            number: self.get("invoice_number").filter(long_enough),
            order: self.get("order_number").filter(long_enough),
            words: words_of(&sender),
            on: issued,
            by_paypal_mail,
            means: self.means(by_paypal_mail),
            credit,
            sender,
            ordered: self
                .get(crate::readers::invoice::ORDER_DATE)
                .and_then(|date| day(&date))
                .filter(|ordered| *ordered <= issued),
            authorised: self.kind == Kind::Receipt
                && self.get(crate::readers::paypal::AUTHORISED).is_some(),
            from: plus(issued, -parameters::DAYS_BEFORE),
            until: plus(due.max(issued), parameters::DAYS_AFTER),
        })
    }

    fn means(&self, by_paypal_mail: bool) -> Option<Means> {
        if by_paypal_mail {
            return Some(Means::PayPal);
        }
        match self.get(means::PAID_WITH).as_deref() {
            Some(means::PAYPAL) => Some(Means::PayPal),
            Some(means::CREDIT_CARD) => Some(Means::CreditCard),
            Some(means::CARD) => Some(Means::Card),
            _ => None,
        }
    }
}
