//! How much an answer says: the depth chosen for a chat, and the depth a question is answered at
//! (knowledge/decision-chat.md, "The depth of an answer").

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use super::{THINKING, instructions};
use crate::ollama::{Sampling, Think};

/// The depth chosen for a chat: one of the depths for every question, or "Passend", which takes one per question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum DepthChosen {
    Fitting,
    Brief,
    Detailed,
    Thorough,
}

/// The depth a question is answered at: "Knapp" names the value, "Ausführlich" places it in a few sentences,
/// "Gründlich" does so after the model thought.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Depth {
    Brief,
    Detailed,
    Thorough,
}

/// The temperature an answer that places its value writes its words at, so like questions get unlike sentences
/// (knowledge/decision-chat.md, "The depth of an answer").
pub const DETAILED_TEMPERATURE: f64 = 0.5;

static THOROUGH_THINKING: Think = Think::On;

impl Depth {
    /// What the model is told on `today` at this depth.
    pub(super) fn instructions(self, today: Date) -> String {
        match self {
            Depth::Brief => instructions::on(today),
            Depth::Detailed | Depth::Thorough => instructions::detailed(today),
        }
    }

    pub(super) fn think(self) -> &'static Think {
        match self {
            Depth::Brief | Depth::Detailed => &THINKING,
            Depth::Thorough => &THOROUGH_THINKING,
        }
    }

    /// How the model picks the words it writes over what the lookups returned.
    pub(super) fn sampling(self) -> Sampling {
        match self {
            Depth::Brief => Sampling::Repeatable,
            Depth::Detailed | Depth::Thorough => Sampling::Varied(DETAILED_TEMPERATURE),
        }
    }
}
