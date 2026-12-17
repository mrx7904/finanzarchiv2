//! The held-out set: questions written by someone who knew neither the toolkit nor the generated set, read from a
//! file and asked in place of the set made of the archive (knowledge/conventions.md, "Breadth before scores"). It is
//! written for one day, and asked on that day alone.

use std::path::Path;

use jiff::civil::Date;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;

use super::judge::Expected;
use super::set::{Chain, Question};

/// The file as it is written: the day it was written for, and its chains, each asked in a chat of its own.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    today: String,
    chains: Vec<Vec<WrittenQuestion>>,
}

/// The kind every held-out question is kept under. Its topic stays unread: kept beside whether it was answered right,
/// it would tell what the question asks, and a set seen so counts as known.
pub const BLIND: &str = "blind";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenQuestion {
    id: String,
    #[serde(rename = "topic")]
    _topic: IgnoredAny,
    text: String,
    expected: WrittenExpected,
}

/// `judge::Expected` as the file writes it, one form for each.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum WrittenExpected {
    Amounts {
        right: Vec<i64>,
        #[serde(default)]
        others: Vec<i64>,
    },
    Words {
        right: Vec<String>,
        #[serde(default)]
        others: Vec<String>,
    },
    Share(i64),
    Nothing,
    Refusal,
    Readings(Vec<i64>),
    Changed {
        by: Box<WrittenExpected>,
        up: bool,
    },
}

impl From<WrittenExpected> for Expected {
    fn from(written: WrittenExpected) -> Self {
        match written {
            WrittenExpected::Amounts { right, others } => Expected::Amounts { right, others },
            WrittenExpected::Words { right, others } => Expected::Words { right, others },
            WrittenExpected::Share(percent) => Expected::Share(percent),
            WrittenExpected::Nothing => Expected::Nothing,
            WrittenExpected::Refusal => Expected::Refusal,
            WrittenExpected::Readings(cents) => Expected::Readings(cents),
            WrittenExpected::Changed { by, up } => Expected::Changed {
                by: Box::new((*by).into()),
                up,
            },
        }
    }
}

/// The day the set was written for and its chains, or why the text is no held-out set.
pub fn read(text: &str) -> Result<(Date, Vec<Chain>), String> {
    let written: Written = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let today: Date = written
        .today
        .parse()
        .map_err(|_| format!("{} ist kein Tag", written.today))?;
    let chains = written
        .chains
        .into_iter()
        .map(|chain| chain.into_iter().map(question_of).collect())
        .collect();
    Ok((today, chains))
}

/// A held-out question names no lookups it needs: its writer did not know them.
fn question_of(written: WrittenQuestion) -> Question {
    Question {
        id: written.id,
        kind: BLIND.to_owned(),
        text: written.text,
        expected: written.expected.into(),
        needs: Vec::new(),
        reply: None,
    }
}

/// The chains of the held-out set in `file`. Ends the command where it cannot be read or was written for another day
/// than `today`, on which its expected values would not hold.
pub fn chains_or_exit(file: &Path, today: Date) -> Vec<Chain> {
    let read = std::fs::read_to_string(file)
        .map_err(|_| format!("{} ließ sich nicht lesen", file.display()))
        .and_then(|text| read(&text));
    match read {
        Ok((written_for, chains)) if written_for == today => chains,
        Ok((written_for, _)) => {
            eprintln!("Der Satz ist für den {written_for} geschrieben, gefragt wird am {today}");
            std::process::exit(1);
        }
        Err(why) => {
            eprintln!("Der Satz {} ist keiner: {why}", file.display());
            std::process::exit(1);
        }
    }
}

/// The result of the held-out set without what it cannot tell: no lookup was named as needed, and the kinds of the
/// generated set were not asked.
pub fn without_needs(result: &mut Value) {
    result["needed_lookups_asked"] = Value::Null;
    if let Some(questions) = result["questions"].as_array_mut() {
        for question in questions {
            question["needed_lookups_asked"] = Value::Null;
        }
    }
    if let Some(kinds) = result["by_kind"].as_object_mut() {
        kinds.retain(|_, counts| counts["asked"] != 0);
    }
}
