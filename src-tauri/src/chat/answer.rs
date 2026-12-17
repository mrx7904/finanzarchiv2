//! What an answer keeps of its way beside its text: the steps of its lookups, their sources and proofs, and what
//! each lookup returned for the turns after it. Kept with the answer as JSON, so a field added later reads as its
//! default in an answer kept before.

use serde::{Deserialize, Serialize};

use super::{BookingsWanted, Depth, FoundRow};

/// Kept in a proof as its kind, "document" or "booking", and its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "(String, i64)", try_from = "(String, i64)")]
pub enum Source {
    Document(i64),
    Booking(i64),
}

impl From<Source> for (String, i64) {
    fn from(source: Source) -> Self {
        match source {
            Source::Document(id) => ("document".to_owned(), id),
            Source::Booking(id) => ("booking".to_owned(), id),
        }
    }
}

impl TryFrom<(String, i64)> for Source {
    type Error = &'static str;

    fn try_from((kind, id): (String, i64)) -> Result<Self, Self::Error> {
        match kind.as_str() {
            "document" => Ok(Self::Document(id)),
            "booking" => Ok(Self::Booking(id)),
            _ => Err("no kind of a source"),
        }
    }
}

/// One lookup as it ran, for the way to an answer. A step kept before it had rows, chips or thinking has them empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepRun {
    /// The lookup in words, such as "Kategorie".
    pub tool: String,
    /// What it was asked, such as "Lebensmittel, 2026".
    pub asked: String,
    /// What it was asked, each part apart, a month by its name: "Lebensmittel", "2026", "März".
    #[serde(default)]
    pub chips: Vec<String>,
    /// What it found in one line, or "nichts".
    pub found: String,
    /// How long the lookup took.
    pub ms: u64,
    /// How long the model took to write the call before it, none for a later call of the same message.
    #[serde(default)]
    pub model_ms: u64,
    /// What the model thought before it wrote the call, empty for a later call of the same message.
    #[serde(default)]
    pub thinking: String,
    /// The first of what it found, a booking, a month, a document, as the window shows them under the step.
    #[serde(default)]
    pub rows: Vec<FoundRow>,
    /// How many it found of the kind of its rows.
    #[serde(default)]
    pub count: usize,
    /// Every booking it found.
    #[serde(default)]
    pub bookings: Vec<i64>,
}

/// What the way to an answer holds beyond its steps, kept with the answer so the chat opened again shows it as it
/// stood. An answer kept before has none of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Way {
    /// How long the question took from its asking to its answer.
    #[serde(default)]
    pub ms: u64,
    /// How long the model took to load, none where it was loaded.
    #[serde(default)]
    pub loaded_ms: Option<u64>,
    /// The amounts of a text the model was asked to write again, since no lookup returned them.
    #[serde(default)]
    pub corrected: Vec<String>,
    /// The amounts code took out of the answer, or for which it said the sentence without numbers.
    #[serde(default)]
    pub replaced: Vec<String>,
    /// What the model thought after its last call, before it wrote its text. None for an answer kept before the
    /// thinking was kept with each step.
    #[serde(default)]
    pub closing: Option<String>,
    /// The depth the question was answered at, none for an answer kept before an answer had one.
    #[serde(default)]
    pub depth: Option<Depth>,
}

/// What a lookup over bookings was asked, from which its "Aufstellung" is made anew whenever it is opened.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub tool: String,
    pub query: String,
    /// None for bookings searched in every year, and for a period that is no year and no month.
    pub year: Option<i32>,
    pub month: Option<i8>,
    /// The first and the last month, `YYYY-MM`, which an "Aufstellung" reads before the year and the month. An answer
    /// kept before has none.
    #[serde(default)]
    pub first_month: Option<String>,
    #[serde(default)]
    pub last_month: Option<String>,
    /// The id of the category or the party the lookup chose, where it chose one.
    #[serde(default)]
    pub chosen: Option<i64>,
    /// What a search of bookings asked, so its "Aufstellung" finds them without words too.
    #[serde(default)]
    pub wanted: Option<BookingsWanted>,
    /// When the "Aufstellung" was first made and the sum it had then, so a changed archive is told.
    #[serde(default)]
    pub made_at: String,
    #[serde(default)]
    pub sum_then: Option<i64>,
}

/// An amount of the answer and the lookup that returned it, with the sources that lookup returned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proof {
    pub amount: String,
    /// The index of the step in `Answer::steps`, none for a lookup of an earlier turn of the chat.
    pub step: Option<usize>,
    pub sources: Vec<Source>,
}

/// A lookup of an answer as the model called it and what it returned, kept for the turns after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    pub tool: String,
    pub arguments: serde_json::Value,
    /// The lines the model was given.
    pub result: String,
    pub amounts: Vec<String>,
    pub sources: Vec<Source>,
    /// The counts its lines wrote. A lookup kept before they were has none.
    #[serde(default)]
    pub counts: Vec<u64>,
    /// The amounts its lines wrote in words for a figure below nought, which an answer may write with a minus.
    #[serde(default)]
    pub signed: Vec<String>,
}
