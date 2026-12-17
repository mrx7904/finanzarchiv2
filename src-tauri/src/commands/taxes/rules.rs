//! The commands of the rules by sender and period: the rules as they stand, what a rule would take before it is
//! saved, saving, changing and removing one, and the sender of a document a rule starts from.

use std::sync::{Arc, Mutex};

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

use super::rows::{TaxAmount, amount};
use crate::archive::Opened;
use crate::changes::{Action, Actor};
use crate::commands::{CommandError, Reading, id32, read, with_change, with_ready};
use crate::taxes::rules::{self, Period, Rule, RuleError, Share, StoredRule, Tally};

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxRuleRow {
    pub id: u32,
    pub party: u32,
    pub party_name: String,
    pub category: String,
    pub share_percent: u32,
    /// "2/3", "50 %", empty for none.
    pub refunded: String,
    /// ISO days, each end optional.
    pub from: Option<String>,
    pub until: Option<String>,
    /// "ab 01.10.2023", "immer" and the like.
    pub period: String,
    pub with_bookings: bool,
    /// The assignments the rule made that stand.
    pub entries: u32,
}

#[derive(Debug, Clone, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxRuleInput {
    /// The rule changed, none for a new one.
    pub id: Option<u32>,
    pub party: u32,
    pub category: String,
    pub share_percent: u32,
    /// As typed: "2/3", "50 %", "zwei Drittel", empty for none. The core reads it.
    pub refunded: String,
    /// ISO days as the date fields give them, empty for an open end.
    pub from: String,
    pub until: String,
    pub with_bookings: bool,
}

/// What a rule takes, requirement 4 of #207: the documents and bookings in the period with their sum, those taken
/// with what counts of them, and those left out because they are assigned already.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxRuleTally {
    pub found: u32,
    pub gross: TaxAmount,
    pub taken: u32,
    pub counted: TaxAmount,
    pub left_out: u32,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxSenderRow {
    pub party: u32,
    pub name: String,
}

#[tauri::command(async)]
#[specta::specta]
pub fn tax_rules(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, Reading>,
) -> Result<Vec<TaxRuleRow>, CommandError> {
    read(&reading, &archive, |conn| {
        rules::rules(conn)
            .map_err(|_| CommandError::internal())?
            .iter()
            .map(rule_row)
            .collect()
    })
}

/// What the rule would take as typed, nothing kept. Refused as saving would be refused.
#[tauri::command(async)]
#[specta::specta]
pub fn tax_rule_preview(
    archive: State<'_, Arc<Mutex<Opened>>>,
    input: TaxRuleInput,
) -> Result<TaxRuleTally, CommandError> {
    let (own, rule) = rule_of(&input)?;
    with_ready(&archive, |conn| {
        tally_row(rules::preview(conn, &rule, own, jiff::Timestamp::now()).map_err(rule_error)?)
    })
}

/// Keeps a new rule, or changes one, and assigns what it takes.
#[tauri::command(async)]
#[specta::specta]
pub fn save_tax_rule(
    archive: State<'_, Arc<Mutex<Opened>>>,
    input: TaxRuleInput,
) -> Result<TaxRuleTally, CommandError> {
    let (own, rule) = rule_of(&input)?;
    with_change(&archive, Actor::Window, Action::SaveTaxRule, |conn| {
        let now = jiff::Timestamp::now();
        let tally = match own {
            Some(id) => rules::change(conn, id, &rule, now),
            None => rules::add(conn, &rule, now).map(|(_, tally)| tally),
        };
        tally_row(tally.map_err(rule_error)?)
    })
}

/// Ends a rule: what it assigned goes, what the owner changed by hand since stays.
#[tauri::command(async)]
#[specta::specta]
pub fn remove_tax_rule(
    archive: State<'_, Arc<Mutex<Opened>>>,
    rule: u32,
) -> Result<(), CommandError> {
    with_change(&archive, Actor::Window, Action::RemoveTaxRule, |conn| {
        rules::remove(conn, i64::from(rule))
            .map(|_| ())
            .map_err(rule_error)
    })
}

/// The party of a document, none while it has none.
#[tauri::command(async)]
#[specta::specta]
pub fn tax_sender_of(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, Reading>,
    document: u32,
) -> Result<Option<TaxSenderRow>, CommandError> {
    read(&reading, &archive, |conn| {
        let found: Option<(i64, String)> = conn
            .query_row(
                "SELECT p.id, p.name FROM documents d JOIN parties p ON p.id = d.party_id WHERE d.id = ?1",
                [document],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|_| CommandError::internal())?;
        found
            .map(|(party, name)| {
                Ok(TaxSenderRow {
                    party: id32(party)?,
                    name,
                })
            })
            .transpose()
    })
}

/// The rule that made an entry of a tax year.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxEntryRule {
    pub id: u32,
    /// "Alle von Beispiel Hochschule, ab 01.10.2023": why the rule made the entry.
    pub why: String,
}

pub fn entry_rule(conn: &Connection, rule: i64) -> Result<TaxEntryRule, CommandError> {
    let found = rules::rules(conn)
        .map_err(|_| CommandError::internal())?
        .into_iter()
        .find(|stored| stored.id == rule)
        .ok_or_else(CommandError::internal)?;
    Ok(TaxEntryRule {
        id: id32(rule)?,
        why: format!(
            "Alle von {}, {}",
            found.party_name,
            found.rule.period.text()
        ),
    })
}

fn rule_of(input: &TaxRuleInput) -> Result<(Option<i64>, Rule), CommandError> {
    let refused = |error: RuleError| CommandError::refused(error.to_string());
    let day = |text: &str| -> Result<Option<jiff::civil::Date>, CommandError> {
        let typed = text.trim();
        if typed.is_empty() {
            return Ok(None);
        }
        typed
            .parse()
            .map(Some)
            .map_err(|_| CommandError::refused("Bitte ein Datum wählen.".into()))
    };
    Ok((
        input.id.map(i64::from),
        Rule {
            party: i64::from(input.party),
            category: input.category.clone(),
            share_percent: i64::from(input.share_percent),
            refunded: Share::parse_de(&input.refunded)
                .ok_or_else(|| refused(RuleError::Refunded))?,
            period: Period {
                from: day(&input.from)?,
                until: day(&input.until)?,
            },
            with_bookings: input.with_bookings,
        },
    ))
}

fn rule_row(stored: &StoredRule) -> Result<TaxRuleRow, CommandError> {
    let rule = &stored.rule;
    Ok(TaxRuleRow {
        id: id32(stored.id)?,
        party: id32(rule.party)?,
        party_name: stored.party_name.clone(),
        category: rule.category.clone(),
        share_percent: u32::try_from(rule.share_percent).map_err(|_| CommandError::internal())?,
        refunded: rule.refunded.text(),
        from: rule.period.from.map(|day| day.to_string()),
        until: rule.period.until.map(|day| day.to_string()),
        period: rule.period.text(),
        with_bookings: rule.with_bookings,
        entries: stored.entries,
    })
}

fn tally_row(tally: Tally) -> Result<TaxRuleTally, CommandError> {
    Ok(TaxRuleTally {
        found: tally.found,
        gross: amount(tally.gross)?,
        taken: tally.taken,
        counted: amount(tally.counted)?,
        left_out: tally.left_out,
    })
}

fn rule_error(error: RuleError) -> CommandError {
    match error {
        RuleError::Database(_) => CommandError::internal(),
        other => CommandError::refused(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(from: &str, until: &str, refunded: &str) -> TaxRuleInput {
        TaxRuleInput {
            id: None,
            party: 1,
            category: "fortbildung".into(),
            share_percent: 100,
            refunded: refunded.into(),
            from: from.into(),
            until: until.into(),
            with_bookings: false,
        }
    }

    #[test]
    fn a_typed_rule_is_read_with_open_ends_and_its_share() {
        let (own, rule) = rule_of(&input("2023-10-01", "", "2/3")).unwrap();
        assert_eq!(own, None);
        assert_eq!(rule.period.from, Some(jiff::civil::date(2023, 10, 1)));
        assert_eq!(rule.period.until, None);
        assert_eq!(rule.refunded, Share { parts: 2, whole: 3 });
    }

    #[test]
    fn a_refund_that_is_no_share_is_refused_with_its_reason() {
        let error = rule_of(&input("", "", "viel")).unwrap_err();
        assert_eq!(error.kind, crate::commands::ErrorKind::Refused);
        assert!(error.message.contains("2/3"), "{}", error.message);
    }
}
