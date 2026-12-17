//! The judgement of a text the model wrote against what the lookups returned: answered, asked again, or cut down to
//! the sentences whose amounts a lookup returned.

use super::super::{
    LEFT_OUT, NO_SURE_NUMBERS, NO_TEXT, NOTHING_FOUND, amounts, parts, still_unclear,
};
use super::lines::once;
use super::{Judged, Underway};

impl Underway {
    /// Holds the text of the model against what the lookups returned. An answer to a reply that found again words it
    /// did not settle ends with the sentence that says so, and every answer after a lookup that touched taxes
    /// carries the notice, whatever it says.
    pub(in crate::chat) fn judge(&mut self, text: String) -> Judged {
        match self.weigh(text) {
            Judged::Answered(text) => {
                let text = match &self.unclear {
                    Some(words) => format!("{text}\n\n{}", still_unclear(words)),
                    None => text,
                };
                Judged::Answered(self.with_notice(text))
            }
            judged => judged,
        }
    }

    pub(super) fn with_notice(&self, text: String) -> String {
        if self.taxes {
            format!("{text}\n\n{}", crate::taxes::CHECK_NOTICE)
        } else {
            text
        }
    }

    /// Whether the text names an amount a lookup of an earlier turn returned.
    fn names_earlier(&self, text: &str) -> bool {
        amounts::written_in(text).any(|named| {
            self.earlier
                .iter()
                .any(|returned| returned.amounts.contains(&named))
        })
    }

    /// The text without each sentence, item and row that names an amount no lookup returned, and the note that
    /// they were left out. None left: the sentence without numbers.
    fn without_wrong(&self, text: &str) -> String {
        let kept = parts::without(parts::of(text), &|said| {
            !self.known.wrong_in(said).is_empty()
        });
        if kept.is_empty() {
            return NO_SURE_NUMBERS.to_owned();
        }
        format!("{}\n\n{LEFT_OUT}", parts::written(&kept))
    }

    fn weigh(&mut self, text: String) -> Judged {
        if text.is_empty() {
            return once(
                &mut self.pressed_for_a_text,
                "Hinweis: Antworte jetzt mit einem Text.".to_owned(),
                NO_TEXT,
            );
        }
        let wrong = self.known.wrong_in(&text);
        if self.lookups.is_empty() {
            // A number without a lookup is refused.
            if wrong.is_empty() {
                if self.sent_to_look_up || self.unreadable || self.names_earlier(&text) {
                    return Judged::Answered(text);
                }
                self.sent_to_look_up = true;
                return Judged::LookUpFirst;
            }
            let judged = once(
                &mut self.reminded_to_look_up,
                "Hinweis: Schlage zuerst nach, bevor du Beträge nennst.".to_owned(),
                NO_SURE_NUMBERS,
            );
            return match judged {
                Judged::AskAgain { hint, .. } => {
                    self.way.corrected.clone_from(&wrong);
                    Judged::AskAgain {
                        hint,
                        amounts: wrong,
                    }
                }
                answered => {
                    self.way.replaced = wrong;
                    answered
                }
            };
        }
        if self.all_empty && !self.names_earlier(&text) {
            self.sources.clear();
            return Judged::Answered(NOTHING_FOUND.to_owned());
        }
        if !wrong.is_empty() {
            if self.corrected {
                let answer = self.without_wrong(&text);
                self.way.replaced = wrong;
                return Judged::Answered(answer);
            }
            self.corrected = true;
            self.way.corrected.clone_from(&wrong);
            return Judged::AskAgain {
                hint: format!(
                    "Hinweis: Diese Zahlen stehen so in keinem Ergebnis: {}. Antworte noch einmal und übernimm Beträge, Vorzeichen und Anzahlen genau.",
                    wrong.join(", ")
                ),
                amounts: wrong,
            };
        }
        Judged::Answered(text)
    }
}
