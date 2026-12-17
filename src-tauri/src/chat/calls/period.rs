//! The parameters of a period as the model writes them: a day, a quarter, a first or a last month in any usual German
//! way, and the flag for every year.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use super::{MONTHS, YEARS, number};
use crate::chat::lookups::span::{QUARTERS, not_a_month, not_a_quarter};
use crate::chat::lookups::{Step, When};
use crate::fixed;
use crate::search::quick::fold;

/// The letters of a month's name that name it: "Jan", "Sept".
const MIN_LETTERS_OF_A_MONTH: usize = 3;

/// "2026-03", "2026-3", also a day of it.
static YEAR_FIRST: LazyLock<Regex> =
    LazyLock::new(|| fixed::pattern(r"^(\d{4})-(\d{1,2})(?:-\d{1,2})?$"));
/// "03.2026", "3/2026", also a day of it.
static MONTH_FIRST: LazyLock<Regex> =
    LazyLock::new(|| fixed::pattern(r"^(?:\d{1,2}\.)?(\d{1,2})[./](\d{4})$"));
/// "März 2026", "Maerz", "Sept. 2026".
static BY_NAME: LazyLock<Regex> = LazyLock::new(|| fixed::pattern(r"^(\p{L}+)\.?(?:\s+(\d{4}))?$"));

pub(super) fn quarter(arguments: &Map<String, Value>, name: &str) -> Result<Option<u8>, String> {
    let Some(quarter) = number(arguments, name)? else {
        return Ok(None);
    };
    u8::try_from(quarter)
        .ok()
        .filter(|quarter| QUARTERS.contains(quarter))
        .map(Some)
        .ok_or_else(|| not_a_quarter(quarter, name))
}

/// Reads the parameter of a period into the step.
pub(super) fn read(
    step: &mut Step,
    when: When,
    arguments: &Map<String, Value>,
) -> Result<(), String> {
    match when {
        When::Day => step.day = day(arguments, "day")?,
        When::Quarter => step.quarter = quarter(arguments, "quarter")?,
        When::From => step.from = month_text(arguments, "from")?,
        When::To => step.to = month_text(arguments, "to")?,
        When::All => step.all = flag(arguments, "all"),
    }
    Ok(())
}

/// The name of a parameter of a period and its schema, described in German.
pub(super) fn described(when: When) -> (&'static str, Value) {
    match when {
        When::Day => (
            "day",
            json!({ "type": "integer", "description": "Der Tag im Monat, 1 bis 31" }),
        ),
        When::Quarter => (
            "quarter",
            json!({ "type": "integer", "description": "Quartal 1 bis 4 im Jahr, geht month vor" }),
        ),
        When::From => (
            "from",
            json!({ "type": "string", "description": "Erster Monat des Zeitraums, etwa 2026-03. Ohne to bis heute. from und to gehen year, quarter und month vor" }),
        ),
        When::To => (
            "to",
            json!({ "type": "string", "description": "Letzter Monat des Zeitraums" }),
        ),
        When::All => (
            "all",
            json!({ "type": "boolean", "description": "true für alle Jahre des Archivs, geht allem anderen vor" }),
        ),
    }
}

/// The days a month can have.
const DAYS: std::ops::RangeInclusive<i64> = 1..=31;

/// A day of a month, 1 to 31. Whether the month has it is the lookup's to say.
fn day(arguments: &Map<String, Value>, name: &str) -> Result<Option<i8>, String> {
    let Some(day) = number(arguments, name)? else {
        return Ok(None);
    };
    i8::try_from(day)
        .ok()
        .filter(|_| DAYS.contains(&day))
        .map(Some)
        .ok_or_else(|| format!("{day} ist kein Tag. Gib {name} als Zahl von 1 bis 31 an."))
}

/// A first or a last month, kept as `YYYY-MM`, as `MM` without its year, or as `YYYY` for a whole year.
fn month_text(arguments: &Map<String, Value>, name: &str) -> Result<Option<String>, String> {
    let written = match arguments.get(name) {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(text)) if text.trim().is_empty() => return Ok(None),
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(Value::Number(number)) => number.to_string(),
        Some(_) => String::new(),
    };
    read_month(&written)
        .map(Some)
        .ok_or_else(|| not_a_month(&written, name))
}

fn read_month(text: &str) -> Option<String> {
    if let Some(found) = YEAR_FIRST.captures(text) {
        return of_year_and_month(&found[1], &found[2]);
    }
    if let Some(found) = MONTH_FIRST.captures(text) {
        return of_year_and_month(&found[2], &found[1]);
    }
    if let Ok(number) = text.parse::<i64>() {
        return if YEARS.contains(&number) {
            Some(format!("{number:04}"))
        } else {
            MONTHS.contains(&number).then(|| format!("{number:02}"))
        };
    }
    let found = BY_NAME.captures(text)?;
    let month = month_named(&found[1])?;
    Some(match found.get(2) {
        Some(year) => format!("{}-{month:02}", year.as_str()),
        None => format!("{month:02}"),
    })
}

fn of_year_and_month(year: &str, month: &str) -> Option<String> {
    let (year, month) = (year.parse::<i64>().ok()?, month.parse::<i64>().ok()?);
    (YEARS.contains(&year) && MONTHS.contains(&month)).then(|| format!("{year:04}-{month:02}"))
}

/// The number of the month a German name or its start names, "März", "Maerz" and "Mär" alike.
fn month_named(word: &str) -> Option<usize> {
    let word = fold(word).replace("ae", "a");
    if word.chars().count() < MIN_LETTERS_OF_A_MONTH {
        return None;
    }
    crate::recurring::MONTHS
        .iter()
        .position(|name| fold(name).starts_with(&word))
        .map(|at| at + 1)
}

/// A yes: true, "true", "ja" or 1.
fn flag(arguments: &Map<String, Value>, name: &str) -> bool {
    match arguments.get(name) {
        Some(Value::Bool(yes)) => *yes,
        Some(Value::Number(number)) => number.as_i64() == Some(1),
        Some(Value::String(text)) => {
            matches!(text.trim().to_lowercase().as_str(), "true" | "ja" | "1")
        }
        _ => false,
    }
}
