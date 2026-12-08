//! The question of each group, with what the owner may answer.

use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    DATE, LINK, PAID_BY, PAIR, Question, Reading, check_of, field_in, first_reason, is_implausible,
    waiting,
};
use crate::checks::{self, BALANCE, DUPLICATE, KIND, SUM, Seen, UNDONE};
use crate::documents::kind_of;
use crate::kinds::Kind;
use crate::money::Cents;

/// The questions of a group, oldest document first.
pub fn questions(conn: &Connection, key: &str) -> rusqlite::Result<Vec<Question>> {
    if key == PAID_BY {
        return crate::paid_by::questions(conn, crate::days::local_today())?
            .iter()
            .map(|asked| paid_by_question(conn, asked))
            .collect();
    }
    if key == PAIR {
        return crate::payments::pair_questions(conn)?
            .iter()
            .map(|asked| pair_question(conn, asked))
            .collect();
    }
    if key == DATE {
        return crate::dates::undated(conn)?
            .into_iter()
            .map(|document| date_question(conn, document, DATE))
            .collect();
    }
    let mut found = Vec::new();
    if key == LINK {
        for document in crate::links::asked(conn)? {
            found.extend(link_question(conn, document)?);
        }
        return Ok(found);
    }
    for document in waiting(conn)? {
        if first_reason(conn, document)?.as_deref() == Some(key) {
            found.push(check_question(conn, document, key)?);
        }
    }
    Ok(found)
}

/// What a question asks and offers, before it is joined to its document.
struct Asking {
    key: String,
    field: Option<String>,
    text: String,
    readings: Vec<Reading>,
}

impl Asking {
    fn of(self, conn: &Connection, document: i64) -> rusqlite::Result<Question> {
        let page = self
            .readings
            .first()
            .and_then(|reading| reading.page)
            .unwrap_or(1);
        Ok(Question {
            document,
            name: name_of(conn, document)?,
            key: self.key,
            field: self.field,
            text: self.text,
            readings: self.readings,
            page,
            pages: page_count(conn, document)?.max(page),
            mail: is_mail(conn, document)?,
        })
    }
}

impl Reading {
    /// An answer that is offered and stands at no place of a page.
    fn offered(reader: &str, printed: String, value: i64) -> Self {
        Self {
            reader: reader.to_owned(),
            printed,
            value: value.to_string(),
            page: None,
            rect: None,
            size: None,
        }
    }
}

fn check_question(conn: &Connection, document: i64, key: &str) -> rusqlite::Result<Question> {
    // A date that cannot be the document's own is asked as a missing one is.
    if is_implausible(key) {
        return date_question(conn, document, key);
    }
    let kind = kind_of(conn, document)?;
    let chosen = checks::chosen_of(conn, document)?;
    let sender = from_whom(&chosen, &["sender", "employer"]);
    let field = field_of(key, kind);
    let readings = match &field {
        Some(field) => readings(conn, document, field)?,
        None => Vec::new(),
    };
    let text = match (check_of(key), &field, readings.first()) {
        (KIND, _, _) => "Welche Art hat das Dokument?".to_owned(),
        (UNDONE, _, _) => {
            "Du hast das Ablegen rückgängig gemacht. Soll es doch abgelegt werden?".to_owned()
        }
        (DUPLICATE, _, _) => format!("Ist das ein eigenes Dokument{sender} und kein Doppel?"),
        (BALANCE, _, _) => balance_text(conn, document)?,
        (SUM, _, _) => sum_text(kind, &chosen, &sender),
        (_, Some(field), Some(first)) => format!(
            "Ist {} der {}{sender}?",
            amount_of(&first.value),
            checks::field_label(field)
        ),
        (_, Some(field), None) => {
            format!("Wie hoch ist der {}{sender}?", checks::field_label(field))
        }
        _ => "Soll das Dokument abgelegt werden?".to_owned(),
    };
    Asking {
        key: key.to_owned(),
        field,
        text,
        readings,
    }
    .of(conn, document)
}

/// The field a question is about: the field of the check, or the decisive value of a sum.
pub(super) fn field_of(key: &str, kind: Kind) -> Option<String> {
    match field_in(key) {
        Some(field) => Some(field.to_owned()),
        None if key == SUM => checks::decisive(kind)
            .last()
            .map(|field| (*field).to_owned()),
        None => None,
    }
}

fn balance_text(conn: &Connection, statement: i64) -> rusqlite::Result<String> {
    Ok(match crate::statements::difference_of(conn, statement)? {
        Some(crate::statements::BalanceCheck {
            opening,
            bookings: sum,
            closing,
            count,
        }) => {
            let reached = opening
                .checked_add(sum)
                .map_or_else(|| "zu viel".to_owned(), |reached| reached.to_string());
            format!(
                "Alter Kontostand {opening} und {count} Buchungen ergeben {reached}, gedruckt ist {closing}. Trotzdem ablegen?"
            )
        }
        None => {
            "Den Aufbau dieses Kontoauszugs kennt das Archiv nicht. Trotzdem ablegen?".to_owned()
        }
    })
}

fn sum_text(kind: Kind, chosen: &BTreeMap<String, Seen>, sender: &str) -> String {
    let get = |field: &str| {
        chosen
            .get(field)
            .map(|seen| amount_of(&seen.value))
            .unwrap_or_else(|| "–".into())
    };
    if kind == Kind::Payslip {
        format!(
            "Stimmt das Netto {}{sender}, obwohl Brutto {} minus Abzüge nicht aufgeht?",
            get("netto"),
            get("brutto")
        )
    } else {
        format!(
            "Stimmen Netto {}, Steuer {} und Brutto {}{sender} so?",
            get("net"),
            get("vat"),
            get("gross")
        )
    }
}

/// Which of the fitting bookings paid the document. None when it is not asked.
pub(super) fn link_question(
    conn: &Connection,
    document: i64,
) -> rusqlite::Result<Option<Question>> {
    let Some(candidates) = crate::links::question(conn, document)? else {
        return Ok(None);
    };
    let sender = from_whom(&checks::chosen_of(conn, document)?, &["sender", "employer"]);
    let readings = candidates
        .iter()
        .map(|(id, day, cents, other)| {
            let other_side = other.as_deref().unwrap_or("ohne Gegenseite");
            Reading::offered("Buchung", offered_line(day, *cents, other_side), *id)
        })
        .collect();
    let text = match crate::links::asked_as(conn, document)? {
        Some(crate::links::Asked::Settlement) => {
            format!("Mit Kreditkarte bezahlt. Gehört das Dokument{sender} zu dieser Abrechnung?")
        }
        Some(crate::links::Asked::MaybeSettlement) => format!(
            "Vielleicht mit Kreditkarte bezahlt. Gehört das Dokument{sender} zu dieser Abrechnung?"
        ),
        Some(crate::links::Asked::Early(days)) => format!(
            "Buchung {days} Tage vor dem Datum. Welche Buchung hat das Dokument{sender} bezahlt?"
        ),
        None => {
            let off = crate::links::difference(conn, document)?
                .map(|cents| format!("Betrag weicht um {} ab. ", Cents::new(cents)))
                .unwrap_or_default();
            format!("{off}Welche Buchung hat das Dokument{sender} bezahlt?")
        }
    };
    Asking {
        key: LINK.to_owned(),
        field: Some("booking".into()),
        text,
        readings,
    }
    .of(conn, document)
    .map(Some)
}

/// Whether a receipt belongs to an invoice of another gross: the receipt is shown, the invoice stands as the one
/// reading.
fn pair_question(conn: &Connection, asked: &crate::payments::Asked) -> rusqlite::Result<Question> {
    let invoice = Reading::offered(
        "Rechnung",
        offered_line(&asked.day, asked.cents, &name_of(conn, asked.invoice)?),
        asked.invoice,
    );
    Asking {
        key: PAIR.to_owned(),
        field: Some("invoice".into()),
        text: "Gehört dieser Beleg zu dieser Rechnung?".to_owned(),
        readings: vec![invoice],
    }
    .of(conn, asked.receipt)
}

/// The date of a filed document that has none, or of a waiting one whose date cannot be its own. The dates offered
/// stand as its readings, the likeliest first: the dates near a date word of its text, each with its line, and the
/// day its mail came.
pub(super) fn date_question(
    conn: &Connection,
    document: i64,
    key: &str,
) -> rusqlite::Result<Question> {
    let sender = from_whom(&checks::chosen_of(conn, document)?, &["sender"]);
    let mut readings = Vec::new();
    for candidate in crate::dates::candidates(conn, document)? {
        let line = candidate.line.as_ref();
        let page = line.map(|line| line.page);
        readings.push(Reading {
            reader: candidate.source.into(),
            printed: candidate.printed(),
            value: candidate.day.to_string(),
            page,
            rect: line.map(|line| [line.left, line.bottom, line.right, line.top]),
            size: match page {
                Some(page) => page_size(conn, document, page)?,
                None => None,
            },
        });
    }
    Asking {
        key: key.to_owned(),
        field: Some(
            crate::dates::field_of(kind_of(conn, document)?)
                .unwrap_or("invoice_date")
                .to_owned(),
        ),
        text: format!("Welches Datum hat das Dokument{sender}?"),
        readings,
    }
    .of(conn, document)
}

/// Whether another person paid an overdue invoice: the person's name stands as the reader of each transfer, the
/// ticked ones first, and the window opens the dialog of Dokumente with them.
fn paid_by_question(
    conn: &Connection,
    asked: &crate::paid_by::Asked,
) -> rusqlite::Result<Question> {
    let readings = asked
        .transfers
        .iter()
        .map(|transfer| {
            Reading::offered(
                &asked.name,
                offered_line(&transfer.day, transfer.free, &transfer.purpose),
                transfer.booking,
            )
        })
        .collect();
    Asking {
        key: PAID_BY.to_owned(),
        field: Some("transfer".into()),
        text: format!("Hat {} diese Rechnung bezahlt?", asked.name),
        readings,
    }
    .of(conn, asked.document)
}

/// " von „…“" with the first of the fields the document has, else nothing.
fn from_whom(chosen: &BTreeMap<String, Seen>, fields: &[&str]) -> String {
    fields
        .iter()
        .find_map(|field| chosen.get(*field))
        .map(|seen| format!(" von „{}“", seen.printed))
        .unwrap_or_default()
}

/// A booking, an invoice or a transfer as one line to choose: its day, its amount and what names it.
fn offered_line(iso_day: &str, cents: i64, named: &str) -> String {
    let day = iso_day.parse::<Date>().map_or_else(
        |_| iso_day.to_owned(),
        |day| day.strftime("%d.%m.%Y").to_string(),
    );
    format!("{day} · {} · {named}", Cents::new(cents))
}

fn amount_of(value: &str) -> String {
    value
        .parse::<i64>()
        .map_or_else(|_| value.to_owned(), |cents| Cents::new(cents).to_string())
}

/// One reading per distinct value, of the first reader that gave it.
pub(super) fn readings(
    conn: &Connection,
    document: i64,
    field: &str,
) -> rusqlite::Result<Vec<Reading>> {
    let rows: Vec<Reading> = conn
        .prepare(
            "SELECT reader, printed, value, page, left, bottom, right, top FROM field_values
             WHERE document_id = ?1 AND field = ?2 ORDER BY id",
        )?
        .query_map(params![document, field], |row| {
            let rect = match (
                row.get::<_, Option<f64>>(4)?,
                row.get::<_, Option<f64>>(5)?,
                row.get::<_, Option<f64>>(6)?,
                row.get::<_, Option<f64>>(7)?,
            ) {
                (Some(left), Some(bottom), Some(right), Some(top)) => {
                    Some([left, bottom, right, top])
                }
                _ => None,
            };
            Ok(Reading {
                reader: reader_label(&row.get::<_, String>(0)?),
                printed: row.get(1)?,
                value: row.get(2)?,
                page: row.get(3)?,
                rect,
                size: None,
            })
        })?
        .collect::<rusqlite::Result<Vec<Reading>>>()?
        .into_iter()
        .map(|reading| {
            let size = match reading.page {
                Some(page) => page_size(conn, document, page)?,
                None => None,
            };
            Ok(Reading { size, ..reading })
        })
        .collect::<rusqlite::Result<_>>()?;
    let mut distinct: Vec<Reading> = Vec::new();
    for reading in rows {
        if !distinct.iter().any(|have| have.value == reading.value) {
            distinct.push(reading);
        }
    }
    Ok(distinct)
}

fn reader_label(reader: &str) -> String {
    match reader.split_once(':').map_or(reader, |(family, _)| family) {
        "owner" => "du".into(),
        "e-invoice" => "E-Rechnung".into(),
        "code" => "Code".into(),
        "model" => "Modell".into(),
        "image" => "Bild".into(),
        other => other.into(),
    }
}

fn page_size(conn: &Connection, document: i64, page: u32) -> rusqlite::Result<Option<(f64, f64)>> {
    conn.query_row(
        "SELECT width, height FROM pages WHERE document_id = ?1 AND number = ?2",
        params![document, page],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
}

fn name_of(conn: &Connection, document: i64) -> rusqlite::Result<String> {
    conn.query_row(
        "SELECT coalesce(name, original_name) FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )
}

fn is_mail(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT file_type = 'mail' FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )
}

/// At least one.
fn page_count(conn: &Connection, document: i64) -> rusqlite::Result<u32> {
    let pages: Option<i64> = conn.query_row(
        "SELECT coalesce(pages, (SELECT max(number) FROM pages WHERE document_id = ?1)) FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )?;
    Ok(pages
        .and_then(|pages| u32::try_from(pages).ok())
        .unwrap_or(1)
        .max(1))
}
