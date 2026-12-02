//! PayPal's payment mails (#32, FA-36), read by code. Only the text of a mail whose sender is one
//! of PayPal's own domains counts, never a document that only names PayPal. Read are the payee,
//! the amount, the day and PayPal's transaction code, and the seller's order number where PayPal
//! prints it. Measured layout on the owner's mail (2026-11-26, masked): "Sie haben 9,99 € EUR an
//! … gezahlt", the lines "Händler …", "Transaktionsdatum …", "Bestellnummer …", "Gesamtbetrag …" and
//! "Transaktionscode: …", the code sometimes on the next line.

use std::sync::LazyLock;

use regex::Regex;

use super::parse::{after_label, first_date, last_amount};
use super::{Input, Line, Normalized, Reader, Value};
use crate::money::Cents;

static DOMAIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^([a-z0-9-]+\.)*paypal\.(de|com|at|ch|fr|it|es|nl|be|pl|co\.uk)$")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

static SENTENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:sie haben|du hast)\s+(.+?)\s+an\s+(.+?)\s+(?:gezahlt|gesendet|bezahlt)\b")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// Who gives back in a refund: "Deine Rückzahlung über 3,50 € EUR von Beispiel Spiele wurde
/// veranlasst" (#154).
static REFUND_FROM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)rückzahlung über .+? von (.+?) wurde\b")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// "Zahlung an" in a subject, found without lowercasing it: a lowered text can differ in length,
/// and its index cut the subject inside a letter (#142).
static PAID_TO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)zahlung an ").unwrap_or_else(|_| unreachable!("a fixed pattern"))
});
static CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b([0-9A-Z]{12,20})\b").unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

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
        .take(6)
        .find_map(|line| line.text.strip_prefix("Von:"))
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
    /// "Zwischensumme" and "Steuer" of a purchase, when they add up to the amount (#153).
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
    // A hyphen goes on with the word: "Händler-Transaktions-ID:" is no line of the seller (#157).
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
    let mut payment = Payment::default();
    // A refund tells the payment it gives back, "Sie haben ursprünglich am … bezahlt" (#153).
    let sentence = lines
        .iter()
        .filter(|line| !line.text.to_lowercase().contains("ursprünglich"))
        .find_map(|line| {
            SENTENCE
                .captures(line.text.trim())
                .map(|found| (line, found[1].to_owned(), found[2].to_owned()))
        });
    // The payee: the seller's line, then PayPal's sentence, then the subject.
    payment.payee = lines
        .iter()
        .filter(|line| starts_with_label(&line.text, "händler"))
        .find_map(|line| {
            let name = tidy_name(after_label(&line.text, "händler")?)?;
            Some(Value::on(
                "sender",
                name.clone(),
                Normalized::Text(name),
                line,
            ))
        })
        .or_else(|| {
            let (line, _, name) = sentence.as_ref()?;
            let name = tidy_name(name)?;
            Some(Value::on(
                "sender",
                name.clone(),
                Normalized::Text(name),
                line,
            ))
        })
        .or_else(|| {
            lines.iter().find_map(|line| {
                let name = tidy_name(&REFUND_FROM.captures(&line.text)?[1])?;
                Some(Value::on(
                    "sender",
                    name.clone(),
                    Normalized::Text(name),
                    line,
                ))
            })
        })
        .or_else(|| {
            // "Zahlung an" on a line of its own, the payee on the next (#153).
            lines.iter().enumerate().find_map(|(at, line)| {
                if line.text.trim().to_lowercase() != "zahlung an" {
                    return None;
                }
                let next = lines[at + 1..]
                    .iter()
                    .find(|next| !next.text.trim().is_empty())?;
                let name = tidy_name(&next.text)?;
                Some(Value::on(
                    "sender",
                    name.clone(),
                    Normalized::Text(name),
                    next,
                ))
            })
        })
        .or_else(|| {
            lines.iter().take(6).find_map(|line| {
                let subject = line.text.strip_prefix("Betreff:")?;
                let at = PAID_TO.find_iter(subject).last()?.end();
                let name = tidy_name(&subject[at..])?;
                Some(Value::on(
                    "sender",
                    name.clone(),
                    Normalized::Text(name),
                    line,
                ))
            })
        });
    // The amount paid: PayPal's sentence, else the total.
    payment.amount = sentence
        .as_ref()
        .and_then(|(line, amount, _)| {
            let (printed, cents) = last_amount(amount)?;
            Some(Value::on("gross", printed, Normalized::Cents(cents), line))
        })
        .or_else(|| {
            ["gesamtbetrag", "summe", "rückzahlung insgesamt"]
                .iter()
                .find_map(|label| {
                    lines
                        .iter()
                        .filter(|line| starts_with_label(&line.text, label))
                        .find_map(|line| {
                            let (printed, cents) = last_amount(&line.text)?;
                            Some(Value::on("gross", printed, Normalized::Cents(cents), line))
                        })
                })
        });
    // The net and the tax of a purchase, only when they make the amount (#153).
    let labelled = |labels: &[&str], field: &'static str| {
        lines
            .iter()
            .filter(|line| {
                labels
                    .iter()
                    .any(|label| starts_with_label(&line.text, label))
            })
            .find_map(|line| {
                let (printed, cents) = last_amount(&line.text)?;
                Some((
                    Value::on(field, printed, Normalized::Cents(cents), line),
                    cents,
                ))
            })
    };
    if let (Some(amount), Some((net, net_cents)), Some((vat, vat_cents))) = (
        payment.amount.as_ref().and_then(|value| match value.value {
            Normalized::Cents(cents) => Some(cents),
            _ => None,
        }),
        labelled(&["zwischensumme"], "net"),
        labelled(&["steuer", "umsatzsteuer", "mehrwertsteuer"], "vat"),
    ) && net_cents != Cents::ZERO
        && net_cents.checked_add(vat_cents) == Some(amount)
    {
        payment.net = Some(net);
        payment.vat = Some(vat);
    }
    // The day: the day of the transaction, else the day of the mail.
    payment.day = lines
        .iter()
        .filter(|line| starts_with_label(&line.text, "transaktionsdatum"))
        .chain(
            lines
                .iter()
                .take(6)
                .filter(|line| line.text.starts_with("Datum:")),
        )
        .find_map(|line| {
            let (printed, date) = first_date(&line.text)?;
            Some(Value::on(
                "invoice_date",
                printed,
                Normalized::Date(date),
                line,
            ))
        });
    // PayPal's transaction code, on the line of its label or the next.
    payment.code = lines.iter().enumerate().find_map(|(at, line)| {
        let lower = line.text.to_lowercase();
        let label = ["transaktionscode", "transaktions-id"]
            .into_iter()
            .find(|label| lower.contains(label))?;
        let rest = after_label(&line.text, label).unwrap_or("");
        let (text, line) = if CODE.is_match(rest) {
            (rest.to_owned(), line)
        } else {
            let next = lines.get(at + 1)?;
            (next.text.clone(), next)
        };
        let code = CODE
            .captures(&text)
            .map(|found| found[1].to_owned())
            .filter(|code| {
                code.chars().any(|c| c.is_ascii_digit())
                    && code.chars().any(|c| c.is_ascii_uppercase())
            })?;
        Some(Value::on(
            "invoice_number",
            code.clone(),
            Normalized::Text(code),
            line,
        ))
    });
    payment.order = lines
        .iter()
        .filter(|line| starts_with_label(&line.text, "bestellnummer"))
        .find_map(|line| {
            let token = after_label(&line.text, "bestellnummer")?
                .split_whitespace()
                .next()?
                .to_owned();
            token
                .chars()
                .any(|c| c.is_ascii_digit())
                .then(|| Value::on("order_number", token.clone(), Normalized::Text(token), line))
        });
    Some(payment)
}

/// The field that marks a document as a payment over PayPal.
pub const VIA: &str = "paid_via";

/// The field that marks a PayPal mail that only authorises an amount (#170): the seller charges later, and often
/// less than was authorised.
pub const AUTHORISED: &str = "authorised";

/// PayPal's sentence and subject of an authorisation: "Sie haben 10,00 € EUR an … autorisiert", "Betreff: Sie
/// haben eine Zahlung autorisiert". "Wenn Sie diese Zahlung nicht autorisiert haben" at the foot of a mail is none.
static AUTHORISES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:betreff:\s*)?(?:sie haben|du hast)\s.*\bautorisiert\.?$")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// The line by which a PayPal mail says it only authorises an amount (#170): its sentence or subject, or the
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
            values.push(Value::on(
                VIA,
                "PayPal",
                Normalized::Text("PayPal".into()),
                first,
            ));
        }
        // Paid from PayPal's balance alone (#167): no booking of a bank belongs to it.
        let paid = payment.amount.as_ref().and_then(|value| match value.value {
            Normalized::Cents(cents) => Some(cents),
            _ => None,
        });
        values.extend(super::means::from_balance(&input.lines, paid));
        // Only authorised (#170): the rules link it where a booking fits and never ask about it.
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
mod tests {
    use super::*;
    use crate::kinds::Kind;

    pub fn lines(texts: &[&str]) -> Vec<Line> {
        texts
            .iter()
            .enumerate()
            .map(|(at, text)| Line {
                page: 1,
                text: (*text).to_owned(),
                left: 0.0,
                bottom: -(at as f64) - 1.0,
                right: 0.0,
                top: -(at as f64),
            })
            .collect()
    }

    fn mail(from: &str) -> Vec<Line> {
        lines(&[
            &format!("Von: PayPal <{from}>"),
            "An: test@example.com",
            "Datum: 26.11.2026 10:15",
            "Betreff: Beleg für Ihre Zahlung an Beispiel Musik AB",
            "",
            "Hallo Max Muster!",
            "Sie haben 9,99 € EUR an Beispiel Musik AB gezahlt",
            "Händler Beispiel Musik AB",
            "Transaktionsdatum 25.11.2026",
            "Bestellnummer B1X2Y3",
            "Zwischensumme 9,99 €",
            "Gesamtbetrag 9,99 € EUR",
            "Transaktionscode: 1AB23456CD7890123",
        ])
    }

    fn stored(values: &[Value], field: &str) -> Option<String> {
        values
            .iter()
            .find(|value| value.field == field)
            .map(|value| value.value.stored())
    }

    #[test]
    fn a_payment_from_the_balance_alone_is_marked_and_one_from_the_bank_is_not() {
        // #167, invented: the source of the money stands under "Bezahlt mit".
        let read = |source: &str| {
            let mut text = mail("service@paypal.de");
            text.extend(lines(&["Bezahlt mit", source]));
            PayPalCode.read(&Input {
                kind: Kind::Receipt,
                lines: text,
                e_invoice: None,
                known: Vec::new(),
                own: Vec::new(),
            })
        };
        let from_balance = read("PayPal-Guthaben 9,99 € EUR");
        assert_eq!(
            stored(&from_balance, crate::readers::means::PAID_FROM).as_deref(),
            Some(crate::readers::means::BALANCE)
        );
        assert_eq!(stored(&from_balance, VIA).as_deref(), Some("PayPal"));
        let from_bank = read("Bankkonto x-1234 9,99 € EUR");
        assert_eq!(stored(&from_bank, crate::readers::means::PAID_FROM), None);
        let partly = read("PayPal-Guthaben 3,00 € EUR");
        assert_eq!(stored(&partly, crate::readers::means::PAID_FROM), None);
    }

    #[test]
    fn a_mail_that_only_authorises_an_amount_is_marked_and_a_payment_is_not() {
        // #170, invented: PayPal's sentence, its subject and its label of an authorisation.
        let read = |extra: &[&str]| {
            let mut text = mail("service@paypal.de");
            text.extend(lines(extra));
            PayPalCode.read(&Input {
                kind: Kind::Receipt,
                lines: text,
                e_invoice: None,
                known: Vec::new(),
                own: Vec::new(),
            })
        };
        for line in [
            "Sie haben 10,00 € EUR an Beispiel Tankstelle autorisiert",
            "Betreff: Sie haben eine Zahlung autorisiert",
            "Autorisierter Betrag: €10,00 EUR",
        ] {
            assert_eq!(
                stored(&read(&[line]), AUTHORISED).as_deref(),
                Some("1"),
                "{line}"
            );
        }
        // A payment, the foot of every mail, and a till's slip that is no mail of PayPal.
        assert_eq!(stored(&read(&[]), AUTHORISED), None);
        assert_eq!(
            stored(
                &read(&["Wenn Sie diese Zahlung nicht autorisiert haben, melden Sie sich."]),
                AUTHORISED
            ),
            None
        );
        assert!(
            authorises(&lines(&[
                "Von: Muster Markt <kasse@example.com>",
                "*** Autorisierung erfolgt ***"
            ]))
            .is_none()
        );
    }

    #[test]
    fn a_payment_mail_of_paypal_is_read_by_code() {
        let values = PayPalCode.read(&Input {
            kind: Kind::Receipt,
            lines: mail("service@paypal.de"),
            e_invoice: None,
            known: Vec::new(),
            own: Vec::new(),
        });
        assert_eq!(
            stored(&values, "sender").as_deref(),
            Some("Beispiel Musik AB")
        );
        assert_eq!(stored(&values, "gross").as_deref(), Some("999"));
        assert_eq!(
            stored(&values, "invoice_date").as_deref(),
            Some("2026-11-25")
        );
        assert_eq!(
            stored(&values, "invoice_number").as_deref(),
            Some("1AB23456CD7890123")
        );
        assert_eq!(stored(&values, "order_number").as_deref(), Some("B1X2Y3"));
        assert_eq!(stored(&values, VIA).as_deref(), Some("PayPal"));
    }

    #[test]
    fn a_subject_with_letters_whose_lowercase_is_longer_is_cut_right() {
        // "İ" lowers to two letters, so an index of the lowered text lay one byte off (#142).
        let values = PayPalCode.read(&Input {
            kind: Kind::Receipt,
            lines: lines(&[
                "Von: PayPal <service@paypal.de>",
                "Betreff: İİİ Beleg für Ihre Zahlung an Beispiel Musik AB",
                "Gesamtbetrag 9,99 € EUR",
            ]),
            e_invoice: None,
            known: Vec::new(),
            own: Vec::new(),
        });
        assert_eq!(
            stored(&values, "sender").as_deref(),
            Some("Beispiel Musik AB")
        );
    }

    #[test]
    fn only_paypal_own_domains_count() {
        for own in [
            "service@paypal.de",
            "service@paypal.com",
            "noreply@mail.paypal.de",
            "x@e.paypal.co.uk",
        ] {
            assert!(from_paypal(&mail(own)), "{own}");
        }
        // A display name or a local part that says PayPal is not PayPal.
        assert!(!from_paypal(&mail("paypal@example.com")));
        assert!(read_payment(&mail("paypal@example.com")).is_none());
        for other in [
            "paypal.de.example.com",
            "notpaypal.de",
            "paypal-sicherheit.de",
            "example.com",
        ] {
            assert!(!own_domain(other), "{other}");
        }
    }

    #[test]
    fn the_payee_comes_from_the_sentence_or_the_subject_and_the_code_from_the_next_line() {
        let older = lines(&[
            "Von: PayPal <service@paypal.de>",
            "Datum: 02.03.2026 08:00",
            "Betreff: Beleg für Ihre Zahlung an Beispiel Kino…",
            "",
            "Sie haben 12,50 € EUR an Beispiel Kino… gezahlt",
            "Transaktionscode",
            "9ZY87654XW3210987",
        ]);
        let payment = read_payment(&older).unwrap();
        assert_eq!(payment.payee.unwrap().value.stored(), "Beispiel Kino");
        assert_eq!(payment.amount.unwrap().value.stored(), "1250");
        assert_eq!(
            payment.day.unwrap().value.stored(),
            "2026-03-02",
            "the day of the mail"
        );
        assert_eq!(payment.code.unwrap().value.stored(), "9ZY87654XW3210987");

        let subject_only = lines(&[
            "Von: PayPal <service@paypal.de>",
            "Datum: 02.03.2026 08:00",
            "Betreff: Beleg für Ihre Zahlung an Beispiel Verein",
            "",
            "Sie haben 5,00 € EUR an gezahlt",
            "Händler",
        ]);
        let payment = read_payment(&subject_only).unwrap();
        assert_eq!(payment.payee.unwrap().value.stored(), "Beispiel Verein");
        assert!(payment.code.is_none(), "an older layout prints none");
    }

    fn read(texts: &[&str]) -> Vec<Value> {
        let mut all = vec![
            "Von: service@paypal.de <service@paypal.de>",
            "An: test@example.com",
            "Datum: 14.04.2026 09:30",
        ];
        all.extend_from_slice(texts);
        PayPalCode.read(&Input {
            kind: Kind::Receipt,
            lines: lines(&all),
            e_invoice: None,
            known: Vec::new(),
            own: Vec::new(),
        })
    }

    #[test]
    fn a_purchase_names_its_payee_below_its_label_and_its_sum_net_and_tax() {
        // Invented, in the shapes of #153.
        let bought = read(&[
            "Betreff: Beleg für Ihre PayPal-Zahlung",
            "Zahlung an",
            "",
            "Beispiel Schmuck",
            "Versand und Verpackung 0,00 € EUR",
            "Umsatzsteuer 0,00 € EUR",
            "Summe 45,00 € EUR",
        ]);
        assert_eq!(
            stored(&bought, "sender").as_deref(),
            Some("Beispiel Schmuck")
        );
        assert_eq!(stored(&bought, "gross").as_deref(), Some("4500"));
        assert_eq!(stored(&bought, "net"), None, "no net of zero");
        let taxed = read(&[
            "Sie haben 26,00 € EUR an Beispiel Apotheke autorisiert",
            "Zahlung an",
            "Beispiel Apotheke GmbH",
            "Zwischensumme 21,85 €",
            "Steuer 4,15 €",
            "Gesamtbetrag 26,00 € EUR",
        ]);
        assert_eq!(stored(&taxed, "gross").as_deref(), Some("2600"));
        assert_eq!(stored(&taxed, "net").as_deref(), Some("2185"));
        assert_eq!(stored(&taxed, "vat").as_deref(), Some("415"));
    }

    #[test]
    fn a_refund_is_read_by_what_it_gives_back() {
        let refund = read(&[
            "Betreff: Rückzahlung von Beispiel Spiele",
            "Deine Rückzahlung über 3,50 € EUR von Beispiel Spiele wurde veranlasst",
            "Sie haben ursprünglich am 3. Mai 2026 3,90 € EUR an Beispiel Spiele bezahlt.",
            "Rückzahlung insgesamt 3,50 € EUR",
        ]);
        assert_eq!(stored(&refund, "gross").as_deref(), Some("350"));
    }

    #[test]
    fn a_refund_names_who_gives_back() {
        let refund = read(&[
            "Betreff: Rückzahlung",
            "Deine Rückzahlung über 3,50 € EUR von Beispiel Spiele wurde veranlasst",
            "Rückzahlung insgesamt 3,50 € EUR",
        ]);
        assert_eq!(
            stored(&refund, "sender").as_deref(),
            Some("Beispiel Spiele")
        );
    }

    #[test]
    fn a_label_with_a_hyphen_is_no_line_of_the_seller() {
        // Invented, in the shape of #157.
        let paid = read(&[
            "Betreff: Ihr PayPal-Beleg",
            "Sie haben €18,00 EUR an Beispiel Pizza gezahlt",
            "Ihr Transaktionscode:",
            "1AB23456CD7890123",
            "Händler-Transaktions-ID:",
            "123456",
        ]);
        assert_eq!(stored(&paid, "sender").as_deref(), Some("Beispiel Pizza"));
    }
}
