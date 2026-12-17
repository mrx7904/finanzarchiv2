//! The chat corpus (`--chat`): two years and a quarter of one invented household, asked on a fixed day, so the chat is
//! measured on full years before that day, on its running year, on payments that come back and on parties with names
//! alike (knowledge/decision-corpus.md). Statements of two own accounts in layout A, payslips and invoices in the
//! layouts the code reads whole, so the intake reads all of it without a model. Beside them stand the truths the
//! questions are reckoned from: the categories of the parties, the tax assignments and the names of the accounts.

mod payees;
mod plan;

use std::fs;
use std::path::Path;

use jiff::civil::{Date, date};
use serde_json::{Value, json};

use crate::payslips::{self, Month as SlipMonth};
use crate::statements::{self, Statement};
use crate::{Writer, invoices};
use payees::{BOOKSHOP, EMPLOYER, ONCE, PAINTER, PAINTER_LABOUR, PAYEES};
use plan::{Plan, Planned, months, plan};

/// The day the chat corpus is asked on.
pub const CHAT_DAY: Date = date(2025, 4, 14);
/// The months of the first and the last statement.
const FIRST: Month = (2023, 1);
const LAST: Month = (2025, 3);
const FOLDERS: [&str; 3] = ["rechnungen", "gehalt", "kontoauszuege"];

type Month = payees::Month;

/// One of the two own accounts of the household.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Own {
    Giro,
    Savings,
}

impl Own {
    const BOTH: [Own; 2] = [Own::Giro, Own::Savings];

    fn name(self) -> &'static str {
        match self {
            Own::Giro => "Girokonto",
            Own::Savings => "Tagesgeld",
        }
    }

    /// The other side the statement of the other account prints for a move to or from this one.
    fn party(self) -> &'static str {
        match self {
            Own::Giro => "Eigenes Girokonto",
            Own::Savings => "Eigenes Tagesgeld",
        }
    }

    fn at(self) -> usize {
        match self {
            Own::Giro => 0,
            Own::Savings => 1,
        }
    }
}

/// Writes the chat corpus for a seed into `root`, whose folders of documents it empties first.
pub fn generate(seed: u64, root: &Path) {
    for folder in FOLDERS {
        // A folder that is not there yet is nothing to empty.
        let _ = fs::remove_dir_all(root.join(folder));
    }
    let writer = Writer {
        root: root.to_path_buf(),
    };
    let planned = plan(seed);
    for own in Own::BOTH {
        write_statements(&writer, &planned, own);
    }
    for payslip in &planned.payslips {
        let (year, month) = payslip.month;
        let of = SlipMonth {
            year,
            month: month as usize,
        };
        payslips::write_payslip(&writer, of, payslip.gross, &payslip.deductions);
    }
    for (at, invoice) in planned.invoices.iter().enumerate() {
        writer.write(
            "rechnungen",
            &format!("rechnung-{}-{:02}", invoice.issued.year(), at + 1),
            &invoices::text_pdf(invoice),
            invoices::truth_of(invoice),
        );
    }
    write_json(root, "categories.json", &categories());
    write_json(root, "taxes.json", &taxes());
    write_json(root, "accounts.json", &accounts(&planned));
    write_json(
        root,
        "corpus.json",
        &json!({ "seed": seed, "today": CHAT_DAY.to_string() }),
    );
}

/// The statements of one account, one a month in layout A, each beside its truth with the account's name, and the
/// purpose of each booking and whether it moves money between the two own accounts.
fn write_statements(writer: &Writer, planned: &Plan, own: Own) {
    let account = &planned.ibans[own.at()];
    let mut balance = planned.openings[own.at()];
    for (year, month) in months() {
        let mut bookings: Vec<statements::Booking> = planned
            .bookings
            .iter()
            .filter(|booking| booking.own == own && in_month(booking, (year, month)))
            .map(|booking| booking.booking.clone())
            .collect();
        bookings.sort_by_key(|booking| booking.on);
        let from = date(year, month, 1);
        let opening = balance;
        balance += bookings.iter().map(|booking| booking.amount).sum::<i64>();
        let statement = Statement {
            account,
            number: month,
            from,
            before: from.yesterday().unwrap_or(from),
            to: from.last_of_month(),
            opening,
            closing: balance,
            bookings: &bookings,
        };
        let mut truth = statements::truth_of(&statement, true);
        truth["account"] = json!(own.name());
        for (at, booking) in bookings.iter().enumerate() {
            truth["bookings"][at]["purpose"] = json!(booking.purpose);
            let moved = Own::BOTH.iter().any(|other| other.party() == booking.party);
            truth["bookings"][at]["move"] = json!(moved);
        }
        let pdf = crate::pdf::bytes(crate::pdf::pages_pdf(&statements::layout_a_pages(
            &statement,
        )));
        let name = format!(
            "kontoauszug-{}-{year}-{month:02}",
            own.name().to_lowercase()
        );
        writer.write("kontoauszuege", &name, &pdf, truth);
    }
}

fn in_month(planned: &Planned, (year, month): Month) -> bool {
    planned.booking.on.year() == year && planned.booking.on.month() == month
}

/// Each party by its name and the category the app seeds that it belongs to.
fn categories() -> Value {
    let mut named: serde_json::Map<String, Value> = PAYEES
        .iter()
        .map(|payee| (payee.name.to_owned(), json!(payee.category)))
        .chain(
            ONCE.iter()
                .map(|once| (once.name.to_owned(), json!(once.category))),
        )
        .collect();
    named.insert(EMPLOYER.into(), json!("Gehalt und Lohn"));
    named.insert(payees::BANK.into(), json!("Zinsen und Erträge"));
    Value::Object(named)
}

/// The two payments that carry a tax assignment: the painter's labour as a craftsman's service, the bookshop's book
/// as literature for work.
fn taxes() -> Value {
    let paid = |name: &str| {
        ONCE.iter()
            .find(|once| once.name == name)
            .and_then(|once| once.paid.map(|(y, m, d)| (date(y, m, d), once.cents)))
            .unwrap_or((CHAT_DAY, 0))
    };
    let (painted, painter) = paid(PAINTER);
    let (bought, book) = paid(BOOKSHOP);
    json!([
        { "day": painted.to_string(), "cents": -painter, "party": PAINTER, "category": "handwerker",
          "share_percent": 100, "labour_cents": PAINTER_LABOUR },
        { "day": bought.to_string(), "cents": -book, "party": BOOKSHOP, "category": "fachliteratur",
          "share_percent": 100, "labour_cents": null },
    ])
}

/// The name the owner gave each account, by its IBAN.
fn accounts(planned: &Plan) -> Value {
    json!(
        Own::BOTH
            .iter()
            .map(|own| json!({ "iban": planned.ibans[own.at()], "name": own.name() }))
            .collect::<Vec<_>>()
    )
}

fn write_json(root: &Path, name: &str, value: &Value) {
    let text = serde_json::to_string_pretty(value).unwrap_or_default();
    fs::create_dir_all(root).unwrap_or_else(|_| panic!("{} could not be created", root.display()));
    fs::write(root.join(name), format!("{text}\n"))
        .unwrap_or_else(|_| panic!("{name} could not be written"));
}

#[cfg(test)]
mod tests;
