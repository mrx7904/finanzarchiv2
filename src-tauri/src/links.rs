//! Documents linked to the bookings that paid them. Rules with stable ids, the surest first, each link a decision
//! with the values it saw, which "Rückgängig" takes back. Where more than one booking fits, the document waits as
//! a question in "Prüfen". The rules and their numbers stand in `knowledge/decision-payments.md`.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use rusqlite::{Connection, params};

mod bookings;
mod by_amount;
mod by_number;
mod decided;
mod in_parts;
mod off_amount;
mod open;
mod questions;
mod release;
mod run;

pub use questions::{Asked, Candidate, answer, asked, asked_as, difference, question, undo};

/// The invoice number stands in the purpose and the amount fits. One booking may pay several invoices whose
/// numbers it names, when their sum is its amount to the cent.
pub const RULE_NUMBER: &str = "link.number:1";
/// The amount with the party, within the days around the invoice.
pub const RULE_PARTY_AMOUNT: &str = "link.party-amount:1";
/// The amount within the days, and a word of the sender's name in the booking's other side or purpose: the bank
/// spells the party otherwise than the document.
pub const RULE_AMOUNT_NAME: &str = "link.amount-name:1";
/// A payslip's Netto from its employer, in its month or the first days after it.
pub const RULE_PAYSLIP: &str = "link.payslip:1";
/// The owner chose the booking in "Prüfen".
pub const RULE_OWNER: &str = "link.owner:1";
/// Of several bookings of the amount that name the party or the sender, the nearest to the document's date, the
/// next one `NEAREST_GAP` days further or more: a subscription's booking of this month beside the next month's.
pub const RULE_NEAREST: &str = "link.nearest:1";
/// A receipt paid over PayPal and the one PayPal booking of its amount in its days.
pub const RULE_PAYPAL: &str = "link.paypal:1";
/// The other document of a pair of an invoice and its receipt takes the same booking.
pub const RULE_PAIR: &str = "link.pair:1";
/// An invoice paid in two or three parts: the bookings of its payee within `PARTS_DAYS` whose sum is its amount,
/// or the bookings of the receipts that are its parts.
pub const RULE_PARTS: &str = "link.parts:1";
/// A receipt that is one of two or three parts of an invoice, in `receipts_of`.
pub const RULE_PART_RECEIPT: &str = "receipt.parts:1";
/// The one booking near a document's amount in its days that names its payee and that no other document points
/// at: a fee, a discount, another currency.
pub const RULE_NEAR: &str = "link.near:1";
/// The one booking of a document's amount up to `EARLY_DAYS` before its date that names its payee and that no
/// other document points at: paid at the order, the invoice written later.
pub const RULE_EARLY: &str = "link.early:1";
/// A receipt that only authorises an amount and the final charge of its order: the booking of the final receipt
/// of the order, or the one booking that names its order or its transaction and takes no more than was authorised.
pub const RULE_AUTHORISED: &str = "link.authorised:1";

/// The field under which the owner leaves a document without a date.
pub const NO_DATE: &str = "no_date";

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
    /// branches (a payment service's "Payment" beside a shop's "Payment GmbH").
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
    /// subscription's next booking lies a month on, two payments of one bill lie closer.
    pub const NEAREST_GAP: i32 = 20;
    /// A booking this many percent off a document's amount is asked about, never linked: a
    /// discount, a conversion of currency, a part rounded otherwise.
    pub const NEAR_PERCENT: i64 = 3;
    /// A payment service's fee: a booking off by no more than its share of the amount and its fixed part together
    /// is asked about as well.
    pub const FEE_HUNDREDTHS_OF_A_PERCENT: i64 = 249;
    pub const FEE_FIXED_CENTS: i64 = 39;
    /// More documents than this named by one booking are matched only as all of them or as one:
    /// every choice of some of them is tried, and their number doubles with each document.
    pub const MAX_NAMED: usize = 12;
    /// Days before the date of an invoice a booking of its exact amount is asked about: a card payment at
    /// the counter, the invoice written a week later. Never linked by itself.
    pub const EARLY_DAYS: i64 = 14;
    /// Days after the date of an invoice the settlement of the credit card it names may lie.
    pub const SETTLED_WITHIN: i64 = 45;
    /// Days before the date of an invoice that names no means of payment the settlement of a credit card may lie
    /// when the invoice names no day of its order: a card is charged at the order.
    pub const SETTLED_BEFORE: i64 = 45;
    /// Days after its date an invoice without a booking and without a means of payment is asked against the
    /// settlements of a credit card. One that names the day of its order is asked at once.
    pub const OLD_AFTER: i64 = 30;
    /// Days the parts of one invoice lie apart at most: a ride and its tip.
    pub const PARTS_DAYS: i32 = 2;
    /// More receipts or bookings of one payee than this in the days of an invoice are not tried as its parts.
    pub const MAX_PART_CANDIDATES: usize = 12;
    /// The wallets a bank names in the purpose of a purchase by card: no payee, though a seller is named so.
    pub const WALLETS: &[&str] = &["apple pay", "google pay"];
    /// An order number shorter than this does not tell the final charge of an authorisation.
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

/// The word by which a bank and a mail name PayPal, lowered.
const PAYPAL: &str = "paypal";
const PERCENT: i64 = 100;
const HUNDREDTHS_OF_A_PERCENT: i64 = 10_000;

/// Whether an amount is not the expected one but near it: the same direction, and off by at most `NEAR_PERCENT`
/// or by a payment service's fee. Such a booking is asked about, never linked for its amount alone.
pub fn near(expected: i64, actual: i64) -> bool {
    if expected == actual || expected == 0 || expected.signum() != actual.signum() {
        return false;
    }
    let amount = expected.abs();
    let percent = amount.saturating_mul(parameters::NEAR_PERCENT) / PERCENT;
    let fee = (amount.saturating_mul(parameters::FEE_HUNDREDTHS_OF_A_PERCENT)
        / HUNDREDTHS_OF_A_PERCENT)
        .saturating_add(parameters::FEE_FIXED_CENTS);
    (actual - expected).abs() <= percent.max(fee)
}

/// Runs the rules over every filed document without a link. Returns the links made and the questions asked.
pub fn find(conn: &Connection, now: Timestamp) -> rusqlite::Result<(usize, usize)> {
    find_in(conn, now, &TimeZone::system())
}

/// `find` with the day of `now` in `zone`, the owner's day (`knowledge/conventions.md`, "The owner's day"). The app
/// runs in the zone of the machine, a test chooses one.
pub(crate) fn find_in(
    conn: &Connection,
    now: Timestamp,
    zone: &TimeZone,
) -> rusqlite::Result<(usize, usize)> {
    release::release_balance(conn, now)?;
    release::release_named(conn, now)?;
    release::forget_the_questions_of_balance_receipts(conn)?;
    // A receipt and an invoice that name one order are a pair, their gross a little apart: made first, so the
    // invoice takes the receipt's booking and never looks for one of its own amount.
    crate::payments::pair_by_order(conn, now)?;
    // A receipt and its invoice stand for one payment: the one without a link takes the other's booking before
    // any rule looks for one of its own amount.
    let shared = crate::payments::share_bookings(conn, now)?;
    let documents = open::open_documents(conn)?;
    let today = now.to_zoned_datetime(zone.clone()).date();
    let mut run = run::Run::start(conn, now, today, &documents)?;
    run.made = shared;
    run.link_by_number()?;
    crate::payments::pair_by_number(conn, now)?;
    run.read_the_pairs()?;
    run.link_by_amount()?;
    run.link_the_decided()?;
    run.link_authorisations()?;
    run.link_wholes()?;
    // A receipt linked by its number in this run gives its booking to its invoice as well.
    run.made += crate::payments::share_bookings(conn, now)?;
    Ok((run.made, run.questions))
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

/// The open question about the booking of a document goes. An answered one stays.
pub(crate) fn forget_question(conn: &Connection, document: i64) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
        [document],
    )?;
    Ok(())
}

/// A text as a number or a name is looked for in it: its letters and digits, lowered.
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
    // A day past the end of the calendar stays the day.
    day.checked_add(jiff::Span::new().days(days)).unwrap_or(day)
}

/// The ids of bookings as a question stores them. A text that cannot be read holds none.
fn stored_candidates(text: &str) -> Vec<i64> {
    serde_json::from_str(text).unwrap_or_default()
}

#[cfg(test)]
mod day_tests;
#[cfg(test)]
mod test_rows;
#[cfg(test)]
mod tests;
