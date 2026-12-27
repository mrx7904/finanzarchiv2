//! The run of the readers over one document, and again over every document an older version of the
//! readers read.

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    Input, READERS_VERSION, ReadBy, Reader, e_invoice, invoice, lines_of, model, name, paper,
    paypal, payslip, save,
};
use crate::kinds::Kind;

/// The check that says whether the XML of an e-invoice could be read (`field_checks`).
pub const E_INVOICE_CHECK: &str = "e-invoice:readable";

/// `documents.kind_signals` of a kind the owner chose: no reader changes such a kind.
const CHOSEN_BY_OWNER: &str = "[\"owner\"]";
const MAX_KNOWN_NAME_WORDS: usize = 6;
/// How many of the owner's names are kept, and how many words one has.
const OWN_NAMES: i64 = 5;
const OWN_NAME_WORDS: std::ops::RangeInclusive<usize> = 2..=4;
/// How often a name stands on the other side of a move between own accounts before it counts.
const TIMES_PRINTED: i64 = 2;

/// The readers that fit a kind of document. The e-invoice reader gives nothing without an XML.
pub fn for_kind(kind: Kind) -> Vec<Box<dyn Reader>> {
    match kind {
        Kind::Invoice | Kind::Receipt => {
            vec![
                Box::new(e_invoice::EInvoice),
                Box::new(invoice::InvoiceCode),
            ]
        }
        Kind::Payslip => vec![Box::new(payslip::PayslipCode)],
        Kind::Statement => vec![Box::new(crate::statements::StatementCode)],
        kind if kind.is_paper() => vec![Box::new(paper::PaperCode)],
        _ => Vec::new(),
    }
}

/// The names a paper's sender is looked for by: the employers the payslips name, the most
/// often first, then the senders with a legal form of invoices and receipts. Each cleaned, at most
/// `MAX_KNOWN_NAME_WORDS` words.
pub fn known_names(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut names: Vec<String> = Vec::new();
    for (kinds, field) in [
        ("'payslip'", "employer"),
        ("'invoice', 'receipt'", "sender"),
    ] {
        let found: Vec<String> = conn
            .prepare(&format!(
                "SELECT v.value FROM field_values v JOIN documents d ON d.id = v.document_id
                 WHERE d.kind IN ({kinds}) AND v.field = '{field}'
                 GROUP BY v.value ORDER BY count(*) DESC, length(v.value) DESC"
            ))?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for name in found {
            let name = name::clean(&name);
            let fits = name.split_whitespace().count() <= MAX_KNOWN_NAME_WORDS
                && (field == "employer" || name::has_legal_form(&name));
            if fits && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    Ok(names)
}

/// The owner's names: the other sides of the moves between own accounts, printed at least
/// twice, of two to four words of letters. A payout of a wallet is no account of the owner's name,
/// so its other side tells none.
pub fn own_names(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let sides: Vec<String> = conn
        .prepare(&format!(
            "SELECT b.other_side FROM bookings b
             WHERE b.other_side IS NOT NULL AND EXISTS (SELECT 1 FROM booking_pairs m
                 WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL AND m.rule <> ?1)
             GROUP BY lower(b.other_side) HAVING count(*) >= {TIMES_PRINTED} ORDER BY count(*) DESC LIMIT {OWN_NAMES}"
        ))?
        .query_map([crate::moves::RULE_WALLET], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(sides
        .into_iter()
        .map(|side| side.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|side| {
            let words: Vec<&str> = side.split_whitespace().collect();
            OWN_NAME_WORDS.contains(&words.len())
                && words.iter().all(|word| {
                    word.chars()
                        .all(|c| c.is_alphabetic() || c == '-' || c == ',')
                })
        })
        .collect())
}

/// Runs the readers of the kind and stores their values with the version of the readers. An
/// attached e-invoice is read whatever the kind, and whether its XML could be read is a check.
/// Returns how many values were read.
pub fn read_document(
    conn: &Connection,
    document: i64,
    kind: Kind,
    now: Timestamp,
) -> rusqlite::Result<usize> {
    let input = Input {
        kind,
        lines: lines_of(conn, document)?,
        e_invoice: e_invoice::attachment_of(conn, document)?,
        known: if kind.is_paper() {
            known_names(conn)?
        } else {
            Vec::new()
        },
        own: own_names(conn)?,
    };
    let readers = readers_of(conn, document, &input)?;
    check_e_invoice(conn, document, input.e_invoice.as_deref(), now)?;
    keep_bookings(conn, document, &input, now)?;
    let read: Vec<ReadBy> = readers
        .iter()
        .map(|reader| ReadBy {
            reader: reader.name(),
            values: reader.read(&input),
        })
        .collect();
    save(conn, document, &read, now)?;
    conn.execute(
        "UPDATE documents SET read_version = ?2 WHERE id = ?1",
        params![document, READERS_VERSION],
    )?;
    // A PayPal mail finds the seller's invoice it paid, an invoice its order.
    crate::payments::pair(conn, now)?;
    crate::orders::match_invoices(conn)?;
    Ok(read.iter().map(|by| by.values.len()).sum())
}

fn is_mail(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT file_type = 'mail' FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )
}

/// The readers of a document: those of its kind, the one of PayPal's payments alone for a mail of
/// PayPal, never the one of invoices, and the one of the e-invoice first wherever an XML is attached.
fn readers_of(
    conn: &Connection,
    document: i64,
    input: &Input,
) -> rusqlite::Result<Vec<Box<dyn Reader>>> {
    let mut readers = for_kind(input.kind);
    if is_mail(conn, document)? && paypal::from_paypal(&input.lines) {
        readers = vec![Box::new(paypal::PayPalCode)];
    }
    let e_invoice_name = e_invoice::EInvoice.name();
    if input.e_invoice.is_some() && !readers.iter().any(|reader| reader.name() == e_invoice_name) {
        readers.insert(0, Box::new(e_invoice::EInvoice));
    }
    Ok(readers)
}

/// Stores whether the XML of an attached e-invoice could be read, in place of what stood before.
fn check_e_invoice(
    conn: &Connection,
    document: i64,
    xml: Option<&[u8]>,
    now: Timestamp,
) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM field_checks WHERE document_id = ?1 AND check_id = ?2",
        params![document, E_INVOICE_CHECK],
    )?;
    let Some(xml) = xml else {
        return Ok(());
    };
    let problem = e_invoice::read_xml(xml).problem;
    conn.execute(
        "INSERT INTO field_checks (document_id, field, check_id, passed, detail, checked_at) VALUES (?1, NULL, ?2, ?3, ?4, ?5)",
        params![
            document,
            E_INVOICE_CHECK,
            problem.is_none(),
            problem.map(|problem| problem.to_string()),
            now.to_string()
        ],
    )?;
    Ok(())
}

/// A statement's bookings go to their own tables with their parties, the moves between own accounts
/// and the documents they paid. A document of another kind keeps none.
fn keep_bookings(
    conn: &Connection,
    document: i64,
    input: &Input,
    now: Timestamp,
) -> rusqlite::Result<()> {
    if input.kind != Kind::Statement {
        return crate::statements::forget(conn, document);
    }
    crate::statements::store(conn, document, &input.lines, now)?;
    crate::parties::assign(conn, now)?;
    crate::moves::find(conn, now)?;
    crate::links::find(conn, now)?;
    Ok(())
}

/// A document an older version of the readers read.
struct Outdated {
    id: i64,
    kind: Kind,
    chosen_by_owner: bool,
}

/// Reads again every document an older version of the readers read. Returns how many.
pub fn read_outdated(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let mut read = 0;
    let mut after = 0;
    while let Some(document) = read_next_outdated(conn, after, now)? {
        after = document;
        read += 1;
    }
    Ok(read)
}

/// Reads again the first document after the id `after` that an older version of the readers read, as one change that
/// stands or falls whole. Returns its id, `None` when none is left. Each call looks at the archive as it is now, so
/// between two calls the owner may delete a document or choose its kind.
pub fn read_next_outdated(
    conn: &Connection,
    after: i64,
    now: Timestamp,
) -> rusqlite::Result<Option<i64>> {
    let Some(document) = next_outdated(conn, after)? else {
        return Ok(None);
    };
    let tx = crate::archive::atomic(conn)?;
    let mut kind = document.kind;
    if !document.chosen_by_owner {
        kind = receipt_of_paypal(&tx, document.id, kind)?;
        kind = kind_of_the_mended_text(&tx, document.id, kind)?;
    }
    if read_again(&tx, document.id, kind, now)? {
        crate::parties::assign(&tx, now)?;
    }
    tx.commit()?;
    Ok(Some(document.id))
}

fn next_outdated(conn: &Connection, after: i64) -> rusqlite::Result<Option<Outdated>> {
    conn.query_row(
        "SELECT id, kind, kind_signals FROM documents
         WHERE id > ?1 AND text_state IS NOT NULL AND kind_signals IS NOT NULL AND read_version < ?2
         ORDER BY id LIMIT 1",
        [after, READERS_VERSION],
        |row| {
            Ok(Outdated {
                id: row.get(0)?,
                kind: Kind::from_code(&row.get::<_, String>(1)?),
                chosen_by_owner: row.get::<_, String>(2)? == CHOSEN_BY_OWNER,
            })
        },
    )
    .optional()
}

/// A payment mail of PayPal is a receipt by code, whatever kind the model gave its mail. Returns the
/// kind the document has now.
fn receipt_of_paypal(conn: &Connection, document: i64, kind: Kind) -> rusqlite::Result<Kind> {
    if kind == Kind::Receipt || !is_mail(conn, document)? {
        return Ok(kind);
    }
    let payment = paypal::read_payment(&lines_of(conn, document)?);
    if !payment.is_some_and(|payment| payment.complete()) {
        return Ok(kind);
    }
    crate::documents::set_kind(conn, document, Kind::Receipt, &["paypal"])?;
    Ok(Kind::Receipt)
}

/// A payslip the signals did not know, a certificate taken for a payslip and terms of business taken
/// for an invoice find their kind, and a document of no clear kind may turn out an invoice once its
/// text is mended. Returns the kind the document has now.
fn kind_of_the_mended_text(conn: &Connection, document: i64, kind: Kind) -> rusqlite::Result<Kind> {
    if !matches!(
        kind,
        Kind::Other | Kind::Unknown | Kind::Payslip | Kind::Invoice
    ) {
        return Ok(kind);
    }
    let lines = crate::documents::lines_of(conn, document)?;
    let found = crate::kinds::classify(lines.iter().map(String::as_str));
    let terms = found
        .signals
        .iter()
        .any(|signal| crate::kinds::TERMS.contains(signal));
    let unclear_to_invoice =
        matches!(kind, Kind::Other | Kind::Unknown) && found.kind == Kind::Invoice;
    let changes = found.kind != kind
        && (kind != Kind::Invoice || terms)
        && (found.kind.is_paper()
            || unclear_to_invoice
            || matches!(found.kind, Kind::Payslip | Kind::Receipt | Kind::Other));
    if !changes {
        return Ok(kind);
    }
    crate::documents::set_kind(conn, document, found.kind, &found.signals)?;
    Ok(found.kind)
}

/// The sender the document shows, the employer for a payslip.
fn sender_of(conn: &Connection, document: i64) -> rusqlite::Result<Option<String>> {
    let chosen = crate::checks::chosen(&crate::checks::values(conn, document)?);
    Ok(chosen
        .get("sender")
        .or_else(|| chosen.get("employer"))
        .map(|seen| seen.value.clone()))
}

/// Reads one document again and lets what hangs on its values follow. Returns whether its sender
/// changed, so its party is found anew.
fn read_again(
    conn: &Connection,
    document: i64,
    kind: Kind,
    now: Timestamp,
) -> rusqlite::Result<bool> {
    let sender_before = sender_of(conn, document)?;
    read_document(conn, document, kind, now)?;
    model::drop_refused_numbers(conn, document)?;
    // The owner's sender counts before any reader, so it never changes here.
    let sender_changed = sender_of(conn, document)? != sender_before;
    if sender_changed {
        conn.execute(
            "UPDATE documents SET party_id = NULL WHERE id = ?1",
            [document],
        )?;
    }
    // A filed document follows its template with what was read now, a name the owner gave
    // stays (`name_document`).
    let filed: bool = conn.query_row(
        "SELECT state = 'filed' FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )?;
    if filed {
        crate::naming::name_document(conn, document)?;
    }
    // A waiting document is checked again with what was read now, unless the owner holds it.
    conn.execute(
        "UPDATE documents SET state = 'open' WHERE id = ?1 AND state = 'waiting'
         AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = ?1 AND v.reader = 'owner' AND v.field = 'hold' AND v.value = '1')",
        [document],
    )?;
    Ok(sender_changed)
}

#[cfg(test)]
mod tests;
