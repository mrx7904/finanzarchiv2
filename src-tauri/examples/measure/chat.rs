//! The chat asked a fixed set of questions whose right answer the core computes on the same archive: per question
//! whether the answer is right and why not, the lookups asked against those needed, the rounds with the model, the
//! seconds until the first sign and until the answer, and the tokens Ollama reports beside the context length the
//! model ran with (knowledge/decision-chat.md).
//!
//! On the generated corpus, read into an archive of its own, the result goes to `measurements/` with the questions
//! and the answers, which are all invented. On a copy of the owner's archive only the counts go to
//! `measurements/private/`, never a question or an answer, which name the owner's parties and amounts. The held-out
//! set keeps no question and no answer either, so the measurements do not spread it. The one exception: the unseen
//! questions of `--questions`, asked on the copy, keep their questions and answers in `measurements/private/`, which
//! git ignores, since only a reader can judge them. Only their counts leave it. An answer that asks back is followed
//! by the owner's reply where its question holds one, sent through the card in the same chat as the window sends it
//! (`replied`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use finanzarchiv2_lib::chat::{self, CheckedReply, Choice, Choosing, DepthChosen, Turn};

use finanzarchiv2_lib::ollama::{
    self, Heard, LocalModel, ModelError, Question as Asked, Reply, Sampling, Talk, Think, Tokens,
};
use jiff::civil::Date;
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::model::Source;
use crate::open::{MODEL_BUDGET, OUT_OF_TIME, model_or_exit, open_copy, unload};
use crate::tally::write;

mod corpus;
mod held_out;
pub mod judge;
mod part;
mod replied;
pub mod set;
mod starts;
mod timed;
pub mod unseen;

use judge::{Wrong, judged};
pub use part::Part;
use set::{Chain, Kind, Question};
use timed::timed;

/// One turn of the model while the chat asked it: the tokens it took, the lookups it called, as the model wrote
/// them (its tool by `tool`, its arguments by `arguments`), the text it wrote before code judged it, and the
/// temperature it was sent at.
#[derive(Debug, Clone, PartialEq)]
pub struct Round {
    pub tokens: Tokens,
    pub calls: Vec<Value>,
    pub text: String,
    pub temperature: f64,
}

impl Round {
    /// The lookups by the names the model called them.
    fn tools(&self) -> impl Iterator<Item = String> + '_ {
        self.calls
            .iter()
            .map(|call| call["tool"].as_str().unwrap_or_default().to_owned())
    }
}

/// What the model gave on one turn of a talk.
pub type Talked = Result<Reply, ModelError>;

/// The way a measurement lets the model talk: Ollama, or a model that plays given turns.
type Talking<'a> = dyn Fn(&Talk, &mut dyn FnMut(Heard)) -> Talked + Send + Sync + 'a;

/// The model as the chat asks it, keeping what each of its turns took.
pub struct Counted<'a> {
    talk: Box<Talking<'a>>,
    rounds: Mutex<Vec<Round>>,
    thinks: bool,
}

impl<'a> Counted<'a> {
    /// A model that can think, as a runtime that cannot tell says.
    pub fn new(talk: impl Fn(&Talk, &mut dyn FnMut(Heard)) -> Talked + Send + Sync + 'a) -> Self {
        Self {
            talk: Box::new(talk),
            rounds: Mutex::new(Vec::new()),
            thinks: true,
        }
    }

    /// The model as it says it can think, so "Gründlich" is asked of a model that cannot as the app asks it.
    pub fn thinking(self, thinks: bool) -> Self {
        Self { thinks, ..self }
    }

    /// The rounds since the last time they were taken.
    fn take(&self) -> Vec<Round> {
        self.rounds
            .lock()
            .map(|mut rounds| std::mem::take(&mut *rounds))
            .unwrap_or_default()
    }
}

impl LocalModel for Counted<'_> {
    fn name(&self) -> String {
        "gemessen".into()
    }

    fn ask(&self, _question: &Asked) -> Result<String, ModelError> {
        Err(ModelError::BadAnswer("der Chat spricht".into()))
    }

    fn thinks(&self) -> bool {
        self.thinks
    }

    fn talk(&self, talk: &Talk, on: &mut dyn FnMut(Heard)) -> Talked {
        let reply = (self.talk)(talk, on);
        let round = Round {
            temperature: temperature_of(talk.sampling),
            text: reply
                .as_ref()
                .map(|reply| reply.text.clone())
                .unwrap_or_default(),
            tokens: reply.as_ref().map(|reply| reply.tokens).unwrap_or_default(),
            calls: reply
                .as_ref()
                .map(|reply| {
                    reply
                        .calls
                        .iter()
                        .map(|call| json!({ "tool": call.name, "arguments": call.arguments }))
                        .collect()
                })
                .unwrap_or_default(),
        };
        if let Ok(mut rounds) = self.rounds.lock() {
            rounds.push(round);
        }
        reply
    }
}

/// The temperature a talk is sent at: 0 where it is repeatable.
fn temperature_of(sampling: Sampling) -> f64 {
    match sampling {
        Sampling::Repeatable => 0.0,
        Sampling::Varied(temperature) => temperature,
    }
}

/// The rounds of a run by the temperature each was sent at, written as "0" or "0.5": a depth that places its value
/// varies its words only after a lookup returned, and "Passend" mixes the depths.
fn rounds_by_temperature(records: &[Record]) -> BTreeMap<String, usize> {
    let mut by_temperature = BTreeMap::new();
    let replies = records.iter().filter_map(|record| record.reply.as_deref());
    for round in records
        .iter()
        .chain(replies)
        .flat_map(|record| &record.rounds)
    {
        *by_temperature
            .entry(round.temperature.to_string())
            .or_default() += 1;
    }
    by_temperature
}

/// What one question brought.
#[derive(Debug, Clone)]
pub struct Record {
    pub id: String,
    /// The code of the question's kind, or `held_out::BLIND`.
    pub kind: String,
    pub wrong: Option<Wrong>,
    /// The lookups the model asked for, in their order.
    pub lookups: Vec<String>,
    /// Whether they hold every lookup the question needs.
    pub needed: bool,
    pub rounds: Vec<Round>,
    pub first_sign: Duration,
    pub answered: Duration,
    pub question: String,
    /// The text of the answer, or the error in its place.
    pub answer: String,
    /// The choices of an answer that asked back, and whether one of them may be ticked or several.
    pub choices: Vec<Choice>,
    pub choosing: Option<Choosing>,
    /// The reading the answer took of a word with several, in words, none where it took none.
    pub reading: Option<String>,
    /// The turn the answer makes for the questions after it in its chat, none after an error.
    pub turn: Option<Turn>,
    /// The way of the answer, with the depth it was given at and the amounts code corrected or took out, none after an
    /// error.
    pub way: Option<chat::Way>,
    /// The owner's reply to the question back, sent through its card as the next question of the chat: its
    /// `question` is the sentence the window keeps of it, its `answer` the answer after it. None where the answer did
    /// not ask back or the question holds no reply.
    pub reply: Option<Box<Record>>,
    /// How the record of a reply went through its card, none for a question of the owner's own.
    pub sent: Option<replied::Sent>,
}

impl Record {
    /// The labels of the choices of the question back.
    pub fn labels(&self) -> Vec<&str> {
        self.choices
            .iter()
            .map(|choice| choice.label.as_str())
            .collect()
    }
}

/// How a run asks: within its budget, at a depth, with the thinking it measures or else the depth's, on a fixed day
/// so the same corpus measures the same in any year.
pub struct Run {
    pub budget: Duration,
    pub think: Option<Think>,
    pub depth: DepthChosen,
    pub today: Date,
}

/// What a measurement of the chat asks, by the flags of the command.
pub struct Measured<'a> {
    pub model_name: String,
    pub source: Source<'a>,
    /// The thinking of `--think`, none for the depth's.
    pub think: Option<Think>,
    pub depth: DepthChosen,
    /// The day of `--today`. Without it the corpus names its day in `corpus.json`, else it is the local day.
    pub today: Option<Date>,
    pub part: Part,
    /// The held-out set of `--set`, asked in place of the set made of the archive.
    pub held_out: Option<PathBuf>,
    /// The unseen questions of `--questions`, asked on a copy in place of the set made of it.
    pub questions: Option<PathBuf>,
}

/// Asks the chains of the set in order, each in a chat of its own, until the budget is spent. Where an answer asks
/// back and its question holds the owner's reply, the reply is sent next in the same chat through the card, as the
/// window sends it, and kept with the record of the question. Gives back the records and whether the budget ended the
/// run.
pub fn ask_all(
    conn: &Connection,
    model: &Counted<'_>,
    chains: &[Chain],
    asked: &Run,
) -> (Vec<Record>, bool) {
    let started = Instant::now();
    let mut records = Vec::new();
    for chain in chains {
        if started.elapsed() > asked.budget {
            return (records, true);
        }
        let mut history: Vec<Turn> = Vec::new();
        let mut ask = |question: &Question, reply: Option<&CheckedReply>| {
            let asking = chat::Asking {
                question: &question.text,
                history: &history,
                today: asked.today,
                range: None,
                depth: asked.depth.resolved(&question.text, &history),
                think: asked.think.as_ref(),
                reply: reply.map(CheckedReply::asking),
            };
            let record = ask_one(conn, model, question, &asking);
            history.extend(record.turn.clone());
            record
        };
        for question in chain {
            let mut record = ask(question, None);
            if let Some(replying) = replied::reply_to(question, &record) {
                let mut replied = ask(&replying.question, Some(&replying.card));
                replied.sent = Some(replying.sent);
                record.reply = Some(Box::new(replied));
            }
            records.push(record);
        }
    }
    (records, false)
}

/// One question of the set, asked in its chat as `asking` puts it, as the window asks it.
fn ask_one(
    conn: &Connection,
    model: &Counted<'_>,
    question: &Question,
    asking: &chat::Asking<'_>,
) -> Record {
    let timed = timed(conn, model, asking);
    let answer = timed.answer;
    let lookups: Vec<String> = timed.rounds.iter().flat_map(Round::tools).collect();
    let text = answer.as_ref().ok().map(|answer| answer.text.as_str());
    let choices: Vec<Choice> = answer
        .as_ref()
        .map(|answer| answer.choices.clone())
        .unwrap_or_default();
    // A question with two readings is answered right by asking back.
    let asked_back_right =
        matches!(question.expected, judge::Expected::Readings(_)) && choices.len() >= 2;
    Record {
        id: question.id.clone(),
        kind: question.kind.clone(),
        wrong: if asked_back_right {
            None
        } else {
            judged(text, &question.expected)
        },
        needed: holds_every_need(&lookups, &question.needs),
        lookups,
        rounds: timed.rounds,
        first_sign: timed.first_sign,
        answered: timed.answered,
        question: question.text.clone(),
        answer: match &answer {
            Ok(answer) => answer.text.clone(),
            Err(error) => format!("Fehler: {error}"),
        },
        turn: answer
            .as_ref()
            .ok()
            .map(|answer| Turn::of(&question.text, answer)),
        way: answer.as_ref().ok().map(|answer| answer.way.clone()),
        choosing: answer.as_ref().ok().and_then(|answer| answer.choosing),
        reading: answer
            .as_ref()
            .ok()
            .and_then(|answer| answer.reading.as_ref())
            .map(|reading| reading.taken.clone()),
        choices,
        reply: None,
        sent: None,
    }
}

/// Whether each need is met by a lookup of its own among those asked.
fn holds_every_need(lookups: &[String], needs: &[&[&str]]) -> bool {
    let mut left: Vec<&str> = lookups.iter().map(String::as_str).collect();
    needs.iter().all(|serving| {
        let Some(at) = left.iter().position(|lookup| serving.contains(lookup)) else {
            return false;
        };
        left.remove(at);
        true
    })
}

/// The chat on the corpus, read into an archive of its own, or on a copy of the owner's archive. Within the GPU
/// budget, counted from the first question, the model unloaded after.
pub fn measure_chat(measured: &Measured<'_>, out: &Path) {
    let model = model_or_exit(&measured.model_name);
    let scratch = tempfile::tempdir().unwrap_or_else(|_| std::process::exit(1));
    let (database, private) = match measured.source {
        Source::Archive(copy) => (open_copy(copy).path().to_path_buf(), true),
        Source::Corpus(corpus) => (corpus::read_into_archive(corpus, scratch.path()), false),
    };
    let Ok(conn) = chat::read_only(&database) else {
        eprintln!("Das Archiv ließ sich nicht lesend öffnen");
        std::process::exit(1);
    };
    let today = day_of(measured);
    let chains = measured.part.of_chains(chains_of(&conn, measured, today));
    let counted = Counted::new(|talk, on| model.talk_keeping(talk, ollama::KEEP_AT_WORK, on))
        .thinking(model.thinks());
    let run = Run {
        budget: MODEL_BUDGET,
        think: measured.think.clone(),
        depth: measured.depth,
        today,
    };
    let (records, out_of_time) = ask_all(&conn, &counted, &chains, &run);
    let context = model.context_length();
    let memory = model.loaded_bytes();
    unload(&model, &measured.model_name);
    let made = chains.iter().map(Vec::len).sum();
    let mut result = if measured.questions.is_some() {
        unseen::result(&records, made, context)
    } else {
        with_questions(report(&records, made, context), &records, measured, private)
    };
    result["model"] = json!(measured.model_name);
    result["memory_bytes"] = json!(memory);
    result["think"] = json!(run.think.as_ref().map(|think| format!("{think:?}")));
    result["depth"] = json!(run.depth);
    result["rounds_by_temperature"] = json!(rounds_by_temperature(&records));
    result["same_start"] = json!(starts::same_starts(&answers_of(&records)));
    result["day"] = json!(today.to_string());
    result["stopped"] = json!(out_of_time.then_some(OUT_OF_TIME));
    if measured.questions.is_some() {
        unseen::print_summary(&result);
    } else {
        print_summary(&result);
    }
    write(&result_path(measured, private, out, &run), &result);
}

/// The result of the set with its questions, which keep their texts on the invented corpus alone.
fn with_questions(
    mut result: Value,
    records: &[Record],
    measured: &Measured<'_>,
    private: bool,
) -> Value {
    let with_texts = !private && measured.held_out.is_none();
    result["questions"] = json!(
        records
            .iter()
            .map(|record| record_json(record, with_texts))
            .collect::<Vec<_>>()
    );
    if measured.held_out.is_some() {
        held_out::without_needs(&mut result);
    }
    result
}

/// The answers the chat gave, without the errors in place of one.
fn answers_of(records: &[Record]) -> Vec<&str> {
    records
        .iter()
        .filter(|record| record.wrong != Some(Wrong::Error))
        .map(|record| record.answer.as_str())
        .collect()
}

/// The day the questions are asked on: `--today`, else the day the corpus names, else the local day.
fn day_of(measured: &Measured<'_>) -> Date {
    let named = match measured.source {
        Source::Corpus(corpus) => corpus::day_of(corpus),
        Source::Archive(_) => None,
    };
    measured
        .today
        .or(named)
        .unwrap_or_else(finanzarchiv2_lib::days::local_today)
}

/// The unseen questions where they are asked, the held-out set where it is asked, which must be written for the day
/// of the run, else the set made of the archive.
fn chains_of(conn: &Connection, measured: &Measured<'_>, today: Date) -> Vec<Chain> {
    if let Some(file) = &measured.questions {
        return unseen::chains_or_exit(file);
    }
    match &measured.held_out {
        Some(file) => held_out::chains_or_exit(file, today),
        None => set::questions(conn, today).unwrap_or_default(),
    }
}

/// Where the result goes: the counts alone under `private/` for the owner's copy, else beside the other runs, with
/// thinking, a depth other than "Knapp", the held-out set and a part each named in the file, so the gate keeps its
/// files. The unseen questions go under `private/` with their depth always named.
fn result_path(measured: &Measured<'_>, private: bool, out: &Path, run: &Run) -> PathBuf {
    let thought = match &run.think {
        Some(think) if *think != Think::Off => "-think",
        _ => "",
    };
    let model_part = crate::model::file_part(&measured.model_name);
    let part = measured.part.suffix();
    let depth = format!("-{}", json!(run.depth).as_str().unwrap_or_default());
    if measured.questions.is_some() {
        return out.join("private").join(format!(
            "chat-unseen-{model_part}{thought}{depth}{part}.json"
        ));
    }
    let depth = if run.depth == DepthChosen::Brief {
        ""
    } else {
        depth.as_str()
    };
    let asked = format!("{model_part}{thought}{depth}{part}");
    if private {
        return out.join("private").join(format!("chat-{asked}.json"));
    }
    let set = if measured.held_out.is_some() {
        "-held-out"
    } else {
        ""
    };
    out.join(format!("synthetic-chat{set}-{asked}.json"))
}

/// The counts of a run: per kind asked and right, the wrong ones by why, the seconds, the rounds and the largest
/// prompt beside the context length.
pub fn report(records: &[Record], made: usize, context: Option<u64>) -> Value {
    // The kinds of the set stand with none asked too, so two runs list the same kinds.
    let mut by_kind: BTreeMap<&str, (u32, u32)> =
        Kind::ALL.iter().map(|kind| (kind.code(), (0, 0))).collect();
    let mut wrong: BTreeMap<&str, u32> = Wrong::ALL.iter().map(|why| (why.code(), 0)).collect();
    for record in records {
        let counts = by_kind.entry(record.kind.as_str()).or_default();
        counts.0 += 1;
        match record.wrong {
            None => counts.1 += 1,
            Some(why) => *wrong.entry(why.code()).or_default() += 1,
        }
    }
    let seconds = |of: &dyn Fn(&Record) -> Duration| {
        mean(records.iter().map(|record| of(record).as_secs_f64()))
    };
    let prompts = records
        .iter()
        .flat_map(|record| record.rounds.iter().map(|round| round.tokens.prompt));
    let counted = json!({
        "reader": "chat",
        "made": made,
        "asked": records.len(),
        "right": records.iter().filter(|record| record.wrong.is_none()).count(),
        "by_kind": by_kind.iter().map(|(kind, (asked, right))| (*kind, json!({ "asked": asked, "right": right }))).collect::<BTreeMap<_, _>>(),
        "wrong": wrong,
        "needed_lookups_asked": records.iter().filter(|record| record.needed).count(),
        "mean_seconds": seconds(&|record| record.answered),
        "mean_seconds_to_first_sign": seconds(&|record| record.first_sign),
        "mean_rounds": mean(records.iter().map(|record| record.rounds.len() as f64)),
        "largest_prompt_tokens": prompts.max(),
        "context_length": context,
    });
    replied::with_counts(counted, records)
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, count) = values.fold((0.0, 0_u32), |(sum, count), value| (sum + value, count + 1));
    (count > 0).then(|| sum / f64::from(count))
}

/// A record as the result keeps it; the question, the lookups as the model wrote them and the answer only where
/// `with_texts`, on the invented corpus.
fn record_json(record: &Record, with_texts: bool) -> Value {
    let mut kept = json!({
        "id": record.id,
        "kind": record.kind,
        "right": record.wrong.is_none(),
        "wrong": record.wrong.map(Wrong::code),
        "lookups": record.lookups,
        "needed_lookups_asked": record.needed,
        "rounds": record.rounds.len(),
        "seconds_to_first_sign": record.first_sign.as_secs_f64(),
        "seconds": record.answered.as_secs_f64(),
        "prompt_tokens": record.rounds.iter().map(|round| round.tokens.prompt).collect::<Vec<_>>(),
        "answer_tokens": record.rounds.iter().map(|round| round.tokens.answer).sum::<u64>(),
    });
    if with_texts {
        kept["question"] = json!(record.question);
        kept["steps"] = json!(
            record
                .rounds
                .iter()
                .flat_map(|round| round.calls.clone())
                .collect::<Vec<_>>()
        );
        kept["answer"] = json!(record.answer);
        kept["choices"] = json!(record.labels());
        kept["reading"] = json!(record.reading);
    }
    kept
}

fn print_summary(result: &Value) {
    println!(
        "  {} Fragen gemacht, {} gefragt, {} richtig, {} gleich beginnend",
        result["made"], result["asked"], result["right"], result["same_start"]["sharing"]
    );
    if let Some(kinds) = result["by_kind"].as_object() {
        for (kind, counts) in kinds {
            println!(
                "  {kind}: {} von {} richtig",
                counts["right"], counts["asked"]
            );
        }
    }
    println!(
        "  falsch: {}, im Schnitt {} s, erstes Zeichen nach {} s, größter Prompt {} Tokens bei einem Kontext von {}",
        result["wrong"],
        result["mean_seconds"],
        result["mean_seconds_to_first_sign"],
        result["largest_prompt_tokens"],
        result["context_length"]
    );
}

#[cfg(test)]
mod tests;
