//! PayPal's payment mails, read by code. Only the text of a mail whose sender is one
//! of PayPal's own domains counts, never a document that only names PayPal. Read are the payee,
//! the amount, the day and PayPal's transaction code, and the seller's order number where PayPal
//! prints it. Such a mail writes "Sie haben 9,99 € EUR an … gezahlt", the lines "Händler …",
//! "Transaktionsdatum …", "Bestellnummer …", "Gesamtbetrag …" and "Transaktionscode: …", the code
//! sometimes on the next line.

use std::sync::LazyLock;

use regex::Regex;

use super::head::{FROM, SENT, SUBJECT};
use super::parse::{after_label, first_date, last_amount};
use super::{Input, Line, Normalized, Reader, Value};
use crate::money::Cents;

static DOMAIN: LazyLock<Regex> = LazyLock::new(|| {
    crate::fixed::pattern(r"(?i)^([a-z0-9-]+\.)*paypal\.(de|com|at|ch|fr|it|es|nl|be|pl|co\.uk)$")
});

static SENTENCE: LazyLock<Regex> = LazyLock::new(|| {
    crate::fixed::pattern(
        r"(?i)^(?:sie haben|du hast)\s+(.+?)\s+an\s+(.+?)\s+(?:gezahlt|gesendet|bezahlt)\b",
    )
});

/// Who gives back in a refund: "Deine Rückzahlung über 3,50 € EUR von Beispiel Spiele wurde
/// veranlasst".
static REFUND_FROM: LazyLock<Regex> =
    LazyLock::new(|| crate::fixed::pattern(r"(?i)rückzahlung über .+? von (.+?) wurde\b"));

/// "Zahlung an" in a subject, found without lowercasing it: a lowered text can differ in length,
/// and its index cut the subject inside a letter.
static PAID_TO: LazyLock<Regex> = LazyLock::new(|| crate::fixed::pattern(r"(?i)zahlung an "));
static CODE: LazyLock<Regex> = LazyLock::new(|| crate::fixed::pattern(r"\b([0-9A-Z]{12,20})\b"));

/// The head of a mail kept as its text is looked for in this many lines.
const HEAD_LINES: usize = 6;
const SELLER: &str = "händler";
const ORDER: &str = "bestellnummer";
/// The labels of the amount paid, the first that stands in the mail counts.
const TOTALS: &[&str] = &["gesamtbetrag", "summe", "rückzahlung insgesamt"];
const NET: &[&str] = &["zwischensumme"];
const VAT: &[&str] = &["steuer", "umsatzsteuer", "mehrwertsteuer"];
const TRANSACTION_DAY: &str = "transaktionsdatum";
const TRANSACTION_CODES: &[&str] = &["transaktionscode", "transaktions-id"];
/// The name PayPal's mails are marked with as the way a document was paid.
const PAYPAL: &str = "PayPal";

/// The address of a "Von:" line, `info@example.com` of `Von: Beispiel <info@example.com>`.
fn address_of(from: &str) -> Option<&str> {
    let from = from.trim();
    match (from.rfind('<'), from.rfind('>')) {
        (Some(open), Some(close)) if open < close => Some(from[open + 1..close].trim()),
        _ => from.split_whitespace().find(|word| word.contains('@')),
    }
}

/// Whether a domain is one of PayPal's own, with any subdomain.
pub fn own_domain(domain: &str) -> bool {
    DOMAIN.is_match(domain)
}

/// Whether the "Von:" line of the text of a mail names one of PayPal's own domains.
pub fn from_paypal(lines: &[Line]) -> bool {
    lines
        .iter()
        .take(HEAD_LINES)
        .find_map(|line| line.text.strip_prefix(FROM))
        .and_then(address_of)
        .and_then(|address| address.rsplit_once('@'))
        .is_some_and(|(_, domain)| own_domain(domain))
}

/// A name as PayPal prints it, the dots of a cut name dropped.
fn tidy_name(name: &str) -> Option<String> {
    let name = name
        .trim()
        .trim_end_matches(['…', '.'])
        .trim()
        .trim_matches(['"', '„', '“', '\''])
        .trim();
    (!name.is_empty() && name.chars().any(char::is_alphabetic)).then(|| name.to_owned())
}

/// The payment a PayPal mail tells, as far as code could read it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Payment {
    pub payee: Option<Value>,
    pub amount: Option<Value>,
    pub day: Option<Value>,
    pub code: Option<Value>,
    pub order: Option<Value>,
    /// "Zwischensumme" and "Steuer" of a purchase, when they add up to the amount.
    pub net: Option<Value>,
    pub vat: Option<Value>,
}

impl Payment {
    /// Payee, amount and day are what make it a payment; the code may be missing in older mails.
    pub fn complete(&self) -> bool {
        self.payee.is_some() && self.amount.is_some() && self.day.is_some()
    }

    pub fn code_text(&self) -> Option<String> {
        self.code.as_ref().map(|value| value.value.stored())
    }
}

fn starts_with_label(text: &str, label: &str) -> bool {
    let lower = text.to_lowercase();
    // A hyphen goes on with the word: "Händler-Transaktions-ID:" is no line of the seller.
    lower.starts_with(label)
        && lower[label.len()..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric() && c != '-')
}

/// Reads the payment of a PayPal mail, `None` when the mail is not from PayPal.
pub fn read_payment(lines: &[Line]) -> Option<Payment> {
    if !from_paypal(lines) {
        return None;
    }
    let sentence = Sentence::of(lines);
    let amount = amount_of(lines, sentence.as_ref());
    let (net, vat) = match net_and_vat(lines, amount.as_ref()) {
        Some((net, vat)) => (Some(net), Some(vat)),
        None => (None, None),
    };
    Some(Payment {
        payee: payee_of(lines, sentence.as_ref()),
        amount,
        day: day_of(lines),
        code: code_of(lines),
        order: order_of(lines),
        net,
        vat,
    })
}

/// PayPal's sentence of a payment, "Sie haben 9,99 € EUR an Beispiel Shop gezahlt".
struct Sentence<'a> {
    line: &'a Line,
    amount: String,
    payee: String,
}

impl<'a> Sentence<'a> {
    fn of(lines: &'a [Line]) -> Option<Self> {
        lines
            .iter()
            // A refund tells the payment it gives back, "Sie haben ursprünglich am … bezahlt".
            .filter(|line| !line.text.to_lowercase().contains("ursprünglich"))
            .find_map(|line| {
                let found = SENTENCE.captures(line.text.trim())?;
                Some(Self {
                    line,
                    amount: found[1].to_owned(),
                    payee: found[2].to_owned(),
                })
            })
    }
}

/// The payee: the seller's line, then PayPal's sentence, then who gives back, then the line below
/// "Zahlung an", then the subject.
fn payee_of(lines: &[Line], sentence: Option<&Sentence>) -> Option<Value> {
    let sender = |name: &str, line: &Line| Some(Value::text_on("sender", tidy_name(name)?, line));
    lines
        .iter()
        .filter(|line| starts_with_label(&line.text, SELLER))
        .find_map(|line| sender(after_label(&line.text, SELLER)?, line))
        .or_else(|| sentence.and_then(|sentence| sender(&sentence.payee, sentence.line)))
        .or_else(|| {
            lines
                .iter()
                .find_map(|line| sender(&REFUND_FROM.captures(&line.text)?[1], line))
        })
        .or_else(|| {
            lines.iter().enumerate().find_map(|(at, line)| {
                if line.text.trim().to_lowercase() != "zahlung an" {
                    return None;
                }
                let next = lines[at + 1..]
                    .iter()
                    .find(|next| !next.text.trim().is_empty())?;
                sender(&next.text, next)
            })
        })
        .or_else(|| {
            lines.iter().take(HEAD_LINES).find_map(|line| {
                let subject = line.text.strip_prefix(SUBJECT)?;
                let at = PAID_TO.find_iter(subject).last()?.end();
                sender(&subject[at..], line)
            })
        })
}

/// The amount of the first line that starts with one of the labels.
fn labelled_amount(lines: &[Line], labels: &[&str], field: &'static str) -> Option<Value> {
    lines
        .iter()
        .filter(|line| {
            labels
                .iter()
                .any(|label| starts_with_label(&line.text, label))
        })
        .find_map(|line| {
            let (printed, cents) = last_amount(&line.text)?;
            Some(Value::on(field, printed, Normalized::Cents(cents), line))
        })
}

/// The amount paid: PayPal's sentence, else the total.
fn amount_of(lines: &[Line], sentence: Option<&Sentence>) -> Option<Value> {
    sentence
        .and_then(|sentence| {
            let (printed, cents) = last_amount(&sentence.amount)?;
            Some(Value::on(
                "gross",
                printed,
                Normalized::Cents(cents),
                sentence.line,
            ))
        })
        .or_else(|| {
            TOTALS
                .iter()
                .find_map(|label| labelled_amount(lines, &[label], "gross"))
        })
}

/// The net and the tax of a purchase, only when they make the amount.
fn net_and_vat(lines: &[Line], amount: Option<&Value>) -> Option<(Value, Value)> {
    let amount = amount?.cents()?;
    let net = labelled_amount(lines, NET, "net")?;
    let vat = labelled_amount(lines, VAT, "vat")?;
    let net_cents = net.cents()?;
    (net_cents != Cents::ZERO && net_cents.checked_add(vat.cents()?) == Some(amount))
        .then_some((net, vat))
}

/// The day: the day of the transaction, else the day of the mail.
fn day_of(lines: &[Line]) -> Option<Value> {
    lines
        .iter()
        .filter(|line| starts_with_label(&line.text, TRANSACTION_DAY))
        .chain(
            lines
                .iter()
                .take(HEAD_LINES)
                .filter(|line| line.text.starts_with(SENT)),
        )
        .find_map(|line| {
            let (printed, date) = first_date(&line.text)?;
            Some(Value::on(
                "invoice_date",
                printed,
                Normalized::Date(date),
                line,
            ))
        })
}

/// PayPal's transaction code, on the line of its label or the next.
fn code_of(lines: &[Line]) -> Option<Value> {
    lines.iter().enumerate().find_map(|(at, line)| {
        let lower = line.text.to_lowercase();
        let label = TRANSACTION_CODES
            .iter()
            .find(|label| lower.contains(*label))?;
        let rest = after_label(&line.text, label).unwrap_or("");
        let (text, line) = if CODE.is_match(rest) {
            (rest, line)
        } else {
            let next = lines.get(at + 1)?;
            (next.text.as_str(), next)
        };
        let code = CODE
            .captures(text)
            .map(|found| found[1].to_owned())
            .filter(|code| {
                code.chars().any(|c| c.is_ascii_digit())
                    && code.chars().any(|c| c.is_ascii_uppercase())
            })?;
        Some(Value::text_on("invoice_number", code, line))
    })
}

/// The seller's order number where PayPal prints it.
fn order_of(lines: &[Line]) -> Option<Value> {
    lines
        .iter()
        .filter(|line| starts_with_label(&line.text, ORDER))
        .find_map(|line| {
            let token = after_label(&line.text, ORDER)?.split_whitespace().next()?;
            token
                .chars()
                .any(|c| c.is_ascii_digit())
                .then(|| Value::text_on("order_number", token, line))
        })
}

/// The field that marks a document as a payment over PayPal.
pub const VIA: &str = "paid_via";

/// The field that marks a PayPal mail that only authorises an amount: the seller charges later, and often
/// less than was authorised.
pub const AUTHORISED: &str = "authorised";

/// PayPal's sentence and subject of an authorisation: "Sie haben 10,00 € EUR an … autorisiert", "Betreff: Sie
/// haben eine Zahlung autorisiert". "Wenn Sie diese Zahlung nicht autorisiert haben" at the foot of a mail is none.
static AUTHORISES: LazyLock<Regex> = LazyLock::new(|| {
    crate::fixed::pattern(r"(?i)^(?:betreff:\s*)?(?:sie haben|du hast)\s.*\bautorisiert\.?$")
});

/// The line by which a PayPal mail says it only authorises an amount: its sentence or subject, or the
/// label "Autorisierter Betrag". A till's "Autorisierung erfolgt" is a payment and no mail of PayPal.
pub fn authorises(lines: &[Line]) -> Option<&Line> {
    if !from_paypal(lines) {
        return None;
    }
    lines.iter().find(|line| {
        let text = line.text.trim();
        AUTHORISES.is_match(text) || starts_with_label(text, "autorisierter betrag")
    })
}

/// The reader of PayPal's mails. It stands in for the reader of invoices on such a mail.
pub struct PayPalCode;

impl Reader for PayPalCode {
    fn name(&self) -> String {
        format!("code:{}", super::READERS_VERSION)
    }

    fn read(&self, input: &Input) -> Vec<Value> {
        let Some(payment) = read_payment(&input.lines) else {
            return Vec::new();
        };
        let mut values: Vec<Value> = [
            payment.payee.clone(),
            payment.amount.clone(),
            payment.day.clone(),
            payment.code.clone(),
            payment.order.clone(),
            payment.net.clone(),
            payment.vat.clone(),
        ]
        .into_iter()
        .flatten()
        .collect();
        if let Some(first) = input.lines.first() {
            values.push(Value::text_on(VIA, PAYPAL, first));
        }
        // Paid from PayPal's balance alone: no booking of a bank belongs to it.
        let paid = payment.amount.as_ref().and_then(Value::cents);
        values.extend(super::means::from_balance(&input.lines, paid));
        // Only authorised: the rules link it where a booking fits and never ask about it.
        if let Some(line) = authorises(&input.lines) {
            values.push(Value::on(
                AUTHORISED,
                line.text.trim(),
                Normalized::Text("1".into()),
                line,
            ));
        }
        values
    }
}

#[cfg(test)]
mod tests;
