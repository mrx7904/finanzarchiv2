//! How a document says it was paid, read by code from its words, never by the model: the
//! means of payment an invoice names, whether a PayPal receipt was paid from PayPal's balance, and
//! whether an invoice is a credit note. The rules that use them stand in
//! `knowledge/decision-payments.md`, "What the open invoices showed".

use super::parse::last_amount;
use super::{Line, Normalized, Value};
use crate::money::Cents;

/// The field of the means of payment an invoice or a receipt names.
pub const PAID_WITH: &str = "paid_with";
pub const PAYPAL: &str = "paypal";
/// A card settled once a month: Mastercard, Visa, "Kreditkarte".
pub const CREDIT_CARD: &str = "credit_card";
/// A card of any other kind, or a wallet that stands for one: girocard, Apple Pay.
pub const CARD: &str = "card";
pub const DEBIT: &str = "debit";
pub const TRANSFER: &str = "transfer";

/// The field of where a PayPal payment took its money from.
pub const PAID_FROM: &str = "paid_from";
/// PayPal's own balance and nothing else: no booking of a bank belongs to the payment.
pub const BALANCE: &str = "balance";

/// The field that marks an invoice as a credit note: money that comes back, nothing to pay.
pub const CREDIT_NOTE: &str = "credit_note";
/// What the field of a credit note holds.
const MARKED: &str = "1";

/// A word of at most this many letters counts only as a whole word.
const SHORT_WORD_LETTERS: usize = 4;
/// The most words of a line that names the means under a label standing alone.
const MEANS_LINE_WORDS: usize = 6;
/// The most words of a line that names PayPal's balance as the source.
const BALANCE_LINE_WORDS: usize = 8;
/// The most words of the line below it that carries its amount.
const AMOUNT_LINE_WORDS: usize = 4;
/// The most words of the title of a credit note.
const TITLE_WORDS: usize = 6;

/// The words of a line that tells how the document was paid. A line that only lists what a shop
/// accepts carries none of them.
const TELLING: &[&str] = &[
    "zahlungsart",
    "zahlungsmethode",
    "zahlungsmittel",
    "zahlungsweise",
    "zahlart",
    "zahlweise",
    "bezahlt",
    "gezahlt",
    "bezahlung",
    "zahlung",
    "belastet",
    "abgebucht",
    "eingezogen",
    "payment",
    "paid",
    "charged",
];

/// The words of a card settled once a month. "visa" and "amex" count only as whole words.
const CREDIT_CARDS: &[&str] = &[
    "mastercard",
    "master card",
    "visa",
    "kreditkarte",
    "credit card",
    "american express",
    "amex",
];
const CARDS: &[&str] = &[
    "apple pay",
    "google pay",
    "girocard",
    "ec-karte",
    "ec karte",
    "debitkarte",
    "debit card",
    "kartenzahlung",
];
const DEBITS: &[&str] = &["lastschrift", "bankeinzug", "direct debit", "sepa-mandat"];
const TRANSFERS: &[&str] = &[
    "überweisung",
    "überweisen",
    "bank transfer",
    "vorkasse",
    "rechnungskauf",
];

/// Whether a lowered text holds a word at the start of a word, and for the short ones as a whole
/// word: "visa" is none in "visagistin".
fn names_word(lower: &str, word: &str) -> bool {
    let whole = word.chars().count() <= SHORT_WORD_LETTERS;
    lower.match_indices(word).any(|(at, _)| {
        let before = lower[..at].chars().next_back();
        let after = lower[at + word.len()..].chars().next();
        before.is_none_or(|c| !c.is_alphanumeric())
            && (!whole || after.is_none_or(|c| !c.is_alphanumeric()))
    })
}

/// The means a lowered text names, each once.
fn named(lower: &str) -> Vec<&'static str> {
    let any = |words: &[&str]| words.iter().any(|word| names_word(lower, word));
    let mut found = Vec::new();
    if names_word(lower, "paypal") {
        found.push(PAYPAL);
    }
    if any(CREDIT_CARDS) {
        found.push(CREDIT_CARD);
    } else if any(CARDS) {
        found.push(CARD);
    }
    if any(DEBITS) {
        found.push(DEBIT);
    }
    if any(TRANSFERS) {
        found.push(TRANSFER);
    }
    found
}

/// A card of either kind is one way to pay, so "Apple Pay" on one line and "Visa" on another agree.
fn are_one_way_to_pay(one: &str, other: &str) -> bool {
    let card = |means: &str| means == CREDIT_CARD || means == CARD;
    one == other || (card(one) && card(other))
}

/// The means of payment a document names: the lines that tell how it was paid ("Zahlungsart:
/// Kreditkarte", "Mit PayPal bezahlt", "wird per Lastschrift eingezogen"), a label alone with the
/// means on the next line. Every such line must name the same one means, so a list of what a shop
/// accepts tells nothing. A card settled once a month wins over a wallet named beside it.
pub fn paid_with(lines: &[Line]) -> Option<Value> {
    struct Told<'a> {
        means: &'static str,
        line: &'a Line,
    }
    let mut told: Option<Told> = None;
    for (at, line) in lines.iter().enumerate() {
        let lower = line.text.to_lowercase();
        if !TELLING.iter().any(|word| names_word(&lower, word)) {
            continue;
        }
        let mut means = named(&lower);
        let mut on = line;
        if means.is_empty()
            && let Some(next) = lines[at + 1..]
                .iter()
                .find(|next| !next.text.trim().is_empty())
            && next.text.split_whitespace().count() <= MEANS_LINE_WORDS
        {
            means = named(&next.text.to_lowercase());
            on = next;
        }
        let [one] = means[..] else {
            if means.is_empty() {
                continue;
            }
            // A line with two ways to pay is a choice, not what was done.
            return None;
        };
        match &mut told {
            None => {
                told = Some(Told {
                    means: one,
                    line: on,
                });
            }
            Some(first) if !are_one_way_to_pay(first.means, one) => return None,
            Some(first) => {
                if one == CREDIT_CARD && first.means == CARD {
                    first.means = CREDIT_CARD;
                }
            }
        }
    }
    let told = told?;
    Some(Value::on(
        PAID_WITH,
        told.line.text.trim(),
        Normalized::Text(told.means.to_owned()),
        told.line,
    ))
}

const BALANCE_WORDS: &[&str] = &[
    "paypal-guthaben",
    "paypal guthaben",
    "paypal balance",
    "guthaben bei paypal",
];

const OTHER_SOURCES: &[&str] = &[
    "bankkonto",
    "girokonto",
    "bank account",
    "lastschrift",
    "kreditkarte",
    "debitkarte",
    "visa",
    "mastercard",
    "american express",
];

/// The value of a PayPal payment paid from PayPal's balance alone, `None` for any other: a short
/// line names the balance, and its amount (on the line or the next) is the amount paid, or it prints none and no
/// other source is named. A payment split between the balance and a bank is not one of these: its
/// bank part is a booking.
pub fn from_balance(lines: &[Line], paid: Option<Cents>) -> Option<Value> {
    let (at, line) = lines.iter().enumerate().find(|(_, line)| {
        let lower = line.text.to_lowercase();
        BALANCE_WORDS.iter().any(|word| lower.contains(word))
            && line.text.split_whitespace().count() <= BALANCE_LINE_WORDS
    })?;
    let part = last_amount(&line.text).or_else(|| {
        lines
            .get(at + 1)
            .filter(|next| next.text.split_whitespace().count() <= AMOUNT_LINE_WORDS)
            .and_then(|next| last_amount(&next.text))
    });
    let alone = match (part, paid) {
        (Some((_, part)), Some(paid)) => part == paid,
        (Some(_), None) => false,
        (None, _) => !lines.iter().any(|other| {
            let lower = other.text.to_lowercase();
            OTHER_SOURCES.iter().any(|word| names_word(&lower, word))
        }),
    };
    alone.then(|| {
        Value::on(
            PAID_FROM,
            line.text.trim(),
            Normalized::Text(BALANCE.to_owned()),
            line,
        )
    })
}

/// The titles of a credit note, at the start of one of the first lines.
const CREDIT_TITLES: &[&str] = &[
    "gutschrift",
    "rechnungskorrektur",
    "korrekturrechnung",
    "stornorechnung",
    "storno-rechnung",
    "credit note",
    "credit memo",
];

/// The labels only a credit note prints, anywhere.
const CREDIT_LABELS: &[&str] = &[
    "gutschriftsnummer",
    "gutschriftnummer",
    "gutschrift-nr",
    "gutschrift nr",
    "gutschriftsdatum",
    "credit note number",
    "credit note no",
];

/// How many lines from the top a title is looked for.
const TITLE_LINES: usize = 15;

/// The value that marks an invoice as a credit note, `None` for any other: its title among the
/// first lines, or a label only a credit note prints. "Gutschriftverfahren" (self-billing) and a "Gutschrift" inside a sentence
/// are none.
pub fn credit_note(lines: &[Line]) -> Option<Value> {
    let head = super::mail_head(lines);
    let titled = lines.iter().skip(head).take(TITLE_LINES).find(|line| {
        let lower = line.text.trim().to_lowercase();
        CREDIT_TITLES.iter().any(|title| {
            lower.strip_prefix(title).is_some_and(|rest| {
                rest.chars().next().is_none_or(|c| !c.is_alphabetic())
                    && line.text.split_whitespace().count() <= TITLE_WORDS
            })
        })
    });
    let line = titled.or_else(|| {
        lines.iter().find(|line| {
            let lower = line.text.to_lowercase();
            CREDIT_LABELS.iter().any(|label| names_word(&lower, label))
        })
    })?;
    Some(Value::on(
        CREDIT_NOTE,
        line.text.trim(),
        Normalized::Text(MARKED.to_owned()),
        line,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(texts: &[&str]) -> Vec<Line> {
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

    fn means(texts: &[&str]) -> Option<String> {
        paid_with(&lines(texts)).map(|value| value.value.stored())
    }

    #[test]
    fn the_means_of_payment_is_read_from_the_lines_that_tell_it() {
        assert_eq!(
            means(&["Rechnung R-1", "Zahlungsart: Kreditkarte"]).as_deref(),
            Some(CREDIT_CARD)
        );
        assert_eq!(
            means(&["Zahlungsmethode", "Visa **** 4242"]).as_deref(),
            Some(CREDIT_CARD),
            "the label alone, the means on the next line"
        );
        assert_eq!(
            means(&["Mit PayPal bezahlt am 03.03.2026"]).as_deref(),
            Some(PAYPAL)
        );
        assert_eq!(
            means(&["Bezahlt mit Apple Pay"]).as_deref(),
            Some(CARD),
            "a wallet stands for a card"
        );
        assert_eq!(
            means(&["Bezahlt mit Apple Pay", "Zahlung: Mastercard 1234"]).as_deref(),
            Some(CREDIT_CARD),
            "the card behind the wallet"
        );
        assert_eq!(
            means(&["Der Betrag wird per Lastschrift eingezogen."]).as_deref(),
            Some(DEBIT)
        );
    }

    #[test]
    fn a_list_of_what_a_shop_accepts_names_no_means() {
        assert_eq!(
            means(&["Wir akzeptieren Visa, Mastercard und PayPal"]),
            None
        );
        assert_eq!(
            means(&["Zahlung per PayPal oder Kreditkarte möglich"]),
            None,
            "two ways on one line are a choice"
        );
        assert_eq!(
            means(&["Zahlungsart: PayPal", "Zahlung per Lastschrift"]),
            None,
            "two lines that disagree"
        );
        assert_eq!(
            means(&["Bezahlt von der Visagistin"]),
            None,
            "a word that only starts like a card"
        );
        assert_eq!(means(&["Rechnungsbetrag 11,90 €"]), None);
    }

    #[test]
    fn a_payment_from_the_balance_alone_is_told_from_a_split_one() {
        let paid = Some(Cents::new(999));
        let alone = lines(&["Bezahlt mit", "PayPal-Guthaben 9,99 € EUR"]);
        assert_eq!(
            from_balance(&alone, paid).map(|value| value.value.stored()),
            Some(BALANCE.to_owned())
        );
        let below = lines(&["Zahlungsquelle", "PayPal-Guthaben", "9,99 € EUR"]);
        assert!(from_balance(&below, paid).is_some(), "the amount below");
        let split = lines(&["PayPal-Guthaben 3,00 € EUR", "Bankkonto 6,99 € EUR"]);
        assert_eq!(
            from_balance(&split, paid),
            None,
            "a part came from the bank"
        );
        let bare = lines(&["Zahlungsquelle: PayPal-Guthaben"]);
        assert!(from_balance(&bare, paid).is_some());
        let beside = lines(&["Zahlungsquelle: PayPal-Guthaben", "Visa x-1234"]);
        assert_eq!(
            from_balance(&beside, paid),
            None,
            "another source beside it"
        );
        let bank = lines(&["Bezahlt mit", "Bankkonto 9,99 € EUR"]);
        assert_eq!(from_balance(&bank, paid), None);
    }

    #[test]
    fn a_credit_note_is_known_by_its_title_or_its_labels() {
        let credit = |texts: &[&str]| credit_note(&lines(texts)).is_some();
        assert!(credit(&[
            "Beispiel Versand GmbH",
            "Gutschrift",
            "Betrag 25,00 €"
        ]));
        assert!(credit(&[
            "Beispiel Versand GmbH",
            "Gutschrift Nr. G-2026-7"
        ]));
        assert!(credit(&["Rechnungskorrektur zu R-2026-0042"]));
        assert!(credit(&["Beleg", "Gutschriftsnummer: G-7"]));
        assert!(!credit(&["Rechnung", "Abrechnung im Gutschriftverfahren"]));
        assert!(!credit(&[
            "Rechnung R-1",
            "Die Gutschrift erfolgt auf Ihr Konto, sobald die Ware bei uns ist."
        ]));
        assert!(!credit(&["Rechnung R-1", "Rechnungsbetrag 11,90 €"]));
    }
}
