//! The checks that decide what is filed by itself (FA-21, #16). Each check has a stable id, its
//! result is a row of `field_checks`, and a document that passes all of them is filed with a row of
//! `decisions`: the rule, the values it saw and how to undo it (knowledge/decision-checks.md).

use std::collections::BTreeMap;

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use crate::kinds::Kind;
use crate::money::Cents;

/// The rule that files a document whose checks all passed.
pub const RULE_CHECKED: &str = "file.checks-passed:1";
/// The rule that filed a statement without checks in stage 2, the owner's choice of 2026-11-25.
/// Since #20 a statement passes `check:balance` instead, and these decisions are superseded.
pub const RULE_STATEMENT: &str = "file.statement:1";

/// The rule that files a document after the owner answered for what a check could not see (#17).
pub const RULE_OWNER: &str = "file.owner-answered:1";

/// The field under which the owner accepts a check that failed, `accept:check:sum` for example.
pub const ACCEPT: &str = "accept:";

/// Whether the owner accepted the failed check (a value of the owner under `accept:<check>`).
fn accepted(values: &BTreeMap<String, Vec<Seen>>, check: &str) -> bool {
    values.get(&format!("{ACCEPT}{check}")).is_some_and(|seen| {
        seen.iter()
            .any(|seen| seen.family == "owner" && seen.value == "1")
    })
}

/// The ids of the checks. Every result of #16 is stored under one of them, the field beside it.
pub const KIND: &str = "check:kind";
pub const PRESENT: &str = "check:present";
pub const SOURCE: &str = "check:source";
pub const AGREE: &str = "check:agree";
pub const SUM: &str = "check:sum";
pub const DUPLICATE: &str = "check:duplicate";
pub const UNDONE: &str = "check:undone";
pub const BALANCE: &str = "check:balance";
/// The date of an invoice or a receipt can be its own for the day the document arrived (#169).
pub const PLAUSIBLE: &str = "check:date";

/// Readers in the order their value counts: the owner, the sender's own data, code, the text
/// model, the image.
const FAMILIES: [&str; 5] = ["owner", "e-invoice", "code", "model", "image"];

/// One value a reader stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub family: &'static str,
    pub printed: String,
    pub value: String,
    pub on_a_line: bool,
}

/// One result of a check, with the German sentence the owner reads under "Warum?".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub check: &'static str,
    pub field: Option<&'static str>,
    pub passed: bool,
    pub detail: String,
}

impl Outcome {
    fn of(check: &'static str, field: Option<&'static str>, passed: bool, detail: String) -> Self {
        Self {
            check,
            field,
            passed,
            detail,
        }
    }
}

fn family(reader: &str) -> Option<&'static str> {
    let name = reader.split_once(':').map_or(reader, |(family, _)| family);
    FAMILIES.into_iter().find(|family| *family == name)
}

pub fn label(field: &str) -> &'static str {
    match field {
        "gross" => "Bruttobetrag",
        "net" => "Nettobetrag",
        "vat" => "Umsatzsteuer",
        "vat_rate" => "Steuersatz",
        "brutto" => "Brutto",
        "netto" => "Netto",
        "auszahlung" => "Auszahlung",
        "erstattung" => "Erstattung",
        "sender" => "Absender",
        "invoice_number" => "Rechnungsnummer",
        "employer" => "Arbeitgeber",
        "period" => "Monat",
        "invoice_date" => "Datum",
        _ => "Wert",
    }
}

fn reader_label(family: &str) -> &'static str {
    match family {
        "owner" => "du",
        "e-invoice" => "die E-Rechnung",
        "code" => "der Code",
        "model" => "das Modell",
        _ => "das Bild",
    }
}

/// Every value of a document by field, the strongest reader first.
pub fn values(conn: &Connection, document: i64) -> rusqlite::Result<BTreeMap<String, Vec<Seen>>> {
    let mut statement = conn.prepare(
        "SELECT field, reader, printed, value, page IS NOT NULL AND top IS NOT NULL OR element IS NOT NULL
         FROM field_values WHERE document_id = ?1 ORDER BY id",
    )?;
    let rows = statement.query_map([document], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, bool>(4)?,
        ))
    })?;
    let mut by_field: BTreeMap<String, Vec<Seen>> = BTreeMap::new();
    for row in rows {
        let (field, reader, printed, value, on_a_line) = row?;
        let Some(family) = family(&reader) else {
            continue;
        };
        by_field.entry(field).or_default().push(Seen {
            family,
            printed,
            value,
            on_a_line: on_a_line || family == "owner",
        });
    }
    for seen in by_field.values_mut() {
        seen.sort_by_key(|seen| FAMILIES.iter().position(|family| *family == seen.family));
    }
    Ok(by_field)
}

/// The value that counts for each field: the one of the strongest reader.
pub fn chosen(values: &BTreeMap<String, Vec<Seen>>) -> BTreeMap<String, Seen> {
    values
        .iter()
        .filter_map(|(field, seen)| Some((field.clone(), seen.first()?.clone())))
        .collect()
}

pub fn chosen_of(conn: &Connection, document: i64) -> rusqlite::Result<BTreeMap<String, Seen>> {
    Ok(chosen(&values(conn, document)?))
}

fn cents(chosen: &BTreeMap<String, Seen>, field: &str) -> Option<Cents> {
    chosen
        .get(field)
        .and_then(|seen| seen.value.parse().ok())
        .map(Cents::new)
}

/// The values a decision rests on: the gross of an invoice, the Brutto and Netto of a payslip.
pub fn decisive(kind: Kind) -> &'static [&'static str] {
    crate::readers::image::decisive(kind)
}

/// The value is there, stands in the text or the XML, and two independent readers agree on it.
fn decisive_checks(field: &'static str, seen: Option<&Vec<Seen>>) -> Vec<Outcome> {
    let name = label(field);
    let Some(first) = seen.and_then(|seen| seen.first()) else {
        return vec![Outcome::of(
            PRESENT,
            Some(field),
            false,
            format!("Der {name} fehlt, kein Leser hat ihn gefunden."),
        )];
    };
    let seen = seen.map_or(&[][..], Vec::as_slice);
    let mut outcomes = vec![Outcome::of(
        PRESENT,
        Some(field),
        true,
        format!("Der {name} ist {}.", first.printed),
    )];
    outcomes.push(if first.on_a_line {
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
    });
    let differing = seen.iter().find(|other| other.value != first.value);
    let agreeing: Vec<&str> = {
        let mut families: Vec<&str> = seen
            .iter()
            .filter(|other| other.value == first.value)
            .map(|other| other.family)
            .collect();
        families.dedup();
        families
    };
    // The owner's value stands above every reading, the readings beside it no longer count.
    let differing = differing.filter(|_| first.family != "owner");
    outcomes.push(match differing {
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
        None if first.family == "owner" => Outcome::of(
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
    });
    outcomes
}

/// Whether the date that counts can be the document's own (#169): it lies between three years
/// before and three days after the day the document arrived. The owner's date stands above it, a
/// document without a date is asked for it once it is filed, and without a day of arrival nothing
/// can be said.
fn date_check(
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
        seen.value.parse::<jiff::civil::Date>(),
        crate::dates::mail_day(conn, document)?,
    ) else {
        return Ok(None);
    };
    let print = |day: jiff::civil::Date| day.strftime("%d.%m.%Y").to_string();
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

/// Net plus VAT is the gross to the cent, and the VAT fits the rate within a cent. A net equal to
/// the gross without any VAT is a document that shows no tax, such as a receipt of a payment, and
/// adds up as well (#31: the model gives such a net where only the gross is printed).
/// The labels of a gross no other figure of an invoice carries (#113).
const STRONG_GROSS: &[&str] = &[
    "rechnungsbetrag",
    "zahlbetrag",
    "gesamtbetrag",
    "gesamtsumme",
    "bruttobetrag",
    "endbetrag",
    "zu zahlender betrag",
];

/// Whether the code read a document's gross from a line a strong label names (#113): then that
/// line is its proof when the model gave no gross at all.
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

/// Whether the gross only the code read stands a second time in the text (#153): another line that
/// names the gross by a label prints the same amount ("Summe 2,00 € EUR" below PayPal's sentence).
fn gross_stands_twice(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
    let read: Option<(String, Option<i64>, Option<f64>)> = conn
        .query_row(
            "SELECT value, page, top FROM field_values WHERE document_id = ?1 AND field = 'gross' AND reader LIKE 'code:%' LIMIT 1",
            [document],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((value, page, top)) = read else {
        return Ok(false);
    };
    let Ok(gross) = value.parse::<i64>().map(Cents::new) else {
        return Ok(false);
    };
    // The text as it is read, mended where its PDF split it (#155).
    let lines: Vec<(i64, f64, String)> = crate::readers::lines_of(conn, document)?
        .into_iter()
        .map(|line| (i64::from(line.page), line.top, line.text))
        .collect();
    Ok(lines.iter().any(|(on_page, on_top, text)| {
        let own = page == Some(*on_page) && top.is_some_and(|top| (top - on_top).abs() < 0.5);
        !own && crate::readers::invoice::names_gross(text)
            && crate::readers::parse::amounts(text)
                .iter()
                .any(|(_, cents)| *cents == gross)
    }))
}

/// The labels of a gross as a text layer prints them that sets every letter apart (#170), without their spaces.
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

/// Whether a line whose amounts cannot be read as printed names the gross and prints these figures (#170): a
/// text layer that sets "S u m m e  i n kl .  USt  278 50  €". The figures must stand alone, so the "278 50" of
/// "1 278 50" is none.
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

/// Whether the gross stands in the text of the document as an amount at a total word (#170): a line that names
/// the gross prints it. Then a gross only the model or the page image read needs no second reader, the line is it.
fn gross_at_a_total(conn: &Connection, document: i64, gross: Cents) -> rusqlite::Result<bool> {
    // The text as it is read, mended where its PDF split it (#155).
    let texts = crate::documents::lines_of(conn, document)?;
    if texts.iter().any(|text| {
        crate::readers::invoice::names_gross(text)
            && crate::readers::parse::amounts(text)
                .iter()
                .any(|(_, cents)| *cents == gross)
    }) {
        return Ok(true);
    }
    // Figures set apart are told only for an amount of a euro or more: "000" stands in every "10 00".
    if gross.value() < 100 {
        return Ok(false);
    }
    let figures = format!("{}{:02}", gross.value() / 100, gross.value() % 100);
    Ok(texts.iter().any(|text| squeezed_total(text, &figures)))
}

/// The signs and the words of a currency, by which a line names money without an amount the readers know.
const CURRENCY_SIGNS: &[char] = &['€', '$', '£'];
const CURRENCY_WORDS: &[&str] = &[
    "eur", "euro", "usd", "chf", "gbp", "czk", "kč", "pln", "zł", "sek", "dkk", "nok",
];

/// Whether the text of a mail prints no amount at all (#170): no amount a reader knows, no sign and no word of a
/// currency. Such a mail tells of an invoice or of a parcel and is none to wait for a gross. Only the text of a
/// mail counts, never a PDF: its amount may stand in a picture.
fn mail_without_amount(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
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

/// Whether the sum of an invoice can fail only because the net or the tax is missing (#170): a net without a
/// tax, or a tax of zero without a net. A tax that is there and does not fit is no such case.
fn sum_only_misses(net: Option<Cents>, vat: Option<Cents>) -> bool {
    match (net, vat) {
        (Some(_), None) => true,
        (None, Some(vat)) => vat == Cents::ZERO,
        _ => false,
    }
}

/// Whether the text of a document names a tax anywhere (#152).
fn names_a_tax(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
    // The text as it is read, mended where its PDF split it (#155).
    let texts = crate::documents::lines_of(conn, document)?;
    Ok(texts.iter().any(|text| {
        let lower = text.to_lowercase();
        lower.contains("steuer")
            || ["mwst", "ust", "vat", "tax"]
                .iter()
                .any(|word| crate::readers::parse::has_label(&lower, word))
    }))
}

/// The net, the tax and the rate the sum of an invoice is reckoned with (#152). A net or a tax only
/// the model read, on a document that names no tax, is one it made up: a PayPal mail that paid part
/// from the bank and part from the balance. A net of zero beside a gross is a "Zwischensumme 0,00 €".
/// Beside a net, a rate counts only from the reader of the tax, so the rate of one row of a till's
/// table of rates never judges the tax of the whole.
fn sum_parts(
    chosen: &BTreeMap<String, Seen>,
    gross: Cents,
    names_a_tax: bool,
) -> (Option<Cents>, Option<Cents>, Option<u32>) {
    let made_up =
        |field: &str| !names_a_tax && chosen.get(field).is_some_and(|seen| seen.family == "model");
    let vat = cents(chosen, "vat").filter(|_| !made_up("vat"));
    // A net equal to the gross beside a tax is the gross read as the net, whoever read it (#153).
    let by_owner = chosen.get("net").is_some_and(|seen| seen.family == "owner");
    let net = cents(chosen, "net")
        .filter(|_| !made_up("net"))
        .filter(|net| *net != Cents::ZERO || gross == Cents::ZERO)
        .filter(|net| by_owner || *net != gross || vat.is_none_or(|vat| vat == Cents::ZERO))
        // A net equal to the tax is the tax read twice (#155: the model's net, the code's tax).
        .filter(|net| by_owner || vat.is_none_or(|vat| vat != *net));
    let rate = chosen
        .get("vat_rate")
        .filter(|rate| {
            net.is_none()
                || rate.family == "owner"
                || chosen
                    .get("vat")
                    .is_some_and(|vat| vat.family == rate.family)
        })
        .and_then(|seen| seen.value.parse().ok());
    (net, vat, rate)
}

/// Whether another reader took the code's tax for the gross and the code's own tax and rate prove
/// its gross (#153): every other gross is the code's tax, the tax is contained in the code's gross at
/// the rate to the cent, and with the code's net, net and tax make the gross. Only that mistake is
/// overruled; any other reading that differs still holds the document.
fn code_proves_gross(values: &BTreeMap<String, Vec<Seen>>) -> bool {
    let code = |field: &str| {
        values.get(field).and_then(|seen| {
            seen.iter()
                .find(|one| one.family == "code" && one.on_a_line)
        })
    };
    let amount = |field: &str| {
        code(field)
            .and_then(|seen| seen.value.parse().ok())
            .map(Cents::new)
    };
    let (Some(gross), Some(vat), Some(rate)) = (
        amount("gross"),
        amount("vat"),
        code("vat_rate").and_then(|seen| seen.value.parse::<u32>().ok()),
    ) else {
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
        && amount("net").is_none_or(|net| net.checked_add(vat) == Some(gross))
}

/// The rate at which a tax is contained in a gross within a cent: the rate printed, else 19 % or
/// 7 % when none is (#155).
fn included_rate(gross: Cents, vat: Cents, rate: Option<u32>) -> Option<u32> {
    let rates = rate.map_or_else(|| vec![19, 7], |rate| vec![rate]);
    rates.into_iter().find(|rate| {
        let expected = (i128::from(gross.value()) * i128::from(*rate) + i128::from(100 + rate) / 2)
            .div_euclid(i128::from(100 + rate));
        vat != Cents::ZERO && (expected - i128::from(vat.value())).abs() <= 1
    })
}

/// Whether the code's own net and tax, each from its line, make the code's gross and the tax fits
/// the code's rate (#155): three lines that agree prove the gross as a payslip's sum does (#109).
/// Only for a gross no other reader read differently.
fn code_sum_adds_up(values: &BTreeMap<String, Vec<Seen>>) -> bool {
    let code = |field: &str| {
        values.get(field).and_then(|seen| {
            seen.iter()
                .find(|one| one.family == "code" && one.on_a_line)
        })
    };
    let amount = |field: &str| {
        code(field)
            .and_then(|seen| seen.value.parse().ok())
            .map(Cents::new)
    };
    let (Some(gross), Some(net), Some(vat), Some(rate)) = (
        amount("gross"),
        amount("net"),
        amount("vat"),
        code("vat_rate").and_then(|seen| seen.value.parse::<u32>().ok()),
    ) else {
        return false;
    };
    vat != Cents::ZERO
        && net != gross
        && invoice_sum(Some(net), Some(vat), gross, Some(rate)).passed
}

pub fn invoice_sum(
    net: Option<Cents>,
    vat: Option<Cents>,
    gross: Cents,
    rate: Option<u32>,
) -> Outcome {
    let outcome = |passed, detail| Outcome::of(SUM, Some("gross"), passed, detail);
    match (net, vat) {
        (None, None) => outcome(
            true,
            "Netto und Steuer sind nicht ausgewiesen, es zählt der Bruttobetrag.".into(),
        ),
        (Some(net), None) if net == gross => outcome(
            true,
            "Keine Steuer ausgewiesen, Netto und Brutto sind gleich.".into(),
        ),
        // A document that shows no tax: a rate of a table of rates beside it is no tax (#113).
        (Some(net), Some(vat)) if vat == Cents::ZERO && net == gross => outcome(
            true,
            "Keine Steuer berechnet, Netto und Brutto sind gleich.".into(),
        ),
        // The tax with its rate makes the gross, the net was not read (#113). Without a rate
        // printed, the German rates are tried: "(enthält MwSt. in Höhe von 0,96 €)" (#155).
        (None, Some(vat)) if included_rate(gross, vat, rate).is_some() => outcome(
            true,
            match (rate, included_rate(gross, vat, rate)) {
                (None, Some(found)) => {
                    format!("Die Steuer {vat} ist zu {found} % im Bruttobetrag {gross} enthalten.")
                }
                _ => format!("Die Steuer {vat} ist im Bruttobetrag {gross} enthalten."),
            },
        ),
        (Some(net), Some(vat)) => {
            if net.checked_add(vat) != Some(gross) {
                return outcome(
                    false,
                    format!("Netto {net} plus Steuer {vat} ergibt nicht den Bruttobetrag {gross}."),
                );
            }
            if let Some(rate) = rate {
                let expected = (i128::from(net.value()) * i128::from(rate) + 50).div_euclid(100);
                if (expected - i128::from(vat.value())).abs() > 1 {
                    return outcome(
                        false,
                        format!("Die Steuer {vat} passt nicht zu {rate} % von {net}."),
                    );
                }
            }
            outcome(
                true,
                format!("Netto {net} plus Steuer {vat} ergibt {gross}."),
            )
        }
        _ => outcome(
            false,
            "Netto oder Steuer fehlt, die Summe lässt sich nicht prüfen.".into(),
        ),
    }
}

/// The deductions of a payslip that come off the Brutto.
/// A deduction given back, as a settlement of the year's wage tax, is a negative deduction (#85).
pub const DEDUCTIONS: &[&str] = &[
    "lohnsteuer",
    "lohnsteuer_ausgleich",
    "solidaritaetszuschlag",
    "solidaritaetszuschlag_ausgleich",
    "kirchensteuer",
    "kirchensteuer_ausgleich",
    "krankenversicherung",
    "zusatzbeitrag",
    "rentenversicherung",
    "arbeitslosenversicherung",
    "pflegeversicherung",
];

/// The deductions a payslip's sum takes: where its Brutto and Netto come from the code, only the
/// deductions the code read too, never one the model guessed beside them (#109: a small model gave
/// the sum of the year's wage tax as a solidarity surcharge the slip does not print).
pub fn deductions_of(chosen: &BTreeMap<String, Seen>) -> Vec<Cents> {
    let by_code = |field: &str| {
        chosen
            .get(field)
            .is_some_and(|seen| matches!(seen.family, "code" | "owner"))
    };
    let code_only = by_code("brutto") && by_code("netto");
    DEDUCTIONS
        .iter()
        .filter(|field| !code_only || by_code(field))
        .filter_map(|field| cents(chosen, field))
        .collect()
}

/// Whether a payslip's values read by code add up: Brutto less the code's deductions is its Netto (#109).
/// Then the model is not asked for it: the sum is the second reader (the owner's word of #85).
pub fn payslip_adds_up_by_code(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
    let values = values(conn, document)?;
    let by_code: BTreeMap<String, Seen> = values
        .iter()
        .filter_map(|(field, seen)| {
            seen.iter()
                .find(|seen| matches!(seen.family, "code" | "owner"))
                .map(|seen| (field.clone(), seen.clone()))
        })
        .collect();
    Ok(
        match (cents(&by_code, "brutto"), cents(&by_code, "netto")) {
            (Some(brutto), Some(netto)) => {
                payslip_sum(brutto, &deductions_of(&by_code), netto).passed
            }
            _ => false,
        },
    )
}

/// Once: the payslips that wait are checked again with the sum of #109, and a deduction only the
/// model gave beside a sum the code's values make is taken away. A slip the owner holds stays.
/// Returns how many were opened again.
pub fn recheck_payslips_once(conn: &Connection) -> rusqlite::Result<usize> {
    const DONE: &str = "checks.payslips_by_code";
    let done: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [DONE], |row| {
            row.get(0)
        })
        .optional()?;
    if done.is_some() {
        return Ok(0);
    }
    let payslips: Vec<i64> = conn
        .prepare("SELECT id FROM documents WHERE kind = 'payslip'")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut opened = 0;
    for document in payslips {
        if !payslip_adds_up_by_code(conn, document)? {
            continue;
        }
        for field in DEDUCTIONS {
            let by_code: bool = conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM field_values WHERE document_id = ?1 AND field = ?2 AND (reader LIKE 'code:%' OR reader = 'owner'))",
                params![document, field],
                |row| row.get(0),
            )?;
            if !by_code {
                conn.execute(
                    "DELETE FROM field_values WHERE document_id = ?1 AND field = ?2 AND reader LIKE 'model:%'",
                    params![document, field],
                )?;
            }
        }
        opened += conn.execute(
            "UPDATE documents SET state = 'open' WHERE id = ?1 AND state = 'waiting'
             AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = ?1 AND v.reader = 'owner' AND v.field = 'hold' AND v.value = '1')",
            [document],
        )?;
    }
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, '1') ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        [DONE],
    )?;
    Ok(opened)
}

/// The Brutto minus every deduction is the Netto to the cent.
pub fn payslip_sum(brutto: Cents, deductions: &[Cents], netto: Cents) -> Outcome {
    let total = deductions
        .iter()
        .try_fold(Cents::ZERO, |sum, deduction| sum.checked_add(*deduction));
    let rest = total.and_then(|total| brutto.checked_sub(total));
    match (total, rest) {
        (Some(total), Some(rest)) if rest == netto => Outcome::of(
            SUM,
            Some("netto"),
            true,
            format!("Brutto {brutto} minus Abzüge {total} ergibt das Netto {netto}."),
        ),
        (Some(total), Some(rest)) => Outcome::of(
            SUM,
            Some("netto"),
            false,
            format!("Brutto {brutto} minus Abzüge {total} ergibt {rest}, gedruckt ist {netto}."),
        ),
        _ => Outcome::of(
            SUM,
            Some("netto"),
            false,
            "Die Abzüge sind zu groß zum Rechnen.".into(),
        ),
    }
}

fn folded(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The keys under which two documents are the same: sender, number and gross of an invoice (the
/// date instead of a missing number), employer and month of a payslip.
fn identity(kind: Kind, chosen: &BTreeMap<String, Seen>) -> Option<Vec<String>> {
    let get = |field: &str| chosen.get(field).map(|seen| folded(&seen.value));
    match kind {
        Kind::Invoice | Kind::Receipt => {
            let second = get("invoice_number").or_else(|| get("invoice_date"))?;
            Some(vec![get("sender")?, second, get("gross")?])
        }
        Kind::Payslip => Some(vec![get("employer")?, get("period")?]),
        _ => None,
    }
}

/// Another document of the same kind with the same identity, if there is one.
fn duplicate_of(
    conn: &Connection,
    document: i64,
    kind: Kind,
    key: &[String],
) -> rusqlite::Result<Option<i64>> {
    let since = std::time::Instant::now();
    let others: Vec<i64> = conn
        .prepare("SELECT id FROM documents WHERE id <> ?1 AND kind = ?2 ORDER BY id")?
        .query_map(params![document, kind.code()], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let compared = u64::try_from(others.len()).unwrap_or(u64::MAX);
    let mut same = None;
    for other in others {
        if identity(kind, &chosen(&values(conn, other)?)).as_deref() == Some(key) {
            same = Some(other);
            break;
        }
    }
    crate::log::timing_of("check.duplicate", since.elapsed(), &[("others", compared)]);
    Ok(same)
}

/// The invoice a document is a part of (#168): the whole of a ride and its tip took this invoice's booking and
/// one more, so the two invoices name one payment and its money counts once, in its bookings.
pub fn whole_of(conn: &Connection, document: i64) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT document_id FROM links WHERE undone_at IS NULL AND rule = ?1 AND json_extract(inputs, '$.whole_of') = ?2
         ORDER BY id LIMIT 1",
        params![crate::links::RULE_PARTS, document],
        |row| row.get(0),
    )
    .optional()
}

/// What the duplicate check says of a document that is a part of a whole (#168).
fn part_detail(conn: &Connection, whole: i64) -> rusqlite::Result<String> {
    let name: String = conn.query_row(
        "SELECT coalesce(name, original_name) FROM documents WHERE id = ?1",
        [whole],
        |row| row.get(0),
    )?;
    let gross = cents(&chosen(&values(conn, whole)?), "gross")
        .map(|gross| format!(" über {gross}"))
        .unwrap_or_default();
    Ok(format!(
        "Kein Doppel, aber Teil der Rechnung „{name}“{gross}. Das Geld zählt einmal."
    ))
}

/// The duplicate check of a filed part names its whole as soon as the rules found it (#168), without waiting for
/// the next time the document is checked.
pub fn name_part(conn: &Connection, document: i64) -> rusqlite::Result<()> {
    if let Some(whole) = whole_of(conn, document)? {
        conn.execute(
            "UPDATE field_checks SET detail = ?3 WHERE document_id = ?1 AND check_id = ?2 AND passed = 1",
            params![document, DUPLICATE, part_detail(conn, whole)?],
        )?;
    }
    Ok(())
}

/// Every check of a document, and whether it is filed.
pub struct Verdict {
    pub rule: Option<&'static str>,
    pub outcomes: Vec<Outcome>,
    pub chosen: BTreeMap<String, Seen>,
}

impl Verdict {
    pub fn filed(&self) -> bool {
        self.rule.is_some()
    }
}

/// Runs the checks of a document without writing anything.
pub fn judge(conn: &Connection, document: i64) -> rusqlite::Result<Verdict> {
    let kind: String = conn.query_row(
        "SELECT kind FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )?;
    let kind = Kind::from_code(&kind);
    let values = values(conn, document)?;
    let chosen = chosen(&values);
    let undone: bool = conn
        .query_row(
            "SELECT 1 FROM decisions WHERE document_id = ?1 AND undone_at IS NOT NULL AND rule <> ?2 LIMIT 1",
            params![document, RULE_STATEMENT],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false);
    let mut outcomes = Vec::new();
    if undone {
        outcomes.push(Outcome::of(
            UNDONE,
            None,
            false,
            "Du hast das automatische Ablegen rückgängig gemacht, das Dokument wartet auf dich."
                .into(),
        ));
    }
    match kind {
        Kind::Statement => {
            outcomes.push(Outcome::of(
                KIND,
                None,
                true,
                "Das Dokument ist ein Kontoauszug.".into(),
            ));
            // #20: a statement is filed when its bookings lead from the old to the new balance.
            outcomes.push(match crate::statements::difference_of(conn, document)? {
                None => Outcome::of(
                    BALANCE,
                    None,
                    false,
                    "Den Aufbau dieses Kontoauszugs kennt das Archiv nicht, seine Buchungen ließen sich nicht lesen.".into(),
                ),
                Some((opening, sum, closing, count)) => {
                    let reached = opening.checked_add(sum);
                    if reached == Some(closing) {
                        Outcome::of(
                            BALANCE,
                            None,
                            true,
                            format!("Alter Kontostand {opening} und {count} Buchungen ergeben den neuen Kontostand {closing}."),
                        )
                    } else {
                        let reached = reached.map_or_else(|| "zu viel".to_owned(), |reached| reached.to_string());
                        Outcome::of(
                            BALANCE,
                            None,
                            false,
                            format!("Alter Kontostand {opening} und {count} Buchungen ergeben {reached}, gedruckt ist {closing}."),
                        )
                    }
                }
            });
        }
        Kind::Invoice | Kind::Receipt | Kind::Payslip => {
            outcomes.push(Outcome::of(
                KIND,
                None,
                true,
                format!(
                    "Das Dokument ist {}.",
                    match kind {
                        Kind::Payslip => "eine Gehaltsabrechnung",
                        Kind::Receipt => "ein Zahlungsbeleg",
                        _ => "eine Rechnung",
                    }
                ),
            ));
            // A mail that prints no amount is no invoice or receipt to wait for one (#170): it is filed without a
            // gross, and no money counts twice by it.
            let amountless = kind != Kind::Payslip
                && !values.contains_key("gross")
                && mail_without_amount(conn, document)?;
            for field in decisive(kind) {
                if amountless {
                    outcomes.push(Outcome::of(
                        PRESENT,
                        Some(*field),
                        true,
                        "Die Mail nennt keinen Betrag, abgelegt ohne Bruttobetrag.".into(),
                    ));
                    continue;
                }
                outcomes.extend(decisive_checks(field, values.get(*field)));
            }
            // A gross the code read from a line only a gross is named by, and that no model read at
            // all, stands on its own line (#113): the small model of a small computer often finds none.
            let only_code = values.get("gross").is_some_and(|seen| {
                seen.iter().all(|one| one.family == "code") && !seen.is_empty()
            });
            if kind != Kind::Payslip && only_code && gross_by_strong_label(conn, document)? {
                for outcome in outcomes.iter_mut().filter(|outcome| {
                    outcome.check == AGREE && !outcome.passed && outcome.field == Some("gross")
                }) {
                    outcome.passed = true;
                    outcome.detail = format!(
                        "{} Er steht in einer Zeile, die nur ein Bruttobetrag so nennt.",
                        outcome.detail
                    );
                }
            } else if kind != Kind::Payslip && only_code && code_sum_adds_up(&values) {
                for outcome in outcomes.iter_mut().filter(|outcome| {
                    outcome.check == AGREE && !outcome.passed && outcome.field == Some("gross")
                }) {
                    outcome.passed = true;
                    outcome.detail = format!(
                        "{} Netto und Steuer, die der Code in eigenen Zeilen las, ergeben ihn zum Steuersatz.",
                        outcome.detail
                    );
                }
            } else if kind != Kind::Payslip && only_code && gross_stands_twice(conn, document)? {
                for outcome in outcomes.iter_mut().filter(|outcome| {
                    outcome.check == AGREE && !outcome.passed && outcome.field == Some("gross")
                }) {
                    outcome.passed = true;
                    outcome.detail = format!(
                        "{} Er steht ein zweites Mal im Text, in einer Zeile des Bruttobetrags.",
                        outcome.detail
                    );
                }
            }
            // A gross only the model or the page image read stands in the text at a total word (#170): that line
            // is its second reader. Two readings that differ still hold the document.
            let unseconded = values.get("gross").is_some_and(|seen| {
                seen.first().is_some_and(|first| {
                    seen.iter().all(|one| {
                        matches!(one.family, "model" | "image") && one.value == first.value
                    })
                })
            });
            if kind != Kind::Payslip
                && unseconded
                && let Some(gross) = cents(&chosen, "gross")
                && gross_at_a_total(conn, document, gross)?
            {
                for outcome in outcomes.iter_mut().filter(|outcome| {
                    matches!(outcome.check, AGREE | SOURCE)
                        && !outcome.passed
                        && outcome.field == Some("gross")
                }) {
                    outcome.passed = true;
                    outcome.detail = format!(
                        "{} Er steht im Text in einer Zeile des Bruttobetrags.",
                        outcome.detail
                    );
                }
            }
            match kind {
                Kind::Payslip => {
                    if let (Some(brutto), Some(netto)) =
                        (cents(&chosen, "brutto"), cents(&chosen, "netto"))
                    {
                        let sum = payslip_sum(brutto, &deductions_of(&chosen), netto);
                        // The owner's word (#85): Brutto less every deduction to the cent, each read
                        // from its line by the code, proves the code's Brutto and Netto. A model that
                        // reads them otherwise is wrong, and the slip needs no second reader.
                        // The deductions of the sum are the code's alone when these two are (#109).
                        let by_code = ["brutto", "netto"].iter().all(|field| {
                            chosen.get(*field).is_some_and(|seen| {
                                seen.on_a_line && matches!(seen.family, "code" | "owner")
                            })
                        });
                        if sum.passed && by_code {
                            for outcome in outcomes.iter_mut().filter(|outcome| {
                                outcome.check == AGREE
                                    && !outcome.passed
                                    && matches!(outcome.field, Some("brutto" | "netto"))
                            }) {
                                outcome.passed = true;
                                outcome.detail = format!(
                                    "{} Brutto minus Abzüge ergibt das Netto, das bestätigt den Code.",
                                    outcome.detail
                                );
                            }
                        }
                        outcomes.push(sum);
                    }
                }
                _ => {
                    if let Some(gross) = cents(&chosen, "gross") {
                        let (net, vat, rate) =
                            sum_parts(&chosen, gross, names_a_tax(conn, document)?);
                        outcomes.push(invoice_sum(net, vat, gross, rate));
                        // A model that read the code's tax as the gross is wrong when the code's own
                        // tax with its rate proves its gross (#153), as a payslip's sum proves the code (#109).
                        if code_proves_gross(&values) {
                            for outcome in outcomes.iter_mut().filter(|outcome| {
                                outcome.check == AGREE
                                    && !outcome.passed
                                    && outcome.field == Some("gross")
                            }) {
                                outcome.passed = true;
                                outcome.detail = format!(
                                    "{} Das ist die Steuer, und Steuer und Steuersatz des Codes passen zu seinem Bruttobetrag, das bestätigt den Code.",
                                    outcome.detail
                                );
                            }
                        }
                        // A gross that is sure is not held for a net or a tax nobody read (#170): the gross is
                        // what was paid. A sum that is there and does not add up still holds the document.
                        let gross_sure = outcomes
                            .iter()
                            .filter(|outcome| {
                                outcome.field == Some("gross")
                                    && matches!(outcome.check, PRESENT | SOURCE | AGREE)
                            })
                            .all(|outcome| outcome.passed);
                        if gross_sure && sum_only_misses(net, vat) {
                            for outcome in outcomes
                                .iter_mut()
                                .filter(|outcome| outcome.check == SUM && !outcome.passed)
                            {
                                outcome.passed = true;
                                outcome.detail =
                                    "Netto oder Steuer fehlt, es zählt der sichere Bruttobetrag."
                                        .into();
                            }
                        }
                    }
                }
            }
            outcomes.push(match identity(kind, &chosen) {
                Some(key) => match duplicate_of(conn, document, kind, &key)? {
                    Some(_) => Outcome::of(DUPLICATE, None, false, "Ein anderes Dokument hat denselben Absender, dieselbe Nummer und denselben Betrag.".into()),
                    // The invoice of a ride beside the invoice of the ride with its tip is no double, and says so (#168).
                    None => match whole_of(conn, document)? {
                        Some(whole) => Outcome::of(DUPLICATE, None, true, part_detail(conn, whole)?),
                        None => Outcome::of(DUPLICATE, None, true, "Kein anderes Dokument gleicht ihm.".into()),
                    },
                },
                // Without an amount no money counts twice (#170), and the same mail is known by its content.
                None if amountless => Outcome::of(DUPLICATE, None, true, "Ohne Betrag zählt kein Geld doppelt.".into()),
                None => Outcome::of(DUPLICATE, None, false, "Ohne Absender, Nummer oder Datum lässt sich ein Doppel nicht ausschließen.".into()),
            });
            // A date that cannot be the document's own never files it by itself (#169). A payslip's
            // month comes from its own reader.
            if kind != Kind::Payslip {
                outcomes.extend(date_check(conn, document, &chosen)?);
            }
        }
        // A paper without values of money is kept by its kind alone (#99).
        Kind::Payroll | Kind::Delivery | Kind::Notice | Kind::Contract => {
            outcomes.push(Outcome::of(
                KIND,
                None,
                true,
                format!("Das Dokument ist ein Papier der Art „{}“.", kind.label()),
            ));
        }
        Kind::Other | Kind::Unknown => {
            outcomes.push(Outcome::of(
                KIND,
                None,
                false,
                "Die Art des Dokuments ist unklar.".into(),
            ));
        }
    }
    // What the owner answered in "Prüfen" (#17) stands above a check that cannot see it.
    for outcome in outcomes.iter_mut().filter(|outcome| !outcome.passed) {
        if accepted(&values, outcome.check) {
            outcome.passed = true;
            outcome.detail = format!("Von dir bestätigt: {}", outcome.detail);
        }
    }
    let passed = outcomes.iter().all(|outcome| outcome.passed);
    let rule = passed.then_some(if values.keys().any(|field| field.starts_with(ACCEPT)) {
        RULE_OWNER
    } else {
        RULE_CHECKED
    });
    Ok(Verdict {
        rule,
        outcomes,
        chosen,
    })
}

/// Runs the checks, stores their results, and files the document with a decision or lets it wait.
pub fn decide(conn: &Connection, document: i64, now: Timestamp) -> rusqlite::Result<Verdict> {
    let verdict = judge(conn, document)?;
    conn.execute(
        "DELETE FROM field_checks WHERE document_id = ?1 AND check_id LIKE 'check:%'",
        [document],
    )?;
    for outcome in &verdict.outcomes {
        conn.execute(
            "INSERT INTO field_checks (document_id, field, check_id, passed, detail, checked_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![document, outcome.field, outcome.check, outcome.passed, outcome.detail, now.to_string()],
        )?;
    }
    let state = if verdict.filed() { "filed" } else { "waiting" };
    conn.execute(
        "UPDATE documents SET state = ?2 WHERE id = ?1",
        params![document, state],
    )?;
    if let Some(rule) = verdict.rule {
        let inputs: serde_json::Map<String, serde_json::Value> = verdict
            .chosen
            .iter()
            .map(|(field, seen)| {
                (
                    field.clone(),
                    json!({ "value": seen.value, "printed": seen.printed, "reader": seen.family }),
                )
            })
            .collect();
        conn.execute(
            "INSERT INTO decisions (document_id, rule, inputs, change, undo, decided_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                document,
                rule,
                serde_json::Value::Object(inputs).to_string(),
                json!({ "state": ["open", "filed"] }).to_string(),
                json!({ "state": "waiting" }).to_string(),
                now.to_string()
            ],
        )?;
    }
    if verdict.filed() {
        crate::naming::name_document(conn, document)?;
        // A filed document's sender is a party, as the other side of a booking is (#25).
        let since = std::time::Instant::now();
        crate::parties::assign(conn, now)?;
        crate::log::timing("check.parties", since.elapsed());
        // A filed document looks for the booking that paid it (#24).
        let since = std::time::Instant::now();
        crate::links::find(conn, now)?;
        crate::log::timing("check.links", since.elapsed());
    }
    Ok(verdict)
}

/// Undoes the automatic filing of a document: it waits for the owner and is not filed by itself
/// again. Returns whether there was a decision to undo.
pub fn undo(conn: &Connection, document: i64, now: Timestamp) -> rusqlite::Result<bool> {
    let tx = conn.unchecked_transaction()?;
    let changed = tx.execute(
        "UPDATE decisions SET undone_at = ?2 WHERE id = (SELECT max(id) FROM decisions WHERE document_id = ?1 AND undone_at IS NULL)",
        params![document, now.to_string()],
    )?;
    if changed > 0 {
        tx.execute(
            "UPDATE documents SET state = 'waiting' WHERE id = ?1",
            [document],
        )?;
        // An earlier "Ja, ablegen" of the owner does not file it again by itself (#144).
        tx.execute(
            "DELETE FROM field_values WHERE document_id = ?1 AND reader = 'owner' AND field = ?2",
            params![document, format!("{ACCEPT}{UNDONE}")],
        )?;
        tx.execute(
            "INSERT INTO field_checks (document_id, field, check_id, passed, detail, checked_at) VALUES (?1, NULL, ?2, 0, ?3, ?4)",
            params![document, UNDONE, "Du hast das automatische Ablegen rückgängig gemacht, das Dokument wartet auf dich.", now.to_string()],
        )?;
    }
    tx.commit()?;
    Ok(changed > 0)
}

/// The statements stage 2 filed without checks (`file.statement:1`) are checked again once their
/// bookings are read (#20): the old decision is marked undone, which the check `check:undone` does
/// not count, and the document waits for a job at the stage `read`. Returns how many.
pub fn supersede_statement_rule(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let tx = conn.unchecked_transaction()?;
    let documents: Vec<i64> = tx
        .prepare(
            "SELECT DISTINCT document_id FROM decisions WHERE rule = ?1 AND undone_at IS NULL",
        )?
        .query_map([RULE_STATEMENT], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute(
        "UPDATE decisions SET undone_at = ?2 WHERE rule = ?1 AND undone_at IS NULL",
        params![RULE_STATEMENT, now.to_string()],
    )?;
    for document in &documents {
        tx.execute(
            "UPDATE documents SET state = 'open' WHERE id = ?1",
            [document],
        )?;
    }
    tx.commit()?;
    Ok(documents.len())
}

/// The waiting documents whose sum failed only for want of a tax are decided again with the rule
/// that a net equal to the gross needs none (#31). A document the owner holds is left. Returns how
/// many were filed.
pub fn recheck_missing_tax(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let documents: Vec<i64> = conn
        .prepare(
            "SELECT DISTINCT c.document_id FROM field_checks c JOIN documents d ON d.id = c.document_id
             WHERE d.state = 'waiting' AND c.check_id = ?1 AND c.passed = 0 AND c.detail LIKE 'Netto oder Steuer fehlt%'
             AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.reader = 'owner' AND v.field = 'hold' AND v.value = '1')
             AND NOT EXISTS (SELECT 1 FROM intake_jobs j WHERE j.document_id = d.id AND j.stage NOT IN ('filed', 'waiting', 'failed'))",
        )?
        .query_map([SUM], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut filed = 0;
    for document in documents {
        if decide(conn, document, now)?.filed() {
            filed += 1;
        }
    }
    Ok(filed)
}

/// The documents of an older archive that were never checked get a job at the stage `read`, so the
/// model reads what code left and the checks decide (#16). Returns how many.
pub fn requeue_unchecked(
    conn: &Connection,
    root: &std::path::Path,
    now: Timestamp,
) -> rusqlite::Result<usize> {
    let documents: Vec<(i64, String)> = conn
        .prepare(
            "SELECT id, original_name FROM documents d WHERE state = 'open' AND text_state IS NOT NULL
             AND NOT EXISTS (SELECT 1 FROM intake_jobs j WHERE j.document_id = d.id AND j.stage NOT IN ('filed', 'waiting', 'failed'))",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let tx = conn.unchecked_transaction()?;
    for (id, name) in &documents {
        let path = crate::documents::stored_of(&tx, root, *id)?
            .map(|(path, _)| path.to_string_lossy().into_owned())
            .unwrap_or_default();
        tx.execute(
            // Known: a document read again is not "aufgenommen" today (#146).
            "INSERT INTO intake_jobs (source, path, name, stage, document_id, known, created_at, updated_at) VALUES ('dialog', ?1, ?2, 'read', ?3, 1, ?4, ?4)",
            params![path, name, id, now.to_string()],
        )?;
    }
    tx.commit()?;
    Ok(documents.len())
}

/// What the window shows of a document's checks: its state, the decision that filed it, every check.
pub struct Shown {
    pub state: String,
    pub rule: Option<String>,
    pub decided_at: Option<String>,
    pub outcomes: Vec<(String, Option<String>, bool, Option<String>)>,
}

pub fn shown(conn: &Connection, document: i64) -> rusqlite::Result<Shown> {
    let state: String = conn.query_row(
        "SELECT state FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )?;
    let decision: Option<(String, String)> = conn
        .query_row(
            "SELECT rule, decided_at FROM decisions WHERE document_id = ?1 AND undone_at IS NULL ORDER BY id DESC LIMIT 1",
            [document],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let outcomes = conn
        .prepare("SELECT check_id, field, passed, detail FROM field_checks WHERE document_id = ?1 ORDER BY passed, id")?
        .query_map([document], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Shown {
        state,
        rule: decision.as_ref().map(|(rule, _)| rule.clone()),
        decided_at: decision.map(|(_, at)| at),
        outcomes,
    })
}

#[cfg(test)]
mod tests;
