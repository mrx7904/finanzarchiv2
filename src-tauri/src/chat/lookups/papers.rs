//! The lookups of documents: found by the search of the core with their values and the lines that hold the words,
//! who paid an invoice, the payslips of a year or of one month, what is gathered for taxes and the open invoices.

use std::collections::{BTreeMap, HashMap};

use jiff::civil::Date;
use rusqlite::Connection;

use super::choosing::{self, Among};
use super::{FoundRow, LookedUp, Step, contains_all, month_name, words};
use crate::chat::{By, Choice, Source, Thing};
use crate::checks::{self, Seen};
use crate::invoices::Payment;
use crate::money::Cents;
use crate::readers::model::{Form, fields_of};
use crate::salary::{PayslipField, REFUND};

/// The documents shown with their values and lines, and those named after them.
const MAX_DOCUMENTS_IN_FULL: usize = 3;
const MAX_DOCUMENTS_SHOWN: usize = 8;
const MAX_LINES_OF_A_DOCUMENT: usize = 3;
const REFUNDED: &str = "Erstattung des Arbeitgebers (mit dem Gehalt ausgezahlt)";

/// The documents every word of the query finds by the search of the core, in its order (knowledge/decision-search.md):
/// the query whole first, else each word alone, keeping the documents each word found.
fn found_by_search(conn: &Connection, query: &str) -> rusqlite::Result<Vec<i64>> {
    let whole: Vec<i64> = crate::search::documents(conn, query, crate::search::MAX_DOCUMENTS)?
        .into_iter()
        .map(|hit| hit.document)
        .collect();
    if !whole.is_empty() {
        return Ok(whole);
    }
    let mut kept: Option<Vec<i64>> = None;
    for word in query.split_whitespace() {
        let by_word: Vec<i64> = crate::search::documents(conn, word, crate::search::MAX_DOCUMENTS)?
            .into_iter()
            .map(|hit| hit.document)
            .collect();
        kept = Some(match kept {
            None => by_word,
            Some(before) => before
                .into_iter()
                .filter(|id| by_word.contains(id))
                .collect(),
        });
    }
    Ok(kept.unwrap_or_default())
}

pub(super) fn documents(conn: &Connection, step: &Step, today: Date) -> rusqlite::Result<LookedUp> {
    let query = step.query.clone().unwrap_or_default();
    let found_ids = found_by_search(conn, &query)?;
    let payments = crate::invoices::payments(conn, today)?;
    let wanted = words(Some(&query));
    let mut found = LookedUp {
        empty: found_ids.is_empty(),
        ..LookedUp::default()
    };
    let mut rows = Vec::new();
    let mut candidates = Vec::new();
    for (at, id) in found_ids.iter().take(MAX_DOCUMENTS_SHOWN).enumerate() {
        let row = document_row(conn, *id)?;
        candidates.extend(document_choice(&row));
        rows.push(row.row);
        let head = head_of(conn, *id)?;
        if at < MAX_DOCUMENTS_IN_FULL {
            found.line(format!("Dokument {head}"));
            values(conn, *id, &mut found)?;
            if let Some(paid) = payments.get(id).and_then(paid_line) {
                found.line(format!("  {paid}"));
            }
            for line in lines_holding(conn, *id, &wanted)? {
                found.line(format!("  Zeile: {line}"));
            }
        } else {
            found.line(format!("Dokument {head}"));
        }
        found.sources.push(Source::Document(*id));
    }
    found.count_list(found_ids.len(), MAX_DOCUMENTS_SHOWN);
    found.keep_rows(rows, found_ids.len());
    found.asking_back = choosing::asked_back(step.query.as_deref(), Among::Documents, &candidates);
    Ok(found)
}

/// A document shown as a choice of a question back, told apart by its day: none for one without an amount.
fn document_choice(row: &DocumentRow) -> Option<Choice> {
    Some(Choice {
        label: row.row.label.clone(),
        detail: row.row.day.clone(),
        count: None,
        cents: Some(row.cents?),
        sides: None,
        within: None,
        by: By::App,
        thing: row.row.document.map(Thing::Document),
        first_month: None,
        last_month: None,
        preselected: false,
    })
}

/// A document as a row, with the amount of the row as a number.
struct DocumentRow {
    row: FoundRow,
    cents: Option<i64>,
}

/// A document as a row: its name, and the first day and the first amount of its values in the order its lines name
/// them.
fn document_row(conn: &Connection, id: i64) -> rusqlite::Result<DocumentRow> {
    let kind = crate::documents::kind_of(conn, id)?;
    let chosen = checks::chosen_of(conn, id)?;
    let values: Vec<(Form, &Seen)> = fields_of(kind)
        .iter()
        .filter_map(|field| Some((field.form, chosen.get(field.name)?)))
        .collect();
    let day = values
        .iter()
        .find(|(form, _)| *form == Form::Date)
        .map(|(_, seen)| crate::days::german_or_stored(&seen.value));
    let cents = values
        .iter()
        .filter(|(form, _)| *form == Form::Amount)
        .find_map(|(_, seen)| seen.value.parse::<i64>().ok());
    Ok(DocumentRow {
        row: FoundRow {
            day: day.unwrap_or_default(),
            label: name_of(conn, id)?,
            amount: amount_text(cents),
            document: Some(id),
            ..FoundRow::default()
        },
        cents,
    })
}

/// The name of a document, else the name of its file.
fn name_of(conn: &Connection, id: i64) -> rusqlite::Result<String> {
    conn.query_row(
        "SELECT coalesce(name, original_name) FROM documents WHERE id = ?1",
        [id],
        |row| row.get(0),
    )
}

/// An amount as code writes it, empty where there is none.
fn amount_text(cents: Option<i64>) -> String {
    cents
        .map(|cents| Cents::new(cents).to_string())
        .unwrap_or_default()
}

/// "Name (Rechnung)", with a note while it waits for a check.
pub(super) fn head_of(conn: &Connection, id: i64) -> rusqlite::Result<String> {
    let (name, state): (String, String) = conn.query_row(
        "SELECT coalesce(name, original_name), state FROM documents WHERE id = ?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let kind = crate::documents::kind_of(conn, id)?;
    let waits = if state == "filed" {
        ""
    } else {
        ", wartet auf Prüfung"
    };
    Ok(format!("{name} ({}{waits})", kind.label()))
}

/// Each value of the document with its name as "Dokumente" shows it, an amount written by code.
pub(super) fn values(conn: &Connection, id: i64, found: &mut LookedUp) -> rusqlite::Result<()> {
    let kind = crate::documents::kind_of(conn, id)?;
    let chosen: BTreeMap<String, Seen> = checks::chosen_of(conn, id)?;
    for field in fields_of(kind) {
        let Some(seen) = chosen.get(field.name) else {
            continue;
        };
        let value = match field.form {
            Form::Amount => match seen.value.parse::<i64>() {
                Ok(cents) => found.noted(cents),
                Err(_) => continue,
            },
            Form::Date => crate::days::german_or_stored(&seen.value),
            _ => seen.value.clone(),
        };
        let label = match checks::field_label(field.name) {
            "Wert" => field.meaning,
            label => label,
        };
        found.line(format!("  {label}: {value}"));
    }
    Ok(())
}

/// Who paid an invoice and when, or that it is still open.
fn paid_line(payment: &Payment) -> Option<String> {
    let day = |day: Option<Date>| {
        day.map(|day| format!(" am {}", crate::days::german(day)))
            .unwrap_or_default()
    };
    Some(match payment {
        Payment::PaidBy { name, day: on, .. } => format!("Bezahlt von {name}{}", day(*on)),
        Payment::Open { due } => format!("Offen, fällig am {}", crate::days::german(*due)),
        Payment::Overdue { due } => format!("Überfällig seit {}", crate::days::german(*due)),
        Payment::NotExpected => return None,
        other => format!("{}{}", capitalized(other.word()?), day(other.day())),
    })
}

fn capitalized(word: &str) -> String {
    let mut letters = word.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// The lines of its text that hold a word asked, in the order they stand, at most a few.
fn lines_holding(conn: &Connection, id: i64, wanted: &[String]) -> rusqlite::Result<Vec<String>> {
    let lines: Vec<String> = conn
        .prepare("SELECT text FROM page_lines WHERE document_id = ?1 ORDER BY page, line")?
        .query_map([id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(lines
        .into_iter()
        .filter(|line| {
            wanted
                .iter()
                .any(|word| contains_all(line, std::slice::from_ref(word)))
        })
        .take(MAX_LINES_OF_A_DOCUMENT)
        .collect())
}

pub(super) fn salary(
    conn: &Connection,
    year: i32,
    month: Option<i8>,
) -> rusqlite::Result<LookedUp> {
    match month {
        Some(month) => payslip_of_a_month(conn, year, month),
        None => salary_of_a_year(conn, year),
    }
}

fn salary_of_a_year(conn: &Connection, year: i32) -> rusqlite::Result<LookedUp> {
    let years = crate::salary::years(conn)?;
    let Some(this) = years.iter().find(|one| one.year == year) else {
        return Ok(LookedUp::nothing());
    };
    let mut found = LookedUp::default();
    for field in crate::salary::PayslipField::ALL {
        if let Some(cents) = this.totals.get(field.code()) {
            let amount = found.noted(*cents);
            found.line(format!("{year} {} zusammen: {amount}", field.label()));
        }
    }
    if let Some(cents) = this.totals.get(REFUND) {
        let amount = found.noted(*cents);
        let count = found.counted(
            this.months
                .iter()
                .filter(|month| month.amounts.contains_key(REFUND))
                .count(),
        );
        found.line(format!(
            "{year} {REFUNDED} zusammen, Zahl der Monate {count}: {amount}"
        ));
    }
    let months = found.counted_as(this.months.len(), "Monat", "Monate");
    let missing = found.counted(this.missing());
    found.line(format!("{months}, davon {missing} ohne Abrechnung"));
    for month in &this.months {
        found
            .sources
            .extend(month.payslips.iter().map(|id| Source::Document(*id)));
    }
    let rows: Vec<FoundRow> = this
        .months
        .iter()
        .filter(|month| !month.is_missing())
        .map(payslip_row)
        .collect();
    let count = rows.len();
    found.keep_rows(rows, count);
    Ok(found)
}

/// A month of payslips as a row: its Netto, else the first amount its payslips have, and its first payslip.
fn payslip_row(month: &crate::salary::Month) -> FoundRow {
    let cents = std::iter::once(PayslipField::Netto)
        .chain(PayslipField::ALL)
        .find_map(|field| month.amounts.get(field.code()).copied());
    FoundRow {
        label: month_name(month.year, month.month),
        amount: amount_text(cents),
        document: month.payslips.first().copied(),
        ..FoundRow::default()
    }
}

fn payslip_of_a_month(conn: &Connection, year: i32, month: i8) -> rusqlite::Result<LookedUp> {
    let named = month_name(year, month);
    let months = crate::salary::months(conn)?;
    let Some(this) = months
        .iter()
        .find(|one| one.year == year && one.month == month && !one.payslips.is_empty())
    else {
        return Ok(LookedUp {
            lines: vec![format!("Für {named} gibt es keine Gehaltsabrechnung.")],
            ..LookedUp::nothing()
        });
    };
    let mut found = LookedUp::default();
    found.line(format!("Gehaltsabrechnung {named}:"));
    for field in crate::salary::PayslipField::ALL {
        if let Some(cents) = this.amounts.get(field.code()) {
            let amount = found.noted(*cents);
            found.line(format!("  {}: {amount}", field.label()));
        }
    }
    if let Some(cents) = this.amounts.get(REFUND) {
        let amount = found.noted(*cents);
        found.line(format!("  {REFUNDED}: {amount}"));
    }
    found
        .sources
        .extend(this.payslips.iter().map(|id| Source::Document(*id)));
    found.keep_rows([payslip_row(this)], 1);
    Ok(found)
}

pub(super) fn taxes(conn: &Connection, year: i32) -> rusqlite::Result<LookedUp> {
    let collected = crate::taxes::year(conn, year)?;
    let mut found = LookedUp {
        taxes: true,
        empty: collected.sections.is_empty(),
        ..LookedUp::default()
    };
    for section in &collected.sections {
        let amount = found.noted(section.counted);
        found.line(format!(
            "{} ({}): {amount}",
            section.category.label, section.category.elster
        ));
        for entry in &section.entries {
            found.sources.push(match entry.on {
                crate::taxes::On::Document(id) => Source::Document(id),
                crate::taxes::On::Booking(id) => Source::Booking(id),
            });
        }
    }
    if !found.empty {
        let total = found.noted(collected.werbungskosten);
        found.line(format!("Werbungskosten zusammen voraussichtlich {total}"));
    }
    Ok(found)
}

/// The gross of a document in cents. One that is no number is a gross the document does not have.
fn gross_of(chosen: &BTreeMap<String, Seen>) -> Option<i64> {
    chosen
        .get("gross")
        .and_then(|seen| seen.value.parse::<i64>().ok())
}

pub(super) fn open_invoices(conn: &Connection, today: Date) -> rusqlite::Result<LookedUp> {
    let payments: HashMap<i64, Payment> = crate::invoices::payments(conn, today)?;
    let mut open: Vec<(i64, Payment)> = payments
        .into_iter()
        .filter(|(_, payment)| payment.is_unpaid())
        .collect();
    if open.is_empty() {
        return Ok(LookedUp::none(
            "Keine offene oder überfällige Rechnung.".to_owned(),
        ));
    }
    open.sort_by_key(|(document, payment)| (payment.day(), *document));
    let mut found = LookedUp::default();
    let count = open.len();
    let mut lines = Vec::new();
    let mut rows = Vec::new();
    let mut whole = Unpaid::default();
    for (document, payment) in open {
        let name = name_of(conn, document)?;
        let cents = gross_of(&checks::chosen_of(conn, document)?);
        whole.add(cents, matches!(payment, Payment::Overdue { .. }));
        let gross = cents.map(|cents| found.noted(cents));
        let due = payment.day().map(crate::days::german).unwrap_or_default();
        let word = payment.word().unwrap_or_default();
        lines.push(match gross {
            Some(gross) => format!("{name}: {gross}, {word}, fällig am {due}"),
            None => format!("{name}: {word}, fällig am {due}"),
        });
        found.sources.push(Source::Document(document));
        rows.push(FoundRow {
            day: due,
            label: name,
            amount: amount_text(cents),
            document: Some(document),
            ..FoundRow::default()
        });
    }
    let summary = whole.in_words(&mut found, count);
    found.line(summary);
    found.lines.extend(lines);
    found.keep_rows(rows, count);
    Ok(found)
}

/// What the unpaid invoices come to: all of them and the overdue among them, and how many lack their gross.
#[derive(Default)]
struct Unpaid {
    cents: i64,
    overdue: usize,
    overdue_cents: i64,
    without_gross: usize,
}

impl Unpaid {
    fn add(&mut self, gross: Option<i64>, overdue: bool) {
        let cents = gross.unwrap_or(0);
        self.cents += cents;
        self.without_gross += usize::from(gross.is_none());
        if overdue {
            self.overdue += 1;
            self.overdue_cents += cents;
        }
    }

    /// "3 offene Rechnungen, zusammen X, davon 1 überfällig mit Y, bei 1 fehlt der Betrag".
    fn in_words(&self, found: &mut LookedUp, count: usize) -> String {
        let count = found.counted_as(count, "offene Rechnung", "offene Rechnungen");
        let sum = found.noted(self.cents);
        let mut line = format!("{count}, zusammen {sum}");
        if self.overdue > 0 {
            let (overdue, cents) = (found.counted(self.overdue), found.noted(self.overdue_cents));
            line.push_str(&format!(", davon {overdue} überfällig mit {cents}"));
        }
        if self.without_gross > 0 {
            let missing = found.counted(self.without_gross);
            line.push_str(&format!(", bei {missing} fehlt der Betrag"));
        }
        line
    }
}
