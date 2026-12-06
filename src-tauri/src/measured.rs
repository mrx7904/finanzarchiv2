//! What is read back after the rounds through the mail: the timing lines of the log (`log::timing`), summed
//! per step, and the documents that wait in "Prüfen", counted by reason and source. Both give counts and times only,
//! never a value of the archive. The example `measure` prints them (`--reader timing`, `--reader waiting`).

use std::collections::BTreeMap;

use jiff::Timestamp;
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::checks::{AGREE, BALANCE, DUPLICATE, KIND, PRESENT, SOURCE, SUM, UNDONE};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timing {
    /// When the step ended: the line is written at its end.
    pub ended: Timestamp,
    pub step: String,
    pub ms: u64,
    pub numbers: BTreeMap<String, u64>,
}

/// Reads a timing line. `None` for every other line of the log.
pub fn parse(line: &str) -> Option<Timing> {
    let mut words = line.trim_end().split(' ');
    let ended = words.next()?.parse().ok()?;
    if words.next()? != crate::log::TIMING {
        return None;
    }
    let step = words.next()?.to_owned();
    let mut numbers = BTreeMap::new();
    for pair in words {
        let (name, number) = pair.split_once('=')?;
        numbers.insert(name.to_owned(), number.parse().ok()?);
    }
    let ms = numbers.remove("ms")?;
    Some(Timing {
        ended,
        step,
        ms,
        numbers,
    })
}

/// How often a step ran and how long, with the sums of its numbers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    pub count: u64,
    pub ms: u64,
    pub longest_ms: u64,
    pub numbers: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rounds {
    pub rounds: u64,
    pub ms: u64,
    /// Mails looked at for the first time.
    pub looked: u64,
    pub heads: u64,
}

/// The calls of the model, and how long they waited: the time of a call that Ollama spent neither on loading the
/// model nor on the prompt nor on the answer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModelCalls {
    pub calls: u64,
    pub unanswered: u64,
    pub waited_ms: u64,
    /// Calls that waited longer than `SLOW_MS`.
    pub slow: u64,
    /// Calls for which Ollama loaded the model anew (`load_ms` from `LOADED_MS` on).
    pub loads: u64,
    pub load_ms: u64,
}

/// A wait longer than this counts as a wait, as for the archive's lock (`archive::SLOW_LOCK`). The keys of the
/// result carry the number in their name.
pub const SLOW_MS: u64 = 200;
/// A warm model reports some milliseconds of loading, a model loaded anew seconds.
pub const LOADED_MS: u64 = 1000;

// The steps of the log as `log::timing` names them: one step, or the start of the names of a group.
const MAIL_ROUND: &str = "mail.round";
const MAIL_LOCK: &str = "mail.lock";
const INTAKE_CHECK: &str = "intake.check";
const LOCK_WAIT: &str = "lock.wait";
const LOCK_HOLD: &str = "lock.hold";
const MAIL_STEPS: &str = "mail.";
const INTAKE_STEPS: &str = "intake.";
const CHECK_STEPS: &str = "check.";
const MODEL_STEPS: &str = "model.";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub steps: BTreeMap<String, Step>,
    /// Rounds during which no stage of the intake ended.
    pub rounds_alone: Rounds,
    /// Rounds during which the intake worked too.
    pub rounds_beside_intake: Rounds,
    pub model: ModelCalls,
}

/// Sums the timing lines among `lines`. Lines of another kind are passed over.
pub fn summarize<'a>(lines: impl Iterator<Item = &'a str>) -> Summary {
    let timings: Vec<Timing> = lines.filter_map(parse).collect();
    let mut summary = Summary::default();
    let mut intake: Vec<Timestamp> = timings
        .iter()
        .filter(|timing| timing.step.starts_with(INTAKE_STEPS))
        .map(|timing| timing.ended)
        .collect();
    intake.sort_unstable();
    for timing in &timings {
        let step = summary.steps.entry(timing.step.clone()).or_default();
        step.count += 1;
        step.ms += timing.ms;
        step.longest_ms = step.longest_ms.max(timing.ms);
        for (name, number) in &timing.numbers {
            *step.numbers.entry(name.clone()).or_default() += number;
        }
        let number = |name: &str| timing.numbers.get(name).copied().unwrap_or(0);
        if timing.step == MAIL_ROUND {
            let start = start_of(timing);
            let from = intake.partition_point(|ended| *ended < start);
            let beside = intake.get(from).is_some_and(|ended| *ended <= timing.ended);
            let rounds = if beside {
                &mut summary.rounds_beside_intake
            } else {
                &mut summary.rounds_alone
            };
            rounds.rounds += 1;
            rounds.ms += timing.ms;
            rounds.looked += number("looked");
            rounds.heads += number("heads");
        }
        if timing.step.starts_with(MODEL_STEPS) {
            let model = &mut summary.model;
            model.calls += 1;
            if number("answered") == 0 {
                model.unanswered += 1;
                continue;
            }
            let waited = timing
                .ms
                .saturating_sub(number("load_ms") + number("prompt_ms") + number("eval_ms"));
            model.waited_ms += waited;
            if waited > SLOW_MS {
                model.slow += 1;
            }
            if number("load_ms") >= LOADED_MS {
                model.loads += 1;
            }
            model.load_ms += number("load_ms");
        }
    }
    summary
}

fn start_of(timing: &Timing) -> Timestamp {
    // A time no clock can hold must not fail the summary: its step then began before every other.
    let ms = i64::try_from(timing.ms).unwrap_or(i64::MAX);
    timing
        .ended
        .checked_sub(jiff::SignedDuration::from_millis(ms))
        .unwrap_or(Timestamp::UNIX_EPOCH)
}

/// The summary as JSON, with the share of each step: a step of the mail round (`mail.*`) of the time of all rounds, a
/// stage of the intake (`intake.*`) of the time of all stages, a part of the check (`check.*`) of the stage
/// `intake.check`. `mail.judge` holds `mail.ask_kind`, and `mail.ask_kind` and the stage `intake.model` hold their
/// calls of the model (`model.*`), so shares do not add up to the whole.
pub fn to_json(summary: &Summary) -> Value {
    json!({
        "steps": steps_json(summary),
        "rounds_alone": rounds_json(&summary.rounds_alone),
        "rounds_beside_intake": rounds_json(&summary.rounds_beside_intake),
        "waits": {
            "model": model_json(&summary.model),
            "lock": lock_json(summary),
        },
    })
}

impl Summary {
    fn ms_of(&self, step: &str) -> u64 {
        self.steps.get(step).map_or(0, |step| step.ms)
    }

    fn count_of(&self, step: &str) -> u64 {
        self.steps.get(step).map_or(0, |step| step.count)
    }

    fn sum_of(&self, step: &str, number: &str) -> u64 {
        self.steps
            .get(step)
            .and_then(|step| step.numbers.get(number))
            .copied()
            .unwrap_or(0)
    }
}

/// The times the share of a step is taken of, in milliseconds.
struct Wholes {
    rounds_ms: u64,
    intake_ms: u64,
    check_ms: u64,
}

impl Wholes {
    fn of(summary: &Summary) -> Self {
        Self {
            rounds_ms: summary.ms_of(MAIL_ROUND),
            intake_ms: summary
                .steps
                .iter()
                .filter(|(name, _)| name.starts_with(INTAKE_STEPS))
                .map(|(_, step)| step.ms)
                .sum(),
            check_ms: summary.ms_of(INTAKE_CHECK),
        }
    }

    /// `None` for a step that is the whole itself or belongs to none.
    fn of_step(&self, name: &str) -> Option<u64> {
        if name == MAIL_ROUND || name == MAIL_LOCK {
            None
        } else if name.starts_with(MAIL_STEPS) {
            Some(self.rounds_ms)
        } else if name.starts_with(INTAKE_STEPS) {
            Some(self.intake_ms)
        } else if name.starts_with(CHECK_STEPS) {
            Some(self.check_ms)
        } else {
            None
        }
    }
}

fn steps_json(summary: &Summary) -> serde_json::Map<String, Value> {
    let wholes = Wholes::of(summary);
    summary
        .steps
        .iter()
        .map(|(name, step)| {
            let whole = wholes.of_step(name);
            (
                name.clone(),
                json!({
                    "count": step.count,
                    "ms": step.ms,
                    "mean_ms": step.ms.checked_div(step.count),
                    "longest_ms": step.longest_ms,
                    "share_per_mille": whole.and_then(|whole| per_mille(step.ms, whole)),
                    "sums": step.numbers,
                }),
            )
        })
        .collect()
}

/// A share in thousandths, so the result holds whole numbers only.
fn per_mille(part: u64, whole: u64) -> Option<u64> {
    (whole > 0).then(|| part.saturating_mul(1000) / whole)
}

fn rounds_json(rounds: &Rounds) -> Value {
    json!({
        "rounds": rounds.rounds,
        "ms": rounds.ms,
        "looked": rounds.looked,
        "heads": rounds.heads,
        "ms_per_mail_looked_at": rounds.ms.checked_div(rounds.looked),
        "ms_per_head": rounds.ms.checked_div(rounds.heads),
    })
}

fn model_json(model: &ModelCalls) -> Value {
    json!({
        "calls": model.calls,
        "unanswered": model.unanswered,
        "waited_ms": model.waited_ms,
        "waited_over_200_ms": model.slow,
        "loaded_anew": model.loads,
        "load_ms": model.load_ms,
    })
}

fn lock_json(summary: &Summary) -> Value {
    json!({
        "waits_over_200_ms": summary.count_of(LOCK_WAIT),
        "waited_ms": summary.ms_of(LOCK_WAIT),
        "holds_over_200_ms": summary.count_of(LOCK_HOLD),
        "held_ms": summary.ms_of(LOCK_HOLD),
        "round_asked": summary.sum_of(MAIL_LOCK, "asked"),
        "round_waited_ms": summary.ms_of(MAIL_LOCK),
        "round_waits_over_200_ms": summary.sum_of(MAIL_LOCK, "slow"),
    })
}

/// The reasons of "Prüfen" in the order a document is grouped by (`review.rs`), each with the word the result prints.
const REASONS: [(&str, &str); 9] = [
    (UNDONE, "UNDONE"),
    (KIND, "KIND"),
    (BALANCE, "BALANCE"),
    (PRESENT, "PRESENT"),
    (SOURCE, "SOURCE"),
    (AGREE, "AGREE"),
    (SUM, "SUM"),
    (DUPLICATE, "DUPLICATE"),
    (crate::checks::PLAUSIBLE, "DATE"),
];

/// A group of documents that wait in "Prüfen" for the same reason, from the same source.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Waiting {
    /// One of `REASONS`, `LINK` for a question about a payment, `NONE` when no check of the list failed.
    pub reason: String,
    /// The field the check failed on, a fixed name of the code, where the check has one.
    pub field: Option<String>,
    /// `mail`, `folder`, `dialog` or `drop`.
    pub source: String,
}

/// How many documents wait in "Prüfen", by their first reason and their source.
pub fn waiting(conn: &Connection) -> rusqlite::Result<BTreeMap<Waiting, u32>> {
    let mut counts: BTreeMap<Waiting, u32> = BTreeMap::new();
    let documents: Vec<(i64, String)> = conn
        .prepare(
            "SELECT id, source FROM documents d WHERE state = 'waiting' AND NOT EXISTS (
                 SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.reader = 'owner' AND v.field = 'hold' AND v.value = '1')
             ORDER BY id",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut failed = conn.prepare(
        "SELECT check_id, field FROM field_checks WHERE document_id = ?1 AND passed = 0 AND check_id LIKE 'check:%'",
    )?;
    for (document, source) in documents {
        let checks: Vec<(String, Option<String>)> = failed
            .query_map([document], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let first = REASONS.iter().find_map(|(check, reason)| {
            checks
                .iter()
                .find(|(id, _)| id == check)
                .map(|(_, field)| ((*reason).to_owned(), field.clone()))
        });
        let (reason, field) = first.unwrap_or_else(|| ("NONE".to_owned(), None));
        *counts
            .entry(Waiting {
                reason,
                field,
                source,
            })
            .or_default() += 1;
    }
    for document in crate::links::asked(conn)? {
        let source: String = conn.query_row(
            "SELECT source FROM documents WHERE id = ?1",
            [document],
            |row| row.get(0),
        )?;
        *counts
            .entry(Waiting {
                reason: "LINK".to_owned(),
                field: None,
                source,
            })
            .or_default() += 1;
    }
    Ok(counts)
}

/// Each group, and the sums by reason and by source.
pub fn waiting_json(counts: &BTreeMap<Waiting, u32>) -> Value {
    let mut by_reason: BTreeMap<&str, u32> = BTreeMap::new();
    let mut by_source: BTreeMap<&str, u32> = BTreeMap::new();
    for (group, count) in counts {
        *by_reason.entry(group.reason.as_str()).or_default() += count;
        *by_source.entry(group.source.as_str()).or_default() += count;
    }
    let groups: Vec<Value> = counts
        .iter()
        .map(|(group, count)| {
            json!({ "reason": group.reason, "field": group.field, "source": group.source, "documents": count })
        })
        .collect();
    json!({ "by_reason": by_reason, "by_source": by_source, "groups": groups })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rusqlite::params;

    use super::*;
    use crate::archive::{self, Opened};
    use crate::log::{FILE, Log, MOST_BYTES};
    use crate::testing;

    #[test]
    fn a_timing_line_is_read_back_and_a_line_of_a_problem_is_passed_over() {
        let dir = tempfile::tempdir().unwrap();
        let log = Log::new(dir.path().join(FILE), MOST_BYTES);
        log.write(
            std::panic::Location::caller(),
            "Etwas schlug fehl",
            Some("database"),
        );
        log.write_timing("mail.fetch", Duration::from_millis(40), &[("bytes", 2_000)]);
        let text = std::fs::read_to_string(log.path()).unwrap();
        let read: Vec<Timing> = text.lines().filter_map(parse).collect();
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].step, "mail.fetch");
        assert_eq!(read[0].ms, 40);
        assert_eq!(read[0].numbers.get("bytes"), Some(&2_000));
        assert_eq!(parse("2026-12-02T10:00:00Z timing mail.fetch"), None);
        assert_eq!(
            parse("2026-12-02T10:00:00Z timing mail.fetch ms=viel"),
            None
        );
    }

    #[test]
    fn the_lines_are_summed_per_step_and_a_round_knows_whether_the_intake_worked_beside_it() {
        let lines = [
            // A round of 10 s that ended at 10:00:10, alone.
            "2026-12-02T10:00:02Z timing mail.heads ms=500 mails=50",
            "2026-12-02T10:00:04Z timing mail.fetch ms=300 bytes=1000",
            "2026-12-02T10:00:06Z timing mail.fetch ms=700 bytes=3000",
            "2026-12-02T10:00:10Z timing mail.round ms=10000 heads=50 fetches=2 model=1 looked=20 taken=1 left_out=19 waiting=0",
            // A round of 30 s that ended at 10:20:30, while a stage of the intake ended at 10:20:10.
            "2026-12-02T10:20:10Z timing intake.check ms=900",
            "2026-12-02T10:20:10Z timing check.links ms=300",
            "2026-12-02T10:20:30Z timing mail.round ms=30000 heads=10 fetches=1 model=1 looked=10 taken=1 left_out=9 waiting=0",
            // A stage of the intake after both rounds.
            "2026-12-02T10:40:00Z timing intake.store ms=100",
            // The model: one call that waited 2 s for its turn, one for which the model was loaded, one without an answer.
            "2026-12-02T10:41:00Z timing model.text ms=3000 pages=0 answered=1 load_ms=20 prompt_ms=180 eval_ms=800",
            "2026-12-02T10:42:00Z timing model.image ms=9000 pages=2 answered=1 load_ms=4000 prompt_ms=2000 eval_ms=2900",
            "2026-12-02T10:45:00Z timing model.text ms=180000 pages=0 answered=0 load_ms=0 prompt_ms=0 eval_ms=0",
            "2026-12-02T10:46:00Z timing lock.wait ms=450",
            "2026-12-02T10:46:01Z timing mail.lock ms=600 asked=40 slow=1",
            "2026-12-02T10:46:02Z src/intake/mod.rs:12 Der Eingang konnte nicht schreiben und ruht",
        ];
        let summary = summarize(lines.into_iter());
        let fetch = &summary.steps["mail.fetch"];
        assert_eq!((fetch.count, fetch.ms, fetch.longest_ms), (2, 1000, 700));
        assert_eq!(fetch.numbers["bytes"], 4000);
        assert_eq!(
            summary.rounds_alone,
            Rounds {
                rounds: 1,
                ms: 10_000,
                looked: 20,
                heads: 50
            }
        );
        assert_eq!(
            summary.rounds_beside_intake,
            Rounds {
                rounds: 1,
                ms: 30_000,
                looked: 10,
                heads: 10
            }
        );
        assert_eq!(
            summary.model,
            ModelCalls {
                calls: 3,
                unanswered: 1,
                waited_ms: 2_100,
                slow: 1,
                loads: 1,
                load_ms: 4_020,
            }
        );
        let json = to_json(&summary);
        assert_eq!(json["rounds_alone"]["ms_per_mail_looked_at"], 500);
        assert_eq!(json["rounds_beside_intake"]["ms_per_mail_looked_at"], 3000);
        // 1 s of fetches in 40 s of rounds, 0.3 s of links in 0.9 s of the check stage.
        assert_eq!(json["steps"]["mail.fetch"]["share_per_mille"], 25);
        assert_eq!(json["steps"]["check.links"]["share_per_mille"], 333);
        assert_eq!(json["steps"]["intake.check"]["share_per_mille"], 900);
        assert_eq!(json["waits"]["lock"]["waits_over_200_ms"], 1);
        assert_eq!(json["waits"]["lock"]["round_waited_ms"], 600);
        assert_eq!(json["waits"]["model"]["waited_over_200_ms"], 1);
    }

    fn document(
        conn: &Connection,
        number: u8,
        source: &str,
        failed: &[(&str, Option<&str>)],
    ) -> i64 {
        conn.execute(
            "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, text_state, state)
             VALUES (?1, 'pdf', 'invoice', ?2, 1, ?3, ?4, 'text', 'waiting')",
            params![format!("{number:064x}"), format!("d{number}.pdf"), source, testing::t0().to_string()],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        for (check, field) in failed {
            conn.execute(
                "INSERT INTO field_checks (document_id, field, check_id, passed, detail, checked_at) VALUES (?1, ?2, ?3, 0, 'x', 'x')",
                params![id, field, check],
            )
            .unwrap();
        }
        id
    }

    #[test]
    fn what_waits_is_counted_by_its_first_reason_and_its_source() {
        let dir = tempfile::tempdir().unwrap();
        let Opened::Ready(ready) =
            archive::open(&dir.path().join(archive::FILE_NAME), testing::t0()).unwrap()
        else {
            panic!("the archive did not open");
        };
        let conn = ready.connection();
        document(conn, 1, "mail", &[(PRESENT, Some("gross"))]);
        document(
            conn,
            2,
            "mail",
            &[(PRESENT, Some("gross")), (DUPLICATE, None)],
        );
        document(conn, 3, "folder", &[(DUPLICATE, None), (KIND, None)]);
        // Set aside by the owner: it has left "Prüfen".
        let held = document(conn, 4, "mail", &[(SUM, None)]);
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, 'hold', '1', '1', 'owner', 'x')",
            [held],
        )
        .unwrap();
        let counts = waiting(conn).unwrap();
        let group = |reason: &str, field: Option<&str>, source: &str| Waiting {
            reason: reason.to_owned(),
            field: field.map(str::to_owned),
            source: source.to_owned(),
        };
        assert_eq!(
            counts,
            BTreeMap::from([
                (group("PRESENT", Some("gross"), "mail"), 2),
                (group("KIND", None, "folder"), 1),
            ])
        );
        let shown: u32 = crate::review::groups(conn)
            .unwrap()
            .iter()
            .map(|(_, count)| count)
            .sum();
        assert_eq!(shown, counts.values().sum::<u32>());
        let json = waiting_json(&counts);
        assert_eq!(json["by_reason"]["PRESENT"], 2);
        assert_eq!(json["by_source"]["mail"], 2);
        assert_eq!(json["by_source"]["folder"], 1);
        assert_eq!(json["groups"].as_array().unwrap().len(), 2);
    }
}
