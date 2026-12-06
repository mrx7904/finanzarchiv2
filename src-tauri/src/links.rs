//! Documents linked to the bookings that paid them (FA-29, #24). Rules with stable ids, the surest
//! first, each link a decision with the values it saw, which "Rückgängig" takes back. Where more
//! than one booking fits, the document waits as a question in "Prüfen".

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use crate::kinds::Kind;
use crate::readers::means;

/// The invoice number stands in the purpose and the amount fits. One booking may pay several
/// invoices whose numbers it names, when their sum is its amount to the cent.
pub const RULE_NUMBER: &str = "link.number:1";
/// The amount with the party, within the days around the invoice.
pub const RULE_PARTY_AMOUNT: &str = "link.party-amount:1";
/// The amount within the days, and a word of the sender's name in the booking's other side or
/// purpose: the bank spells the party otherwise than the document.
pub const RULE_AMOUNT_NAME: &str = "link.amount-name:1";
/// A payslip's Netto from its employer, in its month or the first days after it.
pub const RULE_PAYSLIP: &str = "link.payslip:1";
/// The owner chose the booking in "Prüfen".
pub const RULE_OWNER: &str = "link.owner:1";
/// Of several bookings of the amount that name the party or the sender, the nearest to the
/// document's date, the next one 20 days further or more (#156): a subscription's booking of this
/// month beside the next month's.
pub const RULE_NEAREST: &str = "link.nearest:1";
/// A receipt paid over PayPal and the one PayPal booking of its amount in its days (#156).
pub const RULE_PAYPAL: &str = "link.paypal:1";
/// The other document of a pair of an invoice and its receipt takes the same booking (#156).
pub const RULE_PAIR: &str = "link.pair:1";
/// An invoice paid in two or three parts (#167): the bookings of its payee within two days whose sum is its amount,
/// or the bookings of the receipts that are its parts.
pub const RULE_PARTS: &str = "link.parts:1";
/// A receipt that is one of two or three parts of an invoice (#167), in `receipts_of`.
pub const RULE_PART_RECEIPT: &str = "receipt.parts:1";
/// The one booking near a document's amount in its days that names its payee and that no other document points at
/// (#170): a fee, a discount, another currency.
pub const RULE_NEAR: &str = "link.near:1";
/// The one booking of a document's amount up to 14 days before its date that names its payee and that no other
/// document points at (#170): paid at the order, the invoice written later.
pub const RULE_EARLY: &str = "link.early:1";
/// A receipt that only authorises an amount (#170) and the final charge of its order: the booking of the final
/// receipt of the order, or the one booking that names its order or its transaction and takes no more than was
/// authorised.
pub const RULE_AUTHORISED: &str = "link.authorised:1";

/// The parameters of the rules, in one place.
pub mod parameters {
    /// Days before the invoice date a payment may lie (paid in advance, a direct debit).
    pub const DAYS_BEFORE: i64 = 5;
    /// Days after the due date, or after the invoice date without one, a payment may lie.
    pub const DAYS_AFTER: i64 = 45;
    /// Days into the next month a salary may be paid.
    pub const SALARY_DAYS_AFTER_MONTH: i64 = 10;
    /// An invoice number shorter than this is too common to find in a purpose.
    pub const MIN_NUMBER: usize = 4;
    /// A word of a name shorter than this is too common to tell a party.
    pub const MIN_WORD: usize = 4;
    /// At most this many bookings are offered in a question.
    pub const MAX_CANDIDATES: usize = 5;
    /// Words of a name that tell no party: they stand in the names of payment services and their
    /// branches (a payment service's "Payment" beside a shop's "Payment GmbH", #156).
    pub const COMMON_WORDS: &[&str] = &[
        "payment",
        "payments",
        "europe",
        "european",
        "deutschland",
        "germany",
        "ireland",
        "limited",
        "services",
        "service",
        "international",
        "online",
        "group",
        "holding",
        "company",
    ];
    /// How much further than the nearest the next booking must lie for the nearest to be sure: a
    /// subscription's next booking lies a month on, two payments of one bill lie closer (#156).
    pub const NEAREST_GAP: i32 = 20;
    /// A booking this many percent off a document's amount is asked about, never linked (#163): a
    /// discount, a conversion of currency, a part rounded otherwise.
    pub const NEAR_PERCENT: i64 = 3;
    /// A payment service's fee, its share of the amount in hundredths of a percent and its fixed
    /// part in cents: a booking off by no more than both together is asked about as well (#163).
    pub const FEE_SHARE: i64 = 249;
    pub const FEE_FIXED: i64 = 39;
    /// More documents than this named by one booking are matched only as all of them or as one:
    /// every choice of some of them is tried, and their number doubles with each document.
    pub const MAX_NAMED: usize = 12;
    /// Days before the date of an invoice a booking of its exact amount is asked about (#167): a card payment at
    /// the counter, the invoice written a week later. Never linked by itself.
    pub const EARLY_DAYS: i64 = 14;
    /// Days after the date of an invoice the settlement of the credit card it names may lie (#167).
    pub const SETTLED_WITHIN: i64 = 45;
    /// Days before the date of an invoice that names no means of payment the settlement of a credit card may lie
    /// when the invoice names no day of its order (#168): a card is charged at the order.
    pub const SETTLED_BEFORE: i64 = 45;
    /// Days after its date an invoice without a booking and without a means of payment is asked against the
    /// settlements of a credit card (#168). One that names the day of its order is asked at once.
    pub const OLD_AFTER: i64 = 30;
    /// Days the parts of one invoice lie apart at most (#167): a ride and its tip.
    pub const PARTS_DAYS: i32 = 2;
    /// More receipts or bookings of one payee than this in the days of an invoice are not tried as its parts.
    pub const MAX_PART_CANDIDATES: usize = 12;
    /// The wallets a bank names in the purpose of a purchase by card (#170): no payee, though a seller is named so.
    pub const WALLETS: &[&str] = &["apple pay", "google pay"];
    /// An order number shorter than this does not tell the final charge of an authorisation (#170).
    pub const MIN_ORDER: usize = 6;
    /// The words by which a bank names a payment by card, as whole words.
    pub const CARD_WORDS: &[&str] = &["visa", "mastercard", "maestro", "girocard"];
    /// And those it writes inside a longer word or as two.
    pub const CARD_PARTS: &[&str] = &[
        "kartenzahlung",
        "kreditkarte",
        "debitkarte",
        "apple pay",
        "google pay",
    ];
}

/// The means of payment a document names, as far as a rule asks for it (#167).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Means {
    PayPal,
    /// A card settled once a month.
    CreditCard,
    /// Any other card, or a wallet that stands for one.
    Card,
}

/// Whether an amount is not the expected one but near it (#163): the same direction, and off by at
/// most 3 % or by a payment service's fee. Such a booking is asked about, never linked by itself.
pub fn near(expected: i64, actual: i64) -> bool {
    if expected == actual || expected == 0 || expected.signum() != actual.signum() {
        return false;
    }
    let amount = expected.abs();
    let percent = amount.saturating_mul(parameters::NEAR_PERCENT) / 100;
    let fee = (amount.saturating_mul(parameters::FEE_SHARE) / 10_000)
        .saturating_add(parameters::FEE_FIXED);
    (actual - expected).abs() <= percent.max(fee)
}

/// What a document brings to the rules.
struct Document {
    id: i64,
    kind: Kind,
    party: Option<i64>,
    cents: i64,
    number: Option<String>,
    /// The order number, which a shop's booking names in place of the invoice's (#32).
    order: Option<String>,
    /// The words of the sender's or employer's name that may tell its bookings.
    words: Vec<String>,
    /// The day of the document: an invoice's date, a payslip's last day of its month.
    on: Date,
    /// Paid over PayPal, as its mail says (#32).
    paypal: bool,
    /// The means of payment it names (#167): a PayPal mail's is PayPal.
    means: Option<Means>,
    /// A credit note (#167): money that comes in, and no invoice to pay in parts.
    credit: bool,
    /// The sender as the document names it, for the receipts that may be its parts (#167).
    sender: String,
    /// The day of the order an invoice names (#168), never after its date.
    ordered: Option<Date>,
    /// A receipt that only authorises an amount (#170): linked where a rule is sure, never asked about.
    authorised: bool,
    from: Date,
    until: Date,
}

impl Document {
    /// Whether the document names the payee of a booking (#168): the booking's party is its own, or a word of its
    /// sender stands in the name the booking prints, or the whole folded sender does.
    fn named_by(&self, party: Option<i64>, name: &str) -> bool {
        named_by(self.party, &self.sender, &self.words, party, name)
    }

    /// Whether the payee of a booking is the document's own (#170): the booking's party is its party, or the shop
    /// a PayPal booking names after "Ihr Einkauf bei" is its sender, one name in the other. A word of the sender somewhere in the purpose
    /// is not enough to decide by: "Apple Pay" stands in the purpose of every purchase with that wallet. A PayPal
    /// mail that names no payee, only PayPal, has none to compare.
    fn paid_to(&self, booking: &Booking) -> bool {
        if self.sender.to_lowercase().contains("paypal") {
            return false;
        }
        (self.party.is_some() && booking.party == self.party)
            || booking
                .bought_at
                .as_deref()
                .is_some_and(|name| crate::payments::names_match(name, &self.sender))
    }

    /// Whether a booking names the document, enough to ask about it (#170): its payee is the document's, or a word
    /// of the sender stands in its purpose, the names of wallets left out.
    fn named_in(&self, booking: &Booking) -> bool {
        self.paid_to(booking) || self.named_by(booking.party, &without_wallets(&booking.purpose))
    }

    /// Whether another document is one of the same party (#168): the same party, or the same name.
    fn same_party(&self, other: &Document) -> bool {
        (self.party.is_some() && self.party == other.party)
            || crate::payments::names_match(&self.sender, &other.sender)
    }
}

/// A purpose without the names of the wallets a card was held to the till with (#170): they name no payee.
fn without_wallets(purpose: &str) -> String {
    parameters::WALLETS
        .iter()
        .fold(purpose.to_lowercase(), |text, wallet| {
            text.replace(*wallet, " ")
        })
}

/// The words of a sender's or employer's name that may tell its bookings: long enough, no legal form, no word of
/// a payment service.
fn words_of(sender: &str) -> Vec<String> {
    crate::naming::without_legal_form(sender)
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= parameters::MIN_WORD)
        .filter(|word| !parameters::COMMON_WORDS.contains(word))
        .map(str::to_owned)
        .collect()
}

/// Whether a document of this party, sender and words is the one a booking names by its party or by the name it
/// prints (#168).
fn named_by(
    own: Option<i64>,
    sender: &str,
    words: &[String],
    party: Option<i64>,
    name: &str,
) -> bool {
    if own.is_some() && own == party {
        return true;
    }
    let text = alnum(name);
    let folded = crate::parties::fold(sender);
    words.iter().any(|word| text.contains(&alnum(word)))
        || (folded.chars().count() >= parameters::MIN_WORD
            && crate::parties::fold(name).contains(folded.as_str()))
}

/// The two or three of the candidates (id, day, amount) that lie within two days of each other and whose amounts
/// make the total (#167), when exactly one such choice exists: a ride and its tip. Two choices are no sure one.
fn parts_of(candidates: &[(i64, Date, i64)], total: i64) -> Option<Vec<i64>> {
    if total == 0 || candidates.len() > parameters::MAX_PART_CANDIDATES {
        return None;
    }
    let fit: Vec<&(i64, Date, i64)> = candidates
        .iter()
        .filter(|(_, _, cents)| cents.signum() == total.signum() && cents.abs() < total.abs())
        .collect();
    let close = |days: &[Date]| match (days.iter().min(), days.iter().max()) {
        (Some(first), Some(last)) => (*last - *first).get_days() <= parameters::PARTS_DAYS,
        _ => false,
    };
    let mut found: Vec<Vec<i64>> = Vec::new();
    for (a, first) in fit.iter().enumerate() {
        for (b, second) in fit.iter().enumerate().skip(a + 1) {
            if first.2 + second.2 == total && close(&[first.1, second.1]) {
                found.push(vec![first.0, second.0]);
            }
            for third in fit.iter().skip(b + 1) {
                if first.2 + second.2 + third.2 == total && close(&[first.1, second.1, third.1]) {
                    found.push(vec![first.0, second.0, third.0]);
                }
            }
        }
    }
    match found.as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    }
}

/// The documents among those a booking names whose amounts make its own (#163): one invoice of an
/// order with several, or some of them. The fewest documents win, then the earliest, so the same
/// archive gives the same links.
fn paid_by<'a>(named: &[&'a Document], cents: i64) -> Option<Vec<&'a Document>> {
    if named.len() > parameters::MAX_NAMED {
        let all: i64 = named.iter().map(|document| document.cents).sum();
        return if all == cents {
            Some(named.to_vec())
        } else {
            named
                .iter()
                .find(|document| document.cents == cents)
                .map(|document| vec![*document])
        };
    }
    let mut best: Option<Vec<usize>> = None;
    for chosen in 1_u32..(1_u32 << named.len()) {
        let picked: Vec<usize> = (0..named.len())
            .filter(|index| (chosen >> *index) & 1 == 1)
            .collect();
        let sum: i64 = picked.iter().map(|index| named[*index].cents).sum();
        if sum != cents {
            continue;
        }
        let better = match &best {
            Some(have) => (picked.len(), &picked) < (have.len(), have),
            None => true,
        };
        if better {
            best = Some(picked);
        }
    }
    best.map(|picked| picked.into_iter().map(|index| named[index]).collect())
}

fn alnum(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

fn day(text: &str) -> Option<Date> {
    text.parse().ok()
}

pub(crate) fn plus(day: Date, days: i64) -> Date {
    day.checked_add(jiff::Span::new().days(days)).unwrap_or(day)
}

/// The filed invoices, receipts and payslips without a link whose question the owner has not
/// answered (an answered question, or a link undone, leaves a document to the owner), with what
/// the rules need. A question still open is decided again (#156).
fn open_documents(conn: &Connection) -> rusqlite::Result<Vec<Document>> {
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
        let kind = Kind::from_code(&kind);
        let chosen = crate::checks::chosen(&crate::checks::values(conn, id)?);
        let get = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
        let sender = get("sender")
            .or_else(|| get("employer"))
            .unwrap_or_default();
        let words = words_of(&sender);
        let document = if kind == Kind::Payslip {
            let (Some(cents), Some(month)) = (
                get("auszahlung")
                    .or_else(|| get("netto"))
                    .and_then(|v| v.parse().ok()),
                get("period"),
            ) else {
                continue;
            };
            let Some(first) = day(&format!("{month}-01")) else {
                continue;
            };
            let last = first.last_of_month();
            Document {
                id,
                kind,
                party,
                cents,
                number: None,
                order: None,
                words,
                on: last,
                paypal: false,
                means: None,
                credit: false,
                sender,
                ordered: None,
                authorised: false,
                from: first,
                until: plus(last, parameters::SALARY_DAYS_AFTER_MONTH),
            }
        } else {
            let Some(cents) = get("gross").and_then(|v| v.parse::<i64>().ok()) else {
                continue;
            };
            let Some(issued) = get("invoice_date").and_then(|v| day(&v)) else {
                continue;
            };
            let due = get("due_date").and_then(|v| day(&v)).unwrap_or(issued);
            // A receipt paid from PayPal's balance takes no booking of a bank (#167): it stands for the payment
            // itself, and next month's booking of the same amount belongs to next month's invoice.
            if get(means::PAID_FROM).as_deref() == Some(means::BALANCE) {
                continue;
            }
            let paypal = get(crate::readers::paypal::VIA).is_some();
            let named = if paypal {
                Some(Means::PayPal)
            } else {
                match get(means::PAID_WITH).as_deref() {
                    Some(means::PAYPAL) => Some(Means::PayPal),
                    Some(means::CREDIT_CARD) => Some(Means::CreditCard),
                    Some(means::CARD) => Some(Means::Card),
                    _ => None,
                }
            };
            // A credit note is no invoice to pay (#167): its amount comes into the account.
            let credit = kind == Kind::Invoice && get(means::CREDIT_NOTE).is_some();
            Document {
                id,
                kind,
                party,
                // An invoice is paid by money out, a credit note by money in.
                cents: if credit { cents.abs() } else { -cents },
                number: get("invoice_number")
                    .filter(|number| alnum(number).len() >= parameters::MIN_NUMBER),
                order: get("order_number")
                    .filter(|number| alnum(number).len() >= parameters::MIN_NUMBER),
                words,
                on: issued,
                paypal,
                means: named,
                credit,
                sender,
                ordered: get(crate::readers::invoice::ORDER_DATE)
                    .and_then(|v| day(&v))
                    .filter(|ordered| *ordered <= issued),
                authorised: kind == Kind::Receipt
                    && get(crate::readers::paypal::AUTHORISED).is_some(),
                from: plus(issued, -parameters::DAYS_BEFORE),
                until: plus(due.max(issued), parameters::DAYS_AFTER),
            }
        };
        documents.push(document);
    }
    // A fixed order (#163): of two documents of one amount the earlier takes the booking, at every pass.
    documents.sort_by_key(|document| (document.on, document.id));
    Ok(documents)
}

/// A row of a booking as read: id, day, amount, party, purpose, other side, what the bank calls it.
type BookingRow = (
    i64,
    String,
    i64,
    Option<i64>,
    String,
    Option<String>,
    String,
);

/// A booking asked about: id, day, amount in cents, other side.
pub type Candidate = (i64, String, i64, Option<String>);

/// A booking the rules may link: not replaced, no move, not linked yet.
#[derive(Clone)]
struct Booking {
    id: i64,
    day: Date,
    cents: i64,
    party: Option<i64>,
    purpose: String,
    /// What the bank calls the booking: "Kartenzahlung", "Lastschrift".
    kind: String,
    /// The shop a PayPal booking names after "Ihr Einkauf bei" (#168): its payee.
    bought_at: Option<String>,
}

impl Booking {
    /// Whether a PayPal booking names a payee that is not the document's (#168): the rule of the one PayPal booking
    /// leaves it to the document it names.
    fn names_another(&self, document: &Document) -> bool {
        self.paypal()
            && self
                .bought_at
                .as_deref()
                .is_some_and(|name| !document.named_by(self.party, name))
            // A document that names no sender cannot be told from the payee: it is left as it was.
            && !(document.sender.is_empty() && document.party.is_none())
    }

    fn paypal(&self) -> bool {
        self.purpose.to_lowercase().contains("paypal")
    }

    /// Whether the booking is the settlement of a credit card (#105): it names no payee, it holds many.
    fn settles(&self) -> bool {
        crate::parties::card_settlement(&self.purpose)
    }

    /// Paid by card at a till or in a shop (#167). A card behind PayPal ("VISA PAYPAL *…", #111) is PayPal's.
    fn by_card(&self) -> bool {
        if self.paypal() {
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
}

/// Whether a booking can have paid a document by the means the document names (#167): an invoice that names a card
/// takes no booking of PayPal, one that names PayPal no booking by card.
fn takes(document: &Document, booking: &Booking) -> bool {
    match document.means {
        Some(Means::CreditCard | Means::Card) => !booking.paypal(),
        Some(Means::PayPal) => !booking.by_card(),
        None => true,
    }
}

/// Whether a booking of another amount or of another day is one to ask a document about (#170). A document paid
/// over PayPal is asked only about a booking of PayPal or one that names it: the bank books every payment over
/// PayPal as PayPal's.
fn asks(document: &Document, booking: &Booking) -> bool {
    document.means != Some(Means::PayPal) || booking.paypal() || document.named_in(booking)
}

/// Whether a booking near a document's amount is one a person would look at (#170): it names the document, or it
/// is a booking of PayPal for a document paid over PayPal that names no other payee, or the settlement of a card,
/// which names nobody. A booking of another payee that happens to lie near the amount is none.
fn near_fits(document: &Document, booking: &Booking) -> bool {
    document.named_in(booking)
        || (document.means == Some(Means::PayPal)
            && booking.paypal()
            && !booking.names_another(document))
        || (document.means != Some(Means::PayPal) && booking.settles())
}

/// A question with one candidate that a rule may decide by itself (#170), once no other document points at it.
struct Sure {
    /// The place of the document among the open ones.
    document: usize,
    booking: i64,
    rule: &'static str,
}

pub(crate) fn forget_question(conn: &Connection, document: i64) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
        [document],
    )?;
    Ok(())
}

/// The booking of the final receipt of an authorisation's order (#170): another filed receipt of its party that
/// is no authorisation, names the same order and is linked to one booking. With its part of that booking.
fn final_charge(
    conn: &Connection,
    document: &Document,
    order: &str,
) -> rusqlite::Result<Option<(i64, i64, i64)>> {
    let Some(party) = document.party else {
        return Ok(None);
    };
    let found: Vec<(i64, i64, i64)> = conn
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
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?
        .collect::<rusqlite::Result<_>>()?;
    Ok(match found[..] {
        [one] => Some(one),
        _ => None,
    })
}

/// A settlement of a credit card (#105) with what no document took of it yet.
struct Settlement {
    id: i64,
    day: Date,
    left: i64,
}

/// A settlement as read: id, day, what it took from the account, purpose, other side, what documents took of it.
type SettlementRow = (i64, String, i64, String, Option<String>, i64);

/// The settlements of credit cards that count, by day: one booking of the month for several purchases, so several
/// documents may each take a part of it.
fn settlements(conn: &Connection) -> rusqlite::Result<Vec<Settlement>> {
    let rows: Vec<SettlementRow> = conn
        .prepare(
            "SELECT b.id, b.day, -b.amount_cents, b.purpose, b.other_side,
                    coalesce((SELECT sum(abs(l.cents)) FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL), 0)
             FROM bookings b WHERE b.amount_cents < 0 AND b.replaced_by IS NULL AND (b.made_by IS NULL OR b.made_by = 'owner')
             AND NOT EXISTS (SELECT 1 FROM booking_pairs p WHERE (p.out_booking = b.id OR p.in_booking = b.id) AND p.undone_at IS NULL)
             ORDER BY b.day, b.id",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter(|(_, _, _, purpose, other, _)| {
            crate::parties::card_settlement(&format!(
                "{} {purpose}",
                other.as_deref().unwrap_or_default()
            ))
        })
        .filter_map(|(id, on, cents, _, _, taken)| {
            Some(Settlement {
                id,
                day: day(&on)?,
                left: cents - taken,
            })
        })
        .collect())
}

/// A filed receipt without a pair, as it may be a part of an invoice (#167).
struct Receipt {
    id: i64,
    party: Option<i64>,
    payee: String,
    day: Date,
    cents: i64,
}

fn lone_receipts(conn: &Connection) -> rusqlite::Result<Vec<Receipt>> {
    let rows: Vec<(i64, Option<i64>)> = conn
        .prepare(
            "SELECT d.id, d.party_id FROM documents d WHERE d.state = 'filed' AND d.kind = 'receipt'
             AND NOT EXISTS (SELECT 1 FROM receipts_of p WHERE p.receipt_id = d.id) ORDER BY d.id",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut receipts = Vec::new();
    for (id, party) in rows {
        let chosen = crate::checks::chosen(&crate::checks::values(conn, id)?);
        let get = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
        let (Some(cents), Some(on)) = (
            get("gross").and_then(|value| value.parse::<i64>().ok()),
            get("invoice_date").and_then(|value| day(&value)),
        ) else {
            continue;
        };
        receipts.push(Receipt {
            id,
            party,
            payee: get("sender").unwrap_or_default(),
            day: on,
            cents,
        });
    }
    Ok(receipts)
}

/// A receipt paid from PayPal's balance lets go of the bank booking a rule gave it before its text was read so
/// (#167), and its invoice of the booking a rule gave it: the receipt is the payment. The owner's links stay, and
/// a booking that names the invoice's number.
fn release_balance(conn: &Connection, now: Timestamp) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE links SET undone_at = ?1 WHERE undone_at IS NULL AND rule NOT IN (?2, ?3)
         AND document_id IN (SELECT v.document_id FROM field_values v JOIN documents d ON d.id = v.document_id AND d.kind = 'receipt'
                             WHERE v.field = ?4 AND v.value = ?5)",
        params![now.to_string(), RULE_OWNER, crate::paid_by::RULE_LINK, means::PAID_FROM, means::BALANCE],
    )?;
    conn.execute(
        "UPDATE links SET undone_at = ?1 WHERE undone_at IS NULL AND rule NOT IN (?2, ?3, ?6)
         AND document_id IN (SELECT p.invoice_id FROM receipts_of p WHERE p.undone_at IS NULL
                             AND EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = p.receipt_id AND v.field = ?4 AND v.value = ?5))",
        params![now.to_string(), RULE_OWNER, crate::paid_by::RULE_LINK, means::PAID_FROM, means::BALANCE, RULE_NUMBER],
    )?;
    Ok(())
}

/// A PayPal booking that names its payee ("Ihr Einkauf bei …") lets go of the document of another sender the rule
/// of the one PayPal booking gave it before the purpose was read so (#168), and the other document of its pair of
/// that booking. The owner's links stay: only what that rule made is let go, and the rules look again.
fn release_named(conn: &Connection, now: Timestamp) -> rusqlite::Result<()> {
    // The link, its document with its party, the booking with its party, its other side and its purpose.
    type Row = (
        i64,
        i64,
        Option<i64>,
        i64,
        Option<i64>,
        Option<String>,
        String,
    );
    let rows: Vec<Row> = conn
        .prepare(
            "SELECT l.id, d.id, d.party_id, b.id, b.party_id, b.other_side, b.purpose FROM links l
             JOIN documents d ON d.id = l.document_id JOIN bookings b ON b.id = l.booking_id
             WHERE l.undone_at IS NULL AND l.rule = ?1 AND b.purpose LIKE '%Ihr Einkauf bei%' ORDER BY l.id",
        )?
        .query_map([RULE_PAYPAL], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for (link, document, own, booking, party, other, purpose) in rows {
        if !format!("{} {purpose}", other.unwrap_or_default())
            .to_lowercase()
            .contains("paypal")
        {
            continue;
        }
        let Some(name) = crate::parties::bought_at(&purpose) else {
            continue;
        };
        let chosen = crate::checks::chosen(&crate::checks::values(conn, document)?);
        let sender = chosen
            .get("sender")
            .map(|seen| seen.value.clone())
            .unwrap_or_default();
        // A document that names no sender cannot be told from the payee: it keeps its link.
        if (sender.is_empty() && own.is_none())
            || named_by(own, &sender, &words_of(&sender), party, &name)
        {
            continue;
        }
        conn.execute(
            "UPDATE links SET undone_at = ?2 WHERE id = ?1",
            params![link, now.to_string()],
        )?;
        // The other document of its pair took the booking from it, not from the booking's own words.
        conn.execute(
            "UPDATE links SET undone_at = ?3 WHERE undone_at IS NULL AND booking_id = ?2 AND rule IN (?4, ?5)
             AND document_id IN (SELECT invoice_id FROM receipts_of WHERE receipt_id = ?1 AND undone_at IS NULL
                                 UNION SELECT receipt_id FROM receipts_of WHERE invoice_id = ?1 AND undone_at IS NULL)",
            params![document, booking, now.to_string(), RULE_PAIR, crate::payments::RULE_LINK],
        )?;
    }
    Ok(())
}

/// A booking a rule linked is no candidate of another document's open question any more (#168): the question
/// loses it, and goes when nothing is left to ask about.
fn forget_candidate(conn: &Connection, booking: i64) -> rusqlite::Result<()> {
    let open: Vec<(i64, String)> = conn
        .prepare("SELECT document_id, candidates FROM link_questions WHERE answered_at IS NULL")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (document, candidates) in open {
        let ids: Vec<i64> = serde_json::from_str(&candidates).unwrap_or_default();
        if !ids.contains(&booking) {
            continue;
        }
        let left: Vec<i64> = ids.into_iter().filter(|id| *id != booking).collect();
        if left.is_empty() {
            conn.execute(
                "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
                [document],
            )?;
        } else {
            conn.execute(
                "UPDATE link_questions SET candidates = ?2 WHERE document_id = ?1 AND answered_at IS NULL",
                params![document, json!(left).to_string()],
            )?;
        }
    }
    Ok(())
}

/// A filed invoice with one booking of its whole amount (#168): it may be the part of a whole, the ride of a ride
/// with a tip.
struct Paid {
    id: i64,
    party: Option<i64>,
    sender: String,
    on: Date,
    cents: i64,
    booking: i64,
    booked: Date,
}

/// The filed invoices each linked to exactly one booking, with its whole amount.
fn paid_invoices(conn: &Connection) -> rusqlite::Result<Vec<Paid>> {
    // The invoice, its party, the booking, the part of it the invoice took, and its day.
    type Row = (i64, Option<i64>, i64, i64, String);
    let rows: Vec<Row> = conn
        .prepare(
            "SELECT d.id, d.party_id, l.booking_id, l.cents, b.day FROM documents d
             JOIN links l ON l.document_id = d.id AND l.undone_at IS NULL
             JOIN bookings b ON b.id = l.booking_id AND b.replaced_by IS NULL
             WHERE d.state = 'filed' AND d.kind = 'invoice' AND l.rule <> ?1
             AND (SELECT count(*) FROM links o WHERE o.document_id = d.id AND o.undone_at IS NULL) = 1
             AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.field = ?2)
             ORDER BY d.id",
        )?
        .query_map(
            params![crate::paid_by::RULE_LINK, means::CREDIT_NOTE],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )?
        .collect::<rusqlite::Result<_>>()?;
    let mut found = Vec::new();
    for (id, party, booking, part, booked) in rows {
        let chosen = crate::checks::chosen(&crate::checks::values(conn, id)?);
        let get = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
        let (Some(gross), Some(on), Some(booked)) = (
            get("gross").and_then(|value| value.parse::<i64>().ok()),
            get("invoice_date").and_then(|value| day(&value)),
            day(&booked),
        ) else {
            continue;
        };
        // Only a booking of the whole amount: a part of a settlement or of a payment for several is none.
        if part != -gross {
            continue;
        }
        found.push(Paid {
            id,
            party,
            sender: get("sender").unwrap_or_default(),
            on,
            cents: -gross,
            booking,
            booked,
        });
    }
    Ok(found)
}

/// The invoices that look for no booking of their own amount (#167): the receipt of a pair was paid from PayPal's
/// balance, or the invoice was paid in parts and takes the bookings of its receipts.
fn paid_by_receipts(conn: &Connection) -> rusqlite::Result<Vec<i64>> {
    conn.prepare(
        "SELECT DISTINCT p.invoice_id FROM receipts_of p WHERE p.undone_at IS NULL AND (p.rule = ?1
             OR EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = p.receipt_id AND v.field = ?2 AND v.value = ?3))",
    )?
    .query_map(params![RULE_PART_RECEIPT, means::PAID_FROM, means::BALANCE], |row| row.get(0))?
    .collect()
}

fn free_bookings(conn: &Connection) -> rusqlite::Result<Vec<Booking>> {
    let rows: Vec<BookingRow> = conn
        .prepare(
            "SELECT id, day, amount_cents, party_id, purpose, other_side, kind FROM bookings b WHERE replaced_by IS NULL AND (made_by IS NULL OR made_by = 'owner')
             AND NOT EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM booking_pairs p WHERE (p.out_booking = b.id OR p.in_booking = b.id) AND p.undone_at IS NULL)",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut bookings: Vec<Booking> = rows
        .into_iter()
        .filter_map(|(id, on, cents, party, purpose, other, kind)| {
            Some(Booking {
                id,
                day: day(&on)?,
                cents,
                party,
                bought_at: crate::parties::bought_at(&purpose),
                purpose: format!("{} {purpose}", other.unwrap_or_default()),
                kind,
            })
        })
        .collect();
    // A fixed order (#163), which the candidates of a question keep.
    bookings.sort_by_key(|booking| (booking.day, booking.id));
    Ok(bookings)
}

/// A link as it is stored. `cents` is the part of the booking the document takes, and `inputs` what the rule saw.
pub(crate) struct Link<'a> {
    pub document: i64,
    pub booking: i64,
    pub cents: i64,
    pub rule: &'a str,
    pub inputs: serde_json::Value,
}

impl Link<'_> {
    pub(crate) fn store(&self, conn: &Connection, now: Timestamp) -> rusqlite::Result<()> {
        conn.execute(
            "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![self.document, self.booking, self.cents, self.rule, self.inputs.to_string(), now.to_string()],
        )?;
        Ok(())
    }
}

fn link(
    conn: &Connection,
    document: i64,
    booking: i64,
    cents: i64,
    rule: &str,
    inputs: serde_json::Value,
    now: Timestamp,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![document, booking, cents, rule, inputs.to_string(), now.to_string()],
    )?;
    Ok(())
}

/// Runs the rules over every filed document without a link. Returns the links made and the
/// questions asked.
pub fn find(conn: &Connection, now: Timestamp) -> rusqlite::Result<(usize, usize)> {
    // A receipt paid from PayPal's balance gives back the bank booking a rule gave it (#167).
    release_balance(conn, now)?;
    // A PayPal booking that names its payee gives back the document of another sender (#168).
    release_named(conn, now)?;
    // A receipt paid from PayPal's balance looks for no booking, so a question from before its text was read so
    // has nothing left to ask (#170).
    conn.execute(
        "DELETE FROM link_questions WHERE answered_at IS NULL
         AND document_id IN (SELECT v.document_id FROM field_values v WHERE v.field = ?1 AND v.value = ?2)",
        params![means::PAID_FROM, means::BALANCE],
    )?;
    // A receipt and an invoice that name one order are a pair, their gross a little apart (#168): made first, so
    // the invoice takes the receipt's booking and never looks for one of its own amount.
    crate::payments::pair_by_order(conn, now)?;
    // A receipt and its invoice stand for one payment (#163): the one without a link takes the
    // other's booking before any rule looks for one of its own amount.
    let mut made = crate::payments::share_bookings(conn, now)?;
    let documents = open_documents(conn)?;
    let mut bookings = free_bookings(conn)?;
    let settled = settlements(conn)?;
    // The receipts that may be the parts of an invoice (#167), read when the first invoice asks for them.
    let mut receipts: Option<Vec<Receipt>> = None;
    // The day an invoice counts as old from (#168).
    let today = now.to_zoned_datetime(jiff::tz::TimeZone::UTC).date();
    let mut linked: Vec<i64> = Vec::new();
    let mut used: Vec<i64> = Vec::new();
    // 1. Numbers in a purpose: the documents a booking names, when their amounts make its own.
    let mut by_booking: BTreeMap<i64, Vec<&Document>> = BTreeMap::new();
    for document in documents
        .iter()
        .filter(|document| document.number.is_some() || document.order.is_some())
    {
        let numbers: Vec<String> = [&document.number, &document.order]
            .into_iter()
            .flatten()
            .map(|number| alnum(number))
            .collect();
        for booking in &bookings {
            let purpose = alnum(&booking.purpose);
            if numbers
                .iter()
                .any(|number| purpose.contains(number.as_str()))
                && booking.day >= document.from
                && booking.day <= document.until
            {
                by_booking.entry(booking.id).or_default().push(document);
            }
        }
    }
    // The bookings in their order, each against the documents it names that no booking before it
    // paid (#163): an order's shipments are charged one by one, each naming the order.
    for found in &bookings {
        let Some(named) = by_booking.get(&found.id) else {
            continue;
        };
        let free: Vec<&Document> = named
            .iter()
            .copied()
            .filter(|document| !linked.contains(&document.id))
            .collect();
        let Some(paid) = paid_by(&free, found.cents) else {
            continue;
        };
        for document in paid {
            link(
                conn,
                document.id,
                found.id,
                document.cents,
                RULE_NUMBER,
                json!({ "number": document.number, "cents": document.cents, "day": found.day.to_string() }),
                now,
            )?;
            linked.push(document.id);
            conn.execute(
                "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
                [document.id],
            )?;
            made += 1;
        }
        used.push(found.id);
    }
    bookings.retain(|booking| !used.contains(&booking.id));
    // 2. The amount with the party in the days, or a payslip's Netto from its employer.
    let mut questions: usize = 0;
    // An invoice and its receipt, each the other's partner (#156).
    crate::payments::pair_by_number(conn, now)?;
    let partner = partners(conn)?;
    let by_receipts = paid_by_receipts(conn)?;
    // The bookings each document of this pass points at, the documents asked about theirs, and the documents
    // with one candidate a rule may decide (#170).
    let mut points: Vec<(i64, Vec<i64>)> = Vec::new();
    let mut asked_now: Vec<i64> = Vec::new();
    let mut sure_ones: Vec<Sure> = Vec::new();
    for (index, document) in documents.iter().enumerate() {
        if linked.contains(&document.id) {
            continue;
        }
        // An invoice whose receipt was paid from PayPal's balance, or that was paid in parts, is paid by its
        // receipts (#167): a booking of its own amount would be another payment.
        if document.kind == Kind::Invoice && by_receipts.contains(&document.id) {
            forget_question(conn, document.id)?;
            continue;
        }
        // The payee in a booking: its party, or a word of its name.
        let payee = |booking: &Booking| {
            let text = alnum(&booking.purpose);
            (document.party.is_some() && booking.party == document.party)
                || document
                    .words
                    .iter()
                    .any(|word| text.contains(&alnum(word)))
        };
        // The invoice of a pair whose receipt shows another amount waits for its receipt (#163): the receipt is what
        // was paid, and the invoice's own amount would find next month's booking.
        if document.kind == Kind::Invoice
            && let Some(receipt) = partner
                .get(&document.id)
                .and_then(|other| documents.iter().find(|open| open.id == *other))
            && receipt.kind == Kind::Receipt
            && receipt.cents != document.cents
        {
            forget_question(conn, document.id)?;
            continue;
        }
        // The nearer document wins (#168): a booking that another open document of the same party and amount could
        // take as well, and whose date lies nearer to it, is left to that one. This month's booking of a
        // subscription goes to this month's invoice, and last month's invoice looks further.
        let nearer = |booking: &Booking| {
            let own = (booking.day - document.on).get_days().abs();
            documents.iter().any(|other| {
                other.id != document.id
                    && other.cents == document.cents
                    && !linked.contains(&other.id)
                    && partner.get(&document.id) != Some(&other.id)
                    && !(other.kind == Kind::Invoice && by_receipts.contains(&other.id))
                    && document.same_party(other)
                    && booking.day >= other.from
                    && booking.day <= other.until
                    && takes(other, booking)
                    && (booking.day - other.on).get_days().abs() < own
            })
        };
        let in_days: Vec<&Booking> = bookings
            .iter()
            .filter(|booking| {
                booking.cents == document.cents
                    && booking.day >= document.from
                    && booking.day <= document.until
                    && takes(document, booking)
                    && !nearer(booking)
            })
            .collect();
        let by_party: Vec<&Booking> = in_days
            .iter()
            .copied()
            .filter(|booking| document.party.is_some() && booking.party == document.party)
            .collect();
        let by_name: Vec<&Booking> = in_days
            .iter()
            .copied()
            .filter(|booking| {
                let text = alnum(&booking.purpose);
                document
                    .words
                    .iter()
                    .any(|word| text.contains(&alnum(word)))
            })
            .collect();
        // The nearest of several that name the party or the sender, when the next is a week further (#156).
        let nearest = |named: &[&Booking]| -> Option<Booking> {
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
            (second - first >= parameters::NEAREST_GAP).then(|| one.clone())
        };
        // A PayPal receipt and the one PayPal booking of its amount in its days (#156). A booking that names its
        // payee ("Ihr Einkauf bei …") is taken only by a document of that party or name (#168).
        let paypal: Vec<&Booking> = in_days
            .iter()
            .copied()
            .filter(|booking| {
                document.paypal && booking.paypal() && !booking.names_another(document)
            })
            .collect();
        let sure = match (by_party.as_slice(), by_name.as_slice()) {
            ([one], _) => Some((
                (*one).clone(),
                if document.kind == Kind::Payslip {
                    RULE_PAYSLIP
                } else {
                    RULE_PARTY_AMOUNT
                },
            )),
            ([], [one]) => Some(((*one).clone(), RULE_AMOUNT_NAME)),
            _ => None,
        }
        .or_else(|| nearest(&by_party).map(|one| (one, RULE_NEAREST)))
        .or_else(|| nearest(&by_name).map(|one| (one, RULE_NEAREST)))
        .or_else(|| match paypal.as_slice() {
            [one] => Some(((*one).clone(), RULE_PAYPAL)),
            _ => None,
        });
        if let Some((one, rule)) = sure {
            let booking = one.id;
            link(
                conn,
                document.id,
                booking,
                document.cents,
                rule,
                json!({ "party": document.party, "cents": document.cents, "day": one.day.to_string() }),
                now,
            )?;
            linked.push(document.id);
            // A question still open is answered by the link (#156).
            conn.execute(
                "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
                [document.id],
            )?;
            // The other of an invoice and its receipt was paid by the same booking (#156).
            if let Some(&other) = partner.get(&document.id)
                && !linked.contains(&other)
                && documents.iter().any(|open| open.id == other)
            {
                link(
                    conn,
                    other,
                    booking,
                    document.cents,
                    RULE_PAIR,
                    json!({ "pair": document.id }),
                    now,
                )?;
                linked.push(other);
                conn.execute(
                    "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
                    [other],
                )?;
                made += 1;
            }
            bookings.retain(|candidate| candidate.id != booking);
            made += 1;
            continue;
        }
        // An invoice paid in two or three parts (#167): no booking has its amount, the parts together do.
        if document.kind == Kind::Invoice && !document.credit && !partner.contains_key(&document.id)
        {
            // The receipts of its payee around its date, each a payment of its own with a booking of its own.
            if receipts.is_none() {
                receipts = Some(lone_receipts(conn)?);
            }
            let fitting: Vec<(i64, Date, i64)> = receipts
                .iter()
                .flatten()
                .filter(|receipt| {
                    (receipt.day - document.on).get_days().abs() <= crate::payments::DAYS as i32
                        && ((document.party.is_some() && receipt.party == document.party)
                            || crate::payments::names_match(&receipt.payee, &document.sender))
                })
                // The gross of a receipt is positive, the invoice's amount is money out.
                .map(|receipt| (receipt.id, receipt.day, -receipt.cents))
                .collect();
            if let Some(parts) = parts_of(&fitting, document.cents) {
                for receipt in &parts {
                    conn.execute(
                        "INSERT INTO receipts_of (receipt_id, invoice_id, rule, decided_at) VALUES (?1, ?2, ?3, ?4)",
                        params![receipt, document.id, RULE_PART_RECEIPT, now.to_string()],
                    )?;
                }
                if let Some(known) = receipts.as_mut() {
                    known.retain(|receipt| !parts.contains(&receipt.id));
                }
                // Paid by its receipts: their bookings become its own at the end of the pass.
                conn.execute(
                    "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
                    [document.id],
                )?;
                continue;
            }
            // Without receipts, the bookings of its payee in its days.
            let named: Vec<(i64, Date, i64)> = bookings
                .iter()
                .filter(|booking| {
                    booking.day >= document.from
                        && booking.day <= document.until
                        && takes(document, booking)
                        && payee(booking)
                })
                .map(|booking| (booking.id, booking.day, booking.cents))
                .collect();
            // A booking that is the whole amount of another open invoice of the payee and day is that one's
            // (#168): the invoice of a ride beside the invoice of the ride with its tip. The whole is found below,
            // once its part is linked.
            let of_a_sibling = |parts: &[i64]| {
                documents.iter().any(|other| {
                    other.id != document.id
                        && other.kind == Kind::Invoice
                        && other.on == document.on
                        && !linked.contains(&other.id)
                        && document.same_party(other)
                        && bookings.iter().any(|booking| {
                            parts.contains(&booking.id) && booking.cents == other.cents
                        })
                })
            };
            let parts = parts_of(&named, document.cents).filter(|parts| !of_a_sibling(parts));
            if let Some(parts) = parts {
                for part in &parts {
                    let Some(booking) = bookings.iter().find(|booking| booking.id == *part) else {
                        continue;
                    };
                    link(
                        conn,
                        document.id,
                        booking.id,
                        booking.cents,
                        RULE_PARTS,
                        json!({ "party": document.party, "cents": document.cents, "parts": parts, "part": booking.cents, "day": booking.day.to_string() }),
                        now,
                    )?;
                    made += 1;
                }
                linked.push(document.id);
                conn.execute(
                    "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
                    [document.id],
                )?;
                bookings.retain(|candidate| !parts.contains(&candidate.id));
                continue;
            }
        }
        // A pair is one payment (#163), so it is one question (#170): the other document of the pair is asked
        // already, and takes this one along once the owner answered.
        if partner
            .get(&document.id)
            .is_some_and(|other| asked_now.contains(other))
        {
            forget_question(conn, document.id)?;
            continue;
        }
        if !in_days.is_empty() {
            // A receipt that only authorises an amount is no payment to ask about (#170): where no rule is sure
            // of its booking it stays a filed authorisation, and the final charge of its order is looked for below.
            if document.authorised {
                forget_question(conn, document.id)?;
                continue;
            }
            // The amount fits in the days, but no rule is sure which booking it is: the owner says.
            let candidates: Vec<i64> = in_days
                .iter()
                .take(parameters::MAX_CANDIDATES)
                .map(|booking| booking.id)
                .collect();
            conn.execute(
                "INSERT INTO link_questions (document_id, candidates, asked_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (document_id) DO UPDATE SET candidates = excluded.candidates, answered_at = NULL",
                params![document.id, json!(candidates).to_string(), now.to_string()],
            )?;
            points.push((document.id, candidates));
            asked_now.push(document.id);
            questions += 1;
        } else {
            // A booking of the exact amount up to 14 days before the date (#167): a card payment at the counter, the
            // invoice written later. Asked about, the nearest to the date first, never linked by itself.
            let mut early: Vec<&Booking> = bookings
                .iter()
                .filter(|booking| {
                    document.kind != Kind::Payslip
                        && booking.cents == document.cents
                        && booking.day >= plus(document.on, -parameters::EARLY_DAYS)
                        && booking.day < document.from
                        && takes(document, booking)
                        && asks(document, booking)
                })
                .collect();
            early.sort_by_key(|booking| (std::cmp::Reverse(booking.day), booking.id));
            // An invoice that names a credit card (#167): the next settlement of the card that still holds its
            // amount. One booking of the month for several purchases, so it is asked about, never linked by itself.
            let settlement = settled
                .iter()
                .find(|settlement| {
                    document.means == Some(Means::CreditCard)
                        && document.cents < 0
                        && settlement.day >= document.on
                        && settlement.day <= plus(document.on, parameters::SETTLED_WITHIN)
                        && settlement.left >= -document.cents
                })
                .map(|settlement| settlement.id);
            // No booking of the amount, but one near it (#163): a fee, a discount, another currency. It is asked
            // about, the one that names the document first, then the nearest amount. A booking of another payee
            // that only happens to lie near the amount is no question a person would have to answer (#170).
            let names = |booking: &Booking| payee(booking) || (document.paypal && booking.paypal());
            let mut close: Vec<&Booking> = bookings
                .iter()
                .filter(|booking| {
                    near(document.cents, booking.cents)
                        && booking.day >= document.from
                        && booking.day <= document.until
                        && takes(document, booking)
                        && near_fits(document, booking)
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
            // An invoice that names no means of payment (#168): a card is charged at the order, so its settlement
            // can lie before the date. With the day of its order, or once it is old, it is asked against the
            // settlements from that day (else 45 days before its date) to 45 days after its date that still hold its
            // amount. Never linked by itself.
            let mut unnamed: Vec<&Settlement> = settled
                .iter()
                .filter(|settlement| {
                    document.kind == Kind::Invoice
                        && !document.credit
                        && document.cents < 0
                        && document.means.is_none()
                        && !partner.contains_key(&document.id)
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
            // After the day of the order the first settlement comes first, without it the nearest to the date.
            if document.ordered.is_none() {
                unnamed.sort_by_key(|settlement| {
                    (
                        (settlement.day - document.on).get_days().abs(),
                        settlement.day,
                        settlement.id,
                    )
                });
            }
            // One candidate whose payee is the document's is a decision (#170), once the pass has shown that no
            // other document points at the booking: the exact amount before the date, or the one near amount.
            let sure = match (early.as_slice(), settlement, close.as_slice()) {
                ([one], _, _) if document.paid_to(one) => Some((one.id, RULE_EARLY)),
                ([], None, [one]) if document.paid_to(one) && !one.settles() => {
                    Some((one.id, RULE_NEAR))
                }
                _ => None,
            };
            // One kind of question at a time: the exact amount before the date, then the settlement of the card it
            // names, then a near one, then the settlements of a card it does not name.
            let candidates: Vec<i64> = if !early.is_empty() {
                early
                    .iter()
                    .take(parameters::MAX_CANDIDATES)
                    .map(|booking| booking.id)
                    .collect()
            } else if let Some(settlement) = settlement {
                vec![settlement]
            } else if !close.is_empty() {
                close
                    .iter()
                    .take(parameters::MAX_CANDIDATES)
                    .map(|booking| booking.id)
                    .collect()
            } else {
                unnamed
                    .iter()
                    .take(parameters::MAX_CANDIDATES)
                    .map(|settlement| settlement.id)
                    .collect()
            };
            // An authorisation asks nothing (#170): its one sure candidate is decided below as any other, and
            // without one it stays a filed authorisation.
            if document.authorised {
                forget_question(conn, document.id)?;
                if let Some((booking, rule)) = sure {
                    sure_ones.push(Sure {
                        document: index,
                        booking,
                        rule,
                    });
                    points.push((document.id, vec![booking]));
                }
                continue;
            }
            if candidates.is_empty() {
                // What was asked before no longer fits (#170): the question goes with its candidates.
                forget_question(conn, document.id)?;
                continue;
            }
            conn.execute(
                "INSERT INTO link_questions (document_id, candidates, asked_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (document_id) DO UPDATE SET candidates = excluded.candidates, answered_at = NULL",
                params![document.id, json!(candidates).to_string(), now.to_string()],
            )?;
            if let Some((booking, rule)) = sure {
                sure_ones.push(Sure {
                    document: index,
                    booking,
                    rule,
                });
            }
            points.push((document.id, candidates));
            asked_now.push(document.id);
            questions += 1;
        }
    }
    // 2b. One sure candidate is a decision (#170). Every question of the pass is known now: a booking that another
    // document points at as well stays a question, and the owner says which document it paid.
    for one in &sure_ones {
        let document = &documents[one.document];
        let shared = points
            .iter()
            .any(|(other, candidates)| *other != document.id && candidates.contains(&one.booking));
        let Some(booking) = bookings
            .iter()
            .find(|booking| booking.id == one.booking)
            .cloned()
        else {
            continue;
        };
        if shared || linked.contains(&document.id) {
            continue;
        }
        // The booking is linked whole, as an answer of the owner links it: what it took is what was paid.
        link(
            conn,
            document.id,
            booking.id,
            booking.cents,
            one.rule,
            json!({ "party": document.party, "cents": document.cents, "booked": booking.cents, "day": booking.day.to_string() }),
            now,
        )?;
        linked.push(document.id);
        forget_question(conn, document.id)?;
        bookings.retain(|candidate| candidate.id != booking.id);
        forget_candidate(conn, booking.id)?;
        made += 1;
        if asked_now.contains(&document.id) {
            questions = questions.saturating_sub(1);
        }
    }
    // 2c. An authorisation and the final charge of its order (#170): the booking of the final receipt that names
    // the same order, else the one free booking that names its order or its transaction and takes no more than
    // was authorised. Without either it stays a filed authorisation without a booking, and asks nothing.
    for document in documents.iter().filter(|document| document.authorised) {
        // One a rule linked has its booking, and the receipt of an invoice shares the booking of its pair.
        if linked.contains(&document.id) || partner.contains_key(&document.id) {
            continue;
        }
        let order = document
            .order
            .as_deref()
            .filter(|order| alnum(order).len() >= parameters::MIN_ORDER);
        if let Some(order) = order
            && let Some((booking, cents, receipt)) = final_charge(conn, document, order)?
        {
            link(
                conn,
                document.id,
                booking,
                cents,
                RULE_AUTHORISED,
                json!({ "receipt": receipt, "order": order, "authorised": document.cents }),
                now,
            )?;
            linked.push(document.id);
            made += 1;
            continue;
        }
        let numbers: Vec<String> = [&document.number, &document.order]
            .into_iter()
            .flatten()
            .map(|number| alnum(number))
            .filter(|number| number.len() >= parameters::MIN_ORDER)
            .collect();
        let naming: Vec<&Booking> = bookings
            .iter()
            .filter(|booking| {
                let purpose = alnum(&booking.purpose);
                booking.cents != 0
                    && booking.cents.signum() == document.cents.signum()
                    && booking.cents.abs() <= document.cents.abs()
                    && booking.day >= document.from
                    && booking.day <= document.until
                    && takes(document, booking)
                    && numbers
                        .iter()
                        .any(|number| purpose.contains(number.as_str()))
            })
            .collect();
        let [one] = naming[..] else {
            continue;
        };
        let (booking, cents, on) = (one.id, one.cents, one.day);
        link(
            conn,
            document.id,
            booking,
            cents,
            RULE_AUTHORISED,
            json!({ "party": document.party, "authorised": document.cents, "booked": cents, "day": on.to_string() }),
            now,
        )?;
        linked.push(document.id);
        bookings.retain(|candidate| candidate.id != booking);
        forget_candidate(conn, booking)?;
        made += 1;
    }
    // 3. A whole made of a part and a tip (#168): a service sends one invoice of the ride and one of the ride with
    // its tip, and books the two apart. The invoice of the ride has its booking, so the whole finds neither part
    // free. It takes the booking of the smaller invoice of its payee and day and the one free booking of the payee
    // within two days of it that makes up its amount. Two choices are no sure one.
    let by_receipts = paid_by_receipts(conn)?;
    let mut paid: Option<Vec<Paid>> = None;
    for document in &documents {
        if linked.contains(&document.id)
            || document.kind != Kind::Invoice
            || document.credit
            || partner.contains_key(&document.id)
            || by_receipts.contains(&document.id)
        {
            continue;
        }
        if paid.is_none() {
            paid = Some(paid_invoices(conn)?);
        }
        // The smaller invoice, the booking that paid it and its day, and the free booking of the rest.
        let mut found: Vec<(&Paid, i64, i64, Date)> = Vec::new();
        for part in paid.iter().flatten().filter(|part| {
            part.id != document.id
                && part.on == document.on
                && part.cents.signum() == document.cents.signum()
                && part.cents.abs() < document.cents.abs()
                && ((document.party.is_some() && part.party == document.party)
                    || crate::payments::names_match(&part.sender, &document.sender))
        }) {
            let rest = document.cents - part.cents;
            for booking in bookings.iter().filter(|booking| {
                booking.cents == rest
                    && booking.id != part.booking
                    && (booking.day - part.booked).get_days().abs() <= parameters::PARTS_DAYS
                    && takes(document, booking)
                    && document.named_by(booking.party, &booking.purpose)
            }) {
                found.push((part, booking.id, booking.cents, booking.day));
            }
        }
        let [(part, second, second_cents, second_day)] = found[..] else {
            continue;
        };
        for (booking, cents, on) in [
            (part.booking, part.cents, part.booked),
            (second, second_cents, second_day),
        ] {
            link(
                conn,
                document.id,
                booking,
                cents,
                RULE_PARTS,
                json!({ "party": document.party, "cents": document.cents, "whole_of": part.id, "part": cents, "day": on.to_string() }),
                now,
            )?;
            made += 1;
        }
        linked.push(document.id);
        conn.execute(
            "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
            [document.id],
        )?;
        bookings.retain(|candidate| candidate.id != second);
        // The booking is no longer asked about for another document, and the smaller invoice says what it is.
        forget_candidate(conn, second)?;
        crate::checks::name_part(conn, part.id)?;
    }
    // A receipt linked by its number in this pass gives its booking to its invoice as well (#163).
    made += crate::payments::share_bookings(conn, now)?;
    Ok((made, questions))
}

/// The other document of each pair of an invoice and its receipt, both ways. The receipts that are parts of an
/// invoice (#167) are no such pair: each has a booking of its own.
fn partners(conn: &Connection) -> rusqlite::Result<BTreeMap<i64, i64>> {
    let rows: Vec<(i64, i64)> = conn
        .prepare(
            "SELECT receipt_id, invoice_id FROM receipts_of WHERE undone_at IS NULL AND rule <> ?1",
        )?
        .query_map([RULE_PART_RECEIPT], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut found = BTreeMap::new();
    for (receipt, invoice) in rows {
        found.insert(receipt, invoice);
        found.insert(invoice, receipt);
    }
    Ok(found)
}

/// The owner's answer to a link question: the booking that paid it, or none.
pub fn answer(
    conn: &Connection,
    document: i64,
    booking: Option<i64>,
    now: Timestamp,
) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    // A document linked meanwhile, or a booking that no longer counts, is linked no more (#137): the question was a
    // snapshot, and a document would stand with two live links.
    let free: bool = tx.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM links WHERE document_id = ?1 AND undone_at IS NULL)",
        [document],
        |row| row.get(0),
    )?;
    let counts = |booking: i64| -> rusqlite::Result<bool> {
        tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM bookings WHERE id = ?1 AND replaced_by IS NULL)",
            [booking],
            |row| row.get(0),
        )
    };
    // A candidate that gave way to a twin since it was offered is that twin (#151); one that went is no answer, the
    // question goes so the rules look again, rather than reading as "unpaid".
    let booking = match booking {
        Some(booking) if !counts(booking)? => {
            let twin: Option<i64> = tx
                .query_row(
                    "SELECT replaced_by FROM bookings WHERE id = ?1 AND replaced_by <> id",
                    [booking],
                    |row| row.get(0),
                )
                .optional()?;
            if twin.is_none() {
                tx.execute(
                    "DELETE FROM link_questions WHERE document_id = ?1",
                    [document],
                )?;
                tx.commit()?;
                return Ok(());
            }
            twin
        }
        other => other,
    };
    if let Some(booking) = booking.filter(|_| free)
        && counts(booking)?
    {
        let (cents, purpose, other): (i64, String, Option<String>) = tx.query_row(
            "SELECT amount_cents, purpose, other_side FROM bookings WHERE id = ?1",
            [booking],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        // A settlement of a credit card holds several purchases (#167): the document takes its own amount of it.
        let settlement =
            crate::parties::card_settlement(&format!("{} {purpose}", other.unwrap_or_default()));
        let cents = match amount_of(&tx, document)? {
            Some(own) if settlement && own.abs() < cents.abs() => own,
            _ => cents,
        };
        link(
            &tx,
            document,
            booking,
            cents,
            RULE_OWNER,
            json!({ "chosen": booking }),
            now,
        )?;
    }
    tx.execute(
        "UPDATE link_questions SET answered_at = ?2 WHERE document_id = ?1",
        params![document, now.to_string()],
    )?;
    tx.commit()?;
    Ok(())
}

/// The bookings asked about for a document, with their day, amount and other side.
pub fn question(conn: &Connection, document: i64) -> rusqlite::Result<Option<Vec<Candidate>>> {
    let candidates: Option<String> = conn
        .query_row(
            "SELECT candidates FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
            [document],
            |row| row.get(0),
        )
        .optional()?;
    let Some(candidates) = candidates else {
        return Ok(None);
    };
    let ids: Vec<i64> = serde_json::from_str(&candidates).unwrap_or_default();
    let mut found = Vec::new();
    for id in ids {
        if let Some(row) = conn
            .query_row(
                "SELECT id, day, amount_cents, other_side FROM bookings WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?
        {
            found.push(row);
        }
    }
    Ok(Some(found))
}

/// By how many cents the first booking asked about misses the document's amount (#163), none when
/// it is the amount: "Betrag weicht um … ab" in the question.
pub fn difference(conn: &Connection, document: i64) -> rusqlite::Result<Option<i64>> {
    let Some(first) = question(conn, document)?.and_then(|asked| asked.first().cloned()) else {
        return Ok(None);
    };
    Ok(amount_of(conn, document)?
        .map(|cents| (first.2.abs() - cents.abs()).abs())
        .filter(|difference| *difference != 0))
}

/// The amount a booking of a document has, as the rules look for it: a payslip's payout, else its Netto, money in;
/// the gross of an invoice or a receipt, money out; the gross of a credit note, money in (#167).
fn amount_of(conn: &Connection, document: i64) -> rusqlite::Result<Option<i64>> {
    let kind: String = conn.query_row(
        "SELECT kind FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )?;
    let kind = Kind::from_code(&kind);
    let chosen = crate::checks::chosen(&crate::checks::values(conn, document)?);
    let get = |field: &str| {
        chosen
            .get(field)
            .and_then(|seen| seen.value.parse::<i64>().ok())
    };
    Ok(if kind == Kind::Payslip {
        get("auszahlung").or_else(|| get("netto"))
    } else if kind == Kind::Invoice && chosen.contains_key(means::CREDIT_NOTE) {
        get("gross").map(i64::abs)
    } else {
        get("gross").map(|cents| -cents)
    })
}

/// Why a document's question asks about its first booking, where that is not plain from the amounts (#167).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// The settlement of the credit card the invoice names: the document would take its own amount of it.
    Settlement,
    /// A settlement of a credit card for an invoice that names no means of payment (#168).
    MaybeSettlement,
    /// A booking of the exact amount this many days before the date of the document.
    Early(i32),
}

/// Whether the first booking asked about is a settlement of a credit card that holds more than the document's
/// amount, or a booking of the amount before the days the rules link in (#167).
pub fn asked_as(conn: &Connection, document: i64) -> rusqlite::Result<Option<Asked>> {
    let Some(first) = question(conn, document)?.and_then(|asked| asked.first().cloned()) else {
        return Ok(None);
    };
    let Some(own) = amount_of(conn, document)? else {
        return Ok(None);
    };
    let purpose: String = conn.query_row(
        "SELECT purpose FROM bookings WHERE id = ?1",
        [first.0],
        |row| row.get(0),
    )?;
    let text = format!("{} {purpose}", first.3.as_deref().unwrap_or_default());
    if crate::parties::card_settlement(&text) && first.2.abs() > own.abs() {
        // Whether the invoice itself names the card (#167), or the archive only tries one (#168).
        let named = crate::checks::chosen(&crate::checks::values(conn, document)?)
            .get(means::PAID_WITH)
            .is_some_and(|seen| seen.value == means::CREDIT_CARD);
        return Ok(Some(if named {
            Asked::Settlement
        } else {
            Asked::MaybeSettlement
        }));
    }
    if first.2 != own {
        return Ok(None);
    }
    let chosen = crate::checks::chosen(&crate::checks::values(conn, document)?);
    let dated = chosen.get("invoice_date").and_then(|seen| day(&seen.value));
    Ok(match (dated, day(&first.1)) {
        (Some(dated), Some(booked)) => {
            let before = (dated - booked).get_days();
            (i64::from(before) > parameters::DAYS_BEFORE).then_some(Asked::Early(before))
        }
        _ => None,
    })
}

/// The field under which the owner leaves a document without a date (#163).
pub const NO_DATE: &str = "no_date";

/// The filed invoices and receipts with an amount and no date (#163), oldest first: without a date
/// no rule finds their booking, so the owner is asked for it. One the owner linked, answered or
/// left without a date is not asked.
pub fn undated(conn: &Connection) -> rusqlite::Result<Vec<i64>> {
    conn.prepare(
        "SELECT d.id FROM documents d WHERE d.state = 'filed' AND d.kind IN ('invoice', 'receipt')
         AND EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.field = 'gross')
         AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.field = 'invoice_date')
         AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.reader = 'owner' AND v.field = ?1)
         AND NOT EXISTS (SELECT 1 FROM links l WHERE l.document_id = d.id AND l.undone_at IS NULL)
         AND NOT EXISTS (SELECT 1 FROM paid_by o WHERE o.document_id = d.id AND o.undone_at IS NULL)
         AND NOT EXISTS (SELECT 1 FROM paid_outside o WHERE o.document_id = d.id AND o.undone_at IS NULL)
         AND NOT EXISTS (SELECT 1 FROM link_questions q WHERE q.document_id = d.id AND q.answered_at IS NOT NULL)
         ORDER BY d.imported_at, d.id",
    )?
    .query_map([NO_DATE], |row| row.get(0))?
    .collect()
}

/// The documents with an open link question.
pub fn asked(conn: &Connection) -> rusqlite::Result<Vec<i64>> {
    conn.prepare("SELECT document_id FROM link_questions WHERE answered_at IS NULL ORDER BY asked_at, document_id")?
        .query_map([], |row| row.get(0))?
        .collect()
}

/// "Rückgängig": the link is no more, and the rules do not make it again.
pub fn undo(conn: &Connection, link: i64, now: Timestamp) -> rusqlite::Result<bool> {
    let changed = conn.execute(
        "UPDATE links SET undone_at = ?2 WHERE id = ?1 AND undone_at IS NULL",
        params![link, now.to_string()],
    )?;
    if changed > 0 {
        // The document is answered as unpaid, so the rules leave it alone.
        let (document, rule): (i64, String) = conn.query_row(
            "SELECT document_id, rule FROM links WHERE id = ?1",
            [link],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        // A transfer taken back from an invoice another person paid (#166) only lowers the owner's share: the
        // invoice keeps its payer, and no rule looks at it anyway.
        if rule == crate::paid_by::RULE_LINK {
            return Ok(true);
        }
        conn.execute(
            "INSERT INTO link_questions (document_id, candidates, asked_at, answered_at) VALUES (?1, '[]', ?2, ?2)
             ON CONFLICT (document_id) DO UPDATE SET answered_at = excluded.answered_at",
            params![document, now.to_string()],
        )?;
    }
    Ok(changed > 0)
}

#[cfg(test)]
mod tests;
