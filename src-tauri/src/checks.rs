//! The checks that decide what is filed by itself. Each check has a stable id, its result is a row of
//! `field_checks`, and a document that passes all of them is filed with a row of `decisions`: the rule, the values
//! it saw and how to undo it (knowledge/decision-checks.md).

use std::collections::BTreeMap;

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use crate::kinds::Kind;
use crate::money::Cents;

mod again;
mod decisive;
mod doubles;
mod gross;
mod sums;

pub use again::{
    recheck_missing_tax, recheck_payslips_once, requeue_unchecked, supersede_statement_rule,
};
pub use doubles::{name_part, whole_of};
pub use sums::{DEDUCTIONS, deductions_of, invoice_sum, payslip_adds_up_by_code, payslip_sum};

pub const RULE_CHECKED: &str = "file.checks-passed:1";
/// The rule that once filed a statement without checks. Its decisions are superseded, and an undone one does not
/// count as an undone filing.
pub const RULE_STATEMENT: &str = "file.statement:1";
/// The rule that files a document after the owner answered for what a check could not see.
pub const RULE_OWNER: &str = "file.owner-answered:1";

/// The field under which the owner accepts a check that failed, `accept:check:sum` for example.
pub const ACCEPT: &str = "accept:";

pub const KIND: &str = "check:kind";
pub const PRESENT: &str = "check:present";
pub const SOURCE: &str = "check:source";
pub const AGREE: &str = "check:agree";
pub const SUM: &str = "check:sum";
pub const DUPLICATE: &str = "check:duplicate";
pub const UNDONE: &str = "check:undone";
pub const BALANCE: &str = "check:balance";
/// Whether the date of an invoice or a receipt can be its own for the day the document arrived.
pub const PLAUSIBLE: &str = "check:date";

/// Readers in the order their value counts: the owner, the sender's own data, code, the text model, the image.
const FAMILIES: [&str; 5] = ["owner", "e-invoice", "code", "model", "image"];

const UNDONE_DETAIL: &str =
    "Du hast das automatische Ablegen rückgängig gemacht, das Dokument wartet auf dich.";

/// One value a reader stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub family: &'static str,
    pub printed: String,
    pub value: String,
    pub on_a_line: bool,
}

/// One result of a check, with the German sentence the owner reads under "Warum?".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub check: &'static str,
    pub field: Option<&'static str>,
    pub passed: bool,
    pub detail: String,
}

impl Outcome {
    fn of(check: &'static str, field: Option<&'static str>, passed: bool, detail: String) -> Self {
        Self {
            check,
            field,
            passed,
            detail,
        }
    }
}

pub struct Verdict {
    pub rule: Option<&'static str>,
    pub outcomes: Vec<Outcome>,
    pub chosen: BTreeMap<String, Seen>,
}

impl Verdict {
    pub fn filed(&self) -> bool {
        self.rule.is_some()
    }
}

/// Every value of a document by field, the strongest reader first.
pub fn values(conn: &Connection, document: i64) -> rusqlite::Result<BTreeMap<String, Vec<Seen>>> {
    let mut statement = conn.prepare(
        "SELECT field, reader, printed, value, page IS NOT NULL AND top IS NOT NULL OR element IS NOT NULL
         FROM field_values WHERE document_id = ?1 ORDER BY id",
    )?;
    let rows = statement.query_map([document], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, bool>(4)?,
        ))
    })?;
    let mut by_field: BTreeMap<String, Vec<Seen>> = BTreeMap::new();
    for row in rows {
        let (field, reader, printed, value, on_a_line) = row?;
        let Some(family) = family_of(&reader) else {
            continue;
        };
        by_field.entry(field).or_default().push(Seen {
            family,
            printed,
            value,
            on_a_line: on_a_line || family == "owner",
        });
    }
    for seen in by_field.values_mut() {
        seen.sort_by_key(|seen| FAMILIES.iter().position(|family| *family == seen.family));
    }
    Ok(by_field)
}

fn family_of(reader: &str) -> Option<&'static str> {
    let name = reader.split_once(':').map_or(reader, |(family, _)| family);
    FAMILIES.into_iter().find(|family| *family == name)
}

/// The value that counts for each field: the one of the strongest reader.
pub fn chosen(values: &BTreeMap<String, Vec<Seen>>) -> BTreeMap<String, Seen> {
    values
        .iter()
        .filter_map(|(field, seen)| Some((field.clone(), seen.first()?.clone())))
        .collect()
}

pub fn chosen_of(conn: &Connection, document: i64) -> rusqlite::Result<BTreeMap<String, Seen>> {
    Ok(chosen(&values(conn, document)?))
}

fn cents(chosen: &BTreeMap<String, Seen>, field: &str) -> Option<Cents> {
    chosen
        .get(field)
        .and_then(|seen| seen.value.parse().ok())
        .map(Cents::new)
}

/// The values a decision rests on: the gross of an invoice, the Brutto and Netto of a payslip.
pub fn decisive(kind: Kind) -> &'static [&'static str] {
    crate::readers::image::decisive(kind)
}

/// German, for the owner.
pub fn field_label(field: &str) -> &'static str {
    match field {
        "gross" => "Bruttobetrag",
        "net" => "Nettobetrag",
        "vat" => "Umsatzsteuer",
        "vat_rate" => "Steuersatz",
        "brutto" => "Brutto",
        "netto" => "Netto",
        "auszahlung" => "Auszahlung",
        "erstattung" => "Erstattung",
        "sender" => "Absender",
        "invoice_number" => "Rechnungsnummer",
        "employer" => "Arbeitgeber",
        "period" => "Monat",
        "invoice_date" => "Datum",
        _ => "Wert",
    }
}

fn reader_label(family: &str) -> &'static str {
    match family {
        "owner" => "du",
        "e-invoice" => "die E-Rechnung",
        "code" => "der Code",
        "model" => "das Modell",
        _ => "das Bild",
    }
}

/// Writes nothing.
pub fn judge(conn: &Connection, document: i64) -> rusqlite::Result<Verdict> {
    let kind = crate::documents::kind_of(conn, document)?;
    let read = values(conn, document)?;
    let mut judged = Judged {
        conn,
        document,
        kind,
        chosen: chosen(&read),
        values: read,
        outcomes: Vec::new(),
    };
    if judged.filing_was_undone()? {
        judged.fail(UNDONE, UNDONE_DETAIL.into());
    }
    match kind {
        Kind::Statement => judged.statement()?,
        Kind::Invoice | Kind::Receipt => judged.invoice_or_receipt()?,
        Kind::Payslip => judged.payslip()?,
        // A paper without values of money is kept by its kind alone.
        Kind::Payroll | Kind::Delivery | Kind::Notice | Kind::Contract => judged.pass(
            KIND,
            format!("Das Dokument ist ein Papier der Art „{}“.", kind.label()),
        ),
        Kind::Other | Kind::Unknown => {
            judged.fail(KIND, "Die Art des Dokuments ist unklar.".into());
        }
    }
    judged.take_the_owners_word();
    Ok(judged.verdict())
}

/// A document while its checks run.
struct Judged<'a> {
    conn: &'a Connection,
    document: i64,
    kind: Kind,
    values: BTreeMap<String, Vec<Seen>>,
    chosen: BTreeMap<String, Seen>,
    outcomes: Vec<Outcome>,
}

impl Judged<'_> {
    fn pass(&mut self, check: &'static str, detail: String) {
        self.outcomes.push(Outcome::of(check, None, true, detail));
    }

    fn fail(&mut self, check: &'static str, detail: String) {
        self.outcomes.push(Outcome::of(check, None, false, detail));
    }

    /// A proof from elsewhere passes the failed checks of a field, and its sentence follows what they said.
    fn second(&mut self, checks: &[&str], fields: &[&str], proof: &str) {
        for outcome in self.outcomes.iter_mut().filter(|outcome| {
            checks.contains(&outcome.check)
                && !outcome.passed
                && outcome.field.is_some_and(|field| fields.contains(&field))
        }) {
            outcome.passed = true;
            outcome.detail = format!("{} {proof}", outcome.detail);
        }
    }

    fn filing_was_undone(&self) -> rusqlite::Result<bool> {
        Ok(self
            .conn
            .query_row(
                "SELECT 1 FROM decisions WHERE document_id = ?1 AND undone_at IS NOT NULL AND rule <> ?2 LIMIT 1",
                params![self.document, RULE_STATEMENT],
                |_| Ok(true),
            )
            .optional()?
            .unwrap_or(false))
    }

    /// A statement is filed when its bookings lead from the old to the new balance.
    fn statement(&mut self) -> rusqlite::Result<()> {
        self.pass(KIND, "Das Dokument ist ein Kontoauszug.".into());
        let Some(crate::statements::BalanceCheck {
            opening,
            bookings: sum,
            closing,
            count,
        }) = crate::statements::difference_of(self.conn, self.document)?
        else {
            self.fail(
                BALANCE,
                "Den Aufbau dieses Kontoauszugs kennt das Archiv nicht, seine Buchungen ließen sich nicht lesen.".into(),
            );
            return Ok(());
        };
        let reached = opening.checked_add(sum);
        if reached == Some(closing) {
            self.pass(
                BALANCE,
                format!("Alter Kontostand {opening} und {count} Buchungen ergeben den neuen Kontostand {closing}."),
            );
        } else {
            let reached =
                reached.map_or_else(|| "zu viel".to_owned(), |reached| reached.to_string());
            self.fail(
                BALANCE,
                format!("Alter Kontostand {opening} und {count} Buchungen ergeben {reached}, gedruckt ist {closing}."),
            );
        }
        Ok(())
    }

    fn invoice_or_receipt(&mut self) -> rusqlite::Result<()> {
        let word = if self.kind == Kind::Receipt {
            "ein Zahlungsbeleg"
        } else {
            "eine Rechnung"
        };
        self.pass(KIND, format!("Das Dokument ist {word}."));
        // A mail that prints no amount is no invoice or receipt to wait for one: it is filed without a gross, and
        // no money counts twice by it.
        let amountless = !self.values.contains_key("gross")
            && decisive::mail_without_amount(self.conn, self.document)?;
        if amountless {
            for field in decisive(self.kind) {
                self.outcomes.push(Outcome::of(
                    PRESENT,
                    Some(*field),
                    true,
                    "Die Mail nennt keinen Betrag, abgelegt ohne Bruttobetrag.".into(),
                ));
            }
        } else {
            self.decisive_values();
        }
        self.second_the_gross()?;
        self.invoice_sum()?;
        let double = self.double(amountless)?;
        self.outcomes.push(double);
        // A date that cannot be the document's own never files it by itself.
        let date = decisive::date_check(self.conn, self.document, &self.chosen)?;
        self.outcomes.extend(date);
        Ok(())
    }

    fn payslip(&mut self) -> rusqlite::Result<()> {
        self.pass(KIND, "Das Dokument ist eine Gehaltsabrechnung.".into());
        self.decisive_values();
        self.payslip_sum();
        let double = self.double(false)?;
        self.outcomes.push(double);
        Ok(())
    }

    fn decisive_values(&mut self) {
        for field in decisive(self.kind) {
            self.outcomes
                .extend(decisive::decisive_checks(field, self.values.get(*field)));
        }
    }

    /// What the owner answered in "Prüfen" stands above a check that cannot see it.
    fn take_the_owners_word(&mut self) {
        for outcome in self.outcomes.iter_mut().filter(|outcome| !outcome.passed) {
            if accepted(&self.values, outcome.check) {
                outcome.passed = true;
                outcome.detail = format!("Von dir bestätigt: {}", outcome.detail);
            }
        }
    }

    fn verdict(self) -> Verdict {
        let passed = self.outcomes.iter().all(|outcome| outcome.passed);
        let rule = passed.then_some(
            if self.values.keys().any(|field| field.starts_with(ACCEPT)) {
                RULE_OWNER
            } else {
                RULE_CHECKED
            },
        );
        Verdict {
            rule,
            outcomes: self.outcomes,
            chosen: self.chosen,
        }
    }
}

/// Whether the owner accepted the failed check (a value of the owner under `accept:<check>`).
fn accepted(values: &BTreeMap<String, Vec<Seen>>, check: &str) -> bool {
    values.get(&format!("{ACCEPT}{check}")).is_some_and(|seen| {
        seen.iter()
            .any(|seen| seen.family == "owner" && seen.value == "1")
    })
}

/// Runs the checks, stores their results, and files the document with a decision or lets it wait. A filed
/// document is named, its sender becomes a party and the rules look for the booking that paid it.
pub fn decide(conn: &Connection, document: i64, now: Timestamp) -> rusqlite::Result<Verdict> {
    let verdict = judge(conn, document)?;
    conn.execute(
        "DELETE FROM field_checks WHERE document_id = ?1 AND check_id LIKE 'check:%'",
        [document],
    )?;
    for outcome in &verdict.outcomes {
        conn.execute(
            "INSERT INTO field_checks (document_id, field, check_id, passed, detail, checked_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![document, outcome.field, outcome.check, outcome.passed, outcome.detail, now.to_string()],
        )?;
    }
    let state = if verdict.filed() { "filed" } else { "waiting" };
    conn.execute(
        "UPDATE documents SET state = ?2 WHERE id = ?1",
        params![document, state],
    )?;
    if verdict.filed() {
        verdict.store_decision(conn, document, now)?;
        crate::naming::name_document(conn, document)?;
        let since = std::time::Instant::now();
        crate::parties::assign(conn, now)?;
        crate::log::timing("check.parties", since.elapsed());
        let since = std::time::Instant::now();
        crate::links::find(conn, now)?;
        crate::log::timing("check.links", since.elapsed());
        crate::taxes::rules::on_filed(conn, document, now)?;
    }
    Ok(verdict)
}

impl Verdict {
    /// The decision that filed the document, with the values it saw. Nothing where it was not filed.
    fn store_decision(
        &self,
        conn: &Connection,
        document: i64,
        now: Timestamp,
    ) -> rusqlite::Result<()> {
        let Some(rule) = self.rule else {
            return Ok(());
        };
        let inputs: serde_json::Map<String, serde_json::Value> = self
            .chosen
            .iter()
            .map(|(field, seen)| {
                (
                    field.clone(),
                    json!({ "value": seen.value, "printed": seen.printed, "reader": seen.family }),
                )
            })
            .collect();
        conn.execute(
        "INSERT INTO decisions (document_id, rule, inputs, change, undo, decided_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            document,
            rule,
            serde_json::Value::Object(inputs).to_string(),
            json!({ "state": ["open", "filed"] }).to_string(),
            json!({ "state": "waiting" }).to_string(),
            now.to_string()
        ],
    )?;
        Ok(())
    }
}

/// Undoes the automatic filing of a document: it waits for the owner and is not filed by itself again. Returns
/// whether there was a decision to undo.
pub fn undo(conn: &Connection, document: i64, now: Timestamp) -> rusqlite::Result<bool> {
    let tx = conn.unchecked_transaction()?;
    let changed = tx.execute(
        "UPDATE decisions SET undone_at = ?2 WHERE id = (SELECT max(id) FROM decisions WHERE document_id = ?1 AND undone_at IS NULL)",
        params![document, now.to_string()],
    )?;
    if changed > 0 {
        tx.execute(
            "UPDATE documents SET state = 'waiting' WHERE id = ?1",
            [document],
        )?;
        // An earlier "Ja, ablegen" of the owner does not file it again by itself.
        tx.execute(
            "DELETE FROM field_values WHERE document_id = ?1 AND reader = 'owner' AND field = ?2",
            params![document, format!("{ACCEPT}{UNDONE}")],
        )?;
        tx.execute(
            "INSERT INTO field_checks (document_id, field, check_id, passed, detail, checked_at) VALUES (?1, NULL, ?2, 0, ?3, ?4)",
            params![document, UNDONE, UNDONE_DETAIL, now.to_string()],
        )?;
    }
    tx.commit()?;
    Ok(changed > 0)
}

/// What the window shows of a document's checks: its state, the decision that filed it, and every check.
pub struct Shown {
    pub state: String,
    pub rule: Option<String>,
    pub decided_at: Option<String>,
    pub outcomes: Vec<StoredOutcome>,
}

/// An `Outcome` as it was stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredOutcome {
    pub check: String,
    pub field: Option<String>,
    pub passed: bool,
    pub detail: Option<String>,
}

pub fn shown(conn: &Connection, document: i64) -> rusqlite::Result<Shown> {
    let state: String = conn.query_row(
        "SELECT state FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )?;
    let decision: Option<(String, String)> = conn
        .query_row(
            "SELECT rule, decided_at FROM decisions WHERE document_id = ?1 AND undone_at IS NULL ORDER BY id DESC LIMIT 1",
            [document],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let outcomes = conn
        .prepare("SELECT check_id, field, passed, detail FROM field_checks WHERE document_id = ?1 ORDER BY passed, id")?
        .query_map([document], |row| {
            Ok(StoredOutcome {
                check: row.get(0)?,
                field: row.get(1)?,
                passed: row.get(2)?,
                detail: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Shown {
        state,
        rule: decision.as_ref().map(|(rule, _)| rule.clone()),
        decided_at: decision.map(|(_, at)| at),
        outcomes,
    })
}

#[cfg(test)]
mod tests;
