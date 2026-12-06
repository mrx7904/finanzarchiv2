//! The code reader of papers without money: a payroll paper, a delivery note, a notice and a
//! contract get the date they were written, who wrote them and what they are, so they are named
//! like an invoice.

use std::sync::LazyLock;

use regex::Regex;

use super::parse::first_date;
use super::{Input, Line, Normalized, Reader, Value};
use crate::kinds::Kind;

/// Labels of the date a paper was written, the stronger first. "Datum" only at the start of a word,
/// so a "Geburtsdatum" is never its date.
const DATE: &[&str] = &[
    "ausstellungsdatum",
    "ausgestellt am",
    "erstellt am",
    "bescheiddatum",
    "datum",
];

const SV_NOTICE: &str = "SV-Meldung";
/// A date after the town of a letter ends its line, but for this many characters such as a point.
const AFTER_A_LETTER_DATE: usize = 2;

/// What a paper is, by a word of its text, the stronger first. The title is part of its name.
const TITLES: &[(Kind, &str, &str)] = &[
    (
        Kind::Payroll,
        "lohnsteuerbescheinigung",
        "Lohnsteuerbescheinigung",
    ),
    (
        Kind::Payroll,
        "meldebescheinigung zur sozialversicherung",
        SV_NOTICE,
    ),
    (Kind::Payroll, "sozialversicherungsnachweis", "SV-Nachweis"),
    (Kind::Delivery, "lieferschein", "Lieferschein"),
    (Kind::Delivery, "bestellbestätigung", "Bestellbestätigung"),
    (Kind::Delivery, "auftragsbestätigung", "Auftragsbestätigung"),
    (Kind::Delivery, "versandbestätigung", "Versandbestätigung"),
    (Kind::Delivery, "lieferbestätigung", "Lieferbestätigung"),
    (Kind::Notice, "steuerbescheid", "Steuerbescheid"),
    (Kind::Notice, "bescheid", "Bescheid"),
    (Kind::Contract, "versicherungsschein", "Versicherungsschein"),
    (Kind::Contract, "kostenerstattung", "Kostenerstattung"),
    (Kind::Contract, "satzungsleistung", "Satzungsleistung"),
    (
        Kind::Contract,
        "kündigungsbestätigung",
        "Kündigungsbestätigung",
    ),
    (Kind::Contract, "kündigung", "Kündigung"),
    (Kind::Contract, "vertrag", "Vertrag"),
];

/// The date of a letter after its town: "Beispielstadt, 14.03.2025", "Beispielstadt, den 1. März 2025".
static LETTER_DATE: LazyLock<Regex> =
    LazyLock::new(|| crate::fixed::pattern(r"^\s*\p{L}[\p{L} .\-/]{1,40},\s*(?:den\s+)?(.+?)\s*$"));

/// A period from one date to another: "01.10.2023 - 31.12.2023", "vom 01.01.2024 bis 31.12.2024".
static PERIOD: LazyLock<Regex> = LazyLock::new(|| {
    crate::fixed::pattern(r"\d{1,2}\.\d{1,2}\.\d{4}\s*(?:-|–|bis)\s*(\d{1,2}\.\d{1,2}\.\d{4})")
});

pub struct PaperCode;

impl Reader for PaperCode {
    fn name(&self) -> String {
        format!("code:{}", super::READERS_VERSION)
    }

    fn read(&self, input: &Input) -> Vec<Value> {
        [date(&input.lines), sender(input), title(input)]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// The date a paper was written: after its label, else after the town of a letter, else a date
/// that stands alone on its line, else the end of the period it certifies. Page 1 only, never a
/// date of birth.
fn date(lines: &[Line]) -> Option<Value> {
    let first: Vec<Line> = lines
        .iter()
        .filter(|line| line.page == 1 && !of_birth(&line.text))
        .cloned()
        .collect();
    let on = |line: &Line, text: &str| {
        first_date(text)
            .map(|(printed, date)| Value::on("date", printed, Normalized::Date(date), line))
    };
    super::invoice::date_on(&first, DATE, "date")
        .or_else(|| {
            first.iter().find_map(|line| {
                let found = LETTER_DATE.captures(&line.text)?;
                let rest = found.get(1)?.as_str();
                (first_date(rest)?.0.len() + AFTER_A_LETTER_DATE >= rest.len())
                    .then(|| on(line, rest))
                    .flatten()
            })
        })
        .or_else(|| {
            first.iter().find_map(|line| {
                let text = line.text.trim_matches(|c: char| !c.is_alphanumeric());
                let (printed, _) = first_date(text)?;
                (printed.len() == text.len())
                    .then(|| on(line, text))
                    .flatten()
            })
        })
        .or_else(|| {
            first.iter().find_map(|line| {
                let found = PERIOD.captures(&line.text)?;
                on(line, found.get(1)?.as_str())
            })
        })
}

/// Who wrote a paper: a name the archive knows on page 1 outside the recipient's address, the
/// employer of the payslips first (`Input::known`), else a head line with a legal form.
fn sender(input: &Input) -> Option<Value> {
    let recipient = super::recipient_lines(&input.lines, &input.own);
    let first: Vec<&Line> = input
        .lines
        .iter()
        .enumerate()
        .filter(|(at, line)| line.page == 1 && !recipient.contains(at))
        .map(|(_, line)| line)
        .collect();
    let known = input.known.iter().find_map(|name| {
        first
            .iter()
            .find(|line| super::names_in(&line.text, name))
            .map(|line| (name.clone(), *line))
    });
    known
        .or_else(|| super::mail_sender(&input.lines))
        .or_else(|| {
            super::head_line(&input.lines, &[], &input.own)
                .map(|line| (super::name::clean(&line.text), line))
                .filter(|(name, _)| super::name::has_legal_form(name))
        })
        .map(|(name, line)| Value::text_on("sender", name, line))
}

/// What a paper is, as its kind names it by a word of its text.
fn title(input: &Input) -> Option<Value> {
    let page: Vec<&Line> = input.lines.iter().filter(|line| line.page == 1).collect();
    let lower: Vec<String> = page.iter().map(|line| line.text.to_lowercase()).collect();
    let social = page
        .iter()
        .any(|line| crate::kinds::SOCIAL_NUMBER.is_match(&line.text.to_lowercase()));
    TITLES
        .iter()
        .filter(|(kind, _, _)| *kind == input.kind)
        .find_map(|(_, word, title)| {
            let at = lower.iter().position(|text| text.contains(word))?;
            Some(Value::on(
                "title",
                *title,
                Normalized::Text((*title).to_owned()),
                page[at],
            ))
        })
        .or_else(|| {
            (input.kind == Kind::Payroll && social).then(|| {
                Value::on(
                    "title",
                    SV_NOTICE,
                    Normalized::Text(SV_NOTICE.to_owned()),
                    page[0],
                )
            })
        })
}

/// Whether a line speaks of a birth: its date is never the paper's.
fn of_birth(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("geb.") || lower.contains("geboren") || lower.contains("geburt")
}

#[cfg(test)]
mod tests;
