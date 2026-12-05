//! The order an invoice names: its number and its day.

use std::sync::LazyLock;

use regex::Regex;

use super::super::parse::{after_label, first_date, has_label};
use super::super::{Line, Normalized, Value};

/// Amazon's order number, "302-1234567-1234567", as its invoice and the bank's purpose print it.
static AMAZON_ORDER: LazyLock<Regex> =
    LazyLock::new(|| crate::fixed::pattern(r"\b\d{3}-\d{7}-\d{7}\b"));

/// The fewest characters an order number has.
const ORDER_LETTERS: usize = 5;
/// The most words a head line of labels has.
const HEAD_WORDS: usize = 6;

fn could_be_order(token: &str) -> bool {
    token.len() >= ORDER_LETTERS && token.chars().any(|c| c.is_ascii_digit())
}

/// Whether a token under a head can be an order number: long enough, with a digit, and not a date as
/// a whole.
fn is_order(token: &str) -> bool {
    could_be_order(token)
        && first_date(token).is_none_or(|(printed, _)| printed.len() != token.len())
}

/// The value under a label of a head line: "Rechnungsdatum Bestellnummer Bestelldatum Zahlungsmittel" with
/// the values on the line under it, each word of the head over its value. A head is a few capitalised words
/// without a digit, so a sentence that names the label is none. `None` when the two lines do not have the same
/// number of words: then nothing says which value stands under which label.
fn under_head<'a>(lines: &'a [Line], at: usize, label: &str) -> Option<(&'a str, &'a Line)> {
    let head = lines.get(at)?;
    let words: Vec<&str> = head.text.split_whitespace().collect();
    if words.len() > HEAD_WORDS
        || !words.iter().all(|word| {
            word.chars().next().is_some_and(char::is_uppercase)
                && !word.chars().any(|c| c.is_ascii_digit())
        })
    {
        return None;
    }
    let column = words
        .iter()
        .position(|word| word.to_lowercase().starts_with(label))?;
    let under = lines[at + 1..]
        .iter()
        .find(|next| !next.text.trim().is_empty())
        .filter(|next| next.page == head.page)?;
    let values: Vec<&str> = under.text.split_whitespace().collect();
    (values.len() == words.len()).then(|| (values[column], under))
}

/// The order number of an invoice: Amazon's form wherever it stands, else the token after
/// "Bestellnummer" or "Bestellnr.", else the one under that label of a head line. It finds the order mail
/// of the invoice and the booking that names it.
pub fn order_number(lines: &[Line]) -> Option<Value> {
    lines
        .iter()
        .find_map(|line| {
            let found = AMAZON_ORDER.find(&line.text)?;
            Some(Value::text_on("order_number", found.as_str(), line))
        })
        .or_else(|| {
            ["bestellnummer", "bestellnr"].iter().find_map(|label| {
                lines.iter().enumerate().find_map(|(at, line)| {
                    let rest = after_label(&line.text, label)?;
                    let beside = rest
                        .split_whitespace()
                        .next()
                        .map(|token| token.trim_end_matches([',', ';', '.']))
                        .filter(|token| could_be_order(token))
                        .map(|token| (token, line));
                    let (token, on) = beside.or_else(|| {
                        under_head(lines, at, label)
                            .map(|(token, under)| (token.trim_end_matches([',', ';', '.']), under))
                            .filter(|(token, _)| is_order(token))
                    })?;
                    Some(Value::text_on("order_number", token, on))
                })
            })
        })
}

/// The field of the day an invoice says it was ordered on.
pub const ORDER_DATE: &str = "order_date";

/// The day of the order an invoice names: the date after "Bestelldatum" on its line, else the one under
/// that label of a head line. A card is charged at the order, so its settlement can lie before the invoice.
pub fn order_date(lines: &[Line]) -> Option<Value> {
    ["bestelldatum", "bestellt am", "order date"]
        .iter()
        .find_map(|label| {
            lines.iter().enumerate().find_map(|(at, line)| {
                if !has_label(&line.text.to_lowercase(), label) {
                    return None;
                }
                let beside = after_label(&line.text, label)
                    .and_then(first_date)
                    .map(|found| (found, line));
                let ((printed, date), on) = beside.or_else(|| {
                    let (token, under) = under_head(lines, at, label)?;
                    first_date(token).map(|found| (found, under))
                })?;
                Some(Value::on(ORDER_DATE, printed, Normalized::Date(date), on))
            })
        })
}
