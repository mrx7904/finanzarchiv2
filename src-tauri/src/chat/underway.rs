//! A question on its way to its answer: the talk with the model so far, the lookups its calls ran and what they
//! returned, and the judgement of the text the model wrote against them (knowledge/decision-chat.md).

use std::collections::BTreeSet;
use std::time::Instant;

use rusqlite::Connection;

use super::amounts;
use super::calls::Ending;
use super::lookups::{LookedUp, Span, Step, Tool, lookup_knowing};
use super::{
    Answer, Asked, Asking, ChatError, Depth, Found, Heed, MAX_LOOKUPS, MAX_TURNS, NO_SURE_NUMBERS,
    Proof, Source, StepRun, Told, Turn, Way, calls, parts,
};
use crate::ollama::{Call, Role, Said, Sampling};
use asked::{Pinned, asked_in_chips, asked_in_words};
use known::Known;
use lines::{found_in_a_line, lookup_line};
use turns::told_again;

mod asked;
mod judging;
mod known;
mod lines;
mod turns;

/// What a step says where it names no lookup the app has.
const SOME_LOOKUP: &str = "Nachschlagen";

/// What a call past the last lookup of a question is answered with.
pub(super) fn no_more_lookups() -> String {
    format!("Nicht ausgeführt: höchstens {MAX_LOOKUPS} Abfragen je Frage. Antworte jetzt.")
}

/// What one lookup returned that an answer may rest on.
struct Returned {
    amounts: BTreeSet<String>,
    sources: Vec<Source>,
    counts: BTreeSet<u64>,
    signed: BTreeSet<String>,
}

impl Returned {
    fn is_nothing(&self) -> bool {
        self.amounts.is_empty()
    }
}

/// What the calls of the model run in: the archive, the question and who hears the chat.
#[derive(Clone, Copy)]
pub(super) struct Around<'a> {
    pub(super) conn: &'a Connection,
    pub(super) asking: &'a Asking<'a>,
    pub(super) heed: &'a Heed<'a>,
}

pub(super) enum Judged {
    /// The hint the model is asked again with, and the amounts of its text no lookup returned.
    AskAgain {
        hint: String,
        amounts: Vec<String>,
    },
    /// A text without a lookup and without an amount an earlier turn returned: it can only say what could be looked
    /// up, so the question is asked again with the instructions for looking up alone.
    LookUpFirst,
    Answered(String),
}

/// How a question closes: by a refusal or a question back, or by the text code judged.
pub(super) enum Closing {
    Ended(Ending),
    Text(String),
}

pub(super) struct Underway {
    /// The talk with the model: the instructions, the turns of the chat, the question, then the calls and their
    /// results and the hints.
    pub(super) messages: Vec<Said>,
    /// Where the question stands in `messages`.
    pub(super) question_at: usize,
    pub(super) thinking: String,
    /// What the model thought since its last call, for the next step or the end.
    pending_thinking: String,
    pub(super) way: Way,
    /// What the answer may name.
    known: Known,
    sources: Vec<Source>,
    lookups: Vec<String>,
    steps: Vec<StepRun>,
    /// One per step, in the order of `steps`.
    returned: Vec<Returned>,
    /// What the lookups of the earlier turns of the chat returned, which the answer may name again.
    earlier: Vec<Returned>,
    /// What each lookup of this question returned, kept for the turns after it.
    found: Vec<Found>,
    asked: Vec<Asked>,
    all_empty: bool,
    taxes: bool,
    begun: Instant,
    /// Each reminder is given once, and a call that cannot be read is answered once.
    pressed_for_a_text: bool,
    reminded_to_look_up: bool,
    corrected: bool,
    unreadable: bool,
    sent_to_look_up: bool,
    /// The whole instructions, while the talk holds those for looking up alone.
    put_aside: Option<String>,
}

impl Underway {
    pub(super) fn begin(instructions: String, asking: &Asking<'_>) -> Self {
        let mut messages = vec![Said::by(Role::System, instructions)];
        let turns: Vec<&Turn> = asking.history.iter().rev().take(MAX_TURNS).rev().collect();
        for turn in &turns {
            told_again(&mut messages, turn);
        }
        let earlier: Vec<Returned> = turns
            .iter()
            .flat_map(|turn| &turn.found)
            .map(|found| Returned {
                amounts: found.amounts.iter().cloned().collect(),
                sources: found.sources.clone(),
                counts: found.counts.iter().copied().collect(),
                signed: found.signed.iter().cloned().collect(),
            })
            .collect();
        let known = Known::of(
            asking.question,
            turns.iter().flat_map(|turn| &turn.found),
            asking.depth,
        );
        let question_at = messages.len();
        messages.push(Said::by(Role::User, asking.question));
        Self {
            messages,
            question_at,
            thinking: String::new(),
            pending_thinking: String::new(),
            way: Way {
                depth: Some(asking.depth),
                ..Way::default()
            },
            begun: Instant::now(),
            known,
            sources: Vec::new(),
            lookups: Vec::new(),
            steps: Vec::new(),
            returned: Vec::new(),
            earlier,
            found: Vec::new(),
            asked: Vec::new(),
            all_empty: true,
            taxes: false,
            pressed_for_a_text: false,
            reminded_to_look_up: false,
            corrected: false,
            unreadable: false,
            sent_to_look_up: false,
            put_aside: None,
        }
    }

    /// Keeps what the model thought in a turn, with the answer and for the step or the end it leads to.
    pub(super) fn thought(&mut self, thinking: &str) {
        self.thinking.push_str(thinking);
        self.pending_thinking.push_str(thinking);
    }

    pub(super) fn close(self, closing: Closing) -> Answer {
        match closing {
            Closing::Ended(ending) => self.end(ending),
            Closing::Text(text) => self.finish(text),
        }
    }

    /// How the model picks its words in the next turn: as at "Knapp" until a lookup returned, so the first lookup is
    /// chosen alike at every depth, then as the depth says.
    pub(super) fn sampling(&self, depth: Depth) -> Sampling {
        if self.lookups.is_empty() {
            Sampling::Repeatable
        } else {
            depth.sampling()
        }
    }

    pub(super) fn may_look_up(&self) -> bool {
        self.lookups.len() < MAX_LOOKUPS
    }

    /// Runs the calls of one message of the model in their order, each answered by its result. The first step
    /// keeps the time the model took to write them. A second call that cannot be read ends the question. A refusal
    /// or a question back ends it at once, and the lookups of the same message are not run.
    pub(super) fn call(
        &mut self,
        around: &Around<'_>,
        calls: Vec<Call>,
        model_ms: u64,
    ) -> Result<Option<Ending>, ChatError> {
        let endings: Vec<Result<Ending, String>> = calls.iter().filter_map(calls::ending).collect();
        if let Some(ending) = endings.iter().find_map(|ending| ending.as_ref().ok()) {
            return Ok(Some(ending.clone()));
        }
        if let Some(whole) = self.put_aside.take() {
            self.messages[0].content = whole;
        }
        self.messages.push(Said::calls(calls.clone()));
        let mut model_ms = model_ms;
        for call in calls {
            around.heed.stopped()?;
            let result = if let Some(Err(reason)) = calls::ending(&call) {
                if self.unreadable {
                    return Err(ChatError::Unreadable);
                }
                self.unreadable = true;
                reason
            } else if self.may_look_up() {
                match calls::read(&call) {
                    Ok(step) => {
                        let content = self.look_up_or_by_words(around, step, model_ms)?;
                        model_ms = 0;
                        self.keep_found(&call, &content);
                        content
                    }
                    Err(_) if self.unreadable => return Err(ChatError::Unreadable),
                    Err(reason) => {
                        self.unreadable = true;
                        reason
                    }
                }
            } else {
                no_more_lookups()
            };
            self.messages.push(Said::result(&call.name, result));
        }
        Ok(None)
    }

    /// Keeps the call of a lookup with what it returned, for the turns after it.
    fn keep_found(&mut self, call: &Call, result: &str) {
        let Some(returned) = self.returned.last() else {
            return;
        };
        self.found.push(Found {
            tool: call.name.clone(),
            arguments: call.arguments.clone(),
            result: result.to_owned(),
            amounts: returned.amounts.iter().cloned().collect(),
            sources: returned.sources.clone(),
            counts: returned.counts.iter().copied().collect(),
            signed: returned.signed.iter().cloned().collect(),
        });
    }

    /// The answer a refusal or a question back gives. A question back that names an amount no lookup returned is
    /// refused as any text would be, and a refusal after a lookup of taxes carries the notice.
    pub(super) fn end(mut self, ending: Ending) -> Answer {
        self.sources.clear();
        match ending {
            Ending::Refused(sentence) => {
                let text = self.with_notice(sentence.to_owned());
                self.finish(text)
            }
            Ending::AskBack { question, choices } => {
                let said = format!("{question} {}", choices.join(" "));
                let wrong = self.known.wrong_in(&said);
                if !wrong.is_empty() {
                    self.way.replaced = wrong;
                    return self.finish(NO_SURE_NUMBERS.to_owned());
                }
                let mut answer = self.finish(question);
                answer.choices = choices;
                answer
            }
        }
    }

    /// Runs the lookup of a step. A category or a party the archive does not have may still be the words of bookings, so
    /// these are looked up by code as a step of its own, over the same months: a small model does not try again by
    /// itself.
    fn look_up_or_by_words(
        &mut self,
        around: &Around<'_>,
        step: Step,
        model_ms: u64,
    ) -> rusqlite::Result<String> {
        let pinned = asked::pinned(around.conn, around.asking, step)?;
        let may_be_words =
            matches!(pinned.tool, Some(Tool::Category | Tool::Party)) && pinned.refusal.is_none();
        let by_words = Step {
            tool: Some(Tool::Bookings.code().to_owned()),
            ..pinned.step.clone()
        };
        let content = self.look_up(around, pinned, model_ms)?;
        let found_none = self.returned.last().is_some_and(Returned::is_nothing);
        if !may_be_words || !found_none || !self.may_look_up() {
            return Ok(content);
        }
        let by_words = asked::pinned(around.conn, around.asking, by_words)?;
        let bookings = self.look_up(around, by_words, 0)?;
        let none = self.returned.last().is_none_or(Returned::is_nothing);
        Ok(if none {
            content
        } else {
            format!("{content}\nBuchungen mit diesen Wörtern: {bookings}")
        })
    }

    /// Runs the lookup of a pinned step and keeps what it returned. Answers its lines for the model.
    fn look_up(
        &mut self,
        around: &Around<'_>,
        pinned: Pinned,
        model_ms: u64,
    ) -> rusqlite::Result<String> {
        let Around { conn, asking, heed } = *around;
        let Pinned {
            step,
            tool,
            periods,
            refusal,
            narrowed,
        } = pinned;
        let word = tool.map_or(SOME_LOOKUP, Tool::word);
        let asked = asked_in_words(&step, periods);
        let chips = asked_in_chips(&step, periods);
        (heed.on)(Told::CallBegun {
            tool: word,
            asked: &asked,
            chips: &chips,
        });
        let started = Instant::now();
        let mut found = match &refusal {
            Some(refusal) => LookedUp {
                lines: vec![refusal.clone()],
                empty: true,
                ..LookedUp::default()
            },
            None => lookup_knowing(conn, &step, asking.today, &self.known.amounts)?,
        };
        if let Some(held) = narrowed {
            found.lines.push(format!(
                "Nur im Jahr {held}: der Chat ist auf dieses Jahr begrenzt."
            ));
        }
        self.steps.push(StepRun {
            tool: word.to_owned(),
            asked,
            chips,
            found: found_in_a_line(refusal, &found),
            ms: super::millis_since(started),
            model_ms,
            thinking: std::mem::take(&mut self.pending_thinking),
            rows: found.rows.clone(),
            count: found.count,
            bookings: found.bookings.clone(),
        });
        (heed.on)(Told::StepDone(&self.steps[self.steps.len() - 1]));
        if !found.empty {
            self.keep_asked(tool, &step, periods.span, &found);
        }
        Ok(self.keep(lookup_line(&step, periods), found))
    }

    /// Keeps what a lookup that found something asked over bookings, its own step and beyond it, each an
    /// "Aufstellung".
    fn keep_asked(
        &mut self,
        tool: Option<Tool>,
        step: &Step,
        span: Option<Span>,
        found: &LookedUp,
    ) {
        if tool.is_some_and(Tool::is_over_bookings) {
            self.asked.push(Span::asked_over_bookings(
                span,
                step.tool.as_deref().unwrap_or_default(),
                step.query.as_deref().unwrap_or_default(),
            ));
        }
        self.asked.extend(found.over_bookings.iter().cloned());
    }

    /// Keeps what a lookup returned, `line` being the lookup as `Answer::lookups` keeps it. Answers its lines for the
    /// model.
    fn keep(&mut self, line: String, found: LookedUp) -> String {
        self.lookups.push(line);
        self.returned.push(Returned {
            amounts: found.amounts.clone(),
            sources: found.sources.clone(),
            counts: found.counts.clone(),
            signed: found.signed.clone(),
        });
        self.all_empty &= found.empty && !found.none;
        self.taxes |= found.taxes;
        self.known.add(&found);
        for source in found.sources {
            if !self.sources.contains(&source) {
                self.sources.push(source);
            }
        }
        if found.lines.is_empty() {
            lines::NOTHING.to_owned()
        } else {
            found.lines.join("\n")
        }
    }

    /// A call the model wrote as its text that cannot be read is answered once with why, as a call would be. A
    /// second ends the question.
    pub(super) fn unreadable(&mut self) -> Result<(), ChatError> {
        if self.unreadable {
            return Err(ChatError::Unreadable);
        }
        self.unreadable = true;
        Ok(())
    }

    /// The question is asked again with the instructions for looking up alone until the model calls a lookup. What it
    /// wrote goes: read again, it would be taken for an answer.
    pub(super) fn only_look_up(&mut self, instructions: String) {
        self.put_aside = Some(std::mem::replace(
            &mut self.messages[0].content,
            instructions,
        ));
    }

    /// The model is asked again: what it wrote stays in the talk, the hint follows it.
    pub(super) fn ask_again(&mut self, written: String, hint: String) {
        if !written.trim().is_empty() {
            self.messages.push(Said::by(Role::Assistant, written));
        }
        self.messages.push(Said::by(Role::User, hint));
    }

    /// The answer with what proves it, its text kept in its parts as code writes them.
    pub(super) fn finish(mut self, text: String) -> Answer {
        let text = parts::written(&parts::of(&text));
        self.way.closing = Some(std::mem::take(&mut self.pending_thinking));
        self.way.ms = super::millis_since(self.begun);
        let proofs = self.proofs_of(&text);
        for proof in &proofs {
            for source in &proof.sources {
                if !self.sources.contains(source) {
                    self.sources.push(*source);
                }
            }
        }
        Answer {
            text,
            // A count too large for its type is the largest.
            checked: u32::try_from(proofs.len()).unwrap_or(u32::MAX),
            sources: self.sources,
            lookups: self.lookups,
            steps: self.steps,
            proofs,
            asked: self.asked,
            thinking: self.thinking,
            found: self.found,
            choices: Vec::new(),
            model: String::new(),
            in_place_of: None,
            way: self.way,
        }
    }

    /// Each amount the text names, once, with the lookup that returned it and the sources of that lookup the answer
    /// shows. An amount only an earlier turn returned is proved by that lookup's sources.
    fn proofs_of(&self, text: &str) -> Vec<Proof> {
        let mut proofs: Vec<Proof> = Vec::new();
        for named in amounts::written_in(text) {
            if proofs.iter().any(|proof| proof.amount == named) {
                continue;
            }
            let returning = self
                .returned
                .iter()
                .enumerate()
                .find(|(_, returned)| returned.amounts.contains(&named));
            let proof = match returning {
                Some((step, returned)) => Proof {
                    amount: named,
                    step: Some(step),
                    sources: returned
                        .sources
                        .iter()
                        .filter(|source| self.sources.contains(source))
                        .copied()
                        .collect(),
                },
                None => match self
                    .earlier
                    .iter()
                    .find(|returned| returned.amounts.contains(&named))
                {
                    Some(returned) => Proof {
                        amount: named,
                        step: None,
                        sources: returned.sources.clone(),
                    },
                    None => continue,
                },
            };
            proofs.push(proof);
        }
        proofs
    }
}
