//! Finding a document by what stands in it: its name, its sender, its invoice or order number, its amount as the
//! owner types it ("119", "119,00"), and every word of its pages through the FTS5 index of `0028_search.sql`. The
//! core searches, the window only shows what was found.

use std::collections::HashSet;

use rusqlite::{Connection, params};

use crate::money::Cents;

pub mod quick;

/// A document found, and the line of a page that matched when it was found by its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub document: i64,
    pub page: Option<u32>,
    pub line: Option<String>,
}

pub const MAX_DOCUMENTS: usize = 200;

/// The fields a search looks at besides the text: who sent it and its numbers.
const NAMED: [&str; 4] = ["sender", "employer", "invoice_number", "order_number"];
/// The amounts a typed amount is compared with.
const AMOUNTS: [&str; 5] = ["gross", "net", "brutto", "netto", "vat"];

/// The stored lines first, then the mended lines of a text split inside its words.
const LINE_TABLES: [&str; 2] = ["page_lines", "page_lines_mended"];

/// Every document that fits the search, the ones found by name, sender, number or amount first, then those found by
/// the text of their pages, each once, at most `limit`.
pub fn documents(conn: &Connection, text: &str, limit: usize) -> rusqlite::Result<Vec<Hit>> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let mut found = Once::default();
    for document in by_name_or_number(conn, text)? {
        found.add(document, None, None);
    }
    if let Some(cents) = typed_amount(text) {
        for document in by_amount(conn, cents)? {
            found.add(document, None, None);
        }
    }
    if let Some(query) = fts_query(text) {
        for table in LINE_TABLES {
            for line in lines_matching(conn, table, &query, limit)? {
                found.add(line.document, Some(line.page), Some(line.text));
            }
        }
    }
    found.hits.truncate(limit);
    Ok(found.hits)
}

/// An amount as the owner types it into a search, with or without "€".
pub(crate) fn typed_amount(text: &str) -> Option<Cents> {
    Cents::parse_de(text.trim_end_matches('€').trim()).ok()
}

/// Writes the lines of a document that mending changes in place of those it had, so a PDF split inside its words is
/// found by its words. A document read whole writes none.
pub fn mend_lines(conn: &Connection, document: i64) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM page_lines_mended WHERE document_id = ?1",
        [document],
    )?;
    let lines: Vec<StoredLine> = conn
        .prepare(
            "SELECT page, line, text FROM page_lines WHERE document_id = ?1 ORDER BY page, line",
        )?
        .query_map([document], |row| {
            Ok(StoredLine {
                page: row.get(0)?,
                line: row.get(1)?,
                text: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mended = crate::readers::mend::mended(lines.iter().map(|line| line.text.clone()).collect());
    let mut insert = conn.prepare(
        "INSERT INTO page_lines_mended (document_id, page, line, text) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for (stored, mended) in lines.iter().zip(mended) {
        if stored.text != mended {
            insert.execute(params![document, stored.page, stored.line, mended])?;
        }
    }
    Ok(())
}

/// For an archive whose lines were stored without their mended ones.
pub fn mend_all(conn: &Connection) -> rusqlite::Result<()> {
    let documents: Vec<i64> = conn
        .prepare("SELECT DISTINCT document_id FROM page_lines")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for document in documents {
        mend_lines(conn, document)?;
    }
    Ok(())
}

/// The hits of a search, each document once, the first way it was found.
#[derive(Default)]
struct Once {
    hits: Vec<Hit>,
    seen: HashSet<i64>,
}

impl Once {
    fn add(&mut self, document: i64, page: Option<u32>, line: Option<String>) {
        if self.seen.insert(document) {
            self.hits.push(Hit {
                document,
                page,
                line,
            });
        }
    }
}

fn quoted(fields: &[&str]) -> String {
    fields
        .iter()
        .map(|field| format!("'{field}'"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Names, senders and numbers fold as the quick search folds them.
fn by_name_or_number(conn: &Connection, text: &str) -> rusqlite::Result<Vec<i64>> {
    let fits = ["d.name", "d.original_name", "v.printed", "v.value"]
        .map(|column| format!("{} LIKE ?1 ESCAPE '\\'", quick::folded(column)))
        .join(" OR ");
    conn.prepare(&format!(
        "SELECT DISTINCT d.id FROM documents d LEFT JOIN field_values v ON v.document_id = d.id AND v.field IN ({})
             WHERE {fits}
             ORDER BY d.imported_at DESC, d.id DESC",
        quoted(&NAMED)
    ))?
    .query_map([quick::like_pattern(text)], |row| row.get(0))?
    .collect()
}

fn by_amount(conn: &Connection, cents: Cents) -> rusqlite::Result<Vec<i64>> {
    conn.prepare(&format!(
        "SELECT DISTINCT document_id FROM field_values WHERE field IN ({}) AND (value = ?1 OR value = ?2)",
        quoted(&AMOUNTS)
    ))?
    .query_map(
        params![cents.value().to_string(), (-cents.value()).to_string()],
        |row| row.get(0),
    )?
    .collect()
}

/// The words of the search as an FTS5 query: each a prefix, all of them needed.
fn fts_query(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        // No word holds a quotation mark after the split. Should the split change, none may end the phrase.
        .map(|word| format!("\"{}\"*", word.replace('"', "")))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

struct MatchedLine {
    document: i64,
    page: u32,
    text: String,
}

/// The first matching line of each document, the newest documents first, at most `limit` of them: a cut of the lines
/// would let the many lines of new documents hide an old one.
fn lines_matching(
    conn: &Connection,
    table: &str,
    query: &str,
    limit: usize,
) -> rusqlite::Result<Vec<MatchedLine>> {
    // A bound too large for its type is no bound.
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    conn.prepare(&format!(
        "SELECT document_id, page, text FROM (
             SELECT l.document_id, l.page, l.text,
                    row_number() OVER (PARTITION BY l.document_id ORDER BY l.page, l.line) AS nth
             FROM {table}_fts f JOIN {table} l ON l.rowid = f.rowid WHERE {table}_fts MATCH ?1)
         WHERE nth = 1 ORDER BY document_id DESC LIMIT ?2"
    ))?
    .query_map(params![query, limit], |row| {
        Ok(MatchedLine {
            document: row.get(0)?,
            page: row.get(1)?,
            text: row.get(2)?,
        })
    })?
    .collect()
}

struct StoredLine {
    page: i64,
    line: i64,
    text: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::{self, Opened};
    use crate::testing;

    fn document(conn: &Connection, number: u8, name: &str, lines: &[&str]) -> i64 {
        conn.execute(
            "INSERT INTO documents (sha256, file_type, kind, original_name, name, size_bytes, source, imported_at, state)
             VALUES (?1, 'pdf', 'invoice', ?2, ?3, 1, 'dialog', ?4, 'filed')",
            params![format!("{number:064x}"), format!("d{number}.pdf"), name, format!("2026-03-0{number}T08:00:00Z")],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO pages (document_id, number, width, height) VALUES (?1, 1, 595.0, 842.0), (?1, 2, 595.0, 842.0)",
            [id],
        )
        .unwrap();
        for (at, text) in lines.iter().enumerate() {
            let page = if at < 2 { 1 } else { 2 };
            conn.execute(
                "INSERT INTO page_lines (document_id, page, line, text, left, bottom, right, top) VALUES (?1, ?2, ?3, ?4, 0, 0, 1, 1)",
                params![id, page, i64::try_from(at).unwrap() + 1, text],
            )
            .unwrap();
        }
        id
    }

    fn value(conn: &Connection, document: i64, field: &str, printed: &str, value: &str) {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, ?2, ?3, ?4, 'code:3', 'x')",
            params![document, field, printed, value],
        )
        .unwrap();
    }

    #[test]
    fn a_document_is_found_by_its_text_its_number_its_sender_and_its_amount() {
        let dir = tempfile::tempdir().unwrap();
        let Opened::Ready(ready) =
            archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
        else {
            panic!("not ready")
        };
        let conn = ready.connection();
        let music = document(
            conn,
            1,
            "Rechnung Beispiel Musik",
            &[
                "Beispiel Musik GmbH",
                "Musterstraße 1",
                "Pos. 1 Gitarrensaiten",
            ],
        );
        value(
            conn,
            music,
            "sender",
            "Beispiel Musik GmbH",
            "Beispiel Musik GmbH",
        );
        value(conn, music, "invoice_number", "R-2026-0815", "R-2026-0815");
        value(conn, music, "gross", "119,00", "11900");
        let bakery = document(
            conn,
            2,
            "Quittung Bäckerei",
            &["Bäckerei Müller", "Brötchen 3,20"],
        );
        value(conn, bakery, "gross", "3,20", "320");

        let ids = |text: &str| {
            documents(conn, text, MAX_DOCUMENTS)
                .unwrap()
                .iter()
                .map(|hit| hit.document)
                .collect::<Vec<_>>()
        };
        let saiten = documents(conn, "gitarre", MAX_DOCUMENTS).unwrap();
        assert_eq!(
            saiten,
            [Hit {
                document: music,
                page: Some(2),
                line: Some("Pos. 1 Gitarrensaiten".into())
            }]
        );
        assert_eq!(ids("0815"), [music]);
        assert_eq!(ids("Beispiel Musik"), [music]);
        assert_eq!(ids("119"), [music]);
        assert_eq!(ids("119,00 €"), [music]);
        assert_eq!(ids("3,20"), [bakery]);
        assert_eq!(ids("muller"), [bakery]);
        assert_eq!(ids("Müller"), [bakery]);
        assert_eq!(ids("brotchen"), [bakery]);
        assert_eq!(ids("Musterstraße"), [music]);
        assert!(ids("Kündigung").is_empty());
        assert!(ids("   ").is_empty());
        conn.execute("DELETE FROM page_lines WHERE document_id = ?1", [bakery])
            .unwrap();
        assert!(ids("muller").is_empty());
    }

    /// The lines of a PDF split inside its words.
    fn split_page() -> crate::pages::PageText {
        let texts = [
            "I nvoice  n u mber  ABCD12 -0001",
            "Date  d u e  M a rch  1 4 2027",
            "Beisp iel  Ve rlag  S u btota l  €1 1 .00",
        ];
        crate::pages::PageText {
            number: 1,
            width: 595.0,
            height: 842.0,
            lines: texts
                .iter()
                .cycle()
                .take(9)
                .map(|text| crate::pages::Line {
                    text: (*text).into(),
                    left: 0.0,
                    bottom: 0.0,
                    right: 1.0,
                    top: 1.0,
                })
                .collect(),
        }
    }

    #[test]
    fn a_text_split_inside_its_words_is_found_by_its_words() {
        let dir = tempfile::tempdir().unwrap();
        let Opened::Ready(ready) =
            archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
        else {
            panic!("not ready")
        };
        let conn = ready.connection();
        let split = document(conn, 1, "Rechnung 1", &[]);
        crate::documents::save_pages(conn, split, &[split_page()], "text").unwrap();
        let whole = document(conn, 2, "Rechnung 2", &["Rechnung Beispiel Verlag"]);
        let found = documents(conn, "Subtotal", MAX_DOCUMENTS).unwrap();
        assert_eq!(
            found,
            [Hit {
                document: split,
                page: Some(1),
                line: Some("Beispiel Verlag Subtotal €11.00".into())
            }],
            "found by the mended line, which it shows"
        );
        let ids: Vec<i64> = documents(conn, "Verlag", MAX_DOCUMENTS)
            .unwrap()
            .iter()
            .map(|hit| hit.document)
            .collect();
        assert_eq!(ids, [whole, split], "the stored text first");
        let mended = |document: i64| -> i64 {
            conn.query_row(
                "SELECT count(*) FROM page_lines_mended WHERE document_id = ?1",
                [document],
                |row| row.get(0),
            )
            .unwrap()
        };
        assert_eq!(mended(split), 9);
        mend_lines(conn, whole).unwrap();
        assert_eq!(mended(whole), 0, "a text read whole writes no mended line");
        crate::documents::save_pages(conn, split, &[split_page()], "text").unwrap();
        assert_eq!(mended(split), 9);
        crate::documents::delete_rows(conn, dir.path(), split).unwrap();
        assert_eq!(mended(split), 0);
        assert!(
            documents(conn, "Subtotal", MAX_DOCUMENTS)
                .unwrap()
                .is_empty()
        );
    }

    fn ready_archive(dir: &std::path::Path) -> archive::Archive {
        let Opened::Ready(ready) =
            archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap()
        else {
            panic!("not ready")
        };
        ready
    }

    #[test]
    fn a_name_a_sender_and_a_number_are_found_folded_as_the_owner_types_them() {
        let dir = tempfile::tempdir().unwrap();
        let ready = ready_archive(dir.path());
        let conn = ready.connection();
        let doctor = document(conn, 3, "Rechnung ÄRZTEHAUS", &[]);
        let bakery = document(conn, 4, "Quittung", &[]);
        value(conn, bakery, "sender", "BÄCKEREI MÜLLER", "BÄCKEREI MÜLLER");
        let ids = |text: &str| {
            documents(conn, text, MAX_DOCUMENTS)
                .unwrap()
                .iter()
                .map(|hit| hit.document)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids("arztehaus"), [doctor]);
        assert_eq!(ids("backerei muller"), [bakery]);
    }

    #[test]
    fn a_typed_underscore_is_the_letter_itself() {
        let dir = tempfile::tempdir().unwrap();
        let ready = ready_archive(dir.path());
        let conn = ready.connection();
        let bill = document(conn, 3, "Rechnung", &[]);
        value(conn, bill, "invoice_number", "RX2026", "RX2026");
        assert!(documents(conn, "R_2026", MAX_DOCUMENTS).unwrap().is_empty());
    }

    #[test]
    fn many_lines_of_new_documents_hide_no_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let ready = ready_archive(dir.path());
        let conn = ready.connection();
        let old = document(conn, 3, "Alt", &["Gitarrensaiten"]);
        let new = document(conn, 4, "Neu", &[]);
        for line in 1..=2001 {
            conn.execute(
                "INSERT INTO page_lines (document_id, page, line, text, left, bottom, right, top) VALUES (?1, 1, ?2, 'Gitarrensaiten', 0, 0, 1, 1)",
                params![new, line],
            )
            .unwrap();
        }
        let found: Vec<i64> = documents(conn, "gitarrensaiten", MAX_DOCUMENTS)
            .unwrap()
            .iter()
            .map(|hit| hit.document)
            .collect();
        assert_eq!(found, [new, old]);
    }

    #[test]
    fn an_archive_of_before_is_mended_once_at_its_start() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(archive::FILE_NAME);
        {
            let Opened::Ready(old) = archive::open_before(&path, testing::t0(), 41).unwrap() else {
                panic!("not ready")
            };
            let conn = old.connection();
            let split = document(conn, 1, "Rechnung 1", &[]);
            for (line, text) in split_page().lines.iter().enumerate() {
                conn.execute(
                    "INSERT INTO page_lines (document_id, page, line, text, left, bottom, right, top) VALUES (?1, 1, ?2, ?3, 0, 0, 1, 1)",
                    params![split, i64::try_from(line).unwrap() + 1, text.text],
                )
                .unwrap();
            }
            assert!(
                documents(conn, "Subtotal", MAX_DOCUMENTS).is_err(),
                "no mended index before"
            );
        }
        let Opened::Ready(ready) = archive::open(&path, testing::t0()).unwrap() else {
            panic!("not ready")
        };
        let found = documents(ready.connection(), "Subtotal", MAX_DOCUMENTS).unwrap();
        assert_eq!(
            found.iter().map(|hit| hit.document).collect::<Vec<_>>(),
            [1]
        );
    }
}
