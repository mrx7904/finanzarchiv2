//! How a question ends: the answer a refusal or a question back gives, and the answer a text closes with, each with
//! the amounts it names proved by the lookups that returned them.

use super::super::calls::{AskedBack, Ending};
use super::super::{Answer, By, NO_SURE_NUMBERS, Proof, amounts, parts, still_unclear};
use super::Underway;

impl Underway {
    /// The answer a refusal or a question back gives. A question back that names an amount no lookup returned is
    /// refused as any text would be, and a refusal after a lookup of taxes carries the notice. A question back of the
    /// model in a reply, asked once already, is the sentence that says what stays unclear.
    pub(in crate::chat) fn end(mut self, ending: Ending) -> Answer {
        self.sources.clear();
        match ending {
            Ending::Refused(sentence) => {
                let text = self.with_notice(sentence.to_owned());
                self.finish(text)
            }
            Ending::AskBack(_) if self.replied.is_some() => {
                let words = self
                    .replied
                    .as_ref()
                    .map(|replied| replied.words.clone())
                    .unwrap_or_default();
                let text = self.with_notice(still_unclear(&words));
                self.finish(text)
            }
            Ending::AskBack(asked) => {
                let wrong = self.known.wrong_in(&said_by_the_model(&asked));
                if !wrong.is_empty() {
                    self.way.replaced = wrong;
                    return self.finish(NO_SURE_NUMBERS.to_owned());
                }
                let mut answer = self.finish(asked.question);
                answer.choices = asked.choices;
                answer.choosing = Some(asked.choosing);
                answer
            }
        }
    }

    /// The answer with what proves it, its text kept in its parts as code writes them.
    pub(in crate::chat) fn finish(mut self, text: String) -> Answer {
        let text = parts::written(&parts::of(&text));
        self.way.closing = Some(std::mem::take(&mut self.pending_thinking));
        self.way.ms = super::super::millis_since(self.begun);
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
            choosing: None,
            reading: None,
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

/// What the model wrote of a question back: its question and its choices. A question back of the app is written by
/// code and is not held to the amounts.
fn said_by_the_model(asked: &AskedBack) -> String {
    if asked.choices.iter().any(|choice| choice.by == By::App) {
        return String::new();
    }
    std::iter::once(asked.question.as_str())
        .chain(asked.choices.iter().map(|choice| choice.label.as_str()))
        .collect::<Vec<_>>()
        .join(" ")
}
