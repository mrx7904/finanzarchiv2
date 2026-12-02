//! Readers turn the text of a document into values with their source (FA-15, #11). Code, the
//! e-invoice XML, the local model and the page image are readers side by side, measured alike
//! (knowledge/decision-reading.md).

pub mod e_invoice;
pub mod image;
pub mod invoice;
pub mod means;
pub mod mend;
pub mod model;
pub mod name;
pub mod paper;
pub mod parse;
pub mod paypal;
pub mod payslip;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, params};

use crate::money::Cents;

/// Raised when a reader reads differently, so older documents are read again at the next start.
pub const READERS_VERSION: i64 = 18;

/// A line of a page with its place, as the stage `text` stored it.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub page: u32,
    pub text: String,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
    pub top: f64,
}

/// What a reader gets: the kind, the lines of every page, top to bottom, the XML of an e-invoice
/// when the PDF carries one, and the names of the parties the archive knows, the employers of the
/// payslips first, for the sender of a paper (#118).
#[derive(Debug, Clone, PartialEq)]
pub struct Input {
    pub kind: crate::kinds::Kind,
    pub lines: Vec<Line>,
    pub e_invoice: Option<Vec<u8>>,
    pub known: Vec<String>,
    /// The owner's names, as the moves between own accounts print them: a line with one of them and
    /// the address below it are the recipient's, never the sender's (#118).
    pub own: Vec<String>,
}

/// A value in its normalized form. Amounts are cents, dates are dates, the rest is text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Normalized {
    Cents(Cents),
    Date(Date),
    Percent(u32),
    Text(String),
}

impl Normalized {
    /// The form stored in `field_values.value`.
    pub fn stored(&self) -> String {
        match self {
            Self::Cents(cents) => cents.value().to_string(),
            Self::Date(date) => date.to_string(),
            Self::Percent(percent) => percent.to_string(),
            Self::Text(text) => text.clone(),
        }
    }
}

/// One value a reader found, as printed and normalized, with the line it stands on or the XML
/// element it comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct Value {
    pub field: &'static str,
    pub printed: String,
    pub value: Normalized,
    pub line: Option<Line>,
    pub element: Option<String>,
    /// The page a value was read from as an image, when it has no line (#15).
    pub page: Option<u32>,
}

impl Value {
    /// A value from an element of the XML of an e-invoice, named by its path below the root.
    pub fn in_element(
        field: &'static str,
        printed: impl Into<String>,
        value: Normalized,
        element: impl Into<String>,
    ) -> Self {
        Self {
            field,
            printed: printed.into(),
            value,
            line: None,
            element: Some(element.into()),
            page: None,
        }
    }

    pub fn on(
        field: &'static str,
        printed: impl Into<String>,
        value: Normalized,
        line: &Line,
    ) -> Self {
        Self {
            field,
            printed: printed.into(),
            value,
            line: Some(line.clone()),
            element: None,
            page: None,
        }
    }
}

pub trait Reader {
    /// The name stored with each value, for example `code:1`.
    fn name(&self) -> String;
    fn read(&self, input: &Input) -> Vec<Value>;
}

/// The lines of a document with their boxes, page after page.
pub fn lines_of(conn: &Connection, document: i64) -> rusqlite::Result<Vec<Line>> {
    let mut statement = conn.prepare(
        "SELECT page, text, left, bottom, right, top FROM page_lines WHERE document_id = ?1 ORDER BY page, line",
    )?;
    let lines = statement.query_map([document], |row| {
        Ok(Line {
            page: row.get(0)?,
            text: row.get(1)?,
            left: row.get(2)?,
            bottom: row.get(3)?,
            right: row.get(4)?,
            top: row.get(5)?,
        })
    })?;
    let mut lines: Vec<Line> = lines.collect::<rusqlite::Result<_>>()?;
    // A text layer split inside its words is read mended (#155), one that set letters twice once (#157).
    let texts: Vec<String> = mend::mended(lines.iter().map(|line| line.text.clone()).collect());
    for (line, text) in lines.iter_mut().zip(texts) {
        line.text = text;
    }
    // A date the text layer split is read as the one day it can be for the day the document
    // arrived (#169), so code and the model read the same date.
    if lines.iter().any(|line| crate::dates::has_split(&line.text))
        && let Some(arrived) = crate::dates::arrived(conn, document)?
    {
        for line in &mut lines {
            line.text = crate::dates::mend_split(&line.text, arrived);
        }
    }
    Ok(lines)
}

/// Replaces what the given readers read of a document, in any of their versions (`code:1` goes when
/// `code:2` reads). Values of other readers, the owner's above all, stay.
pub fn save(
    conn: &Connection,
    document: i64,
    readers: &[String],
    values: &[(String, Value)],
    now: Timestamp,
) -> rusqlite::Result<()> {
    for reader in readers {
        conn.execute(
            "DELETE FROM field_values WHERE document_id = ?1 AND (reader = ?2 OR reader LIKE ?3)",
            params![document, reader, format!("{}:%", family(reader))],
        )?;
    }
    let mut insert = conn.prepare(
        "INSERT INTO field_values (document_id, field, printed, value, reader, page, left, bottom, right, top, element, read_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
    )?;
    for (reader, value) in values {
        let line = value.line.as_ref();
        insert.execute(params![
            document,
            value.field,
            value.printed,
            value.value.stored(),
            reader,
            line.map(|l| l.page).or(value.page),
            line.map(|l| l.left),
            line.map(|l| l.bottom),
            line.map(|l| l.right),
            line.map(|l| l.top),
            value.element,
            now.to_string()
        ])?;
    }
    Ok(())
}

/// A postcode with its town at the start of a line: the last line of an address.
static POSTCODE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"(?i)^\s*(?:d-)?\d{5}\s+\p{L}")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// The words of a name or a line as they are compared: lower case, letters and figures, without
/// legal forms.
fn name_words(text: &str) -> Vec<String> {
    const FORMS: &[&str] = &[
        "gmbh", "ggmbh", "mbh", "ag", "se", "kg", "co", "ohg", "ev", "eg", "ug", "kgaa", "gbr",
    ];
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty() && !FORMS.contains(word))
        .map(str::to_owned)
        .collect()
}

/// Whether a line names someone (#118): the first two words of the name stand side by side in it,
/// or its only word of five letters or more does. A name a line breaks after two words is found.
pub(crate) fn names_in(line: &str, name: &str) -> bool {
    let wanted = name_words(name);
    let wanted = &wanted[..wanted.len().min(2)];
    match wanted {
        [] => false,
        [one] if one.chars().count() < 5 => false,
        _ => name_words(line)
            .windows(wanted.len())
            .any(|window| window == wanted),
    }
}

/// The lines of page 1 that address the recipient (#118): a salutation that stands alone and the
/// lines below it down to the postcode, at most four; and a line with one of the owner's names and
/// the lines below it down to the postcode, at most three.
pub(crate) fn recipient_lines(lines: &[Line], own: &[String]) -> std::collections::HashSet<usize> {
    let mut marked = std::collections::HashSet::new();
    let first: Vec<usize> = (0..lines.len()).filter(|at| lines[*at].page == 1).collect();
    for (place, at) in first.iter().enumerate() {
        let text = &lines[*at].text;
        let reach = if name::no_sender(text) == Some(true) {
            5
        } else if own.iter().any(|name| names_in(text, name)) {
            // A line of the other column may stand between the name and the street (#157).
            5
        } else {
            continue;
        };
        marked.insert(*at);
        let below = &first[place + 1..(place + reach).min(first.len())];
        match below
            .iter()
            .position(|next| POSTCODE.is_match(&lines[*next].text))
        {
            Some(end) => marked.extend(&below[..=end]),
            None if reach == 5 => marked.extend(below.first()),
            None => {}
        }
    }
    marked
}

/// The first line of page 1 that is no date, no amount, no label with a code, no more than six
/// words and does not start with one of the given words: on a letter the name of the sender stands
/// at the top. A salutation, a title, a label of the owner and an address are no sender, and
/// neither is the address of the recipient (#110, #118).
pub(crate) fn head_line<'a>(
    lines: &'a [Line],
    refused_starts: &[&str],
    own: &[String],
) -> Option<&'a Line> {
    let recipient = recipient_lines(lines, own);
    let head_of_mail = mail_head(lines);
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.page == 1)
        .find(|(at, line)| {
            *at >= head_of_mail
                && !recipient.contains(at)
                && name::no_sender(&line.text).is_none()
                && could_be_a_name(&line.text)
                && {
                    // A firm with its legal form may have a longer name (#157).
                    let name = name::clean(&line.text);
                    let words = name.split_whitespace().count();
                    words <= 6 || (words <= 9 && name::has_legal_form(&name))
                }
                && {
                    let lower = line.text.trim().to_lowercase();
                    !refused_starts.iter().any(|start| lower.starts_with(start))
                }
        })
        .map(|(_, line)| line)
}

/// The labels of the head of a mail kept as its text (#31), in the order it writes them.
const MAIL_HEAD: &[&str] = &["Von:", "An:", "Datum:", "Betreff:", "Anhänge:"];

/// How many lines the head of a mail kept as its text takes, 0 for any other document: the head is
/// never the head of a letter (#154).
pub(crate) fn mail_head(lines: &[Line]) -> usize {
    if !lines
        .first()
        .is_some_and(|line| line.text.starts_with("Von:"))
    {
        return 0;
    }
    lines
        .iter()
        .take_while(|line| MAIL_HEAD.iter().any(|label| line.text.starts_with(label)))
        .count()
}

/// The sender of a mail kept as its text: the name its "Von:" line shows, "Beispiel Shop" of
/// "Von: Beispiel Shop <noreply@example.com>" (#154). A line that shows only an address names nobody.
pub(crate) fn mail_sender(lines: &[Line]) -> Option<(String, &Line)> {
    if mail_head(lines) == 0 {
        return None;
    }
    let line = lines.first()?;
    let from = line.text.strip_prefix("Von:")?.trim();
    let shown = match from.split_once('<') {
        Some((shown, _)) => shown,
        None if from.contains('@') => return None,
        None => from,
    };
    let name = name::clean(shown.trim().trim_matches(['"', '\'']).trim());
    could_be_a_name(&name).then_some((name, line))
}

/// Whether a text could name a person or a firm: letters, and no date, no amount and no label with
/// a code (#103).
pub(crate) fn could_be_a_name(text: &str) -> bool {
    let text = text.trim();
    text.chars().filter(|c| c.is_alphabetic()).count() >= 3
        && parse::first_date(text).is_none()
        && parse::last_amount(text).is_none()
        && !parse::labelled_code(text)
}

/// The name of a reader without its version: `code` of `code:2`.
fn family(reader: &str) -> &str {
    reader.split_once(':').map_or(reader, |(family, _)| family)
}

/// The check that says whether the XML of an e-invoice could be read (`field_checks`).
pub const E_INVOICE_CHECK: &str = "e-invoice:readable";

/// The readers that fit a kind of document. The e-invoice reader gives nothing without an XML.
pub fn for_kind(kind: crate::kinds::Kind) -> Vec<Box<dyn Reader>> {
    match kind {
        crate::kinds::Kind::Invoice | crate::kinds::Kind::Receipt => {
            vec![
                Box::new(e_invoice::EInvoice),
                Box::new(invoice::InvoiceCode),
            ]
        }
        crate::kinds::Kind::Payslip => vec![Box::new(payslip::PayslipCode)],
        crate::kinds::Kind::Statement => vec![Box::new(crate::statements::StatementCode)],
        kind if kind.paper() => vec![Box::new(paper::PaperCode)],
        _ => Vec::new(),
    }
}

/// The names a paper's sender is looked for by (#118): the employers the payslips name, the most
/// often first, then the senders with a legal form of invoices and receipts. Each cleaned, at most
/// six words.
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
            let fits = name.split_whitespace().count() <= 6
                && (field == "employer" || name::has_legal_form(&name));
            if fits && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    Ok(names)
}

/// The owner's names (#118): the other sides of the moves between own accounts, printed at least
/// twice, of two to four words of letters. A payout of a wallet is no account of the owner's name
/// (#171), so its other side tells none.
pub fn own_names(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let sides: Vec<String> = conn
        .prepare(
            "SELECT b.other_side FROM bookings b
             WHERE b.other_side IS NOT NULL AND EXISTS (SELECT 1 FROM booking_pairs m
                 WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL AND m.rule <> ?1)
             GROUP BY lower(b.other_side) HAVING count(*) >= 2 ORDER BY count(*) DESC LIMIT 5",
        )?
        .query_map([crate::moves::RULE_WALLET], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(sides
        .into_iter()
        .map(|side| side.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|side| {
            let words: Vec<&str> = side.split_whitespace().collect();
            (2..=4).contains(&words.len())
                && words.iter().all(|word| {
                    word.chars()
                        .all(|c| c.is_alphabetic() || c == '-' || c == ',')
                })
        })
        .collect())
}

/// Runs the readers of the kind and stores their values with the version of the readers. An
/// attached e-invoice is read whatever the kind, and whether its XML could be read is a check.
pub fn read_document(
    conn: &Connection,
    document: i64,
    kind: crate::kinds::Kind,
    now: Timestamp,
) -> rusqlite::Result<usize> {
    let input = Input {
        kind,
        lines: lines_of(conn, document)?,
        e_invoice: e_invoice::attachment_of(conn, document)?,
        known: if kind.paper() {
            known_names(conn)?
        } else {
            Vec::new()
        },
        own: own_names(conn)?,
    };
    let mut readers = for_kind(kind);
    // A mail of PayPal is read by the reader of its payments, never by the one of invoices (#32).
    let mail: bool = conn
        .query_row(
            "SELECT file_type = 'mail' FROM documents WHERE id = ?1",
            [document],
            |row| row.get(0),
        )
        .unwrap_or(false);
    if mail && paypal::from_paypal(&input.lines) {
        readers = vec![Box::new(paypal::PayPalCode)];
    }
    let e_invoice_name = e_invoice::EInvoice.name();
    if input.e_invoice.is_some() && !readers.iter().any(|reader| reader.name() == e_invoice_name) {
        readers.insert(0, Box::new(e_invoice::EInvoice));
    }
    conn.execute(
        "DELETE FROM field_checks WHERE document_id = ?1 AND check_id = ?2",
        params![document, E_INVOICE_CHECK],
    )?;
    if let Some(xml) = &input.e_invoice {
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
    }
    // A statement's bookings go to their own tables (#20), a document of another kind keeps none.
    if kind == crate::kinds::Kind::Statement {
        crate::statements::store(conn, document, &input.lines, now)?;
        // Every booking gets its party (#25).
        crate::parties::assign(conn, now)?;
        // And the moves between own accounts are paired (#23).
        crate::moves::find(conn, now)?;
        // And the documents find the bookings that paid them (#24).
        crate::links::find(conn, now)?;
    } else {
        crate::statements::forget(conn, document)?;
    }
    let names: Vec<String> = readers.iter().map(|reader| reader.name()).collect();
    let values: Vec<(String, Value)> = readers
        .iter()
        .flat_map(|reader| {
            reader
                .read(&input)
                .into_iter()
                .map(move |value| (reader.name(), value))
        })
        .collect();
    save(conn, document, &names, &values, now)?;
    conn.execute(
        "UPDATE documents SET read_version = ?2 WHERE id = ?1",
        params![document, READERS_VERSION],
    )?;
    // A PayPal mail finds the seller's invoice it paid, an invoice its order (#32).
    crate::payments::pair(conn, now)?;
    crate::orders::match_invoices(conn)?;
    Ok(values.len())
}

/// Reads again every document an older version of the readers read. Returns how many.
pub fn read_outdated(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    use crate::kinds::Kind;
    let documents: Vec<(i64, String, String)> = conn
        .prepare("SELECT id, kind, kind_signals FROM documents WHERE text_state IS NOT NULL AND kind_signals IS NOT NULL AND read_version < ?1")?
        .query_map([READERS_VERSION], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let tx = conn.unchecked_transaction()?;
    let mut senders_changed = false;
    for (id, kind, signals) in &documents {
        let mut kind = Kind::from_code(kind);
        // A payslip the signals did not know and a certificate taken for a payslip find their kind
        // (#85), unless the owner chose it.
        // A payment mail of PayPal is a receipt by code, whatever kind the model gave its mail (#153).
        if kind != Kind::Receipt && signals != "[\"owner\"]" {
            let mail: bool = tx.query_row(
                "SELECT file_type = 'mail' FROM documents WHERE id = ?1",
                [id],
                |row| row.get(0),
            )?;
            if mail
                && paypal::read_payment(&lines_of(&tx, *id)?)
                    .is_some_and(|payment| payment.complete())
            {
                crate::documents::set_kind(&tx, *id, Kind::Receipt, &["paypal"])?;
                kind = Kind::Receipt;
            }
        }
        // So do terms of business taken for an invoice (#152).
        if matches!(
            kind,
            Kind::Other | Kind::Unknown | Kind::Payslip | Kind::Invoice
        ) && signals != "[\"owner\"]"
        {
            let lines = crate::documents::lines_of(&tx, *id)?;
            let found = crate::kinds::classify(lines.iter().map(String::as_str));
            let terms = found
                .signals
                .iter()
                .any(|signal| crate::kinds::TERMS.contains(signal));
            // A document of no clear kind may turn out an invoice once its text is mended (#155).
            let unclear_to_invoice =
                matches!(kind, Kind::Other | Kind::Unknown) && found.kind == Kind::Invoice;
            if found.kind != kind
                && (kind != Kind::Invoice || terms)
                && (found.kind.paper()
                    || unclear_to_invoice
                    || matches!(found.kind, Kind::Payslip | Kind::Receipt | Kind::Other))
            {
                crate::documents::set_kind(&tx, *id, found.kind, &found.signals)?;
                kind = found.kind;
            }
        }
        let sender_of = |conn: &Connection| -> rusqlite::Result<Option<String>> {
            let chosen = crate::checks::chosen(&crate::checks::values(conn, *id)?);
            Ok(chosen
                .get("sender")
                .or_else(|| chosen.get("employer"))
                .map(|seen| seen.value.clone()))
        };
        let sender_before = sender_of(&tx)?;
        read_document(&tx, *id, kind, now)?;
        model::drop_refused_numbers(&tx, *id)?;
        // A sender read otherwise finds its party anew (#103). The owner's sender counts before
        // any reader, so it never changes here.
        if sender_of(&tx)? != sender_before {
            tx.execute("UPDATE documents SET party_id = NULL WHERE id = ?1", [id])?;
            senders_changed = true;
        }
        // A filed document follows its template with what was read now, a name the owner gave
        // stays (`name_document`).
        let filed: bool = tx.query_row(
            "SELECT state = 'filed' FROM documents WHERE id = ?1",
            [id],
            |row| row.get(0),
        )?;
        if filed {
            crate::naming::name_document(&tx, *id)?;
        }
        // A waiting document is checked again with what was read now, unless the owner holds it.
        tx.execute(
            "UPDATE documents SET state = 'open' WHERE id = ?1 AND state = 'waiting'
             AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = ?1 AND v.reader = 'owner' AND v.field = 'hold' AND v.value = '1')",
            [id],
        )?;
    }
    if senders_changed {
        crate::parties::assign(&tx, now)?;
    }
    tx.commit()?;
    Ok(documents.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::{self, Opened};
    use crate::documents::{self, Outcome, Source};
    use crate::testing;

    fn ready(dir: &std::path::Path) -> archive::Archive {
        match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
            Opened::Ready(ready) => ready,
            other => panic!("{other:?}"),
        }
    }

    fn invoice(ready: &archive::Archive, root: &std::path::Path) -> i64 {
        let bytes = testing::pdf(&[
            "Beispiel Stadtwerke GmbH",
            "Rechnungsnummer R-7",
            "Umsatzsteuer 19 % 1,90",
            "Rechnungsbetrag 11,90",
        ]);
        let Outcome::Added { id } = documents::import_bytes(
            ready.connection(),
            root,
            Some(testing::pdfium()),
            &bytes,
            "r.pdf",
            Source::Dialog,
            testing::t0(),
        ) else {
            panic!("not added")
        };
        let read = crate::pages::read(testing::pdfium(), &bytes).unwrap();
        documents::save_pages(ready.connection(), id, &read, "text").unwrap();
        id
    }

    #[test]
    fn a_value_without_a_reader_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let ready = ready(dir.path());
        let id = invoice(&ready, &dir.path().join("Archiv"));
        let refused = ready.connection().execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, 'gross', '1,00', '100', '', 'x')",
            [id],
        );
        assert!(refused.is_err(), "an empty reader must be refused");
    }

    #[test]
    fn reading_stores_each_value_with_its_line_and_keeps_the_owners() {
        let dir = tempfile::tempdir().unwrap();
        let ready = ready(dir.path());
        let id = invoice(&ready, &dir.path().join("Archiv"));
        let conn = ready.connection();
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, 'gross', '11,90', '1190', 'owner', 'x')",
            [id],
        )
        .unwrap();
        assert!(read_document(conn, id, crate::kinds::Kind::Invoice, testing::t0()).unwrap() >= 4);
        assert!(
            read_document(conn, id, crate::kinds::Kind::Invoice, testing::t0()).unwrap() >= 4,
            "reading again replaces, never doubles"
        );
        let (printed, page, top): (String, i64, f64) = conn
            .query_row("SELECT printed, page, top FROM field_values WHERE document_id = ?1 AND field = 'gross' AND reader LIKE 'code:%'", [id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap();
        assert_eq!((printed.as_str(), page), ("11,90", 1));
        assert!(top > 0.0);
        let owners: i64 = conn
            .query_row(
                "SELECT count(*) FROM field_values WHERE reader = 'owner'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(owners, 1, "the owner's value stays");
        let doubled: i64 = conn
            .query_row("SELECT count(*) FROM field_values WHERE document_id = ?1 AND field = 'gross' AND reader LIKE 'code:%'", [id], |row| row.get(0))
            .unwrap();
        assert_eq!(doubled, 1);
    }

    #[test]
    fn a_newer_version_replaces_the_values_of_the_older_one() {
        let dir = tempfile::tempdir().unwrap();
        let ready = ready(dir.path());
        let id = invoice(&ready, &dir.path().join("Archiv"));
        let conn = ready.connection();
        conn.execute(            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, 'gross', '9,99', '999', 'code:1', 'x')",            [id],        )        .unwrap();
        read_document(conn, id, crate::kinds::Kind::Invoice, testing::t0()).unwrap();
        let old: i64 = conn
            .query_row(
                "SELECT count(*) FROM field_values WHERE reader = 'code:1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(old, 0);
    }
    #[test]
    fn the_attachments_of_older_pdfs_are_looked_for_once() {
        let dir = tempfile::tempdir().unwrap();
        let ready = ready(dir.path());
        let root = dir.path().join("Archiv");
        let bytes = testing::pdf_with_xml(
            &["Rechnungsnummer R-1"],
            "factur-x.xml",
            testing::E_INVOICE_XML,
        );
        let Outcome::Added { id } = documents::import_bytes(
            ready.connection(),
            &root,
            Some(testing::pdfium()),
            &bytes,
            "e.pdf",
            Source::Dialog,
            testing::t0(),
        ) else {
            panic!("not added")
        };
        let read = crate::pages::read(testing::pdfium(), &bytes).unwrap();
        documents::save_pages(ready.connection(), id, &read, "text").unwrap();
        let conn = ready.connection();
        assert_eq!(
            e_invoice::extract_missing(conn, &root, testing::pdfium()).unwrap(),
            1
        );
        assert_eq!(
            e_invoice::extract_missing(conn, &root, testing::pdfium()).unwrap(),
            0
        );
        let xml = e_invoice::attachment_of(conn, id).unwrap().unwrap();
        assert_eq!(xml, testing::E_INVOICE_XML.as_bytes());
    }
    #[test]
    fn documents_of_an_older_reader_are_read_again_once() {
        let dir = tempfile::tempdir().unwrap();
        let ready = ready(dir.path());
        let id = invoice(&ready, &dir.path().join("Archiv"));
        let conn = ready.connection();
        documents::set_kind(conn, id, crate::kinds::Kind::Invoice, &["rechnungsnummer"]).unwrap();
        assert_eq!(read_outdated(conn, testing::t0()).unwrap(), 1);
        assert_eq!(read_outdated(conn, testing::t0()).unwrap(), 0);
        let values: i64 = conn
            .query_row(
                "SELECT count(*) FROM field_values WHERE document_id = ?1",
                [id],
                |row| row.get(0),
            )
            .unwrap();
        assert!(values >= 4);
    }

    #[test]
    fn a_payment_mail_of_paypal_read_again_is_a_receipt_whatever_its_mail_was_called() {
        // Invented, in the shape of #153: the model called the mail a payslip, code knew no payee then.
        let dir = tempfile::tempdir().unwrap();
        let ready = ready(dir.path());
        let bytes = testing::pdf(&[
            "Von: service@paypal.de <service@paypal.de>",
            "Datum: 14.04.2026 09:30",
            "Betreff: Beleg für Ihre PayPal-Zahlung",
            "Zahlung an",
            "Beispiel Kino GmbH",
            "Summe 12,50 € EUR",
        ]);
        let Outcome::Added { id } = documents::import_bytes(
            ready.connection(),
            &dir.path().join("Archiv"),
            Some(testing::pdfium()),
            &bytes,
            "m.pdf",
            Source::Mail,
            testing::t0(),
        ) else {
            panic!("not added")
        };
        let read = crate::pages::read(testing::pdfium(), &bytes).unwrap();
        let conn = ready.connection();
        documents::save_pages(conn, id, &read, "mail").unwrap();
        conn.execute(
            "UPDATE documents SET file_type = 'mail' WHERE id = ?1",
            [id],
        )
        .unwrap();
        documents::set_kind(conn, id, crate::kinds::Kind::Payslip, &["mail:model"]).unwrap();
        // The model took the bank line of a refund for its number (#154).
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, 'invoice_number', 'Beispielbank eG Musterstadt ••1234', 'x', 'model:beispiel', 'x')",
            [id],
        )
        .unwrap();
        read_outdated(conn, testing::t0()).unwrap();
        let numbers: i64 = conn
            .query_row(
                "SELECT count(*) FROM field_values WHERE document_id = ?1 AND reader LIKE 'model:%'",
                [id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            numbers, 0,
            "a number refused now is dropped on reading again"
        );
        let kind: String = conn
            .query_row("SELECT kind FROM documents WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(kind, "receipt");
    }

    #[test]
    fn a_document_of_no_kind_read_again_may_turn_out_an_invoice() {
        let dir = tempfile::tempdir().unwrap();
        let ready = ready(dir.path());
        let id = invoice(&ready, &dir.path().join("Archiv"));
        let conn = ready.connection();
        documents::set_kind(conn, id, crate::kinds::Kind::Other, &[]).unwrap();
        read_outdated(conn, testing::t0()).unwrap();
        let kind: String = conn
            .query_row("SELECT kind FROM documents WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(kind, "invoice");
    }

    #[test]
    fn a_filed_invoice_read_again_follows_its_template_and_the_owners_name_stays() {
        let dir = tempfile::tempdir().unwrap();
        let ready = ready(dir.path());
        let root = dir.path().join("Archiv");
        let conn = ready.connection();
        let mut ids = Vec::new();
        for file in ["a.pdf", "b.pdf"] {
            let bytes = testing::pdf(&[
                "Rechnung",
                &format!("Zahlungsreferenznummer 1ABCDEF2GHIJK3L{}", ids.len()),
                "Verkauft von Beispiel Haendler GmbH",
                "Rechnungsdatum 10.11.2026",
                "Rechnungsnummer DE6ABCDEFGH",
                "Beschreibung Menge Preis",
                "Beispiel Grafikkarte 16 GB, PCIe 5.0 | B0ABCDEFGH 1 169,99",
                "Zahlbetrag 169,99",
            ]);
            let Outcome::Added { id } = documents::import_bytes(
                conn,
                &root,
                Some(testing::pdfium()),
                &bytes,
                file,
                Source::Dialog,
                testing::t0(),
            ) else {
                panic!("not added")
            };
            let read = crate::pages::read(testing::pdfium(), &bytes).unwrap();
            documents::save_pages(conn, id, &read, "text").unwrap();
            documents::set_kind(conn, id, crate::kinds::Kind::Invoice, &["rechnungsnummer"])
                .unwrap();
            // As the reader of version 7 read it: the reference as the sender.
            conn.execute(
                "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, 'sender', 'Zahlungsreferenznummer 1ABC', 'Zahlungsreferenznummer 1ABC', 'code:7', 'x')",
                [id],
            )
            .unwrap();
            conn.execute(
                "UPDATE documents SET state = 'filed', read_version = 7 WHERE id = ?1",
                [id],
            )
            .unwrap();
            crate::naming::name_document(conn, id).unwrap();
            ids.push(id);
        }
        crate::parties::assign(conn, testing::t0()).unwrap();
        crate::naming::rename(conn, ids[1], "Meine Grafikkarte").unwrap();
        assert_eq!(read_outdated(conn, testing::t0()).unwrap(), 2);
        let name = |id: i64| -> String {
            conn.query_row("SELECT name FROM documents WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .unwrap()
        };
        assert_eq!(
            name(ids[0]),
            "2026-11-10_Beispiel Haendler_Beispiel Grafikkarte 16 GB"
        );
        assert_eq!(name(ids[1]), "Meine Grafikkarte", "the owner's name stays");
        let party: String = conn
            .query_row(
                "SELECT p.name FROM documents d JOIN parties p ON p.id = d.party_id WHERE d.id = ?1",
                [ids[0]],
                |row| row.get(0),
            )
            .unwrap();
        assert!(party.contains("Haendler"), "{party}");
    }
}
