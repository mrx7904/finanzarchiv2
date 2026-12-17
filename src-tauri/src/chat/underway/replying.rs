//! A reply to a question back on its way: before the model's first turn code looks up what the owner picked, by the
//! ids of the things, so the model never finds them again by words (knowledge/decision-chat.md, "Asking back").

use std::time::Instant;

use serde_json::json;

use super::super::lookups::chosen;
use super::super::{Choice, StepRun, Told};
use super::lines::found_in_a_line;
use super::{Around, Underway};
use crate::ollama::{Call, Said};

/// The step of the lookup over the things picked, as the way shows it.
const CHOSEN_WORD: &str = "Auswahl";
/// The call the lookup over the things picked stands in the talk as. No tool of the model bears this name.
const CHOSEN_CALL: &str = "auswahl";

impl Underway {
    /// Runs the lookup "Auswahl" over the things a reply picked and puts it into the talk as a call `auswahl` with its
    /// result, so its amounts prove the answer, the way shows its step and the turns after it see it. A reply that
    /// picked no thing of the archive, the text of "Andere" alone or choices of the model, runs none.
    pub(in crate::chat) fn look_up_chosen(&mut self, around: &Around<'_>) -> rusqlite::Result<()> {
        let Some(reply) = around.asking.reply else {
            return Ok(());
        };
        let picked: Vec<&Choice> = reply
            .picked()
            .filter(|choice| choice.thing.is_some())
            .collect();
        let Some(first) = picked.first() else {
            return Ok(());
        };
        let labels: Vec<String> = picked.iter().map(|choice| choice.label.clone()).collect();
        let period = chosen::period_of(first);
        let chips: Vec<String> = labels.iter().cloned().chain([period.clone()]).collect();
        let asked = chips.join(", ");
        (around.heed.on)(Told::CallBegun {
            tool: CHOSEN_WORD,
            asked: &asked,
            chips: &chips,
        });
        let started = Instant::now();
        let found = chosen::of(around.conn, &picked)?;
        let run = StepRun {
            tool: CHOSEN_WORD.to_owned(),
            asked,
            chips,
            found: found_in_a_line(None, &found),
            ms: super::super::millis_since(started),
            model_ms: 0,
            thinking: String::new(),
            rows: found.rows.clone(),
            count: found.count,
            bookings: found.bookings.clone(),
        };
        self.add_step(around.heed, run);
        let call = Call {
            name: CHOSEN_CALL.to_owned(),
            arguments: json!({ "auswahl": labels }),
        };
        self.messages.push(Said::calls(vec![call.clone()]));
        let lines = self.keep(
            format!("{CHOSEN_CALL}({}, {period})", labels.join(", ")),
            found,
        );
        self.keep_found(&call, &lines);
        self.messages.push(Said::result(CHOSEN_CALL, lines));
        Ok(())
    }
}
