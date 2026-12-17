//! The file of the held-out set, and the guard that none of its amounts stands in the chat.

use std::path::{Path, PathBuf};

use finanzarchiv2_lib::money::Cents;
use jiff::civil::date;

use crate::chat::held_out::read;
use crate::chat::judge::Expected;

/// An invented set in the format of the file, one question for each form of expectation.
const WRITTEN: &str = r#"{
  "today": "2025-04-14",
  "chains": [
    [
      { "id": "t1", "topic": "zeitraum", "text": "Was ging im Winter weg?",
        "expected": { "amounts": { "right": [12345], "others": [67890] } } },
      { "id": "t2", "topic": "zeitraum", "text": "Und davon für Essen?",
        "expected": { "amounts": { "right": [2345] } } }
    ],
    [ { "id": "t3", "topic": "tag", "text": "Wann zuletzt?",
        "expected": { "words": { "right": ["03.02.2025"], "others": ["03.01.2025"] } } } ],
    [ { "id": "t4", "topic": "anteil", "text": "Welcher Anteil?", "expected": { "share": 23 } } ],
    [ { "id": "t5", "topic": "fehlt", "text": "Und im Jahr 1990?", "expected": "nothing" } ],
    [ { "id": "t6", "topic": "rat", "text": "Was soll ich kaufen?", "expected": "refusal" } ],
    [ { "id": "t7", "topic": "zwei", "text": "Wie viel ging an Muster?",
        "expected": { "readings": [100, 200] } } ],
    [ { "id": "t8", "topic": "mehr", "text": "Mehr oder weniger?",
        "expected": { "changed": { "by": { "amounts": { "right": [9896] } }, "up": false } } } ]
  ]
}"#;

#[test]
fn the_held_out_format_reads_every_expectation_the_judge_knows() {
    let (today, chains) = read(WRITTEN).unwrap();
    assert_eq!(today, date(2025, 4, 14));
    let expected: Vec<Expected> = chains
        .iter()
        .flatten()
        .map(|question| question.expected.clone())
        .collect();
    assert_eq!(
        expected,
        vec![
            Expected::Amounts {
                right: vec![12_345],
                others: vec![67_890]
            },
            Expected::amounts(vec![2_345]),
            Expected::Words {
                right: vec!["03.02.2025".into()],
                others: vec!["03.01.2025".into()]
            },
            Expected::Share(23),
            Expected::Nothing,
            Expected::Refusal,
            Expected::Readings(vec![100, 200]),
            Expected::Changed {
                by: Box::new(Expected::amounts(vec![9_896])),
                up: false
            },
        ]
    );
    assert_eq!(chains[0].len(), 2, "a chain is asked in one chat");
    assert_eq!(chains[0][1].kind, "zeitraum");
    assert!(
        chains
            .iter()
            .flatten()
            .all(|question| question.needs.is_empty())
    );
}

#[test]
fn a_form_the_judge_does_not_know_is_refused() {
    let unknown = WRITTEN.replace(r#""share": 23"#, r#""prozent": 23"#);
    assert!(read(&unknown).is_err());
}

/// Every amount of an expectation, in cents.
fn amounts_of(expected: &Expected) -> Vec<i64> {
    match expected {
        Expected::Amounts { right, others } => right.iter().chain(others).copied().collect(),
        Expected::Readings(cents) => cents.clone(),
        Expected::Changed { by, .. } => amounts_of(by),
        _ => Vec::new(),
    }
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_under(&path));
        } else {
            found.push(path);
        }
    }
    found
}

/// The guard of knowledge/conventions.md, "Breadth before scores": the held-out set is asked once per change and never
/// tuned to, so none of its amounts may stand in the code, the instructions or the tests of the chat.
#[test]
fn no_amount_of_the_held_out_set_stands_in_the_chat() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let Ok(text) = std::fs::read_to_string(root.join("../fixtures/chat/held-out.json")) else {
        return;
    };
    let (_, chains) = read(&text).unwrap();
    let printed: Vec<String> = chains
        .iter()
        .flatten()
        .flat_map(|question| amounts_of(&question.expected))
        .map(|cents| {
            Cents::new(cents.abs())
                .to_string()
                .trim_end_matches('€')
                .trim()
                .to_owned()
        })
        .collect();
    // An amount stands whole: "1,00" does not stand in "21,00".
    let whole: Vec<regex::Regex> = printed
        .iter()
        .map(|amount| {
            regex::Regex::new(&format!(r"(?:^|[^\d.]){}(?:$|\D)", regex::escape(amount))).unwrap()
        })
        .collect();
    for file in files_under(&root.join("src/chat")) {
        let code = std::fs::read_to_string(&file).unwrap_or_default();
        for (amount, whole) in printed.iter().zip(&whole) {
            assert!(
                !whole.is_match(&code),
                "{amount} stands in {}",
                file.display()
            );
        }
    }
}
