//! What a step asked: its periods reckoned in the year the chat is held to and pinned, whether they lie outside that
//! year, and the step in words and in chips.

use rusqlite::Connection;

use crate::chat::Asking;
use crate::chat::lookups::{Periods, Step, Tool, span};

/// A step whose periods are reckoned and written into it, so the lookup reads them as they were reckoned here.
pub(super) struct Pinned {
    pub(super) step: Step,
    pub(super) tool: Option<Tool>,
    pub(super) periods: Periods,
    /// Why the lookup does not run: its period cannot be reckoned, or lies outside the year of the chat.
    pub(super) refusal: Option<String>,
    /// The year of the chat, where the step asked for every year and reads only that one.
    pub(super) narrowed: Option<i32>,
}

/// The step with its periods reckoned on the day of the question and in the year the chat is held to.
pub(super) fn pinned(
    conn: &Connection,
    asking: &Asking<'_>,
    step: Step,
) -> rusqlite::Result<Pinned> {
    let tool = step.tool.as_deref().and_then(Tool::of);
    let mut pinned = Pinned {
        step,
        tool,
        periods: Periods::default(),
        refusal: None,
        narrowed: None,
    };
    let Some(tool) = tool else {
        return Ok(pinned);
    };
    match span::periods_of(conn, &pinned.step, asking.today, asking.range)? {
        Err(reason) => pinned.refusal = Some(reason),
        Ok(periods) => {
            pinned.periods = periods;
            pinned.refusal = outside_range(asking.range, tool, periods);
            if pinned.refusal.is_none() && tool.takes_period() {
                pinned.narrowed = asking.range.filter(|_| pinned.step.all);
                pinned.step.pin(periods);
            }
        }
    }
    Ok(pinned)
}

/// The refusal of a lookup outside the year the chat is held to, none where it is inside or has no period.
fn outside_range(range: Option<i32>, tool: Tool, periods: Periods) -> Option<String> {
    let held = range?;
    let inside = tool.has_no_period()
        || [periods.span, periods.other]
            .into_iter()
            .flatten()
            .all(|span| span.within(held));
    (!inside).then(|| format!("außerhalb des Bereichs {held}"))
}

/// What a step asked, for the line of steps: its query and its period.
pub(super) fn asked_in_words(step: &Step, periods: Periods) -> String {
    [step.query.clone(), periods.span.map(|span| span.label())]
        .into_iter()
        .flatten()
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// What a step asked, each part apart for its chips: its query, its period in one, and the period it was compared
/// with.
pub(super) fn asked_in_chips(step: &Step, periods: Periods) -> Vec<String> {
    [
        step.query.clone(),
        periods.span.map(|span| span.label()),
        periods.other.map(|span| span.label()),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.trim().is_empty())
    .collect()
}
