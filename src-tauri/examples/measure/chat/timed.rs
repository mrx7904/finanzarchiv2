//! One question asked as the window asks it, timed to the first sign of the model and to the answer.

use std::cell::Cell;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use finanzarchiv2_lib::chat;
use rusqlite::Connection;

use super::{Counted, Round};

/// What asking one question brought: the answer or why there is none, the time to the first sign of the model and
/// to the answer, and the turns of the model.
pub struct Timed {
    pub answer: Result<chat::Answer, chat::ChatError>,
    pub first_sign: Duration,
    pub answered: Duration,
    pub rounds: Vec<Round>,
}

/// `asking` asked of `model` on `conn`, never stopped.
pub fn timed(conn: &Connection, model: &Counted<'_>, asking: &chat::Asking<'_>) -> Timed {
    let started = Instant::now();
    let first_sign: Cell<Option<Duration>> = Cell::new(None);
    // `Loading` is told by the chat before the model has said anything, so it is no sign of the model.
    let on = |told: chat::Told<'_>| {
        if first_sign.get().is_none()
            && !matches!(told, chat::Told::End { .. } | chat::Told::Loading)
        {
            first_sign.set(Some(started.elapsed()));
        }
    };
    let never = AtomicBool::new(false);
    let heed = chat::Heed {
        on: &on,
        stop: &never,
    };
    let answer = chat::answer_watched(conn, model, asking, &heed);
    let answered = started.elapsed();
    Timed {
        answer,
        first_sign: first_sign.get().unwrap_or(answered),
        answered,
        rounds: model.take(),
    }
}
