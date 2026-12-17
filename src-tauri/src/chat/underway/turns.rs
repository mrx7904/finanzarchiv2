//! The turns before a question, as the model is told them again.

use crate::chat::Turn;
use crate::ollama::{Call, Role, Said};

/// A turn of the chat as the model is told it again: the question, the lookups its answer called with what they
/// returned, and the answer.
pub(super) fn told_again(messages: &mut Vec<Said>, turn: &Turn) {
    messages.push(Said::by(Role::User, turn.question.clone()));
    if !turn.found.is_empty() {
        messages.push(Said::calls(
            turn.found
                .iter()
                .map(|found| Call {
                    name: found.tool.clone(),
                    arguments: found.arguments.clone(),
                })
                .collect(),
        ));
        for found in &turn.found {
            messages.push(Said::result(&found.tool, found.result.clone()));
        }
    }
    messages.push(Said::by(Role::Assistant, turn.answer.clone()));
}
