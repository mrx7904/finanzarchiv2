//! The unseen questions: written for a run and seen by nobody while the chat was built (knowledge/conventions.md,
//! "Breadth before scores"), asked on a copy of the owner's archive. The core computes no right answer for them, so
//! they are judged by hand from the answers, which the result keeps in `measurements/private/`. Only counts leave it
//! (knowledge/decision-chat.md, "The depth of an answer"). A question may carry the owner's reply to a question back,
//! which is sent only where the chat asks back, so the answer after it is judged too.

use std::collections::BTreeMap;
use std::path::Path;

use finanzarchiv2_lib::chat::parts::{self, Part};
use serde_json::{Value, json};

use super::judge::{Expected, Wrong};
use super::replied::{self, Sent};
use super::set::{Chain, Question};
use super::{Record, mean};

/// The kind every unseen question is kept under, and the start of its id.
pub const KIND: &str = "ungesehen";

/// What a line of the owner's reply begins with, after its indentation.
const REPLY: char = '>';

/// The chains of a file of questions: one question per line, an indented line a follow-up in the chain of the line
/// before it. A line whose text begins with ">", indented or not, is never a question: it is the owner's reply to a
/// question back of the question above it, sent only where the chat asks back, the last such line of a question that
/// holds a text counting. Empty lines and lines that begin with `#` are skipped. A question's id names its chain and its place in it,
/// counted from 1 in the file, so the parts of a run keep the ids of the whole.
pub fn chains(text: &str) -> Vec<Chain> {
    let mut chains: Vec<Chain> = Vec::new();
    for line in text.lines() {
        let question = line.trim();
        if question.is_empty() || question.starts_with('#') {
            continue;
        }
        if let Some(reply) = question.strip_prefix(REPLY) {
            let reply = reply.trim();
            if let Some(asked) = chains.last_mut().and_then(|chain| chain.last_mut())
                && !reply.is_empty()
            {
                asked.reply = Some(reply.to_owned());
            }
            continue;
        }
        if !line.starts_with(char::is_whitespace) || chains.is_empty() {
            chains.push(Vec::new());
        }
        let number = chains.len();
        if let Some(chain) = chains.last_mut() {
            chain.push(Question {
                id: format!("{KIND}.{number}.{}", chain.len() + 1),
                kind: KIND.to_owned(),
                text: question.to_owned(),
                expected: Expected::ByHand,
                needs: Vec::new(),
                reply: None,
            });
        }
    }
    chains
}

/// The chains of the questions in `file`. Ends the command where it cannot be read or holds no question.
pub fn chains_or_exit(file: &Path) -> Vec<Chain> {
    let Ok(text) = std::fs::read_to_string(file) else {
        eprintln!("{} ließ sich nicht lesen", file.display());
        std::process::exit(1);
    };
    let chains = chains(&text);
    if chains.is_empty() {
        eprintln!("{} hält keine Frage", file.display());
        std::process::exit(1);
    }
    chains
}

/// Why the unseen questions may not be asked with these places. Their answers name the owner's parties and amounts
/// and go under `<out>/private/`, which git ignores only as `measurements/private/` of `repository`, the root of the
/// checkout, so `out` must be its `measurements/`. A file of questions in the repository outside that folder would be
/// committed, and seen by the sessions after.
pub fn refusal_of_places(questions: &Path, out: &Path, repository: &Path) -> Option<String> {
    let Ok(questions) = questions.canonicalize() else {
        return Some(format!(
            "Die Datei der Fragen {} gibt es nicht",
            questions.display()
        ));
    };
    let measurements = repository.join("measurements");
    let ignored = matches!(
        (out.canonicalize(), measurements.canonicalize()),
        (Ok(out), Ok(measurements)) if out == measurements
    );
    if !ignored {
        return Some(format!(
            "Die Antworten der ungesehenen Fragen gehen nur nach {}, das git übergeht: --out muss dorthin zeigen",
            measurements.join("private").display()
        ));
    }
    let in_repository = repository
        .canonicalize()
        .is_ok_and(|root| questions.starts_with(root));
    let kept_private = measurements
        .join("private")
        .canonicalize()
        .is_ok_and(|private| questions.starts_with(private));
    (in_repository && !kept_private).then(|| {
        format!(
            "Die Datei der Fragen {} läge im Repository und würde gesehen: sie gehört nach measurements/private/ oder \
             außerhalb des Repositorys",
            questions.display()
        )
    })
}

/// The result of the unseen questions: the counts, and each question with its answer to be judged by hand. A reply
/// sent after a question back stands with its question and is counted in the counts of asking back alone
/// (`replied::with_counts`).
pub fn result(records: &[Record], made: usize, context: Option<u64>) -> Value {
    let mut by_depth: BTreeMap<String, usize> = BTreeMap::new();
    for record in records {
        let depth = record.way.as_ref().and_then(|way| way.depth);
        *by_depth
            .entry(json!(depth).as_str().unwrap_or("keine").to_owned())
            .or_default() += 1;
    }
    let counted =
        |holds: &dyn Fn(&Record) -> bool| records.iter().filter(|record| holds(record)).count();
    let way_holds = |record: &Record, holds: &dyn Fn(&finanzarchiv2_lib::chat::Way) -> bool| {
        record.way.as_ref().is_some_and(holds)
    };
    let result = json!({
        "reader": "chat",
        "set": KIND,
        "made": made,
        "asked": records.len(),
        "by_depth": by_depth,
        "failed": counted(&|record| record.wrong.is_some()),
        "corrected": counted(&|record| way_holds(record, &|way| !way.corrected.is_empty())),
        "replaced": counted(&|record| way_holds(record, &|way| !way.replaced.is_empty())),
        "first_sentence_lost": counted(&|record| !first_sentence_kept(record)),
        "mean_seconds": mean(records.iter().map(|record| record.answered.as_secs_f64())),
        "mean_seconds_to_first_sign": mean(records.iter().map(|record| record.first_sign.as_secs_f64())),
        "mean_rounds": mean(records.iter().map(|record| record.rounds.len() as f64)),
        "largest_prompt_tokens": records.iter().flat_map(|record| record.rounds.iter().map(|round| round.tokens.prompt)).max(),
        "context_length": context,
        "questions": records.iter().map(question_json).collect::<Vec<_>>(),
    });
    replied::with_counts(result, records)
}

/// The counts of the unseen questions, in German as the other runs tell theirs.
pub fn print_summary(result: &Value) {
    println!(
        "  {} Fragen gemacht, {} gefragt, {} gescheitert, {} gleich beginnend, nach Tiefe {}",
        result["made"],
        result["asked"],
        result["failed"],
        result["same_start"]["sharing"],
        result["by_depth"]
    );
    println!(
        "  korrigiert {}, Beträge weggelassen in {}, erster Satz verloren in {}, nachgefragt {}, darauf geantwortet {} \
         (gewählt {}, unter „Andere“ {}), im Schnitt {} s",
        result["corrected"],
        result["replaced"],
        result["first_sentence_lost"],
        result["asked_back"],
        result["replied"],
        result["replied_picked"],
        result["replied_other"],
        result["mean_seconds"]
    );
}

/// A question as the result keeps it: its text, the answer, whether it asked back and with which choices, the reading
/// it named, the depth it was given at and what code did to it. The owner's reply after a question back is kept the
/// same way under `reply`, its `question` the sentence sent through the card, its `card` who asked the card, how many
/// choices it ticked and whether its text went under "Andere", and its `answer` the answer after it, none where no
/// reply was sent.
fn question_json(record: &Record) -> Value {
    let way = record.way.clone().unwrap_or_default();
    json!({
        "id": record.id,
        "question": record.question,
        "answer": record.answer,
        "asked_back": !record.choices.is_empty(),
        "choices": record.labels(),
        "reading": record.reading,
        "card": record.sent.map(Sent::json),
        "reply": record.reply.as_deref().map(question_json),
        "depth": way.depth,
        "failed": record.wrong.map(Wrong::code),
        "seconds": record.answered.as_secs_f64(),
        "seconds_to_first_sign": record.first_sign.as_secs_f64(),
        "rounds": record.rounds.len(),
        "lookups": record.lookups,
        "corrected": way.corrected,
        "replaced": way.replaced,
        "first_sentence_kept": first_sentence_kept(record),
    })
}

/// Whether the first sentence the model wrote last stands in the answer after code took amounts out: the one that
/// names the value asked for. True where code took nothing out.
pub fn first_sentence_kept(record: &Record) -> bool {
    if record
        .way
        .as_ref()
        .is_none_or(|way| way.replaced.is_empty())
    {
        return true;
    }
    let written = record
        .rounds
        .iter()
        .rev()
        .map(|round| round.text.as_str())
        .find(|text| !text.trim().is_empty())
        .unwrap_or_default();
    first_sentence(written).is_none_or(|first| record.answer.contains(&first))
}

/// The first sentence of a text, the first item where it begins with a list, none where it begins with a table.
fn first_sentence(text: &str) -> Option<String> {
    match parts::of(text).into_iter().next()? {
        Part::Text(words) => parts::sentences(&words)
            .first()
            .map(|sentence| sentence.trim().to_owned()),
        Part::List(items) => items.into_iter().next(),
        Part::Table { .. } => None,
    }
}
