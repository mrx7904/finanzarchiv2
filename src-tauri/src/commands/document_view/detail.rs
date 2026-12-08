//! The read values of a document, each with where it stands and who read it, and what paid the document.

use std::sync::{Arc, Mutex};

use rusqlite::OptionalExtension;
use serde::Serialize;
use specta::Type;
use tauri::State;

use super::{id32, internal};
use crate::archive::Opened;
use crate::checks;
use crate::commands::{CommandError, mark_on_page, with_ready};
use crate::documents::FileType;
use crate::money::Cents;

#[derive(Debug, Clone, Serialize, Type, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentValue {
    pub field: String,
    pub name: String,
    pub value: String,
    pub amount: bool,
    /// "read", "checked", "sender" or "owner".
    pub source: String,
    /// Who read the value that counts, in German ("Code", "Modell", "E-Rechnung", "Bild", "Du").
    pub reader: String,
    /// The page the value stands on and its place there as fractions of the page (left, top, width, height), when the
    /// archive stored one.
    pub page: Option<u32>,
    pub mark: Option<Vec<f64>>,
    /// The amount of the document as Steuern marks it on its page: the gross amount, else the first amount, each
    /// where it stands on a page. One value at most.
    pub the_amount: bool,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PaidBy {
    pub booking: u32,
    pub account: u32,
    pub account_name: String,
    /// ISO day.
    pub day: String,
    pub amount: String,
    pub incoming: bool,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentDetail {
    /// A mail has no page to show, its text stands in its place. Null for a type this version does not know and
    /// for a document that is gone.
    pub file_type: Option<FileType>,
    pub values: Vec<DocumentValue>,
    pub paid_by: Vec<PaidBy>,
    /// The person who paid the invoice for the owner.
    pub payer: Option<Payer>,
    /// The owner's word that an account without statements paid it.
    pub outside: Option<PaidOutside>,
    /// What goes and what stays when it is deleted.
    pub deleting: crate::documents::deleting::Consequences,
}

/// An invoice paid from an account without statements: the decision with its "Warum?", undone by
/// `undo_paid_outside`.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PaidOutside {
    /// What counts as spending, "59,90 €".
    pub amount: String,
    /// "Warum?": who decided it and when.
    pub why: String,
}

/// Who paid an invoice for the owner: the decision with its "Warum?", undone by `undo_paid_by`.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Payer {
    pub party: u32,
    pub name: String,
    /// The owner's share, "250,00 €".
    pub share: String,
    /// "Warum?": who decided it and when.
    pub why: String,
}

#[tauri::command(async)]
#[specta::specta]
pub fn document_detail(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<DocumentDetail, CommandError> {
    with_ready(&archive, |conn| detail(conn, i64::from(document)))
}

pub fn detail(conn: &rusqlite::Connection, document: i64) -> Result<DocumentDetail, CommandError> {
    let mut values = values_of(conn, document)?;
    mark_the_amount(&mut values);
    let paid_by = paid_by_of(conn, document)?;
    let payer = payer_of(conn, document)?;
    let outside = crate::paid_outside::marked(conn)
        .map_err(internal)?
        .remove(&document)
        .map(|marked| PaidOutside {
            amount: Cents::new(marked.cents).to_string(),
            why: format!(
                "Du hast es am {} so entschieden.",
                local_day(&marked.decided_at)
            ),
        });
    let (file_type, kind): (String, String) = conn
        .query_row(
            "SELECT file_type, kind FROM documents WHERE id = ?1",
            [document],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(internal)?
        .unwrap_or_default();
    Ok(DocumentDetail {
        file_type: FileType::from_code(&file_type),
        deleting: crate::documents::deleting::of_one(&kind, paid_by.len()),
        values,
        paid_by,
        payer,
        outside,
    })
}

pub(super) struct Field {
    pub(super) key: &'static str,
    pub(super) name: &'static str,
    /// Stored as cents.
    is_amount: bool,
}

const fn text(key: &'static str, name: &'static str) -> Field {
    Field {
        key,
        name,
        is_amount: false,
    }
}

const fn amount(key: &'static str, name: &'static str) -> Field {
    Field {
        key,
        name,
        is_amount: true,
    }
}

/// In the order the window shows them.
pub(super) const FIELDS: [Field; 16] = [
    text("sender", "Absender"),
    text("employer", "Arbeitgeber"),
    text("invoice_number", "Nummer"),
    text("order_number", "Bestellung"),
    text("item", "Posten"),
    text("invoice_date", "Datum"),
    text("due_date", "Fällig"),
    text("period", "Monat"),
    amount("net", "Netto"),
    amount("vat", "Umsatzsteuer"),
    amount("gross", "Brutto"),
    amount("brutto", "Brutto"),
    amount("netto", "Netto"),
    amount("erstattung", "Erstattung"),
    amount("auszahlung", "Auszahlung"),
    text("iban", "IBAN"),
];

const ISO_DAY_LETTERS: usize = 10;

fn values_of(
    conn: &rusqlite::Connection,
    document: i64,
) -> Result<Vec<DocumentValue>, CommandError> {
    let chosen = checks::chosen(&checks::values(conn, document).map_err(internal)?);
    let passed: Vec<String> = conn
        .prepare("SELECT field FROM field_checks WHERE document_id = ?1 AND passed = 1 AND field IS NOT NULL AND check_id IN (?2, ?3)")
        .map_err(internal)?
        .query_map(rusqlite::params![document, checks::AGREE, checks::SUM], |row| row.get(0))
        .map_err(internal)?
        .collect::<rusqlite::Result<_>>()
        .map_err(internal)?;
    FIELDS
        .iter()
        .filter_map(|field| Some((field, chosen.get(field.key)?)))
        .map(|(field, seen)| {
            let place = place_of(conn, document, field.key, &seen.value)?;
            Ok(DocumentValue {
                field: field.key.to_owned(),
                name: field.name.to_owned(),
                value: shown_value(field, seen),
                amount: field.is_amount,
                source: source_of(seen.family, passed.iter().any(|done| done == field.key))
                    .to_owned(),
                reader: reader_word(seen.family).to_owned(),
                page: place.page,
                mark: place.mark,
                the_amount: false,
            })
        })
        .collect()
}

/// An amount as "1.234,56 €", a day as "02.12.2026", anything else as it is stored.
fn shown_value(field: &Field, seen: &checks::Seen) -> String {
    if field.is_amount {
        seen.value.parse::<i64>().map_or_else(
            |_| seen.printed.clone(),
            |cents| Cents::new(cents).to_string(),
        )
    } else if seen.value.len() == ISO_DAY_LETTERS && seen.value.as_bytes().get(4) == Some(&b'-') {
        seen.value.split('-').rev().collect::<Vec<_>>().join(".")
    } else {
        seen.value.clone()
    }
}

/// Where a value stands: the owner's, the sender's own data, checked by the archive, or read.
pub fn source_of(family: &str, checked: bool) -> &'static str {
    match family {
        "owner" => "owner",
        "e-invoice" => "sender",
        _ if checked => "checked",
        _ => "read",
    }
}

fn reader_word(family: &str) -> &'static str {
    match family {
        "owner" => "Du",
        "e-invoice" => "E-Rechnung",
        "code" => "Code",
        "model" => "Modell",
        _ => "Bild",
    }
}

struct Place {
    page: Option<u32>,
    mark: Option<Vec<f64>>,
}

/// A stored place: the box of the value in PDF points and the size of its page.
struct StoredPlace {
    page: Option<i64>,
    left: Option<f64>,
    bottom: Option<f64>,
    right: Option<f64>,
    top: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
}

/// The page and the place of the value that counts, the first the archive stored for it.
fn place_of(
    conn: &rusqlite::Connection,
    document: i64,
    field: &str,
    value: &str,
) -> Result<Place, CommandError> {
    let found: Option<StoredPlace> = conn
        .query_row(
            "SELECT fv.page, fv.left, fv.bottom, fv.right, fv.top, p.width, p.height FROM field_values fv
             LEFT JOIN pages p ON p.document_id = fv.document_id AND p.number = fv.page
             WHERE fv.document_id = ?1 AND fv.field = ?2 AND fv.value = ?3 AND fv.page IS NOT NULL
             ORDER BY fv.top IS NULL, fv.id LIMIT 1",
            rusqlite::params![document, field, value],
            |row| {
                Ok(StoredPlace {
                    page: row.get(0)?,
                    left: row.get(1)?,
                    bottom: row.get(2)?,
                    right: row.get(3)?,
                    top: row.get(4)?,
                    width: row.get(5)?,
                    height: row.get(6)?,
                })
            },
        )
        .optional()
        .map_err(internal)?;
    let Some(stored) = found else {
        return Ok(Place {
            page: None,
            mark: None,
        });
    };
    let mark = match stored {
        StoredPlace {
            left: Some(left),
            bottom: Some(bottom),
            right: Some(right),
            top: Some(top),
            width: Some(width),
            height: Some(height),
            ..
        } if width > 0.0 && height > 0.0 => {
            Some(mark_on_page([left, bottom, right, top], (width, height)))
        }
        _ => None,
    };
    Ok(Place {
        // A page is a small number above zero.
        page: stored.page.and_then(|page| u32::try_from(page).ok()),
        mark,
    })
}

fn paid_by_of(conn: &rusqlite::Connection, document: i64) -> Result<Vec<PaidBy>, CommandError> {
    struct Paid {
        booking: i64,
        account: i64,
        account_name: String,
        day: String,
        cents: i64,
    }
    conn.prepare(
        // A transfer to the person who paid the invoice shows the part it gives this invoice.
        // So does a settlement of a credit card the owner chose for an invoice: the invoice's own amount.
        "SELECT b.id, b.account_id, a.name, b.day,
                    iif(l.rule = 'reimbursement' OR (l.rule = 'link.owner:1' AND abs(l.cents) < abs(b.amount_cents)), l.cents, b.amount_cents) FROM links l
             JOIN bookings b ON b.id = l.booking_id JOIN accounts a ON a.id = b.account_id
             WHERE l.document_id = ?1 AND l.undone_at IS NULL ORDER BY b.day",
    )
    .map_err(internal)?
    .query_map([document], |row| {
        Ok(Paid {
            booking: row.get(0)?,
            account: row.get(1)?,
            account_name: row.get(2)?,
            day: row.get(3)?,
            cents: row.get(4)?,
        })
    })
    .map_err(internal)?
    .collect::<rusqlite::Result<Vec<_>>>()
    .map_err(internal)?
    .into_iter()
    .map(|paid| {
        Ok(PaidBy {
            booking: id32(paid.booking)?,
            account: id32(paid.account)?,
            account_name: paid.account_name,
            day: paid.day,
            amount: Cents::new(paid.cents.abs()).to_string(),
            incoming: paid.cents > 0,
        })
    })
    .collect()
}

fn payer_of(conn: &rusqlite::Connection, document: i64) -> Result<Option<Payer>, CommandError> {
    crate::paid_by::payers(conn)
        .map_err(internal)?
        .remove(&document)
        .map(|paid| {
            Ok(Payer {
                party: id32(paid.party)?,
                name: paid.name,
                share: Cents::new(paid.share).to_string(),
                why: format!(
                    "Du hast es am {} so entschieden.",
                    local_day(&paid.decided_at)
                ),
            })
        })
        .transpose()
}

/// The owner's day of a stored moment as "02.12.2026", empty when it is no moment.
fn local_day(moment: &str) -> String {
    moment
        .parse::<jiff::Timestamp>()
        .ok()
        .map(|at| {
            at.to_zoned_datetime(jiff::tz::TimeZone::system())
                .date()
                .strftime("%d.%m.%Y")
                .to_string()
        })
        .unwrap_or_default()
}

fn mark_the_amount(values: &mut [DocumentValue]) {
    let on_a_page = |value: &DocumentValue| value.page.is_some();
    let at = values
        .iter()
        .position(|value| value.field == "gross" && on_a_page(value))
        .or_else(|| {
            values
                .iter()
                .position(|value| value.amount && on_a_page(value))
        });
    if let Some(value) = at.and_then(|at| values.get_mut(at)) {
        value.the_amount = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(field: &str, amount: bool, page: Option<u32>) -> DocumentValue {
        DocumentValue {
            field: field.to_owned(),
            name: field.to_owned(),
            value: "1,00 €".to_owned(),
            amount,
            source: "read".to_owned(),
            reader: "Code".to_owned(),
            page,
            mark: None,
            the_amount: false,
        }
    }

    fn marked(mut values: Vec<DocumentValue>) -> Vec<String> {
        mark_the_amount(&mut values);
        values
            .into_iter()
            .filter(|value| value.the_amount)
            .map(|value| value.field)
            .collect()
    }

    #[test]
    fn the_amount_of_a_document_is_its_gross_amount_on_a_page_else_its_first_amount_on_one() {
        assert_eq!(
            marked(vec![
                value("net", true, Some(1)),
                value("gross", true, Some(2)),
            ]),
            ["gross"]
        );
        assert_eq!(
            marked(vec![
                value("gross", true, None),
                value("number", false, Some(1)),
                value("net", true, Some(1)),
                value("tax", true, Some(1)),
            ]),
            ["net"]
        );
        assert!(marked(vec![value("gross", true, None)]).is_empty());
    }
}
