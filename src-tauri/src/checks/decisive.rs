//! The checks of a decisive value: it is there, it stands in the document, and two readers agree on it. And the
//! check of the date.

use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::Connection;

use super::{AGREE, Outcome, PLAUSIBLE, PRESENT, SOURCE, Seen, field_label, reader_label};

pub(super) fn decisive_checks(field: &'static str, seen: Option<&Vec<Seen>>) -> Vec<Outcome> {
    let name = field_label(field);
    let seen = seen.map_or(&[][..], Vec::as_slice);
    let Some(first) = seen.first() else {
        return vec![Outcome::of(
            PRESENT,
            Some(field),
            false,
            format!("Der {name} fehlt, kein Leser hat ihn gefunden."),
        )];
    };
    vec![
        Outcome::of(
            PRESENT,
            Some(field),
            true,
            format!("Der {name} ist {}.", first.printed),
        ),
        source(field, first),
        agreement(field, first, seen),
    ]
}

fn source(field: &'static str, first: &Seen) -> Outcome {
    let name = field_label(field);
    if first.on_a_line {
        Outcome::of(
            SOURCE,
            Some(field),
            true,
            format!("Der {name} steht so im Dokument."),
        )
    } else {
        Outcome::of(
            SOURCE,
            Some(field),
            false,
            format!("Der {name} wurde nur aus dem Bild der Seite gelesen."),
        )
    }
}

/// Two independent readers agree on the value that counts. The owner's value stands above every reading: the
/// readings beside it do not count.
fn agreement(field: &'static str, first: &Seen, seen: &[Seen]) -> Outcome {
    let name = field_label(field);
    let by_owner = first.family == "owner";
    let differing = seen
        .iter()
        .find(|other| other.value != first.value)
        .filter(|_| !by_owner);
    let mut agreeing: Vec<&str> = seen
        .iter()
        .filter(|other| other.value == first.value)
        .map(|other| other.family)
        .collect();
    agreeing.dedup();
    match differing {
        Some(other) => Outcome::of(
            AGREE,
            Some(field),
            false,
            format!(
                "Beim {name} liest {} {}, {} aber {}.",
                reader_label(first.family),
                first.printed,
                reader_label(other.family),
                other.printed
            ),
        ),
        None if by_owner => Outcome::of(
            AGREE,
            Some(field),
            true,
            format!("Den {name} hast du bestätigt."),
        ),
        None if agreeing.len() >= 2 => Outcome::of(
            AGREE,
            Some(field),
            true,
            format!(
                "Den {name} lesen {} und {} gleich.",
                reader_label(agreeing[0]),
                reader_label(agreeing[1])
            ),
        ),
        None => Outcome::of(
            AGREE,
            Some(field),
            false,
            format!(
                "Den {name} hat nur {} gelesen, ein zweiter Leser fehlt.",
                reader_label(first.family)
            ),
        ),
    }
}

/// Whether the date that counts can be the document's own for the day it arrived (`dates::plausible`). The owner's
/// date stands above it, a document without a date is asked for it once it is filed, and without a day of arrival
/// nothing can be said.
pub(super) fn date_check(
    conn: &Connection,
    document: i64,
    chosen: &BTreeMap<String, Seen>,
) -> rusqlite::Result<Option<Outcome>> {
    const FIELD: &str = "invoice_date";
    let Some(seen) = chosen.get(FIELD) else {
        return Ok(None);
    };
    if seen.family == "owner" {
        return Ok(Some(Outcome::of(
            PLAUSIBLE,
            Some(FIELD),
            true,
            "Das Datum hast du bestätigt.".into(),
        )));
    }
    let (Ok(date), Some(arrived)) = (
        seen.value.parse::<Date>(),
        crate::dates::mail_day(conn, document)?,
    ) else {
        return Ok(None);
    };
    let print = |day: Date| day.strftime("%d.%m.%Y").to_string();
    let passed = crate::dates::plausible(date, arrived);
    let fits = if passed { "passt" } else { "passt nicht" };
    Ok(Some(Outcome::of(
        PLAUSIBLE,
        Some(FIELD),
        passed,
        format!(
            "Das Datum {} {fits} zum Eingang am {}.",
            print(date),
            print(arrived)
        ),
    )))
}

/// The signs and the words of a currency, by which a line names money without an amount the readers know.
const CURRENCY_SIGNS: &[char] = &['€', '$', '£'];
const CURRENCY_WORDS: &[&str] = &[
    "eur", "euro", "usd", "chf", "gbp", "czk", "kč", "pln", "zł", "sek", "dkk", "nok",
];

/// Whether the text of a mail prints no amount at all: no amount a reader knows, no sign and no word of a
/// currency. Such a mail tells of an invoice or of a parcel and is none to wait for a gross. Only the text of a
/// mail counts, never a PDF: its amount may stand in a picture.
pub(super) fn mail_without_amount(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
    let mail: bool = conn.query_row(
        "SELECT file_type = 'mail' FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )?;
    if !mail {
        return Ok(false);
    }
    let texts = crate::documents::lines_of(conn, document)?;
    Ok(!texts.is_empty()
        && !texts.iter().any(|text| {
            let lower = text.to_lowercase();
            !crate::readers::parse::amounts(text).is_empty()
                || lower.contains(CURRENCY_SIGNS)
                || lower
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| CURRENCY_WORDS.contains(&word))
        }))
}
