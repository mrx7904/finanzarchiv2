//! The reader of statements: on the corpus each statement of a known layout with its balances and bookings, on a
//! copy of the owner's database and on copies of the owner's CSV files how many are read and add up.

use std::fs;
use std::path::Path;

use finanzarchiv2_lib::money::Cents;
use finanzarchiv2_lib::pdf::Pdfium;
use finanzarchiv2_lib::statements::{self, layout_b};
use finanzarchiv2_lib::{documents, kinds, readers};
use serde_json::{Value, json};

use crate::model::Source;
use crate::open::{document_ids, open_read_only};
use crate::tally::{Tallies, count, documents, line_of, reader_lines, report, write};

pub fn measure_statements(pdfium: &Pdfium, source: &Source, out: &Path) {
    let (name, tallies, path) = match source {
        Source::Archive(database) => (
            "archive",
            statements_in_archive(database),
            out.join("private").join("archive-statements.json"),
        ),
        Source::Corpus(corpus) => (
            "synthetic",
            statements_in_corpus(pdfium, corpus),
            out.join("synthetic-statements.json"),
        ),
    };
    let mut result = report(name, &tallies);
    result["reader"] = json!("statements");
    write(&path, &result);
}

/// How many statements of a copy of the owner's database are read, add up and have bookings. Counts only.
fn statements_in_archive(database: &Path) -> Tallies {
    let mut tallies = Tallies::new();
    let Ok(conn) = open_read_only(database) else {
        eprintln!("Die Kopie ließ sich nicht öffnen");
        std::process::exit(1);
    };
    let mut bookings = 0_u32;
    for id in document_ids(&conn) {
        let texts = documents::lines_of(&conn, id).unwrap_or_default();
        if kinds::classify(texts.iter().map(String::as_str)).kind != kinds::Kind::Statement {
            continue;
        }
        let read = statements::read(&readers::lines_of(&conn, id).unwrap_or_default());
        count(&mut tallies, "statement.read", read.is_some());
        let Some(statement) = read else { continue };
        count(
            &mut tallies,
            "statement.adds up",
            statement.difference() == Some(Cents::ZERO),
        );
        count(
            &mut tallies,
            "statement.has bookings",
            !statement.bookings.is_empty(),
        );
        bookings += u32::try_from(statement.bookings.len()).unwrap_or(0);
        for booking in &statement.bookings {
            count(
                &mut tallies,
                "booking.with other side",
                booking.other_side.is_some(),
            );
        }
    }
    println!("  {bookings} Buchungen");
    tallies
}

/// Each statement of a known layout read with its balances and every booking right, one of an unknown layout read
/// as none.
fn statements_in_corpus(pdfium: &Pdfium, corpus: &Path) -> Tallies {
    let mut tallies = Tallies::new();
    for (pdf, truth) in documents(corpus) {
        if truth["kind"] != "statement" {
            continue;
        }
        let read = statements::read(&reader_lines(pdfium, &pdf));
        let known = truth["layout"].is_string();
        count(
            &mut tallies,
            "statement.layout known",
            read.is_some() == known,
        );
        let Some(statement) = read else { continue };
        let truth_cents = |key: &str| truth["cents"][key].as_i64();
        count(
            &mut tallies,
            "statement.opening",
            Some(statement.opening.value()) == truth_cents("opening"),
        );
        count(
            &mut tallies,
            "statement.closing",
            Some(statement.closing.value()) == truth_cents("closing"),
        );
        count(
            &mut tallies,
            "statement.iban",
            statement.iban
                == truth["fields"]["iban"]
                    .as_str()
                    .unwrap_or("")
                    .replace(' ', ""),
        );
        count(
            &mut tallies,
            "statement.adds up",
            statement.difference() == Some(Cents::ZERO),
        );
        let expected = truth["bookings"].as_array().cloned().unwrap_or_default();
        count(
            &mut tallies,
            "statement.booking count",
            expected.len() == statement.bookings.len(),
        );
        for (index, want) in expected.iter().enumerate() {
            count_booking(&mut tallies, statement.bookings.get(index), want);
        }
    }
    tallies
}

fn count_booking(tallies: &mut Tallies, got: Option<&statements::Booking>, want: &Value) {
    count(
        tallies,
        "booking.day",
        got.is_some_and(|got| {
            got.day.strftime("%d.%m.%Y").to_string() == want["date"].as_str().unwrap_or("")
        }),
    );
    count(
        tallies,
        "booking.amount",
        got.is_some_and(|got| Some(got.amount.value()) == want["cents"].as_i64()),
    );
    count(
        tallies,
        "booking.other side",
        got.is_some_and(|got| got.other_side.as_deref() == want["party"].as_str()),
    );
    count(
        tallies,
        "booking.kind",
        got.is_some_and(|got| Some(got.kind.as_str()) == want["kind"].as_str()),
    );
}

/// The reader of layout B on copies of the owner's CSV files: which read as a statement, which add up, how many
/// bookings. Counts only.
pub fn measure_csv(folder: &Path, out: &Path) {
    let mut tallies = Tallies::new();
    let mut bookings = 0_usize;
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("csv"))
        {
            continue;
        }
        let bytes = fs::read(&path).unwrap_or_default();
        let detected = documents::FileType::detect(&bytes) == Some(documents::FileType::Csv);
        let text = layout_b::decode(&bytes);
        let lines: Vec<readers::Line> = layout_b::lines_of(&text)
            .iter()
            .map(|line| line_of(1, line))
            .collect();
        let read = statements::read(&lines);
        count(&mut tallies, "csv.taken at the door", detected);
        count(&mut tallies, "csv.read", read.is_some());
        count(
            &mut tallies,
            "csv.adds up",
            read.as_ref().and_then(|statement| statement.difference()) == Some(Cents::ZERO),
        );
        bookings += read.map_or(0, |statement| statement.bookings.len());
    }
    println!("  {bookings} Buchungen");
    let mut result = report("files", &tallies);
    result["reader"] = json!("csv");
    result["bookings"] = json!(bookings);
    write(&out.join("private").join("files-csv.json"), &result);
}
