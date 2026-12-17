//! The rows the window gets of what the chat kept: a message with its sources, its steps, their rows and its way.

use super::{ChatFoundRow, ChatMessageRow, ChatPart, ChatProof, ChatSource, ChatStep, ChatWay};
use crate::chat::{self, FoundRow, Message, Source, StepRun, Way};
use crate::commands::{CommandError, id32};

pub(super) fn message_row(
    conn: &rusqlite::Connection,
    message: &Message,
) -> Result<ChatMessageRow, CommandError> {
    Ok(ChatMessageRow {
        id: id32(message.id)?,
        role: message.role,
        text: message.text.clone(),
        sources: message
            .sources
            .iter()
            .map(|source| source_row(conn, source))
            .collect::<Result<_, CommandError>>()?,
        asked_at: message.asked_at.clone(),
        steps: message.steps.iter().map(step_row).collect(),
        proofs: message
            .proofs
            .iter()
            .map(|proof| ChatProof {
                amount: proof.amount.clone(),
                // More steps than the type holds cannot be.
                step: proof
                    .step
                    .map(|step| u32::try_from(step).unwrap_or(u32::MAX)),
                sources: proof
                    .sources
                    .iter()
                    .filter_map(|proved| message.sources.iter().position(|source| source == proved))
                    .filter_map(|at| u32::try_from(at).ok())
                    .collect(),
            })
            .collect(),
        checked: message.checked,
        // More lookups than the type holds cannot be.
        breakdowns: u32::try_from(message.asked.len()).unwrap_or(0),
        parts: chat::parts::of(&message.text)
            .into_iter()
            .map(ChatPart::from)
            .collect(),
        choices: message.choices.clone(),
        model: message.model.clone(),
        in_place_of: message.in_place_of.clone(),
        way: way_row(&message.way),
        thinking: message
            .way
            .closing
            .clone()
            .unwrap_or_else(|| message.thinking.clone()),
    })
}

fn way_row(way: &Way) -> ChatWay {
    ChatWay {
        ms: clamped(way.ms),
        loaded_ms: way.loaded_ms.map(clamped),
        corrected: way.corrected.clone(),
        replaced: way.replaced.clone(),
        depth: way.depth,
    }
}

/// A count or a time too large for the window's type as the largest.
pub(super) fn clamped(value: impl TryInto<u32>) -> u32 {
    value.try_into().unwrap_or(u32::MAX)
}

fn source_row(conn: &rusqlite::Connection, source: &Source) -> Result<ChatSource, CommandError> {
    Ok(match source {
        Source::Document(id) => ChatSource {
            document: Some(id32(*id)?),
            booking: None,
            label: crate::commands::money::document_line(conn, *id)?,
        },
        Source::Booking(id) => ChatSource {
            document: None,
            booking: Some(id32(*id)?),
            label: crate::commands::money::booking_line(conn, *id)?,
        },
    })
}

pub(super) fn step_row(step: &StepRun) -> ChatStep {
    ChatStep {
        tool: step.tool.clone(),
        asked: step.asked.clone(),
        chips: step.chips.clone(),
        found: step.found.clone(),
        ms: clamped(step.ms),
        model_ms: clamped(step.model_ms),
        thinking: step.thinking.clone(),
        rows: step.rows.iter().map(found_row).collect(),
        count: clamped(step.count),
        // An id beyond the window's type names no booking the window can open.
        bookings: step
            .bookings
            .iter()
            .filter_map(|id| u32::try_from(*id).ok())
            .collect(),
    }
}

fn found_row(row: &FoundRow) -> ChatFoundRow {
    ChatFoundRow {
        day: row.day.clone(),
        label: row.label.clone(),
        category: row.category.clone(),
        account: row.account.clone(),
        amount: row.amount.clone(),
        share: row.share.map(u32::from),
        booking: row.booking.and_then(|id| u32::try_from(id).ok()),
        document: row.document.and_then(|id| u32::try_from(id).ok()),
    }
}
