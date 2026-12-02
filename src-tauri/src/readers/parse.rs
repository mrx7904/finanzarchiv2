//! Finding amounts, dates and IBANs in a printed line. Readers keep what is printed and let this
//! code turn it into numbers, never a model (lesson of 1.0: a model wrote 1234 for "1.234,56").

use std::sync::LazyLock;

use jiff::civil::Date;
use regex::Regex;

use crate::money::Cents;

static AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
    // "79,00EUR": the currency glued to an amount ends it as a space would (#153).
    Regex::new(r"[-−]?\d{1,3}(?:\.\d{3})+,\d{2}(?:EUR\b|\b)|[-−]?\d+,\d{2}(?:EUR\b|\b)")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});
static NUMERIC_DATE: LazyLock<Regex> = LazyLock::new(|| {
    // "06-05-2026" as a Spanish invoice writes it (#157), the same day, month and year.
    Regex::new(r"\b(\d{1,2})\.(\d{1,2})\.(\d{4}|\d{2})\b|\b(\d{1,2})-(\d{1,2})-(\d{4})\b")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});
static WORD_DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(\d{1,2})\s?[./]?\s*(januar|februar|märz|april|mai|juni|juli|august|september|oktober|november|dezember|jan|feb|mär|mrz|apr|jun|jul|aug|sept|sep|okt|nov|dez)\.?\s+(\d{4})\b")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});
/// An English date: "March 9 2027", "Mar 9, 2027" (#155).
static ENGLISH_DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(january|february|march|april|may|june|july|august|september|october|november|december|jan|feb|mar|apr|jun|jul|aug|sept|sep|oct|nov|dec)\.?\s+(\d{1,2}),?\s+(\d{4})\b")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});
static IBAN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){3,7}(?: ?[A-Z0-9]{1,3})?\b")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});
static PERCENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(\d{1,2})(?:,\d+)?\s?%").unwrap_or_else(|_| unreachable!("a fixed pattern"))
});
static MONTH_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(januar|februar|märz|april|mai|juni|juli|august|september|oktober|november|dezember)\s+(\d{4})\b")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});
static NUMERIC_MONTH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(\d{1,2})\s?[/.]\s?(\d{4})\b")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

const MONTHS: [&str; 12] = [
    "januar",
    "februar",
    "märz",
    "april",
    "mai",
    "juni",
    "juli",
    "august",
    "september",
    "oktober",
    "november",
    "dezember",
];

/// The amounts of a line as printed, left to right. A figure followed by "%" is a rate and no
/// amount, so "Krankenversicherung 300,00 7,30 %" gives 300,00 (lesson of 1.0: a rate read as
/// the deduction).
pub fn amounts(line: &str) -> Vec<(String, Cents)> {
    let mut found: Vec<(usize, String, Cents)> = AMOUNT
        .find_iter(line)
        .filter(|found| !line[found.end()..].trim_start().starts_with('%'))
        .filter_map(|found| {
            let printed = found.as_str().trim_end_matches("EUR");
            Cents::parse_de(printed)
                .ok()
                .map(|cents| (found.start(), printed.to_owned(), cents))
        })
        .collect();
    found.extend(english_amounts(line));
    found.sort_by_key(|(at, _, _)| *at);
    found
        .into_iter()
        .map(|(_, printed, cents)| (printed, cents))
        .collect()
}

/// An amount in English print with the euro beside it (#152): "€2.75", "EUR 1,234.50", "2.75 €".
/// Exactly two figures after the point and the euro make it no German thousands; a bare "2.75"
/// stays unread.
static ENGLISH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:€|\beur)\s?(\d{1,3}(?:,\d{3})+|\d+)\.(\d{2})|(\d{1,3}(?:,\d{3})+|\d+)\.(\d{2})\s?(?:€|eur\b)")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

fn english_amounts(line: &str) -> Vec<(usize, String, Cents)> {
    ENGLISH
        .captures_iter(line)
        .filter_map(|found| {
            let whole = found.get(0)?;
            let (number, cents) = match (found.get(1), found.get(2)) {
                (Some(number), Some(cents)) => (number, cents),
                _ => (found.get(3)?, found.get(4)?),
            };
            // No figure or point may go on before or after: "1.234.56" and "12.05.2026" are no amounts.
            let touching = |c: char| c.is_ascii_digit() || c == '.' || c == ',';
            if line[..number.start()]
                .chars()
                .next_back()
                .is_some_and(touching)
                || line[cents.end()..].chars().next().is_some_and(touching)
            {
                return None;
            }
            let value = Cents::parse_decimal(&format!(
                "{}.{}",
                number.as_str().replace(',', ""),
                cents.as_str()
            ))?;
            Some((whole.start(), whole.as_str().trim().to_owned(), value))
        })
        .collect()
}

/// The last amount of a line: in a row of label and figures, the figure that counts stands at the right.
pub fn last_amount(line: &str) -> Option<(String, Cents)> {
    amounts(line).pop()
}

/// An amount the model copied with a space inside it ("112 ,98 €", "1. 234,56"), the space left out (#100).
pub fn loose_amount(printed: &str) -> Option<(String, Cents)> {
    let joined: String = SPACED_SIGN.replace_all(printed.trim(), "$1").into_owned();
    if joined == printed.trim() {
        return last_amount(printed);
    }
    last_amount(&joined).map(|(_, cents)| (printed.trim().to_owned(), cents))
}

static SPACED_SIGN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\s*([.,])\s*").unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// The first date of a line as printed and as a date: "20.11.2026", "1.3.26", "5. März 2026".
pub fn first_date(line: &str) -> Option<(String, Date)> {
    // The first match that is a date (#141): "12.34.56" in a phone number came first and hid a date later on the line.
    let numeric = NUMERIC_DATE.captures_iter(line).find_map(|found| {
        // The dotted form in the first three groups, the dashed in the next three (#157).
        let first = if found.get(1).is_some() { 1 } else { 4 };
        let part = |at: usize| found.get(first + at).map(|part| part.as_str());
        let day: i8 = part(0)?.parse().ok()?;
        let month: i8 = part(1)?.parse().ok()?;
        let year_text = part(2)?;
        let year: i16 = match year_text.len() {
            // Two digits are of this century up to 69, of the last from 70 on (#141): "01.04.98" is 1998.
            2 => {
                let short = year_text.parse::<i16>().ok()?;
                if short >= 70 {
                    1900 + short
                } else {
                    2000 + short
                }
            }
            _ => year_text.parse().ok()?,
        };
        Some((
            found.get(0)?.start(),
            found[0].to_owned(),
            Date::new(year, month, day).ok()?,
        ))
    });
    let word = WORD_DATE.captures(line).and_then(|found| {
        let day: i8 = found[1].parse().ok()?;
        let month = month_of_word(&found[2])?;
        let year: i16 = found[3].parse().ok()?;
        Some((
            found.get(0)?.start(),
            found[0].to_owned(),
            Date::new(year, i8::try_from(month + 1).ok()?, day).ok()?,
        ))
    });
    let english = ENGLISH_DATE.captures(line).and_then(|found| {
        let month = [
            "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
        ]
        .iter()
        .position(|start| found[1].to_lowercase().starts_with(start))?;
        let day: i8 = found[2].parse().ok()?;
        let year: i16 = found[3].parse().ok()?;
        Some((
            found.get(0)?.start(),
            found[0].to_owned(),
            Date::new(year, i8::try_from(month + 1).ok()?, day).ok()?,
        ))
    });
    [numeric, word, english]
        .into_iter()
        .flatten()
        .min_by_key(|(at, _, _)| *at)
        .map(|(_, printed, date)| (printed, date))
}

/// The month of a German month's name or its short form ("Mrz", "Sept", "Okt"), 0 for January (#100).
fn month_of_word(word: &str) -> Option<usize> {
    let lower = word.to_lowercase();
    let lower = if lower == "mrz" {
        "mär".to_owned()
    } else {
        lower
    };
    MONTHS
        .iter()
        .position(|name| *name == lower || (lower.chars().count() >= 3 && name.starts_with(&lower)))
}

/// The month a line names, as printed and as year and month: "März 2026", "03/2026", "03.2026", or
/// the month of its first date ("Zeitraum 01.03.2026 - 31.03.2026").
pub fn month_of(line: &str) -> Option<(String, i16, i8)> {
    if let Some(found) = MONTH_YEAR.captures(line) {
        let month = MONTHS
            .iter()
            .position(|name| found[1].to_lowercase() == *name)?;
        let year: i16 = found[2].parse().ok()?;
        return Some((found[0].to_owned(), year, i8::try_from(month + 1).ok()?));
    }
    if let Some((printed, date)) = first_date(line) {
        return Some((printed, date.year(), date.month()));
    }
    NUMERIC_MONTH.captures_iter(line).find_map(|found| {
        let whole = found.get(0)?;
        // "01.03.2026" holds "03.2026": a month right after a digit or a point belongs to a date.
        let before = line[..whole.start()].chars().next_back();
        if before.is_some_and(|c| c.is_ascii_digit() || c == '.') {
            return None;
        }
        let month: i8 = found[1].parse().ok()?;
        let year: i16 = found[2].parse().ok()?;
        (1..=12)
            .contains(&month)
            .then(|| (whole.as_str().to_owned(), year, month))
    })
}

/// The first IBAN of a line whose check sum holds, as printed.
pub fn iban(line: &str) -> Option<String> {
    IBAN.find_iter(line)
        .map(|found| found.as_str().to_owned())
        .find(|candidate| iban_is_valid(candidate))
}

pub fn iban_is_valid(printed: &str) -> bool {
    let compact: String = printed.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.len() < 15 || compact.len() > 34 || !compact.is_ascii() {
        return false;
    }
    let moved = format!("{}{}", &compact[4..], &compact[..4]);
    let mut rest: u32 = 0;
    for c in moved.chars() {
        let digits = match c {
            '0'..='9' => c.to_digit(10).map(|d| vec![d]),
            'A'..='Z' => Some(
                (u32::from(c) - 55)
                    .to_string()
                    .chars()
                    .filter_map(|d| d.to_digit(10))
                    .collect(),
            ),
            _ => None,
        };
        let Some(digits) = digits else { return false };
        for digit in digits {
            rest = (rest * 10 + digit) % 97;
        }
    }
    rest == 1
}

/// The first percentage of a line: "19 %" gives 19.
pub fn percent(line: &str) -> Option<(String, u32)> {
    PERCENT
        .captures(line)
        .and_then(|found| Some((found.get(0)?.as_str().to_owned(), found[1].parse().ok()?)))
}

/// Whether a lowered line holds the label at the start of a word, so "datum" is not found in
/// "geburtsdatum".
pub fn has_label(lower: &str, label: &str) -> bool {
    label_at(lower, label).is_some()
}

/// Where a lowered line holds the label at the start of a word, the first time.
pub fn label_at(lower: &str, label: &str) -> Option<usize> {
    lower.match_indices(label).map(|(at, _)| at).find(|at| {
        lower[..*at]
            .chars()
            .next_back()
            .is_none_or(|before| !before.is_alphanumeric())
    })
}

/// Whether a line is a label followed by a code: "Zahlungsreferenznummer 1ABC2", "Kundennummer: 12345",
/// "USt-IDNr. LU123". Such a line names a number, never who wrote the document (#103).
pub fn labelled_code(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    let Some(code) = words
        .iter()
        .position(|word| word.chars().any(|c| c.is_ascii_digit()))
    else {
        return false;
    };
    (1..=3).contains(&code)
        && words[..code].iter().any(|word| {
            let word = word.trim_end_matches([':', '.', '#']).to_lowercase();
            ["nummer", "nr", "-id", "referenz", "kennung", "number"]
                .iter()
                .any(|end| word.ends_with(end))
                || ["id", "no", "iban", "bic", "nif", "cif"].contains(&word.as_str())
        })
}

/// The line with its label removed and trimmed of separators, for values such as an invoice number.
pub fn after_label<'a>(line: &'a str, label_lower: &str) -> Option<&'a str> {
    let lower = line.to_lowercase();
    let at = lower.find(label_lower)?;
    // Lowering can change byte lengths only outside ASCII, labels are compared on the same text.
    let rest = line.get(at + label_lower.len()..)?;
    Some(rest.trim_start_matches([':', '.', ' ', '#']).trim())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn finds_the_amounts_of_a_line() {
        let found = amounts("Umsatzsteuer 19 % von 1.234,56 = 234,57 EUR");
        assert_eq!(
            found.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(),
            ["1.234,56", "234,57"]
        );
        assert_eq!(
            last_amount("Rechnungsbetrag 1.469,13").map(|(_, c)| c.value()),
            Some(146_913)
        );
        assert_eq!(
            last_amount("Gutschrift -12,50").map(|(_, c)| c.value()),
            Some(-1_250)
        );
        assert_eq!(last_amount("Kundennummer 12345"), None);
        assert_eq!(last_amount("Seite 1 von 2, 2026"), None);
    }

    #[test]
    fn a_rate_is_never_an_amount() {
        assert_eq!(
            last_amount("Krankenversicherung 300,00 7,30 %").map(|(p, _)| p),
            Some("300,00".into())
        );
        assert_eq!(
            last_amount("Rentenversicherung 9,30% 372,00").map(|(p, _)| p),
            Some("372,00".into())
        );
        assert_eq!(last_amount("Beitragssatz 14,60 %"), None);
    }

    #[test]
    fn finds_the_month_a_line_names() {
        assert_eq!(
            month_of("Verdienstabrechnung März 2026"),
            Some(("März 2026".into(), 2026, 3))
        );
        assert_eq!(
            month_of("Abrechnungsmonat 03/2026"),
            Some(("03/2026".into(), 2026, 3))
        );
        assert_eq!(
            month_of("Zeitraum 01.11.2026 - 30.11.2026"),
            Some(("01.11.2026".into(), 2026, 11))
        );
        assert_eq!(
            month_of("Monat 11.2026"),
            Some(("11.2026".into(), 2026, 11))
        );
        assert_eq!(month_of("Monat 13/2026"), None);
        assert_eq!(month_of("Personalnummer 00042"), None);
    }

    #[test]
    fn finds_dates_in_both_ways_of_writing() {
        assert_eq!(
            first_date("Rechnungsdatum 20.11.2026"),
            Some(("20.11.2026".into(), date(2026, 11, 20)))
        );
        assert_eq!(
            first_date("vom 1.3.26"),
            Some(("1.3.26".into(), date(2026, 3, 1)))
        );
        assert_eq!(
            first_date("Dortmund, 5. März 2026"),
            Some(("5. März 2026".into(), date(2026, 3, 5)))
        );
        assert_eq!(first_date("am 31.02.2026"), None, "no such day");
        assert_eq!(first_date("Version 1.2.3"), None);
    }

    #[test]
    fn an_iban_counts_only_with_a_valid_check_sum() {
        assert_eq!(
            iban("IBAN DE89 3704 0044 0532 0130 00 BIC X"),
            Some("DE89 3704 0044 0532 0130 00".into())
        );
        assert_eq!(iban("IBAN DE88 3704 0044 0532 0130 00"), None);
        assert!(iban_is_valid("GB82WEST12345698765432"));
        assert!(!iban_is_valid("DE89"));
    }

    #[test]
    fn a_label_counts_only_at_the_start_of_a_word() {
        assert!(has_label("rechnung vom 03.03.2025", "rechnung vom"));
        assert!(!has_label("geburtsdatum 01.01.1990", "datum"));
        assert!(has_label("datum: 01.01.2026", "datum"));
    }

    #[test]
    fn finds_percent_and_the_rest_after_a_label() {
        assert_eq!(
            percent("Umsatzsteuer 19 % 234,57"),
            Some(("19 %".into(), 19))
        );
        assert_eq!(percent("MwSt. 7%"), Some(("7%".into(), 7)));
        assert_eq!(
            after_label("Rechnungsnummer: R-2026-0042", "rechnungsnummer"),
            Some("R-2026-0042")
        );
    }

    #[test]
    fn what_a_small_model_copies_loosely_is_still_read() {
        // #100: a space inside an amount, a short month's name, a slash after the day.
        assert_eq!(
            loose_amount("112 ,98 €").map(|(_, cents)| cents.value()),
            Some(11_298)
        );
        assert_eq!(
            loose_amount("1. 234,56").map(|(_, cents)| cents.value()),
            Some(123_456)
        );
        assert_eq!(loose_amount("1"), None, "no amount without its cents");
        let day = |line: &str| first_date(line).map(|(_, date)| date.to_string());
        assert_eq!(day("15/ Mrz 2026").as_deref(), Some("2026-03-15"));
        assert_eq!(day("19 Oktober 2026").as_deref(), Some("2026-10-19"));
        assert_eq!(day("3. Sept. 2026").as_deref(), Some("2026-09-03"));
        assert_eq!(day("1 Okt 2026").as_deref(), Some("2026-10-01"));
        assert_eq!(day("Mai 2026"), None, "a month alone is no day");
    }

    #[test]
    fn a_date_later_on_the_line_and_a_year_of_two_digits_are_read() {
        // #141: an invalid first match hid the date, and "98" was 2098.
        assert_eq!(
            first_date("Tel. 12.34.56, Datum 01.04.2026").map(|(_, day)| day),
            Some(jiff::civil::date(2026, 4, 1))
        );
        assert_eq!(
            first_date("Vertrag vom 01.04.98").map(|(_, day)| day),
            Some(jiff::civil::date(1998, 4, 1))
        );
        assert_eq!(
            first_date("Rechnung vom 1.3.26").map(|(_, day)| day),
            Some(jiff::civil::date(2026, 3, 1))
        );
    }

    #[test]
    fn an_amount_in_english_print_needs_the_euro_beside_it() {
        let printed = |line: &str| {
            amounts(line)
                .into_iter()
                .map(|(printed, cents)| (printed, cents.value()))
                .collect::<Vec<_>>()
        };
        assert_eq!(printed("Amount paid €2.75"), [("€2.75".to_owned(), 275)]);
        assert_eq!(
            printed("Total EUR 1,234.50"),
            [("EUR 1,234.50".to_owned(), 123_450)]
        );
        assert_eq!(printed("Total 2.75 €"), [("2.75 €".to_owned(), 275)]);
        assert!(
            printed("Version 2.75").is_empty(),
            "a bare point is no amount"
        );
        assert!(printed("€ 12.05.2026").is_empty(), "a date is no amount");
        assert_eq!(
            printed("Summe € 1.234,56 und 2.75 €"),
            [("1.234,56".to_owned(), 123_456), ("2.75 €".to_owned(), 275)],
            "German print stays as it was, both in their order"
        );
    }

    #[test]
    fn an_amount_glued_to_its_currency_is_read() {
        let found = amounts("1 Online Bestellung 100200300 79,00EUR");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, "79,00");
        assert_eq!(found[0].1.value(), 7_900);
    }

    #[test]
    fn an_english_date_is_read() {
        assert_eq!(
            first_date("Date of issue March 9 2027").map(|(_, day)| day),
            Some(jiff::civil::date(2027, 3, 9))
        );
        assert_eq!(
            first_date("Date paid Jul 1, 2026").map(|(_, day)| day),
            Some(jiff::civil::date(2026, 7, 1))
        );
        assert_eq!(first_date("May the 4th"), None);
    }

    #[test]
    fn a_date_with_dashes_is_read_day_first() {
        // Invented, in the shape of #157.
        assert_eq!(
            first_date("Fecha factura / Rechnungsdatum:  07-04-2027").map(|(_, day)| day),
            Some(jiff::civil::date(2027, 4, 7))
        );
        assert_eq!(
            first_date("Bestellung 2027-04-07"),
            None,
            "a year first is no such date"
        );
    }

    #[test]
    fn a_spanish_tax_number_is_a_labelled_code() {
        // Invented, in the shape of #157.
        assert!(labelled_code("NIF: B12345678"));
    }
}
