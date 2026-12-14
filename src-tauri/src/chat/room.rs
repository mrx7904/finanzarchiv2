//! The room a talk has in the model: the context length the core sets, and the rule that shortens a talk that would
//! not fit, so Ollama never cuts it. Ollama cuts a prompt longer than its context without an error and keeps its
//! first tokens and its end, which loses the instructions first (knowledge/decision-chat.md, "What Ollama was found to do").

use crate::ollama::{Role, Said, ToolSpec};

/// The context length of the chat in tokens, one value for every model of the chat. Chosen from the measurement
/// (knowledge/decision-chat.md, "The room of a talk").
pub const CONTEXT: u32 = 20_480;
/// What is kept free for the thinking and the answer of the model.
const ANSWER_ROOM: usize = 4_096;
/// German text takes about four letters a token in the models measured, three is the estimate on the safe side.
const LETTERS_PER_TOKEN: usize = 3;
/// What the template of a message adds around its text.
const TOKENS_PER_MESSAGE: usize = 8;
/// What a result shortened by the rule says in place of its lines.
pub const SHORTENED: &str =
    "Gekürzt, weil der Platz nicht reicht. Frag erneut nach, wenn du es brauchst.";

/// Shortens the talk until it fits `context` with room for the answer: the turns of the chat before the question
/// first, the oldest first, then the results of the lookups of this question, the oldest first. The instructions
/// and the question are never shortened. `question_at` is the index of the question and moves with the turns
/// taken out. False when even so it does not fit.
pub fn fit(
    messages: &mut Vec<Said>,
    tools: &[ToolSpec],
    context: u32,
    question_at: &mut usize,
) -> bool {
    let room = usize::try_from(context)
        .unwrap_or(usize::MAX)
        .saturating_sub(ANSWER_ROOM);
    while estimate(messages, tools) > room {
        if !shorten(messages, question_at) {
            return false;
        }
    }
    true
}

/// Takes out the oldest turn before the question, or else shortens the oldest result of a lookup. False when
/// nothing is left to take.
fn shorten(messages: &mut Vec<Said>, question_at: &mut usize) -> bool {
    // The instructions stand at 0, the turns of the chat between them and the question. A turn is its question,
    // the calls of its answer with their results, and the answer, which is the first message of the model without
    // a call.
    if *question_at > 1 {
        let answer = (2..*question_at)
            .find(|at| messages[*at].role == Role::Assistant && messages[*at].calls.is_empty())
            .unwrap_or(*question_at - 1);
        messages.drain(1..=answer);
        *question_at -= answer;
        return true;
    }
    let oldest = messages
        .iter_mut()
        .skip(*question_at + 1)
        .find(|said| said.role == Role::Tool && said.content != SHORTENED);
    match oldest {
        Some(result) => {
            SHORTENED.clone_into(&mut result.content);
            true
        }
        None => false,
    }
}

/// The tokens a talk takes, estimated on the safe side from its letters.
pub fn estimate(messages: &[Said], tools: &[ToolSpec]) -> usize {
    let letters: usize = messages
        .iter()
        .map(|said| {
            said.content.chars().count()
                + said
                    .calls
                    .iter()
                    .map(|call| call.name.len() + call.arguments.to_string().len())
                    .sum::<usize>()
        })
        .sum::<usize>()
        + tools
            .iter()
            .map(|tool| tool.json().to_string().chars().count())
            .sum::<usize>();
    letters.div_ceil(LETTERS_PER_TOKEN) + messages.len() * TOKENS_PER_MESSAGE
}
