//! The owner's reply to a question back, sent as the window sends it: through the card, by the app's or the model's,
//! the choices it names by every word of their label ticked, else its text under "Andere", and asked as the sentence
//! the window keeps. So the measurement runs "Auswahl" and the rule of no second card as the app does
//! (knowledge/decision-chat.md, "Where it goes").

use finanzarchiv2_lib::chat::{self, By, CheckedReply, Choice, Choosing, Chosen};
use serde_json::{Map, Value, json};

use super::Record;
use super::judge::Expected;
use super::set::Question;

/// What the id of the owner's reply carries behind the id of its question.
const REPLY_ID: &str = "antwort";

/// How a reply went through its card: who asked the card, how many choices it ticked and whether its text went
/// under "Andere".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    pub by: By,
    pub picked: usize,
    pub other: bool,
}

impl Sent {
    /// How `reply` went through the card of the app or the model `by`.
    fn of(reply: &CheckedReply, by: By) -> Self {
        Self {
            by,
            picked: reply.chosen.picked.len(),
            other: !reply.chosen.other.is_empty(),
        }
    }

    pub fn json(self) -> Value {
        json!({ "by": self.by, "picked": self.picked, "other": self.other })
    }
}

/// The owner's reply on its way through the card: the question it is asked as, the sentence the window keeps of it,
/// judged only for an error; the card as sent; and how it went through.
pub struct Replying {
    pub question: Question,
    pub card: CheckedReply,
    pub sent: Sent,
}

/// The owner's reply to the question back of `record`, sent through the card. A card of the model goes the same way,
/// as the window shows it alike. None where the answer did not ask back or `question` holds no reply.
pub fn reply_to(question: &Question, record: &Record) -> Option<Replying> {
    let by = record.choices.first()?.by;
    let text = question.reply.as_deref()?;
    let choosing = record.choosing.unwrap_or(Choosing::One);
    let card = through_card(&record.choices, choosing, text);
    Some(Replying {
        question: Question {
            id: format!("{}.{REPLY_ID}", question.id),
            kind: question.kind.clone(),
            text: card.sentence(),
            expected: Expected::ByHand,
            needs: Vec::new(),
            reply: None,
        },
        sent: Sent::of(&card, by),
        card,
    })
}

/// The reply `text` to the card of `choices` as the owner would send it: the choices it names by every word of their
/// label, as the chat finds them in a question (`chat::named_in`), each choice of a named label ticked. A card of one
/// choice that would be ticked twice ticks none. Where none is ticked the text goes under "Andere". No message is
/// kept here, so the card has no id.
pub fn through_card(choices: &[Choice], choosing: Choosing, text: &str) -> CheckedReply {
    let named = chat::named_in(text, choices);
    let mut picked: Vec<usize> = choices
        .iter()
        .enumerate()
        .filter(|(_, choice)| named.contains(&choice.label))
        .map(|(at, _)| at)
        .collect();
    if choosing == Choosing::One && picked.len() > 1 {
        picked.clear();
    }
    let other = if picked.is_empty() {
        text.trim().to_owned()
    } else {
        String::new()
    };
    CheckedReply {
        card: 0,
        choices: choices.to_vec(),
        chosen: Chosen { picked, other },
    }
}

/// The counts of asking back beside the others of a run: the questions asked back, by the app's card and by the
/// model's, the replies sent, those that ticked a choice and those sent under "Andere", and the answers that named
/// the reading they took.
fn counts(records: &[Record]) -> Map<String, Value> {
    let counted =
        |holds: &dyn Fn(&Record) -> bool| records.iter().filter(|record| holds(record)).count();
    let asked_by =
        |by: By| counted(&|record| record.choices.first().is_some_and(|choice| choice.by == by));
    let sent = |holds: &dyn Fn(Sent) -> bool| {
        counted(&|record| {
            record
                .reply
                .as_deref()
                .and_then(|reply| reply.sent)
                .is_some_and(holds)
        })
    };
    let kept = json!({
        "asked_back": counted(&|record| !record.choices.is_empty()),
        "asked_back_by_app": asked_by(By::App),
        "asked_back_by_model": asked_by(By::Model),
        "replied": counted(&|record| record.reply.is_some()),
        "replied_picked": sent(&|sent| sent.picked > 0),
        "replied_other": sent(&|sent| sent.other),
        "readings_named": counted(&|record| record.reading.is_some()),
    });
    match kept {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// `result` with the counts of asking back of `records` in its head.
pub fn with_counts(mut result: Value, records: &[Record]) -> Value {
    if let Value::Object(map) = &mut result {
        map.extend(counts(records));
    }
    result
}
