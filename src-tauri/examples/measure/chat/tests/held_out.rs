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
    assert!(
        chains
            .iter()
            .flatten()
            .all(|question| question.kind == crate::chat::held_out::BLIND),
        "a topic would tell what a held-out question asks"
    );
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

/// Every word of an expectation: days, months, names, numbers of invoices, counts.
fn words_of(expected: &Expected) -> Vec<String> {
    match expected {
        Expected::Words { right, others } => right.iter().chain(others).cloned().collect(),
        Expected::Changed { by, .. } => words_of(by),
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

/// The cents a literal of code must reach before it is taken for an amount and not for a year or a small number.
const LEAST_CENTS_OF_A_LITERAL: i64 = 10_000;

/// Every way code, a test or a sentence writes an amount, each matched whole: "845,00", "84_500" or "84500" as cents,
/// and "845 €" or "845 Euro" for whole euros.
fn ways_of_writing(cents: i64) -> Vec<regex::Regex> {
    let cents = cents.abs();
    let printed = Cents::new(cents).to_string();
    let euros = printed.trim_end_matches('€').trim();
    let mut ways = vec![format!(r"(?:^|[^\d.]){}(?:$|\D)", regex::escape(euros))];
    if cents >= LEAST_CENTS_OF_A_LITERAL {
        ways.push(format!(r"(?:^|[^\d_]){}(?:$|[^\d_])", grouped(cents)));
    }
    if cents % 100 == 0 {
        let whole = euros.trim_end_matches(",00");
        let plain = whole.replace('.', "");
        for written in [whole, plain.as_str()] {
            ways.push(format!(
                r"(?:^|[^\d.,]){}\s?(?:€|Euro\b|EUR\b)",
                regex::escape(written)
            ));
        }
    }
    ways.iter()
        .map(|way| regex::Regex::new(way).unwrap())
        .collect()
}

/// A number with an underscore allowed between its groups of three, as Rust writes a literal.
fn grouped(number: i64) -> String {
    let digits = number.to_string();
    let first = digits.len() % 3;
    let mut groups: Vec<&str> = Vec::new();
    if first > 0 {
        groups.push(&digits[..first]);
    }
    groups.extend(
        (first..digits.len())
            .step_by(3)
            .map(|at| &digits[at..at + 3]),
    );
    groups.join("_?")
}

/// The files of the chat: its code, its instructions and its tests.
fn files_of_the_chat(root: &Path) -> Vec<PathBuf> {
    let mut files = files_under(&root.join("src/chat"));
    files.push(root.join("src/chat.rs"));
    files
}

/// The files of the set made of the archive, whose amounts the core computes.
fn files_of_the_set(root: &Path) -> Vec<PathBuf> {
    let mut files = files_under(&root.join("examples/measure/chat/set"));
    files.push(root.join("examples/measure/chat/set.rs"));
    files
}

/// The guard of knowledge/conventions.md, "Breadth before scores": the held-out set is asked once per change and never
/// tuned to, so none of its amounts may stand in the code, the instructions or the tests of the chat or in the set made
/// of the archive, and none of its words in the chat. A failure names the file and what stood there, never the value,
/// so reading it does not open the set. The set's words may stand in the generated set, which asks of the same corpus.
#[test]
fn nothing_of_the_held_out_set_stands_in_the_chat_or_the_generated_set() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join("../fixtures/chat/held-out.json"))
        .expect("the held-out set is in the repository, the guard runs on it");
    let (_, chains) = read(&text).unwrap();
    let questions: Vec<&Expected> = chains
        .iter()
        .flatten()
        .map(|question| &question.expected)
        .collect();
    let amounts: Vec<regex::Regex> = questions
        .iter()
        .flat_map(|expected| amounts_of(expected))
        .flat_map(ways_of_writing)
        .collect();
    let words: Vec<String> = questions
        .iter()
        .flat_map(|expected| words_of(expected))
        .collect();
    for file in files_of_the_chat(root)
        .into_iter()
        .chain(files_of_the_set(root))
    {
        let code = std::fs::read_to_string(&file).unwrap();
        assert!(
            !amounts.iter().any(|way| way.is_match(&code)),
            "an amount of the held-out set stands in {}",
            file.display()
        );
    }
    for file in files_of_the_chat(root) {
        let code = std::fs::read_to_string(&file).unwrap();
        assert!(
            !words.iter().any(|word| code.contains(word.as_str())),
            "a word of the held-out set stands in {}",
            file.display()
        );
    }
}

#[test]
fn an_amount_is_found_as_cents_as_whole_euros_and_as_printed() {
    let ways = ways_of_writing(84_500);
    for code in [
        "Cents::new(84_500)",
        "-84500,",
        "über 845 €",
        "845 Euro",
        "845,00 €",
    ] {
        assert!(ways.iter().any(|way| way.is_match(code)), "{code}");
    }
    for code in ["184_500", "8450", "1.845 €", "845,01"] {
        assert!(!ways.iter().any(|way| way.is_match(code)), "{code}");
    }
}
