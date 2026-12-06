//! What proves a gross that two readers did not agree on: a line of the document, or the code's own sum.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension};

use super::sums::invoice_sum;
use super::{AGREE, Judged, SOURCE, Seen, cents};
use crate::money::Cents;

/// Two lines less than this many PDF points apart are one line.
const SAME_LINE_POINTS: f64 = 0.5;

/// The labels of a gross no other figure of an invoice carries.
const STRONG_GROSS: &[&str] = &[
    "rechnungsbetrag",
    "zahlbetrag",
    "gesamtbetrag",
    "gesamtsumme",
    "bruttobetrag",
    "endbetrag",
    "zu zahlender betrag",
];

/// The labels of a gross as a text layer prints them that sets every letter apart, without their spaces.
const SQUEEZED_GROSS: &[&str] = &[
    "rechnungsbetrag",
    "zahlbetrag",
    "gesamtbetrag",
    "gesamtsumme",
    "gesamtpreis",
    "bruttobetrag",
    "endbetrag",
    "zuzahlenderbetrag",
    "summe",
    "gesamt",
    "total",
];

/// The words that make such a line the line of the net or of a part.
const SQUEEZED_NET: &[&str] = &["netto", "ohne", "exkl", "excl", "zwischen"];

/// Figures set apart are told only for an amount of a euro or more: "000" stands in every "10 00".
const MIN_CENTS_SET_APART: i64 = 100;

impl Judged<'_> {
    /// The gross of an invoice or a receipt that no second reader confirmed is confirmed by the document itself
    /// where it can be. Two readings that differ still hold the document.
    pub(super) fn second_the_gross(&mut self) -> rusqlite::Result<()> {
        let gross = self.values.get("gross");
        let only_code = gross
            .is_some_and(|seen| seen.iter().all(|one| one.family == "code") && !seen.is_empty());
        let without_code = gross.is_some_and(|seen| {
            seen.first().is_some_and(|first| {
                seen.iter()
                    .all(|one| matches!(one.family, "model" | "image") && one.value == first.value)
            })
        });
        if only_code && let Some(proof) = self.proof_of_the_codes_gross()? {
            self.second(&[AGREE], &["gross"], proof);
        }
        if without_code
            && let Some(gross) = cents(&self.chosen, "gross")
            && gross_at_a_total(self.conn, self.document, gross)?
        {
            self.second(
                &[AGREE, SOURCE],
                &["gross"],
                "Er steht im Text in einer Zeile des Bruttobetrags.",
            );
        }
        Ok(())
    }

    /// Why a gross only the code read needs no second reader, the first proof that holds. The small model of a
    /// small computer often finds no gross at all.
    fn proof_of_the_codes_gross(&self) -> rusqlite::Result<Option<&'static str>> {
        Ok(if gross_by_strong_label(self.conn, self.document)? {
            Some("Er steht in einer Zeile, die nur ein Bruttobetrag so nennt.")
        } else if code_sum_adds_up(&self.values) {
            Some(
                "Netto und Steuer, die der Code in eigenen Zeilen las, ergeben ihn zum Steuersatz.",
            )
        } else if gross_stands_twice(self.conn, self.document)? {
            Some("Er steht ein zweites Mal im Text, in einer Zeile des Bruttobetrags.")
        } else {
            None
        })
    }
}

/// Whether the code read a document's gross from a line a strong label names.
fn gross_by_strong_label(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
    let line: Option<String> = conn
        .query_row(
            "SELECT l.text FROM field_values v JOIN page_lines l ON l.document_id = v.document_id AND l.page = v.page
             WHERE v.document_id = ?1 AND v.field = 'gross' AND v.reader LIKE 'code:%' AND abs(l.top - v.top) < 0.5 LIMIT 1",
            [document],
            |row| row.get(0),
        )
        .optional()?;
    Ok(line.is_some_and(|text| {
        let lower = text.to_lowercase();
        STRONG_GROSS
            .iter()
            .any(|label| crate::readers::parse::has_label(&lower, label))
    }))
}

/// Whether a line names the gross and prints this amount.
fn prints_as_gross(text: &str, gross: Cents) -> bool {
    crate::readers::invoice::names_gross(text)
        && crate::readers::parse::amounts(text)
            .iter()
            .any(|(_, cents)| *cents == gross)
}

/// The gross as the code read it, with its place.
struct CodeGross {
    value: String,
    page: Option<i64>,
    top: Option<f64>,
}

/// Whether the gross only the code read stands a second time in the text: another line that names the gross by a
/// label prints the same amount ("Summe 2,00 € EUR" below PayPal's sentence).
fn gross_stands_twice(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
    let read: Option<CodeGross> = conn
        .query_row(
            "SELECT value, page, top FROM field_values WHERE document_id = ?1 AND field = 'gross' AND reader LIKE 'code:%' LIMIT 1",
            [document],
            |row| {
                Ok(CodeGross {
                    value: row.get(0)?,
                    page: row.get(1)?,
                    top: row.get(2)?,
                })
            },
        )
        .optional()?;
    let Some(read) = read else {
        return Ok(false);
    };
    let Ok(gross) = read.value.parse::<i64>().map(Cents::new) else {
        return Ok(false);
    };
    let lines = crate::readers::lines_of(conn, document)?;
    Ok(lines.iter().any(|line| {
        let own = read.page == Some(i64::from(line.page))
            && read
                .top
                .is_some_and(|top| (top - line.top).abs() < SAME_LINE_POINTS);
        !own && prints_as_gross(&line.text, gross)
    }))
}

/// Whether a line whose amounts cannot be read as printed names the gross and prints these figures: a text layer
/// that sets "S u m m e  i n kl .  USt  278 50  €". The figures must stand alone, so the "278 50" of "1 278 50" is
/// none.
fn squeezed_total(text: &str, figures: &str) -> bool {
    if !crate::readers::parse::amounts(text).is_empty() {
        return false;
    }
    let squeezed: String = text
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if SQUEEZED_NET.iter().any(|word| squeezed.contains(word))
        || !SQUEEZED_GROSS.iter().any(|label| squeezed.contains(label))
    {
        return false;
    }
    let part_of_a_number = |c: char| c.is_ascii_digit() || c == ',' || c == '.';
    squeezed.match_indices(figures).any(|(at, _)| {
        !squeezed[..at]
            .chars()
            .next_back()
            .is_some_and(part_of_a_number)
            && !squeezed[at + figures.len()..]
                .chars()
                .next()
                .is_some_and(part_of_a_number)
    })
}

/// Whether the gross stands in the text of the document as an amount at a total word. Then a gross only the model
/// or the page image read needs no second reader, the line is it.
fn gross_at_a_total(conn: &Connection, document: i64, gross: Cents) -> rusqlite::Result<bool> {
    let texts = crate::documents::lines_of(conn, document)?;
    if texts.iter().any(|text| prints_as_gross(text, gross)) {
        return Ok(true);
    }
    if gross.value() < MIN_CENTS_SET_APART {
        return Ok(false);
    }
    let figures = format!("{}{:02}", gross.value() / 100, gross.value() % 100);
    Ok(texts.iter().any(|text| squeezed_total(text, &figures)))
}

/// What the code read on a line of its own.
struct ByCode<'a>(&'a BTreeMap<String, Vec<Seen>>);

impl ByCode<'_> {
    fn seen(&self, field: &str) -> Option<&Seen> {
        self.0.get(field).and_then(|seen| {
            seen.iter()
                .find(|one| one.family == "code" && one.on_a_line)
        })
    }

    fn cents(&self, field: &str) -> Option<Cents> {
        self.seen(field)
            .and_then(|seen| seen.value.parse().ok())
            .map(Cents::new)
    }

    fn rate(&self) -> Option<u32> {
        self.seen("vat_rate")
            .and_then(|seen| seen.value.parse::<u32>().ok())
    }
}

/// Whether another reader took the code's tax for the gross and the code's own tax and rate prove its gross:
/// every other gross is the code's tax, the tax is contained in the code's gross at the rate to the cent, and with
/// the code's net, net and tax make the gross. Only that mistake is overruled. Any other reading that differs
/// still holds the document.
pub(super) fn code_proves_gross(values: &BTreeMap<String, Vec<Seen>>) -> bool {
    let code = ByCode(values);
    let (Some(gross), Some(vat), Some(rate)) =
        (code.cents("gross"), code.cents("vat"), code.rate())
    else {
        return false;
    };
    let others: Vec<&Seen> = values
        .get("gross")
        .map(|seen| {
            seen.iter()
                .filter(|one| one.value != gross.value().to_string())
                .collect()
        })
        .unwrap_or_default();
    vat != Cents::ZERO
        && !others.is_empty()
        && others
            .iter()
            .all(|one| one.value == vat.value().to_string())
        && invoice_sum(None, Some(vat), gross, Some(rate)).passed
        && code
            .cents("net")
            .is_none_or(|net| net.checked_add(vat) == Some(gross))
}

/// Whether the code's own net and tax, each from its line, make the code's gross and the tax fits the code's rate:
/// three lines that agree prove the gross as a payslip's sum does.
fn code_sum_adds_up(values: &BTreeMap<String, Vec<Seen>>) -> bool {
    let code = ByCode(values);
    let (Some(gross), Some(net), Some(vat), Some(rate)) = (
        code.cents("gross"),
        code.cents("net"),
        code.cents("vat"),
        code.rate(),
    ) else {
        return false;
    };
    vat != Cents::ZERO
        && net != gross
        && invoice_sum(Some(net), Some(vat), gross, Some(rate)).passed
}
