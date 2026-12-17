//! The lines a question keeps of its steps: what a step found in one line, the lookup as `Answer::lookups` keeps it,
//! and a hint given once.

use super::Judged;
use crate::chat::lookups::{LookedUp, Periods, Step};

pub(super) const NOTHING: &str = "nichts";

/// What a step found in one line: why it did not run, "nichts", or the first line of its lookup, which says so where
/// the archive holds none of what was asked.
pub(super) fn found_in_a_line(outside: Option<String>, found: &LookedUp) -> String {
    match outside {
        Some(refusal) => refusal,
        None if found.empty && !found.none => NOTHING.to_owned(),
        None => found.lines.first().cloned().unwrap_or_default(),
    }
}

/// The lookup of a step as `Answer::lookups` keeps it: "tool(query, period)".
pub(super) fn lookup_line(step: &Step, periods: Periods) -> String {
    format!(
        "{}({}, {})",
        step.tool.clone().unwrap_or_default(),
        step.query.clone().unwrap_or_default(),
        periods.span.map(|span| span.label()).unwrap_or_default()
    )
}

/// The hint the first time, then the answer that stands in for the model's.
pub(super) fn once(given: &mut bool, hint: String, instead: &str) -> Judged {
    if *given {
        return Judged::Answered(instead.to_owned());
    }
    *given = true;
    Judged::AskAgain {
        hint,
        amounts: Vec::new(),
    }
}
