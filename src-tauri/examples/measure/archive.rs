//! What the core makes of a copy of the owner's archive: the chat, the savings hints, the balances, the salary, the
//! recurring payments and the accounts. Counts only; where names are needed for the owner to check, they go to a
//! sample in `private/`.

use std::collections::BTreeMap;
use std::path::Path;

use finanzarchiv2_lib::evaluations::{self, Side};
use finanzarchiv2_lib::money::Cents;
use finanzarchiv2_lib::{
    accounts, balances, chat, hints, links, moves, ollama, parties, recurring, salary,
};
use serde_json::{Value, json};

use crate::open::{MODEL_BUDGET, open_copy, utc_today};
use crate::tally::{Tallies, Tally, count, report, write};

/// What a chat question should bring: an amount the core computes, or the fixed sentence.
enum Expected {
    Cents(i64),
    Nothing,
}

/// The chat, the copy migrated first and then asked on a read-only connection: whether each answer names the amount
/// the core computes, or the fixed sentence where there is nothing, and the time per answer. The answers go to
/// `private/`. Within the GPU budget, the model unloaded after.
pub fn measure_chat(model_name: &str, database: &Path, out: &Path) {
    let ready = open_copy(database);
    let Ok(model) = ollama::Ollama::from_env(model_name) else {
        eprintln!("Ollama ist nicht erreichbar");
        std::process::exit(1);
    };
    let today = utc_today();
    let questions = chat_questions(ready.connection());
    let path = ready.path().to_path_buf();
    let Ok(read_only) = chat::read_only(&path) else {
        eprintln!("Die Kopie ließ sich nicht lesend öffnen");
        std::process::exit(1);
    };
    let started = std::time::Instant::now();
    let mut right = 0;
    let mut asked = 0;
    let mut seconds = Vec::new();
    let mut answers = Vec::new();
    for (question, expected) in &questions {
        if started.elapsed() > MODEL_BUDGET {
            break;
        }
        let one = std::time::Instant::now();
        let answer = ask(&read_only, &model, question, today);
        seconds.push(one.elapsed().as_secs_f64());
        asked += 1;
        let ok = answered_right(
            answer.as_ref().ok().map(|answer| answer.text.as_str()),
            expected,
        );
        let (text, lookups) = match &answer {
            Ok(answer) => (answer.text.clone(), answer.lookups.clone()),
            Err(error) => (format!("Fehler: {error}"), Vec::new()),
        };
        right += u32::from(ok);
        println!(
            "  {}: {} in {:.1} s",
            if ok { "richtig" } else { "falsch" },
            lookups.len(),
            seconds.last().unwrap_or(&0.0)
        );
        answers
            .push(json!({ "question": question, "answer": text, "lookups": lookups, "right": ok }));
    }
    // The answers are counted, whatever becomes of the model after.
    let _ = model.unload();
    let mean =
        seconds.iter().sum::<f64>() / f64::from(u32::try_from(seconds.len().max(1)).unwrap_or(1));
    println!("  {right} von {asked} richtig, im Schnitt {mean:.1} s");
    write(
        &out.join("private").join("chat.json"),
        &json!({ "reader": "chat", "model": model_name, "asked": asked, "right": right, "mean_seconds": mean }),
    );
    write(
        &out.join("private").join("chat-answers.json"),
        &json!(answers),
    );
}

/// A question as the first of a chat, over every year.
fn ask(
    conn: &rusqlite::Connection,
    model: &ollama::Ollama,
    question: &str,
    today: jiff::civil::Date,
) -> Result<chat::Answer, chat::ChatError> {
    let asking = chat::Asking {
        question,
        history: &[],
        today,
        range: None,
    };
    chat::answer(conn, model, &asking)
}

/// The questions the archive can answer, each with what it should bring.
fn chat_questions(conn: &rusqlite::Connection) -> Vec<(&'static str, Expected)> {
    const MARCH: usize = 2;
    const OCTOBER: usize = 9;
    let year = |y: i32| evaluations::year(conn, y).ok();
    let category = |y: i32, name: &str| category_sum(conn, y, name);
    let total = balances::all(conn)
        .ok()
        .and_then(|balances| balances.total.last().map(|known| known.sum.value()));
    let questions: Vec<(&str, Option<Expected>)> = vec![
        (
            "Wie viel habe ich 2025 insgesamt ausgegeben?",
            year(2025).map(|e| Expected::Cents(e.total(Side::Spending).cents)),
        ),
        (
            "Was kam 2025 an Einnahmen herein?",
            year(2025).map(|e| Expected::Cents(e.total(Side::Income).cents)),
        ),
        (
            "Wie viel habe ich im März 2026 ausgegeben?",
            year(2026).map(|e| Expected::Cents(e.spending[MARCH].cents)),
        ),
        (
            "Was habe ich im Oktober 2025 ausgegeben?",
            year(2025).map(|e| Expected::Cents(e.spending[OCTOBER].cents)),
        ),
        (
            "Was habe ich 2025 für Lebensmittel ausgegeben?",
            category(2025, "Lebensmittel").map(Expected::Cents),
        ),
        (
            "Wie viel ging 2024 an Bankgebühren?",
            category(2024, "Bankgebühren").map(Expected::Cents),
        ),
        (
            "Wie hoch sind meine Ausgaben für Restaurant und Café 2025?",
            category(2025, "Restaurant und Café").map(Expected::Cents),
        ),
        (
            "Wie ist mein letzter Kontostand über alle Konten?",
            total.map(Expected::Cents),
        ),
        (
            "Wie viel Netto habe ich laut Lohnabrechnungen 2025 bekommen?",
            Some(Expected::Nothing),
        ),
        (
            "Habe ich ein Dokument zu einem Segelboot?",
            Some(Expected::Nothing),
        ),
    ];
    questions
        .into_iter()
        .filter_map(|(question, expected)| Some((question, expected?)))
        .collect()
}

/// What the year `y` spent on the category `name`, in cents.
fn category_sum(conn: &rusqlite::Connection, y: i32, name: &str) -> Option<i64> {
    let year = evaluations::year(conn, y).ok()?;
    year.categories
        .iter()
        .find(|p| p.name.as_deref() == Some(name))
        .map(|p| p.sum.cents)
}

/// Whether the text of an answer brings what was expected. An error of the chat (`None`) is never right.
fn answered_right(text: Option<&str>, expected: &Expected) -> bool {
    let Some(text) = text else {
        return false;
    };
    match expected {
        Expected::Cents(cents) => {
            let wanted = Cents::new(cents.abs()).to_string().replace(' ', "");
            text.replace([' ', '\u{a0}'], "").contains(&wanted)
        }
        Expected::Nothing => text == chat::NOTHING_FOUND || !text.contains(" €"),
    }
}

/// The savings hints, with the categories the archive has: how many of each kind. The lines go to a sample.
pub fn measure_hints(database: &Path, out: &Path) {
    let ready = open_copy(database);
    // As the app does at start: a PayPal booking belongs to its payee. A copy where that fails is counted as it is.
    let _ = parties::payees(ready.connection(), jiff::Timestamp::now());
    let found = hints::found(ready.connection(), utc_today()).unwrap_or_default();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for hint in &found {
        *counts.entry(hint.kind.code().to_owned()).or_default() += 1;
    }
    print_counts(&counts);
    println!("  {} Hinweise", found.len());
    write(
        &out.join("private").join("hints.json"),
        &json!({ "reader": "hints", "found": found.len(), "counts": counts }),
    );
    let sample: Vec<Value> = found.iter().map(|hint| json!({ "kind": hint.kind.code(), "subject": hint.subject, "line": hint.line, "bookings": hint.bookings.len() })).collect();
    write(
        &out.join("private").join("hints-sample.json"),
        &json!(sample),
    );
}

fn print_counts<T: std::fmt::Display>(counts: &BTreeMap<String, T>) {
    for (key, count) in counts {
        println!("  {key}: {count}");
    }
}

/// The balances over time: the balance counted at each statement's end against the bank's, and the days of the
/// series.
pub fn measure_balances(database: &Path, out: &Path) {
    let ready = open_copy(database);
    let started = std::time::Instant::now();
    let Ok(balances::Balances { accounts, total }) = balances::all(ready.connection()) else {
        eprintln!("Die Kontostände ließen sich nicht zählen");
        std::process::exit(1);
    };
    let seconds = started.elapsed().as_secs_f64();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    counts.insert("Konten mit Startsaldo".into(), accounts.len());
    counts.insert(
        "Tage aller Konten".into(),
        accounts.iter().map(|a| a.days.len()).sum(),
    );
    counts.insert("Tage der Summe".into(), total.len());
    let ends: Vec<_> = accounts
        .iter()
        .flat_map(|a| a.days.iter().filter(|d| d.bank.is_some()))
        .collect();
    counts.insert("Auszugsenden".into(), ends.len());
    counts.insert(
        "Auszugsende stimmt".into(),
        ends.iter().filter(|d| d.difference().is_none()).count(),
    );
    counts.insert(
        "Auszugsende weicht ab".into(),
        ends.iter().filter(|d| d.difference().is_some()).count(),
    );
    print_counts(&counts);
    println!("  {seconds:.2} s");
    write(
        &out.join("private").join("balances.json"),
        &json!({ "reader": "balances", "counts": counts, "seconds": seconds }),
    );
}

/// The salary: months with a payslip, missing months, months whose Netto has a booking and those that differ from
/// it.
pub fn measure_salary(database: &Path, out: &Path) {
    let ready = open_copy(database);
    let months = salary::months(ready.connection()).unwrap_or_default();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut insert = |key: &str, matching: &dyn Fn(&salary::Month) -> bool| {
        counts.insert(key.into(), months.iter().filter(|m| matching(m)).count());
    };
    insert("mit Abrechnung", &|m| !m.is_missing());
    insert("fehlt", &|m| m.is_missing());
    insert("mit Brutto und Netto", &|m| {
        m.amounts.contains_key("brutto") && m.amounts.contains_key("netto")
    });
    insert("Netto mit Buchung", &|m| m.paid.is_some());
    insert("Netto weicht ab", &|m| m.difference().is_some());
    insert("zwei Abrechnungen", &|m| m.payslips.len() > 1);
    for field in salary::PayslipField::ALL {
        let code = field.code();
        insert(&format!("Feld {code}"), &|m| m.amounts.contains_key(code));
    }
    counts.insert("Monate".into(), months.len());
    print_counts(&counts);
    write(
        &out.join("private").join("salary.json"),
        &json!({ "reader": "salary", "counts": counts }),
    );
}

/// The recurring payments: how many per rhythm and direction, how many ended and how many changed their amount. The
/// names go to a sample.
pub fn measure_recurring(database: &Path, out: &Path) {
    let ready = open_copy(database);
    // As the app does at start: a PayPal booking belongs to its payee. A copy where that fails is counted as it is.
    let _ = parties::payees(ready.connection(), jiff::Timestamp::now());
    let found = recurring::found(ready.connection(), utc_today()).unwrap_or_default();
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    for payment in &found {
        let direction = if payment.incoming { "ein" } else { "aus" };
        *counts
            .entry(format!("{} {direction}", payment.rhythm.name()))
            .or_default() += 1;
        if payment.ended {
            *counts.entry("beendet".to_owned()).or_default() += 1;
        }
        if payment.change.is_some() {
            *counts.entry("Betrag geändert".to_owned()).or_default() += 1;
        }
    }
    print_counts(&counts);
    println!("  {} gefunden", found.len());
    write(
        &out.join("private").join("recurring.json"),
        &json!({ "reader": "recurring", "found": found.len(), "counts": counts }),
    );
    let sample: Vec<Value> = found
        .iter()
        .map(|payment| json!({ "name": payment.name, "rhythm": payment.rhythm.name(), "incoming": payment.incoming, "cents": payment.cents, "since": payment.since.to_string(), "last": payment.last.to_string(), "ended": payment.ended, "change": payment.change_text() }))
        .collect();
    write(
        &out.join("private").join("recurring-sample.json"),
        &json!(sample),
    );
}

/// The balance of each account against the bank, the copy migrated and read again, then the parties, the moves
/// between own accounts and the links of documents.
pub fn measure_accounts(database: &Path, out: &Path) {
    let ready = open_copy(database);
    let conn = ready.connection();
    // As the app does at start. A copy where a step fails is counted as it is.
    let _ = finanzarchiv2_lib::documents::classify_missing(conn);
    let _ = finanzarchiv2_lib::readers::read_outdated(conn, jiff::Timestamp::now());
    let mut tallies = account_findings(conn);
    let count_sql = |sql: &str| -> u32 {
        conn.query_row(sql, [], |row| row.get::<_, u32>(0))
            .unwrap_or(0)
    };
    for (key, right, total) in [
        (
            "booking.with party",
            "SELECT count(*) FROM bookings WHERE party_id IS NOT NULL",
            "SELECT count(*) FROM bookings WHERE other_side IS NOT NULL",
        ),
        (
            "booking.with category",
            "SELECT count(*) FROM bookings b LEFT JOIN parties p ON p.id = b.party_id WHERE coalesce(b.category_id, p.category_id) IS NOT NULL",
            "SELECT count(*) FROM bookings",
        ),
        (
            "document.with party",
            "SELECT count(*) FROM documents WHERE party_id IS NOT NULL",
            FILED_TO_LINK,
        ),
    ] {
        tallies.insert(
            key.to_owned(),
            Tally {
                right: count_sql(right),
                total: count_sql(total),
            },
        );
    }
    count_moves(conn, &mut tallies, &count_sql);
    count_links(conn, &mut tallies, &count_sql);
    println!(
        "  {} Parteien, {} Schreibweisen, {} Kategorien",
        count_sql("SELECT count(*) FROM parties"),
        count_sql("SELECT count(*) FROM party_aliases"),
        count_sql("SELECT count(*) FROM categories")
    );
    let mut result = report("archive", &tallies);
    result["reader"] = json!("accounts");
    write(&out.join("private").join("archive-accounts.json"), &result);
}

/// The filed documents a booking can be linked to.
const FILED_TO_LINK: &str = "SELECT count(*) FROM documents WHERE kind IN ('invoice', 'receipt', 'payslip') AND state = 'filed'";

/// Each account without a finding, its balance against the bank's last, and its findings by kind. The balance is
/// that after every booking read, whatever day it is now.
fn account_findings(conn: &rusqlite::Connection) -> Tallies {
    let after_every_booking = jiff::civil::date(2100, 1, 1);
    let listed = accounts::list(conn, after_every_booking).unwrap_or_default();
    let mut tallies = Tallies::new();
    for account in &listed {
        count(
            &mut tallies,
            "account.without finding",
            account.findings.is_empty(),
        );
        count(
            &mut tallies,
            "account.balance equals the bank's last",
            account.balance.is_some()
                && account.bank_balance.map(|printed| printed.balance) == account.balance,
        );
        for finding in &account.findings {
            let kind = match finding {
                accounts::Finding::Differs { .. } => "finding.differs",
                accounts::Finding::Gap { .. } => "finding.gap",
                accounts::Finding::NoOpening => "finding.no opening",
            };
            count(&mut tallies, kind, true);
        }
    }
    tallies
}

/// The pairs of each rule of the moves between own accounts, the halves made, and the bookings marked as a move
/// that are paired.
fn count_moves(
    conn: &rusqlite::Connection,
    tallies: &mut Tallies,
    count_sql: &dyn Fn(&str) -> u32,
) {
    for rule in [
        moves::RULE_OWN_IBAN,
        moves::RULE_MARKED,
        moves::RULE_SAME_DAY,
    ] {
        let pairs = conn
            .query_row(
                "SELECT count(*) FROM booking_pairs WHERE rule = ?1 AND undone_at IS NULL",
                [rule],
                |row| row.get::<_, u32>(0),
            )
            .unwrap_or(0);
        tallies.insert(
            format!("move.{rule}"),
            Tally {
                right: pairs,
                total: pairs,
            },
        );
    }
    let made = count_sql("SELECT count(*) FROM bookings WHERE made_by IS NOT NULL");
    tallies.insert(
        "move.halves made".to_owned(),
        Tally {
            right: made,
            total: made,
        },
    );
    let marked = count_sql("SELECT count(*) FROM bookings WHERE lower(kind) LIKE '%umbuchung%'");
    let marked_paired = count_sql(
        "SELECT count(*) FROM bookings b WHERE lower(b.kind) LIKE '%umbuchung%' AND EXISTS (SELECT 1 FROM booking_pairs p WHERE (p.out_booking = b.id OR p.in_booking = b.id) AND p.undone_at IS NULL)",
    );
    tallies.insert(
        "move.marked bookings paired".to_owned(),
        Tally {
            right: marked_paired,
            total: marked,
        },
    );
}

/// The links of each rule, the documents linked of those that can be, and the questions not answered.
fn count_links(
    conn: &rusqlite::Connection,
    tallies: &mut Tallies,
    count_sql: &dyn Fn(&str) -> u32,
) {
    for rule in [
        links::RULE_NUMBER,
        links::RULE_PARTY_AMOUNT,
        links::RULE_PAYSLIP,
    ] {
        let linked = conn
            .query_row(
                "SELECT count(*) FROM links WHERE rule = ?1 AND undone_at IS NULL",
                [rule],
                |row| row.get::<_, u32>(0),
            )
            .unwrap_or(0);
        tallies.insert(
            format!("link.{rule}"),
            Tally {
                right: linked,
                total: linked,
            },
        );
    }
    tallies.insert(
        "link.documents linked".to_owned(),
        Tally {
            right: count_sql(
                "SELECT count(DISTINCT document_id) FROM links WHERE undone_at IS NULL",
            ),
            total: count_sql(FILED_TO_LINK),
        },
    );
    let questions = count_sql("SELECT count(*) FROM link_questions WHERE answered_at IS NULL");
    tallies.insert(
        "link.questions".to_owned(),
        Tally {
            right: questions,
            total: questions,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_of_the_chat_is_no_right_answer_where_nothing_is_expected() {
        assert!(!answered_right(None, &Expected::Nothing));
        assert!(answered_right(
            Some(chat::NOTHING_FOUND),
            &Expected::Nothing
        ));
    }

    #[test]
    fn an_error_of_the_chat_is_no_right_amount() {
        assert!(!answered_right(None, &Expected::Cents(12_345)));
        assert!(answered_right(
            Some("Es waren 123,45 €."),
            &Expected::Cents(12_345)
        ));
    }
}
