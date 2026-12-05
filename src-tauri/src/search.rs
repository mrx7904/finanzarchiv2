//! Finding a document by what stands in it (#62): its name, its sender, its invoice or order number, its amount as the
//! owner types it ("119", "119,00"), and every word of its pages through the FTS5 index of `0028_search.sql`. The
//! core searches, the window only shows what was found.

use std::collections::HashSet;

use rusqlite::{Connection, params};

use crate::money::Cents;

/// A document found, and the line of a page that matched when it was found by its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub document: i64,
    pub page: Option<u32>,
    pub line: Option<String>,
}

/// How many documents a search returns at most.
pub const MOST: usize = 200;

/// The fields a search looks at besides the text: who sent it and its numbers.
const NAMED: [&str; 4] = ["sender", "employer", "invoice_number", "order_number"];
/// The amounts a typed amount is compared with.
const AMOUNTS: [&str; 5] = ["gross", "net", "brutto", "netto", "vat"];

/// The words of the search as an FTS5 query: each a prefix, all of them needed.
fn fts_query(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| format!("\"{}\"*", word.replace('"', "")))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// Every document that fits the search, the ones found by name, sender, number or amount first, then those found by
/// the text of their pages, each once, at most `limit`.
pub fn documents(conn: &Connection, text: &str, limit: usize) -> rusqlite::Result<Vec<Hit>> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let mut found: Vec<Hit> = Vec::new();
    let mut seen: HashSet<i64> = HashSet::new();
    let mut add = |document: i64, page: Option<u32>, line: Option<String>, found: &mut Vec<Hit>| {
        if seen.insert(document) {
            found.push(Hit {
                document,
                page,
                line,
            });
        }
    };
    let like = format!("%{}%", text.replace('%', ""));
    let named: Vec<i64> = conn
        .prepare(&format!(
            "SELECT DISTINCT d.id FROM documents d LEFT JOIN field_values v ON v.document_id = d.id AND v.field IN ({})
             WHERE d.name LIKE ?1 OR d.original_name LIKE ?1 OR v.printed LIKE ?1 OR v.value LIKE ?1
             ORDER BY d.imported_at DESC, d.id DESC",
            NAMED.iter().map(|field| format!("'{field}'")).collect::<Vec<_>>().join(", ")
        ))?
        .query_map([&like], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for document in named {
        add(document, None, None, &mut found);
    }
    if let Ok(cents) = Cents::parse_de(text.trim_end_matches('€').trim()) {
        let by_amount: Vec<i64> = conn
            .prepare(&format!(
                "SELECT DISTINCT document_id FROM field_values WHERE field IN ({}) AND (value = ?1 OR value = ?2)",
                AMOUNTS.iter().map(|field| format!("'{field}'")).collect::<Vec<_>>().join(", ")
            ))?
            .query_map(params![cents.value().to_string(), (-cents.value()).to_string()], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for document in by_amount {
            add(document, None, None, &mut found);
        }
    }
    if let Some(query) = fts_query(text) {
        // The stored lines first, then the mended lines of a text split inside its words (#158).
        for table in ["page_lines", "page_lines_mended"] {
            let lines: Vec<(i64, u32, String)> = conn
                .prepare(&format!(
                    "SELECT l.document_id, l.page, l.text FROM {table}_fts f JOIN {table} l ON l.rowid = f.rowid
                     WHERE {table}_fts MATCH ?1 ORDER BY l.document_id DESC, l.page, l.line LIMIT 2000"
                ))?
                .query_map([&query], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (document, page, line) in lines {
                add(document, Some(page), Some(line), &mut found);
            }
        }
    }
    found.truncate(limit);
    Ok(found)
}

/// Writes the lines of a document that mending changes (#155) in place of those it had, so a PDF split inside its
/// words is found by its words (#158). A document read whole writes none.
pub fn mend_lines(conn: &Connection, document: i64) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM page_lines_mended WHERE document_id = ?1",
        [document],
    )?;
    let lines: Vec<(i64, i64, String)> = conn
        .prepare(
            "SELECT page, line, text FROM page_lines WHERE document_id = ?1 ORDER BY page, line",
        )?
        .query_map([document], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mended =
        crate::readers::mend::mended(lines.iter().map(|(_, _, text)| text.clone()).collect());
    let mut insert = conn.prepare(
        "INSERT INTO page_lines_mended (document_id, page, line, text) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for ((page, line, text), mended) in lines.iter().zip(mended) {
        if *text != mended {
            insert.execute(params![document, page, line, mended])?;
        }
    }
    Ok(())
}

/// Mends the lines of every document once, for an archive whose lines were stored before the search read them mended.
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

pub mod quick;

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
            documents(conn, text, MOST)
                .unwrap()
                .iter()
                .map(|hit| hit.document)
                .collect::<Vec<_>>()
        };
        // By the text of a page, on the page it stands on, with its line.
        let saiten = documents(conn, "gitarre", MOST).unwrap();
        assert_eq!(
            saiten,
            [Hit {
                document: music,
                page: Some(2),
                line: Some("Pos. 1 Gitarrensaiten".into())
            }]
        );
        // By number, by sender, by the amount as the owner types it.
        assert_eq!(ids("0815"), [music]);
        assert_eq!(ids("Beispiel Musik"), [music]);
        assert_eq!(ids("119"), [music]);
        assert_eq!(ids("119,00 €"), [music]);
        assert_eq!(ids("3,20"), [bakery]);
        // Umlauts folded both ways, and the ß as it is written.
        assert_eq!(ids("muller"), [bakery]);
        assert_eq!(ids("Müller"), [bakery]);
        assert_eq!(ids("brotchen"), [bakery]);
        assert_eq!(ids("Musterstraße"), [music]);
        // Nothing found, and nothing asked.
        assert!(ids("Kündigung").is_empty());
        assert!(ids("   ").is_empty());
        // A document deleted leaves the index with its lines.
        conn.execute("DELETE FROM page_lines WHERE document_id = ?1", [bakery])
            .unwrap();
        assert!(ids("muller").is_empty());
    }

    /// The lines of a PDF split inside its words, invented in the shapes of #155.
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
        let found = documents(conn, "Subtotal", MOST).unwrap();
        assert_eq!(
            found,
            [Hit {
                document: split,
                page: Some(1),
                line: Some("Beispiel Verlag Subtotal €11.00".into())
            }],
            "found by the mended line, which it shows"
        );
        let ids: Vec<i64> = documents(conn, "Verlag", MOST)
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
        // Read again, it writes its mended lines anew; deleted, it leaves none behind.
        crate::documents::save_pages(conn, split, &[split_page()], "text").unwrap();
        assert_eq!(mended(split), 9);
        crate::documents::delete_rows(conn, dir.path(), split).unwrap();
        assert_eq!(mended(split), 0);
        assert!(documents(conn, "Subtotal", MOST).unwrap().is_empty());
    }

    /// An archive whose lines were stored before migration 41 finds a split text after its next start.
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
                documents(conn, "Subtotal", MOST).is_err(),
                "no mended index before"
            );
        }
        let Opened::Ready(ready) = archive::open(&path, testing::t0()).unwrap() else {
            panic!("not ready")
        };
        let found = documents(ready.connection(), "Subtotal", MOST).unwrap();
        assert_eq!(
            found.iter().map(|hit| hit.document).collect::<Vec<_>>(),
            [1]
        );
    }
}
