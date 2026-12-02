//! The chat over the archive (#42, FA-45), taken over from 1.0 (`decision-chat.md` there): the
//! local model reaches data only through fixed lookups that reuse the core's own reads, on a
//! connection that opens the archive read-only. Code formats every amount of a lookup, checks every
//! amount of the answer against them, and the sources of an answer are the documents and bookings
//! the lookups returned (knowledge/decision-chat.md).

use std::collections::BTreeSet;
use std::path::Path;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::money::Cents;
use crate::ollama::{LocalModel, ModelError, Question};

/// The answer when every lookup found nothing.
pub const NOTHING_FOUND: &str = "Dazu habe ich im Archiv nichts gefunden.";
/// The answer when the model kept writing amounts no lookup returned.
pub const NO_SURE_NUMBERS: &str =
    "Die Zahlen dazu kann ich nicht sicher wiedergeben. Die Quellen stehen unten.";
/// At most this many lookups per question.
pub const MAX_LOOKUPS: usize = 4;
/// The turns of the chat that go with a question, so "Und 2025?" works.
pub const HISTORY: usize = 6;

/// The lookups the model may make, with what each takes.
pub const TOOLS: [(&str, &str); 10] = [
    (
        "einnahmen_ausgaben",
        "Einnahmen, Ausgaben und Saldo eines Jahres (year) oder Monats (year, month), mit den größten Kategorien",
    ),
    (
        "kategorie",
        "Ausgaben oder Einnahmen einer Kategorie (query) in einem Jahr (year)",
    ),
    (
        "partei",
        "Was an einen Zahlungspartner ging oder von ihm kam (query), in einem Jahr (year)",
    ),
    (
        "buchungen",
        "Buchungen mit Wörtern (query) in Partner oder Verwendungszweck, optional year und month",
    ),
    (
        "dokumente",
        "Dokumente mit Wörtern (query) im Namen oder im Text",
    ),
    (
        "gehalt",
        "Brutto, Netto und Abzüge der Lohnabrechnungen eines Jahres (year)",
    ),
    (
        "regelmaessig",
        "Laufende regelmäßige Zahlungen wie Abos, Verträge, Miete",
    ),
    (
        "steuern",
        "Was für die Steuererklärung eines Jahres (year) gesammelt ist",
    ),
    (
        "kontostand",
        "Der letzte bekannte Kontostand jedes Kontos und aller zusammen",
    ),
    (
        "offene_rechnungen",
        "Rechnungen, die noch nicht bezahlt sind, offen oder überfällig, mit Betrag und Fälligkeit",
    ),
];

/// A document or a booking an answer rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Document(i64),
    Booking(i64),
}

/// What one lookup returned: its lines for the model, the amounts as code wrote them, its sources.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub lines: Vec<String>,
    pub amounts: BTreeSet<String>,
    pub sources: Vec<Source>,
    pub empty: bool,
    /// The lookup touched taxes: the answer gets the notice.
    pub taxes: bool,
}

impl Found {
    fn money(&mut self, cents: i64) -> String {
        let text = Cents::new(cents).to_string();
        self.amounts.insert(normal(&text));
        text
    }

    fn line(&mut self, line: String) {
        self.lines.push(line);
    }
}

/// An amount as the check compares it: without sign and spaces.
fn normal(amount: &str) -> String {
    amount
        .trim_start_matches(['-', '+', '−'])
        .replace([' ', '\u{a0}'], "")
}

/// Every way an answer writes an amount (#134): with cents, with "€", "EUR" or "Euro" after it, or
/// "€" before it. Before, only "1.234,56 €" was caught and "rund 1.200 €" passed unchecked.
static AMOUNT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(
        r"€\s?\d{1,3}(?:\.\d{3})*(?:,\d{2})?|\d{1,3}(?:\.\d{3})*(?:,\d{2})?\s?(?:€|EUR\b|Euro\b)|\d{1,3}(?:\.\d{3})*,\d{2}",
    )
    .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// An amount of an answer as the lookups write theirs ("1.234,56€"), whatever way it was written.
fn canonical(found: &str) -> String {
    let digits: String = found
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect();
    let digits = digits.trim_matches(['.', ',']);
    match digits.split_once(',') {
        Some((whole, cents)) => format!("{whole},{cents}€"),
        None => format!("{digits},00€"),
    }
}

/// The amounts an answer names that no lookup returned.
pub fn unchecked(answer: &str, amounts: &BTreeSet<String>) -> Vec<String> {
    AMOUNT
        .find_iter(answer)
        .map(|found| canonical(found.as_str()))
        .filter(|amount| !amounts.contains(amount))
        .collect()
}

/// What the model asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Step {
    pub action: String,
    #[serde(default)]
    pub tool: Option<String>,
    #[serde(default)]
    pub year: Option<i32>,
    #[serde(default)]
    pub month: Option<i8>,
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
}

pub fn words(query: Option<&str>) -> Vec<String> {
    query
        .unwrap_or("")
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|word| word.chars().count() >= 2)
        .take(3)
        .collect()
}

pub fn contains_all(text: &str, words: &[String]) -> bool {
    let text = text.to_lowercase();
    words.iter().all(|word| text.contains(word.as_str()))
}

/// A booking a search of the chat found.
pub struct Hit {
    pub id: i64,
    pub day: String,
    pub cents: i64,
    pub party: String,
    pub moved: bool,
}

/// The bookings a search "buchungen" finds: every word of the query in party or purpose, in a year,
/// a month of it, or every year. One function for the answer and its "Aufstellung" (#134).
pub fn booking_hits(
    conn: &Connection,
    query: Option<&str>,
    year: Option<i32>,
    month: Option<i8>,
) -> rusqlite::Result<Vec<Hit>> {
    let wanted = words(query);
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    // A month without a year is of the running year (#151), as the lookups of the chat take it.
    let year = year.or_else(|| month.map(|_| i32::from(crate::days::local_today().year())));
    let prefix = match (year, month.filter(|month| (1..=12).contains(month))) {
        (Some(year), Some(month)) => format!("{year:04}-{month:02}"),
        (Some(year), None) => format!("{year:04}"),
        (None, _) => String::new(),
    };
    let rows: Vec<(i64, String, i64, String, String, bool)> = conn
        .prepare(
            "SELECT b.id, b.day, b.amount_cents, coalesce(p.name, b.other_side, ''), b.purpose,
                EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
             FROM bookings b LEFT JOIN parties p ON p.id = b.party_id
             WHERE b.replaced_by IS NULL AND b.day LIKE ?1 || '%' ORDER BY b.day DESC, b.id DESC",
        )?
        .query_map([prefix], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter(|(_, _, _, party, purpose, _)| contains_all(&format!("{party} {purpose}"), &wanted))
        .map(|(id, day, cents, party, _, moved)| Hit {
            id,
            day,
            cents,
            party,
            moved,
        })
        .collect())
}

/// Runs one lookup on the read-only connection.
pub fn lookup(conn: &Connection, step: &Step, today: Date) -> rusqlite::Result<Found> {
    let year = step.year.unwrap_or_else(|| i32::from(today.year()));
    let mut found = Found::default();
    match step.tool.as_deref().unwrap_or("") {
        "einnahmen_ausgaben" => {
            let evaluated = crate::evaluations::year(conn, year)?;
            match step.month.filter(|month| (1..=12).contains(month)) {
                Some(month) => {
                    let at = usize::from(month.unsigned_abs()) - 1;
                    let (income, spending) = (evaluated.income[at], evaluated.spending[at]);
                    found.empty = income.count + spending.count == 0;
                    let (i, s, b) = (
                        found.money(income.cents),
                        found.money(spending.cents),
                        found.money(income.cents - spending.cents),
                    );
                    found.line(format!(
                        "{month:02}/{year}: Einnahmen {i}, Ausgaben {s}, Saldo {b}"
                    ));
                }
                None => {
                    let income = evaluated.total(crate::evaluations::Side::Income);
                    let spending = evaluated.total(crate::evaluations::Side::Spending);
                    found.empty = income.count + spending.count == 0;
                    let (i, s, b) = (
                        found.money(income.cents),
                        found.money(spending.cents),
                        found.money(income.cents - spending.cents),
                    );
                    found.line(format!("{year}: Einnahmen {i} ({} Buchungen), Ausgaben {s} ({} Buchungen), Saldo {b}", income.count, spending.count));
                    for part in evaluated
                        .categories
                        .iter()
                        .filter(|part| part.side == crate::evaluations::Side::Spending)
                        .take(5)
                    {
                        let cents = found.money(part.sum.cents);
                        let name = part.name.clone().unwrap_or_else(|| "Ohne Kategorie".into());
                        found.line(format!("Ausgaben {name}: {cents}"));
                    }
                }
            }
        }
        "kategorie" | "partei" => {
            let evaluated = crate::evaluations::year(conn, year)?;
            let wanted = words(step.query.as_deref());
            let parts = if step.tool.as_deref() == Some("kategorie") {
                &evaluated.categories
            } else {
                &evaluated.parties
            };
            let matching: Vec<_> = parts
                .iter()
                .filter(|part| {
                    part.name
                        .as_deref()
                        .is_some_and(|name| !wanted.is_empty() && contains_all(name, &wanted))
                })
                .collect();
            found.empty = matching.is_empty();
            for part in matching {
                let side = if part.side == crate::evaluations::Side::Income {
                    "Einnahmen"
                } else {
                    "Ausgaben"
                };
                let cents = found.money(part.sum.cents);
                found.line(format!(
                    "{year} {side} {}: {cents} in {} Buchungen",
                    part.name.clone().unwrap_or_default(),
                    part.sum.count
                ));
            }
            if found.empty && step.tool.as_deref() == Some("kategorie") {
                // The names the owner sees and the lookup matches, not the keys of the rules (#151).
                let names: Vec<String> = conn
                    .prepare("SELECT name FROM categories ORDER BY direction, position, id")?
                    .query_map([], |row| row.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
                found.line(format!(
                    "Keine passende Kategorie. Bekannte Kategorien: {}",
                    names.join(", ")
                ));
            }
        }
        "buchungen" => {
            let hits = booking_hits(conn, step.query.as_deref(), step.year, step.month)?;
            found.empty = hits.is_empty();
            // Moves between own accounts are no money in or out (#134), as in the "Aufstellung".
            let sum: i64 = hits
                .iter()
                .filter(|hit| !hit.moved)
                .map(|hit| hit.cents)
                .sum();
            if !hits.is_empty() {
                let total = found.money(sum);
                found.line(format!("{} Buchungen, zusammen {total}", hits.len()));
            }
            for hit in hits.iter().take(10) {
                let amount = found.money(hit.cents);
                found.line(format!("{} {}: {amount}", hit.day, hit.party));
                found.sources.push(Source::Booking(hit.id));
            }
        }
        "dokumente" => {
            let wanted = words(step.query.as_deref());
            let documents: Vec<(i64, String, String, String)> = conn
                .prepare("SELECT id, coalesce(name, original_name), kind, state FROM documents ORDER BY id DESC")?
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let mut hits = 0;
            for (id, name, kind, state) in documents {
                if wanted.is_empty() || hits >= 8 {
                    break;
                }
                let text: String = conn
                    .prepare(
                        "SELECT group_concat(text, ' ') FROM page_lines WHERE document_id = ?1",
                    )?
                    .query_row([id], |row| row.get::<_, Option<String>>(0))?
                    .unwrap_or_default();
                if !contains_all(&format!("{name} {text}"), &wanted) {
                    continue;
                }
                hits += 1;
                let chosen = crate::checks::chosen(&crate::checks::values(conn, id)?);
                let gross = chosen
                    .get("gross")
                    .and_then(|seen| seen.value.parse::<i64>().ok());
                let mut line = format!("{name} ({kind})");
                if let Some(gross) = gross {
                    let amount = found.money(gross);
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
            found.empty = hits == 0;
        }
        "gehalt" => {
            let years = crate::salary::years(conn)?;
            let this = years.iter().find(|one| one.year == year);
            found.empty = this.is_none();
            if let Some(this) = this {
                for (field, label) in crate::salary::FIELDS {
                    if let Some(cents) = this.totals.get(field) {
                        let amount = found.money(*cents);
                        found.line(format!("{year} {label} zusammen: {amount}"));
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
            }
        }
        "regelmaessig" => {
            let all = crate::recurring::found(conn, today)?;
            let running: Vec<_> = all.iter().filter(|one| !one.ended).collect();
            found.empty = running.is_empty();
            for one in running {
                let (amount, year_amount) = (found.money(one.cents), found.money(one.per_year));
                let mut line = format!(
                    "{}: {} {amount}, im Jahr {year_amount}",
                    one.name,
                    one.rhythm.name()
                );
                if let Some(change) = one.change_text() {
                    found
                        .amounts
                        .extend(AMOUNT.find_iter(&change).map(|m| canonical(m.as_str())));
                    line.push_str(&format!(", {change}"));
                }
                found.line(line);
                found
                    .sources
                    .extend(one.bookings.last().map(|id| Source::Booking(*id)));
            }
        }
        "steuern" => {
            let collected = crate::taxes::year(conn, year)?;
            found.taxes = true;
            found.empty = collected.sections.is_empty();
            for section in &collected.sections {
                let amount = found.money(section.counted);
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
                let total = found.money(collected.werbungskosten);
                found.line(format!("Werbungskosten zusammen voraussichtlich {total}"));
            }
        }
        "kontostand" => {
            let (accounts, total) = crate::balances::all(conn)?;
            found.empty = accounts.is_empty();
            for account in &accounts {
                if let Some(last) = account.days.last() {
                    let amount = found.money(last.shown().value());
                    found.line(format!("{} am {}: {amount}", account.name, last.day));
                }
            }
            if let Some((day, cents)) = total.last() {
                let amount = found.money(cents.value());
                found.line(format!("Alle Konten am {day}: {amount}"));
            }
        }
        "offene_rechnungen" => {
            use crate::invoices::Payment;
            let mut open: Vec<(i64, Payment)> = crate::invoices::payments(conn, today)?
                .into_iter()
                .filter(|(_, payment)| {
                    matches!(payment, Payment::Open { .. } | Payment::Overdue { .. })
                })
                .collect();
            open.sort_by_key(|(document, payment)| (payment.day(), *document));
            found.empty = open.is_empty();
            for (document, payment) in open {
                let name: String = conn.query_row(
                    "SELECT coalesce(name, original_name) FROM documents WHERE id = ?1",
                    [document],
                    |row| row.get(0),
                )?;
                let chosen = crate::checks::chosen(&crate::checks::values(conn, document)?);
                let gross = chosen
                    .get("gross")
                    .and_then(|seen| seen.value.parse::<i64>().ok())
                    .map(|cents| found.money(cents));
                let due = payment
                    .day()
                    .map(|day| day.strftime("%d.%m.%Y").to_string())
                    .unwrap_or_default();
                let word = payment.word().unwrap_or_default();
                found.line(match gross {
                    Some(gross) => format!("{name}: {gross}, {word}, fällig am {due}"),
                    None => format!("{name}: {word}, fällig am {due}"),
                });
                found.sources.push(Source::Document(document));
            }
        }
        other => {
            found.empty = true;
            found.line(format!("Die Abfrage {other} gibt es nicht."));
        }
    }
    Ok(found)
}

fn schema(answer_only: bool) -> Value {
    let tools: Vec<&str> = TOOLS.iter().map(|(name, _)| *name).collect();
    let actions = if answer_only {
        json!(["answer"])
    } else {
        json!(["lookup", "answer"])
    };
    json!({
        "type": "object",
        "properties": {
            "action": { "enum": actions },
            "tool": { "enum": tools },
            "year": { "type": "integer" },
            "month": { "type": "integer" },
            "query": { "type": "string" },
            "text": { "type": "string" },
        },
        "required": ["action"],
    })
}

fn system(today: Date) -> String {
    let tools: Vec<String> = TOOLS
        .iter()
        .map(|(name, what)| format!("- {name}: {what}"))
        .collect();
    format!(
        "Du beantwortest Fragen zum Finanzarchiv eines Privathaushalts, auf Deutsch, kurz und freundlich. \
Heute ist der {}. Ohne Jahr ist das laufende Jahr {} gemeint. \
Schlage zuerst nach (action lookup mit tool und seinen Angaben), dann antworte (action answer mit text). \
Nenne nur Beträge, die genau so in den Ergebnissen stehen, rechne nicht selbst. \
Gib keine Steuer-, Anlage- oder Finanzberatung.\nAbfragen:\n{}",
        today.strftime("%d.%m.%Y"),
        today.year(),
        tools.join("\n")
    )
}

/// One lookup as it ran, for the line of steps above an answer (#90).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepRun {
    /// The lookup in words, such as "Kategorie".
    pub tool: String,
    /// What it was asked, such as "Lebensmittel, 2026".
    pub asked: String,
    /// What it found in one line, or "nichts".
    pub found: String,
    pub ms: u64,
}

/// What a lookup over bookings was asked, from which its "Aufstellung" is made anew whenever it is opened (#90).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub tool: String,
    pub query: String,
    /// None for bookings searched in every year (#134).
    pub year: Option<i32>,
    pub month: Option<i8>,
    /// When the "Aufstellung" was first made and the sum it had then, so a changed archive is told.
    #[serde(default)]
    pub made_at: String,
    #[serde(default)]
    pub sum_then: Option<i64>,
}

/// An amount of the answer and the lookup that returned it, with the sources that lookup returned (#90).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proof {
    pub amount: String,
    /// The index of the step in `Answer::steps`.
    pub step: usize,
    pub sources: Vec<(String, i64)>,
}

/// The answer of the chat, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    pub sources: Vec<Source>,
    /// The lookups made, as "tool(query, year, month)".
    pub lookups: Vec<String>,
    /// The lookups as they ran, in their order (#90).
    pub steps: Vec<StepRun>,
    /// Every amount the answer names, each with the lookup that returned it.
    pub proofs: Vec<Proof>,
    /// How many amounts of the answer were checked against the lookups.
    pub checked: u32,
    /// The lookups over bookings, from which an "Aufstellung" is made.
    pub asked: Vec<Asked>,
}

/// The lookup as the line of steps names it.
pub fn tool_word(tool: &str) -> &'static str {
    match tool {
        "einnahmen_ausgaben" => "Einnahmen und Ausgaben",
        "kategorie" => "Kategorie",
        "partei" => "Partner",
        "buchungen" => "Buchungen",
        "dokumente" => "Dokumente",
        "gehalt" => "Gehalt",
        "regelmaessig" => "Wiederkehrend",
        "steuern" => "Steuern",
        "kontostand" => "Kontostand",
        "offene_rechnungen" => "Offene Rechnungen",
        _ => "Nachschlagen",
    }
}

fn source_pair(source: &Source) -> (String, i64) {
    match source {
        Source::Document(id) => ("document".to_owned(), *id),
        Source::Booking(id) => ("booking".to_owned(), *id),
    }
}

/// The answer with what proves it: each amount it names with the lookup that returned it and that lookup's sources.
fn finish(
    text: String,
    sources: Vec<Source>,
    lookups: Vec<String>,
    steps: Vec<StepRun>,
    found: &[(BTreeSet<String>, Vec<Source>)],
    asked: Vec<Asked>,
) -> Answer {
    let mut proofs: Vec<Proof> = Vec::new();
    // The same form as the check (#151): the amounts it accepts get their proof.
    for named in AMOUNT
        .find_iter(&text)
        .map(|found| canonical(found.as_str()))
    {
        if proofs.iter().any(|proof| proof.amount == named) {
            continue;
        }
        if let Some(step) = found
            .iter()
            .position(|(amounts, _)| amounts.contains(&named))
        {
            let carried = found
                .get(step)
                .map(|(_, carried)| {
                    carried
                        .iter()
                        .filter(|source| sources.contains(source))
                        .map(source_pair)
                        .collect()
                })
                .unwrap_or_default();
            proofs.push(Proof {
                amount: named,
                step,
                sources: carried,
            });
        }
    }
    let checked = u32::try_from(proofs.len()).unwrap_or(u32::MAX);
    Answer {
        text,
        sources,
        lookups,
        steps,
        proofs,
        checked,
        asked,
    }
}

fn ask_step(
    model: &dyn LocalModel,
    system: &str,
    prompt: &str,
    answer_only: bool,
) -> Result<Step, ModelError> {
    let schema = schema(answer_only);
    let text = model.ask(&Question {
        system,
        prompt,
        schema: &schema,
        images: &[],
    })?;
    serde_json::from_str(&text).map_err(|error| ModelError::BadAnswer(error.to_string()))
}

/// Answers a question over the whole archive (`answer_in` without a range).
pub fn answer(
    conn: &Connection,
    model: &dyn LocalModel,
    question: &str,
    history: &[(String, String)],
    today: Date,
) -> Result<Answer, ModelError> {
    answer_in(conn, model, question, history, today, None)
}

/// Answers a question: the model looks up, at most `MAX_LOOKUPS` times, then answers, and code
/// checks the answer. `history` is the chat so far, owner and archive in turn. With a `range` (a
/// year) a lookup of another year is refused before it runs (#90).
pub fn answer_in(
    conn: &Connection,
    model: &dyn LocalModel,
    question: &str,
    history: &[(String, String)],
    today: Date,
    range: Option<i32>,
) -> Result<Answer, ModelError> {
    answer_watched(conn, model, question, history, today, range, &|_| {})
}

/// `answer_in`, telling each lookup as it finishes (#90), so the window shows the steps while the model works.
pub fn answer_watched(
    conn: &Connection,
    model: &dyn LocalModel,
    question: &str,
    history: &[(String, String)],
    today: Date,
    range: Option<i32>,
    on_step: &dyn Fn(&StepRun),
) -> Result<Answer, ModelError> {
    let system = system(today);
    let mut prompt = String::new();
    for (owner, archive) in history.iter().rev().take(HISTORY).rev() {
        prompt.push_str(&format!("Frage: {owner}\nAntwort: {archive}\n"));
    }
    prompt.push_str(&format!("Frage: {question}\n"));
    let mut amounts = BTreeSet::new();
    let mut sources: Vec<Source> = Vec::new();
    let mut lookups = Vec::new();
    let mut all_empty = true;
    let mut taxes = false;
    let mut reminded = false;
    let mut corrected = false;
    let mut pressed = false;
    let mut steps: Vec<StepRun> = Vec::new();
    let mut found_by_step: Vec<(BTreeSet<String>, Vec<Source>)> = Vec::new();
    let mut asked: Vec<Asked> = Vec::new();
    loop {
        let answer_only = lookups.len() >= MAX_LOOKUPS;
        let step = ask_step(model, &system, &prompt, answer_only)?;
        if step.action == "lookup" && !answer_only {
            // A chat held to a year asks in that year when the model names none (#134); a tool without a
            // year is never outside it.
            let mut step = step;
            if step.year.is_none() {
                step.year = range;
            }
            let year = step.year.unwrap_or_else(|| i32::from(today.year()));
            let started = std::time::Instant::now();
            let yearless = matches!(
                step.tool.as_deref(),
                Some("regelmaessig" | "kontostand" | "dokumente" | "offene_rechnungen")
            );
            let outside = !yearless && range.is_some_and(|range| range != year);
            let found = if outside {
                // A lookup outside the range of the field is refused before it runs.
                Found {
                    lines: vec![format!("außerhalb des Bereichs {}", range.unwrap_or(year))],
                    empty: true,
                    ..Found::default()
                }
            } else {
                lookup(conn, &step, today)
                    .map_err(|error| ModelError::BadAnswer(error.to_string()))?
            };
            let tool = step.tool.clone().unwrap_or_default();
            let wanted = [
                step.query.clone().unwrap_or_default(),
                year.to_string(),
                step.month
                    .map(|month| format!("{month:02}"))
                    .unwrap_or_default(),
            ]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
            steps.push(StepRun {
                tool: tool_word(&tool).to_owned(),
                asked: wanted,
                found: if outside {
                    format!("außerhalb des Bereichs {}", range.unwrap_or(year))
                } else if found.empty {
                    "nichts".to_owned()
                } else {
                    found.lines.first().cloned().unwrap_or_default()
                },
                ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            });
            if let Some(done) = steps.last() {
                on_step(done);
            }
            found_by_step.push((found.amounts.clone(), found.sources.clone()));
            if !outside
                && !found.empty
                && matches!(tool.as_str(), "kategorie" | "partei" | "buchungen")
            {
                asked.push(Asked {
                    tool: tool.clone(),
                    query: step.query.clone().unwrap_or_default(),
                    // The bookings were searched in every year when none was named.
                    year: if tool == "buchungen" {
                        step.year
                    } else {
                        Some(year)
                    },
                    month: step.month,
                    made_at: String::new(),
                    sum_then: None,
                });
            }
            let name = format!(
                "{}({}, {}, {})",
                step.tool.clone().unwrap_or_default(),
                step.query.clone().unwrap_or_default(),
                step.year.map(|year| year.to_string()).unwrap_or_default(),
                step.month
                    .map(|month| month.to_string())
                    .unwrap_or_default()
            );
            prompt.push_str(&format!(
                "Ergebnis {name}:\n{}\n",
                if found.lines.is_empty() {
                    "nichts".to_owned()
                } else {
                    found.lines.join("\n")
                }
            ));
            all_empty &= found.empty;
            taxes |= found.taxes;
            amounts.extend(found.amounts);
            for source in found.sources {
                if !sources.contains(&source) {
                    sources.push(source);
                }
            }
            lookups.push(name);
            continue;
        }
        let text = step.text.unwrap_or_default().trim().to_owned();
        // A step without a text, a lookup past the last one included, is asked once more.
        if text.is_empty() {
            if !pressed {
                pressed = true;
                prompt.push_str(
                    "Hinweis: Antworte jetzt mit action answer und einem text.
",
                );
                continue;
            }
            return Ok(finish(
                NO_SURE_NUMBERS.to_owned(),
                sources,
                lookups,
                steps,
                &found_by_step,
                asked,
            ));
        }
        if lookups.is_empty() {
            // A number without a lookup is refused: once a reminder, then the answer goes without it.
            if !reminded && !unchecked(&text, &amounts).is_empty() {
                reminded = true;
                prompt.push_str("Hinweis: Schlage zuerst nach, bevor du Beträge nennst.\n");
                continue;
            }
            if !unchecked(&text, &amounts).is_empty() {
                return Ok(finish(
                    NO_SURE_NUMBERS.to_owned(),
                    sources,
                    lookups,
                    steps,
                    &found_by_step,
                    asked,
                ));
            }
            return Ok(finish(text, sources, lookups, steps, &found_by_step, asked));
        }
        if all_empty {
            return Ok(finish(
                NOTHING_FOUND.to_owned(),
                Vec::new(),
                lookups,
                steps,
                &found_by_step,
                asked,
            ));
        }
        let wrong = unchecked(&text, &amounts);
        if !wrong.is_empty() {
            if !corrected {
                corrected = true;
                prompt.push_str(&format!(
                    "Deine Antwort war: {text}\nDiese Beträge stehen in keinem Ergebnis: {}. Antworte noch einmal und übernimm die Beträge genau.\n",
                    wrong.join(", ")
                ));
                continue;
            }
            return Ok(finish(
                NO_SURE_NUMBERS.to_owned(),
                sources,
                lookups,
                steps,
                &found_by_step,
                asked,
            ));
        }
        let text = if taxes {
            format!("{text}\n\n{}", crate::taxes::CHECK_NOTICE)
        } else {
            text
        };
        return Ok(finish(text, sources, lookups, steps, &found_by_step, asked));
    }
}

/// The archive opened read-only for the lookups: SQLite refuses every write on it.
pub fn read_only(path: &Path) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
}

/// A chat of the history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    pub id: i64,
    pub title: String,
    pub created_at: String,
    pub pinned: bool,
    /// The year the lookups of the chat are held to, none for the whole archive (#90).
    pub range: Option<i32>,
    /// When its last question was asked, which groups it by time.
    pub last_asked: String,
}

/// One message of a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub id: i64,
    /// "owner" or "archive".
    pub role: String,
    pub text: String,
    pub sources: Vec<Source>,
    pub asked_at: String,
    /// What proves an answer (#90), empty for a question and for an answer kept before.
    pub steps: Vec<StepRun>,
    pub proofs: Vec<Proof>,
    pub checked: u32,
    pub asked: Vec<Asked>,
}

fn sources_json(sources: &[Source]) -> String {
    let list: Vec<Value> = sources
        .iter()
        .map(|source| match source {
            Source::Document(id) => json!({ "document": id }),
            Source::Booking(id) => json!({ "booking": id }),
        })
        .collect();
    Value::Array(list).to_string()
}

fn sources_of(text: &str) -> Vec<Source> {
    serde_json::from_str::<Vec<Value>>(text)
        .unwrap_or_default()
        .iter()
        .filter_map(|value| {
            value["document"]
                .as_i64()
                .map(Source::Document)
                .or_else(|| value["booking"].as_i64().map(Source::Booking))
        })
        .collect()
}

/// A new chat, titled by its first question, held to a year or to the whole archive.
pub fn new_chat(conn: &Connection, question: &str, now: Timestamp) -> rusqlite::Result<i64> {
    let title: String = question.chars().take(60).collect();
    conn.execute(
        "INSERT INTO chats (title, created_at) VALUES (?1, ?2)",
        params![title, now.to_string()],
    )?;
    Ok(conn.last_insert_rowid())
}

/// A list kept with an answer as JSON; one that cannot be written is kept empty.
fn json<T: Serialize>(value: &[T]) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "[]".to_owned())
}

/// Keeps an answer with what proves it (#90).
pub fn add_answer(
    conn: &Connection,
    chat: i64,
    answer: &Answer,
    now: Timestamp,
) -> rusqlite::Result<i64> {
    let id = add(conn, chat, "archive", &answer.text, &answer.sources, now)?;
    conn.execute(
        "UPDATE chat_messages SET steps = ?2, proofs = ?3, checked = ?4, asked = ?5 WHERE id = ?1",
        params![
            id,
            json(&answer.steps),
            json(&answer.proofs),
            answer.checked,
            json(&answer.asked)
        ],
    )?;
    Ok(id)
}

/// The range of a chat: a year, or the whole archive.
pub fn set_range(conn: &Connection, chat: i64, range: Option<i32>) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE chats SET range_year = ?2 WHERE id = ?1",
        params![chat, range],
    )
    .map(|_| ())
}

pub fn set_pinned(conn: &Connection, chat: i64, pinned: bool) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE chats SET pinned = ?2 WHERE id = ?1",
        params![chat, pinned],
    )
    .map(|_| ())
}

/// Renames a chat; an empty title keeps the one it had.
pub fn rename(conn: &Connection, chat: i64, title: &str) -> rusqlite::Result<()> {
    let title: String = title.trim().chars().take(80).collect();
    if title.is_empty() {
        return Ok(());
    }
    conn.execute(
        "UPDATE chats SET title = ?2 WHERE id = ?1",
        params![chat, title],
    )
    .map(|_| ())
}

/// The chats whose title, questions or answers hold every word of `text`, the last asked first.
pub fn search(conn: &Connection, text: &str) -> rusqlite::Result<Vec<i64>> {
    let wanted = words(Some(text));
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for chat in chats(conn)? {
        let all = messages(conn, chat.id)?
            .into_iter()
            .map(|message| message.text)
            .collect::<Vec<_>>()
            .join(" ");
        if contains_all(&format!("{} {all}", chat.title), &wanted) {
            found.push(chat.id);
        }
    }
    Ok(found)
}

pub fn add(
    conn: &Connection,
    chat: i64,
    role: &str,
    text: &str,
    sources: &[Source],
    now: Timestamp,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO chat_messages (chat_id, role, text, sources, asked_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![chat, role, text, sources_json(sources), now.to_string()],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn chats(conn: &Connection) -> rusqlite::Result<Vec<Chat>> {
    conn.prepare(
        "SELECT c.id, c.title, c.created_at, c.pinned, c.range_year,
            coalesce((SELECT max(m.asked_at) FROM chat_messages m WHERE m.chat_id = c.id AND m.role = 'owner'), c.created_at) AS last
         FROM chats c ORDER BY last DESC, c.id DESC",
    )?
    .query_map([], |row| {
        Ok(Chat {
            id: row.get(0)?,
            title: row.get(1)?,
            created_at: row.get(2)?,
            pinned: row.get(3)?,
            range: row.get(4)?,
            last_asked: row.get(5)?,
        })
    })?
    .collect()
}

pub fn messages(conn: &Connection, chat: i64) -> rusqlite::Result<Vec<Message>> {
    conn.prepare("SELECT id, role, text, sources, asked_at, steps, proofs, checked, asked FROM chat_messages WHERE chat_id = ?1 ORDER BY id")?
        .query_map([chat], |row| {
            Ok(Message {
                id: row.get(0)?,
                role: row.get(1)?,
                text: row.get(2)?,
                sources: sources_of(&row.get::<_, String>(3)?),
                asked_at: row.get(4)?,
                steps: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
                proofs: serde_json::from_str(&row.get::<_, String>(6)?).unwrap_or_default(),
                checked: row.get(7)?,
                asked: serde_json::from_str(&row.get::<_, String>(8)?).unwrap_or_default(),
            })
        })?
        .collect()
}

/// The turns of a chat as `answer` takes them: each question with the answer after it.
pub fn history(conn: &Connection, chat: i64) -> rusqlite::Result<Vec<(String, String)>> {
    let messages = messages(conn, chat)?;
    Ok(messages
        .windows(2)
        .filter(|pair| pair[0].role == "owner" && pair[1].role == "archive")
        .map(|pair| (pair[0].text.clone(), pair[1].text.clone()))
        .collect())
}

/// What a kept answer asked over bookings, for its "Aufstellung".
pub fn asked_of(conn: &Connection, message: i64) -> rusqlite::Result<Vec<Asked>> {
    let text: Option<String> = conn
        .query_row(
            "SELECT asked FROM chat_messages WHERE id = ?1",
            [message],
            |row| row.get(0),
        )
        .optional()?;
    Ok(text
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default())
}

/// Deletes a chat and its messages.
pub fn delete(conn: &Connection, chat: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM chat_messages WHERE chat_id = ?1", [chat])?;
    conn.execute("DELETE FROM chats WHERE id = ?1", [chat])?;
    Ok(())
}

#[cfg(test)]
mod tests;
