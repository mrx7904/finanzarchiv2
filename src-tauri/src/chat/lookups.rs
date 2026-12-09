//! The fixed lookups the model reaches the archive through. Each reuses a read of the core, and
//! code writes every amount of its lines.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use rusqlite::Connection;

use super::Source;
use super::amounts::{without_sign, written_in};
use crate::checks::{self, Seen};
use crate::evaluations::{self, Part, Side, Sum};
use crate::money::Cents;

const MIN_LETTERS_OF_A_WORD: usize = 2;
const MAX_WORDS_OF_A_QUERY: usize = 3;
const MAX_CATEGORIES_OF_A_YEAR: usize = 5;
const MAX_BOOKINGS_SHOWN: usize = 10;
const MAX_DOCUMENTS_SHOWN: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    IncomeAndSpending,
    Category,
    Party,
    Bookings,
    Documents,
    Salary,
    Recurring,
    Taxes,
    Balances,
    OpenInvoices,
}

impl Tool {
    /// In the order the model is told them.
    pub(super) const ALL: [Tool; 10] = [
        Tool::IncomeAndSpending,
        Tool::Category,
        Tool::Party,
        Tool::Bookings,
        Tool::Documents,
        Tool::Salary,
        Tool::Recurring,
        Tool::Taxes,
        Tool::Balances,
        Tool::OpenInvoices,
    ];

    /// The name the model calls it by, which a kept answer stores.
    pub(super) fn code(self) -> &'static str {
        match self {
            Tool::IncomeAndSpending => "einnahmen_ausgaben",
            Tool::Category => "kategorie",
            Tool::Party => "partei",
            Tool::Bookings => "buchungen",
            Tool::Documents => "dokumente",
            Tool::Salary => "gehalt",
            Tool::Recurring => "regelmaessig",
            Tool::Taxes => "steuern",
            Tool::Balances => "kontostand",
            Tool::OpenInvoices => "offene_rechnungen",
        }
    }

    pub(super) fn of(code: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|tool| tool.code() == code)
    }

    /// What the model is told it answers and takes.
    pub(super) fn takes(self) -> &'static str {
        match self {
            Tool::IncomeAndSpending => {
                "Einnahmen, Ausgaben und Saldo eines Jahres (year) oder Monats (year, month), mit den größten Kategorien"
            }
            Tool::Category => {
                "Ausgaben oder Einnahmen einer Kategorie (query) in einem Jahr (year)"
            }
            Tool::Party => {
                "Was an einen Zahlungspartner ging oder von ihm kam (query), in einem Jahr (year)"
            }
            Tool::Bookings => {
                "Buchungen mit Wörtern (query) in Partner oder Verwendungszweck, optional year und month"
            }
            Tool::Documents => "Dokumente mit Wörtern (query) im Namen oder im Text",
            Tool::Salary => "Brutto, Netto und Abzüge der Lohnabrechnungen eines Jahres (year)",
            Tool::Recurring => "Laufende regelmäßige Zahlungen wie Abos, Verträge, Miete",
            Tool::Taxes => "Was für die Steuererklärung eines Jahres (year) gesammelt ist",
            Tool::Balances => "Der letzte bekannte Kontostand jedes Kontos und aller zusammen",
            Tool::OpenInvoices => {
                "Rechnungen, die noch nicht bezahlt sind, offen oder überfällig, mit Betrag und Fälligkeit"
            }
        }
    }

    /// The lookup as the line of steps names it.
    pub(super) fn word(self) -> &'static str {
        match self {
            Tool::IncomeAndSpending => "Einnahmen und Ausgaben",
            Tool::Category => "Kategorie",
            Tool::Party => "Partner",
            Tool::Bookings => "Buchungen",
            Tool::Documents => "Dokumente",
            Tool::Salary => "Gehalt",
            Tool::Recurring => "Wiederkehrend",
            Tool::Taxes => "Steuern",
            Tool::Balances => "Kontostand",
            Tool::OpenInvoices => "Offene Rechnungen",
        }
    }

    /// A lookup without a year is never outside the year a chat is held to.
    pub(super) fn has_no_year(self) -> bool {
        matches!(
            self,
            Tool::Recurring | Tool::Balances | Tool::Documents | Tool::OpenInvoices
        )
    }

    /// The year a lookup searches in: none for one without a year and for bookings searched in every year, else
    /// the year the step names or the running one, which a month without a year is of.
    pub(super) fn year_searched(self, step: &Step, today: Date) -> Option<i32> {
        let running = i32::from(today.year());
        match self {
            tool if tool.has_no_year() => None,
            Tool::Bookings => step
                .year
                .or_else(|| month_of_a_year(step.month).map(|_| running)),
            _ => Some(step.year.unwrap_or(running)),
        }
    }

    /// A lookup that searches by words cannot run without them.
    pub(super) fn needs_query(self) -> bool {
        matches!(
            self,
            Tool::Category | Tool::Party | Tool::Bookings | Tool::Documents
        )
    }

    pub(super) fn takes_month(self) -> bool {
        matches!(self, Tool::IncomeAndSpending | Tool::Bookings)
    }

    /// Whether an "Aufstellung" of bookings can be made from what it was asked.
    pub(super) fn is_over_bookings(self) -> bool {
        matches!(self, Tool::Category | Tool::Party | Tool::Bookings)
    }
}

/// A lookup the model asked for, as its call was read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    pub tool: Option<String>,
    pub year: Option<i32>,
    pub month: Option<i8>,
    pub query: Option<String>,
}

/// A month the model named that the calendar holds.
fn month_of_a_year(month: Option<i8>) -> Option<i8> {
    month.filter(|month| (1..=12).contains(month))
}

/// What one lookup returned: its lines for the model, the amounts as code wrote them, its sources.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LookedUp {
    pub lines: Vec<String>,
    pub amounts: BTreeSet<String>,
    pub sources: Vec<Source>,
    pub empty: bool,
    /// The lookup touched taxes: the answer gets the notice.
    pub taxes: bool,
}

impl LookedUp {
    /// The amount as a line writes it, noted as one the answer may name.
    fn noted(&mut self, cents: i64) -> String {
        let text = Cents::new(cents).to_string();
        self.amounts.insert(without_sign(&text));
        text
    }

    fn line(&mut self, line: String) {
        self.lines.push(line);
    }
}

pub struct BookingHit {
    pub id: i64,
    pub day: String,
    pub cents: i64,
    pub party: String,
    /// A half of a move between own accounts.
    pub moved: bool,
}

/// The words a query is searched by: lower case, without the signs around them, the first three of two letters or more.
pub fn words(query: Option<&str>) -> Vec<String> {
    query
        .unwrap_or("")
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|word| word.chars().count() >= MIN_LETTERS_OF_A_WORD)
        .take(MAX_WORDS_OF_A_QUERY)
        .collect()
}

pub fn contains_all(text: &str, words: &[String]) -> bool {
    let text = text.to_lowercase();
    words.iter().all(|word| text.contains(word.as_str()))
}

/// The bookings a search "buchungen" finds: every word of the query in party or purpose, in a year,
/// a month of it, or every year. One function for the answer and its "Aufstellung".
pub fn booking_hits(
    conn: &Connection,
    query: Option<&str>,
    year: Option<i32>,
    month: Option<i8>,
) -> rusqlite::Result<Vec<BookingHit>> {
    let wanted = words(query);
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    // A month without a year is of the running year, as the lookups of the chat take it.
    let year = year.or_else(|| month.map(|_| i32::from(crate::days::local_today().year())));
    let days = match (year, month_of_a_year(month)) {
        (Some(year), Some(month)) => format!("{year:04}-{month:02}"),
        (Some(year), None) => format!("{year:04}"),
        (None, _) => String::new(),
    };
    let mut statement = conn.prepare(
        "SELECT b.id, b.day, b.amount_cents, coalesce(p.name, b.other_side, ''), b.purpose,
                EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
             FROM bookings b LEFT JOIN parties p ON p.id = b.party_id
             WHERE b.replaced_by IS NULL AND b.day LIKE ?1 || '%' ORDER BY b.day DESC, b.id DESC",
    )?;
    let mut rows = statement.query([days])?;
    let mut hits = Vec::new();
    while let Some(row) = rows.next()? {
        let hit = BookingHit {
            id: row.get(0)?,
            day: row.get(1)?,
            cents: row.get(2)?,
            party: row.get(3)?,
            moved: row.get(5)?,
        };
        let purpose: String = row.get(4)?;
        if contains_all(&format!("{} {purpose}", hit.party), &wanted) {
            hits.push(hit);
        }
    }
    Ok(hits)
}

/// Runs one lookup on the read-only connection. A year the step does not name is the running one.
pub fn lookup(conn: &Connection, step: &Step, today: Date) -> rusqlite::Result<LookedUp> {
    let year = step.year.unwrap_or_else(|| i32::from(today.year()));
    let asked = step.tool.as_deref().unwrap_or("");
    let Some(tool) = Tool::of(asked) else {
        return Ok(LookedUp {
            lines: vec![format!("Die Abfrage {asked} gibt es nicht.")],
            empty: true,
            ..LookedUp::default()
        });
    };
    match tool {
        Tool::IncomeAndSpending => match month_of_a_year(step.month) {
            Some(month) => income_and_spending_of_month(conn, year, month),
            None => income_and_spending_of_year(conn, year),
        },
        Tool::Category => category(conn, step, year),
        Tool::Party => party(conn, step, year),
        Tool::Bookings => bookings(conn, step),
        Tool::Documents => documents(conn, step),
        Tool::Salary => salary(conn, year),
        Tool::Recurring => recurring(conn, today),
        Tool::Taxes => taxes(conn, year),
        Tool::Balances => balances(conn),
        Tool::OpenInvoices => open_invoices(conn, today),
    }
}

struct InAndOut {
    income: String,
    spending: String,
    left: String,
}

/// A lookup of income and spending with their three amounts noted, empty where neither has a booking.
fn in_and_out(income: Sum, spending: Sum) -> (LookedUp, InAndOut) {
    let mut found = LookedUp {
        empty: income.count + spending.count == 0,
        ..LookedUp::default()
    };
    let written = InAndOut {
        income: found.noted(income.cents),
        spending: found.noted(spending.cents),
        left: found.noted(income.cents - spending.cents),
    };
    (found, written)
}

fn income_and_spending_of_month(
    conn: &Connection,
    year: i32,
    month: i8,
) -> rusqlite::Result<LookedUp> {
    let evaluated = evaluations::year(conn, year)?;
    let at = usize::from(month.unsigned_abs()) - 1;
    let (mut found, written) = in_and_out(evaluated.income[at], evaluated.spending[at]);
    found.line(format!(
        "{month:02}/{year}: Einnahmen {}, Ausgaben {}, Saldo {}",
        written.income, written.spending, written.left
    ));
    Ok(found)
}

fn income_and_spending_of_year(conn: &Connection, year: i32) -> rusqlite::Result<LookedUp> {
    let evaluated = evaluations::year(conn, year)?;
    let income = evaluated.total(Side::Income);
    let spending = evaluated.total(Side::Spending);
    let (mut found, written) = in_and_out(income, spending);
    found.line(format!(
        "{year}: Einnahmen {} ({} Buchungen), Ausgaben {} ({} Buchungen), Saldo {}",
        written.income, income.count, written.spending, spending.count, written.left
    ));
    for part in evaluated
        .categories
        .iter()
        .filter(|part| part.side == Side::Spending)
        .take(MAX_CATEGORIES_OF_A_YEAR)
    {
        let cents = found.noted(part.sum.cents);
        let name = part.name.clone().unwrap_or_else(|| "Ohne Kategorie".into());
        found.line(format!("Ausgaben {name}: {cents}"));
    }
    Ok(found)
}

fn category(conn: &Connection, step: &Step, year: i32) -> rusqlite::Result<LookedUp> {
    let evaluated = evaluations::year(conn, year)?;
    let mut found = parts_named(&evaluated.categories, step, year);
    if found.empty {
        // The names the owner sees and the lookup matches, not the keys of the rules.
        let names: Vec<String> = conn
            .prepare("SELECT name FROM categories ORDER BY direction, position, id")?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        found.line(format!(
            "Keine passende Kategorie. Bekannte Kategorien: {}",
            names.join(", ")
        ));
    }
    Ok(found)
}

fn party(conn: &Connection, step: &Step, year: i32) -> rusqlite::Result<LookedUp> {
    let evaluated = evaluations::year(conn, year)?;
    Ok(parts_named(&evaluated.parties, step, year))
}

/// The categories or the parties of a year whose name holds every word of the query.
fn parts_named(parts: &[Part], step: &Step, year: i32) -> LookedUp {
    let wanted = words(step.query.as_deref());
    let matching: Vec<&Part> = parts
        .iter()
        .filter(|part| {
            part.name
                .as_deref()
                .is_some_and(|name| !wanted.is_empty() && contains_all(name, &wanted))
        })
        .collect();
    let mut found = LookedUp {
        empty: matching.is_empty(),
        ..LookedUp::default()
    };
    for part in matching {
        let side = if part.side == Side::Income {
            "Einnahmen"
        } else {
            "Ausgaben"
        };
        let cents = found.noted(part.sum.cents);
        found.line(format!(
            "{year} {side} {}: {cents} in {} Buchungen",
            part.name.clone().unwrap_or_default(),
            part.sum.count
        ));
    }
    found
}

fn bookings(conn: &Connection, step: &Step) -> rusqlite::Result<LookedUp> {
    let hits = booking_hits(conn, step.query.as_deref(), step.year, step.month)?;
    let mut found = LookedUp {
        empty: hits.is_empty(),
        ..LookedUp::default()
    };
    // Moves between own accounts are no money in or out, as in the "Aufstellung".
    let sum: i64 = hits
        .iter()
        .filter(|hit| !hit.moved)
        .map(|hit| hit.cents)
        .sum();
    if !hits.is_empty() {
        let total = found.noted(sum);
        found.line(format!("{} Buchungen, zusammen {total}", hits.len()));
    }
    for hit in hits.iter().take(MAX_BOOKINGS_SHOWN) {
        let amount = found.noted(hit.cents);
        found.line(format!("{} {}: {amount}", hit.day, hit.party));
        found.sources.push(Source::Booking(hit.id));
    }
    Ok(found)
}

/// The gross of a document in cents. One that is no number is a gross the document does not have.
fn gross_of(chosen: &BTreeMap<String, Seen>) -> Option<i64> {
    chosen
        .get("gross")
        .and_then(|seen| seen.value.parse::<i64>().ok())
}

fn documents(conn: &Connection, step: &Step) -> rusqlite::Result<LookedUp> {
    let wanted = words(step.query.as_deref());
    let all: Vec<(i64, String, String, String)> = conn
        .prepare(
            "SELECT id, coalesce(name, original_name), kind, state FROM documents ORDER BY id DESC",
        )?
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut found = LookedUp::default();
    for (id, name, kind, state) in all {
        if wanted.is_empty() || found.sources.len() >= MAX_DOCUMENTS_SHOWN {
            break;
        }
        let text: String = conn
            .prepare("SELECT group_concat(text, ' ') FROM page_lines WHERE document_id = ?1")?
            .query_row([id], |row| row.get::<_, Option<String>>(0))?
            .unwrap_or_default();
        if !contains_all(&format!("{name} {text}"), &wanted) {
            continue;
        }
        let chosen = checks::chosen_of(conn, id)?;
        let mut line = format!("{name} ({kind})");
        if let Some(gross) = gross_of(&chosen) {
            let amount = found.noted(gross);
            line.push_str(&format!(", {amount}"));
        }
        if let Some(date) = chosen.get("invoice_date") {
            line.push_str(&format!(", vom {}", date.value));
        }
        if state != "filed" {
            line.push_str(", wartet auf Prüfung");
        }
        found.line(line);
        found.sources.push(Source::Document(id));
    }
    found.empty = found.sources.is_empty();
    Ok(found)
}

fn salary(conn: &Connection, year: i32) -> rusqlite::Result<LookedUp> {
    let years = crate::salary::years(conn)?;
    let mut found = LookedUp::default();
    let Some(this) = years.iter().find(|one| one.year == year) else {
        found.empty = true;
        return Ok(found);
    };
    for field in crate::salary::PayslipField::ALL {
        if let Some(cents) = this.totals.get(field.code()) {
            let amount = found.noted(*cents);
            found.line(format!("{year} {} zusammen: {amount}", field.label()));
        }
    }
    found.line(format!(
        "{} Monate, davon {} ohne Abrechnung",
        this.months.len(),
        this.missing()
    ));
    for month in &this.months {
        found
            .sources
            .extend(month.payslips.iter().map(|id| Source::Document(*id)));
    }
    Ok(found)
}

fn recurring(conn: &Connection, today: Date) -> rusqlite::Result<LookedUp> {
    let all = crate::recurring::found(conn, today)?;
    let running: Vec<_> = all.iter().filter(|payment| !payment.ended).collect();
    let mut found = LookedUp {
        empty: running.is_empty(),
        ..LookedUp::default()
    };
    for payment in running {
        let (amount, year_amount) = (found.noted(payment.cents), found.noted(payment.per_year));
        let mut line = format!(
            "{}: {} {amount}, im Jahr {year_amount}",
            payment.name,
            payment.rhythm.name()
        );
        if let Some(change) = payment.change_text() {
            found.amounts.extend(written_in(&change));
            line.push_str(&format!(", {change}"));
        }
        found.line(line);
        found
            .sources
            .extend(payment.bookings.last().map(|id| Source::Booking(*id)));
    }
    Ok(found)
}

fn taxes(conn: &Connection, year: i32) -> rusqlite::Result<LookedUp> {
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

fn balances(conn: &Connection) -> rusqlite::Result<LookedUp> {
    let crate::balances::Balances { accounts, total } = crate::balances::all(conn)?;
    let mut found = LookedUp {
        empty: accounts.is_empty(),
        ..LookedUp::default()
    };
    for account in &accounts {
        if let Some(last) = account.days.last() {
            let amount = found.noted(last.shown().value());
            found.line(format!("{} am {}: {amount}", account.name, last.day));
        }
    }
    if let Some(last) = total.last() {
        let amount = found.noted(last.sum.value());
        found.line(format!("Alle Konten am {}: {amount}", last.day));
    }
    Ok(found)
}

fn open_invoices(conn: &Connection, today: Date) -> rusqlite::Result<LookedUp> {
    use crate::invoices::Payment;
    let mut open: Vec<(i64, Payment)> = crate::invoices::payments(conn, today)?
        .into_iter()
        .filter(|(_, payment)| matches!(payment, Payment::Open { .. } | Payment::Overdue { .. }))
        .collect();
    open.sort_by_key(|(document, payment)| (payment.day(), *document));
    let mut found = LookedUp {
        empty: open.is_empty(),
        ..LookedUp::default()
    };
    for (document, payment) in open {
        let name: String = conn.query_row(
            "SELECT coalesce(name, original_name) FROM documents WHERE id = ?1",
            [document],
            |row| row.get(0),
        )?;
        let gross = gross_of(&checks::chosen_of(conn, document)?).map(|cents| found.noted(cents));
        let due = payment.day().map(crate::days::german).unwrap_or_default();
        let word = payment.word().unwrap_or_default();
        found.line(match gross {
            Some(gross) => format!("{name}: {gross}, {word}, fällig am {due}"),
            None => format!("{name}: {word}, fällig am {due}"),
        });
        found.sources.push(Source::Document(document));
    }
    Ok(found)
}
