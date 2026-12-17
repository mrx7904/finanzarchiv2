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

/// Who wrote a choice of a question back: the app, where it is a thing of the archive, or the model, for the meaning
/// of a word. A choice of the model never leads to a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum By {
    App,
    Model,
}

/// The thing of the archive a choice stands for, by its id, kept as `{"kind": "party", "id": 3}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "lowercase")]
pub enum Thing {
    Party(i64),
    Category(i64),
    Account(i64),
    Document(i64),
}

/// One choice of a question back. A choice kept before it held more than its label has none of the rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// What it is called, such as the name of a party.
    pub label: String,
    /// What tells it apart from a choice of the same label, such as the category of a party or the IBAN of an
    /// account, empty where nothing does.
    #[serde(default)]
    pub detail: String,
    /// How many bookings it holds in its period on both sides, none for a document or no thing of the archive.
    #[serde(default)]
    pub count: Option<u32>,
    /// The amount of a document, or of bookings the sum of the side that holds more of its money, as "Auswertungen"
    /// counts it, so above nought where that side holds money. The question back is bound by it. None where it is no
    /// thing of the archive.
    #[serde(default)]
    pub cents: Option<i64>,
    /// What its bookings hold on each side, none for a document or no thing of the archive.
    #[serde(default)]
    pub sides: Option<ChoiceSides>,
    /// The search its bookings were summed over where only some bookings of its thing were, those of words, of a
    /// direction or of an amount: "Auswahl" counts the thing picked over the same. None where its thing was counted
    /// over its months as "Auswertungen" counts it.
    #[serde(default)]
    pub within: Option<BookingsWanted>,
    pub by: By,
    #[serde(default)]
    pub thing: Option<Thing>,
    /// The first and the last month of its period, `YYYY-MM`, none for every year or no thing of the archive.
    #[serde(default)]
    pub first_month: Option<String>,
    #[serde(default)]
    pub last_month: Option<String>,
    /// Ticked before the owner chooses, as the likely meaning.
    #[serde(default)]
    pub preselected: bool,
}

impl Choice {
    /// A choice the model wrote: its label alone.
    pub fn by_the_model(label: String) -> Self {
        Self {
            label,
            detail: String::new(),
            count: None,
            cents: None,
            sides: None,
            within: None,
            by: By::Model,
            thing: None,
            first_month: None,
            last_month: None,
            preselected: false,
        }
    }

    /// What it holds as the window and the model read it: "Ausgaben 240,00 €", "Ausgaben 2.900,00 €, Einnahmen
    /// 3.000,00 €", the amount alone for a document. None where it is no thing of the archive or holds no booking.
    pub fn amount(&self) -> Option<String> {
        match self.sides {
            Some(sides) => Some(sides.in_words()).filter(|said| !said.is_empty()),
            None => self
                .cents
                .map(|cents| crate::money::Cents::new(cents.abs()).to_string()),
        }
    }
}

/// What the bookings of a choice hold on each side in its period, as "Auswertungen" counts them: none on a side
/// without a booking.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceSides {
    #[serde(default)]
    pub spending: Option<i64>,
    #[serde(default)]
    pub income: Option<i64>,
}

impl ChoiceSides {
    /// Each side with a booking by its word, the spending first. A side whose refunds or reversals outweigh it is
    /// told as what it is, never with a minus a reader may miss: "Erstattungen überwiegen um 2.000,00 €".
    fn in_words(self) -> String {
        [
            ("Ausgaben", "Erstattungen überwiegen um", self.spending),
            ("Einnahmen", "Rückbuchungen überwiegen um", self.income),
        ]
        .into_iter()
        .filter_map(|(word, outweighed, cents)| {
            let word = if cents? < 0 { outweighed } else { word };
            Some(format!("{word} {}", crate::money::Cents::new(cents?.abs())))
        })
        .collect::<Vec<_>>()
        .join(", ")
    }

    /// Whether both sides hold a booking.
    pub fn both(self) -> bool {
        self.spending.is_some() && self.income.is_some()
    }
}

/// Whether a question back takes one choice or several, stored as "one" or "several".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Choosing {
    One,
    Several,
}

impl Choosing {
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::One => "one",
            Self::Several => "several",
        }
    }

    pub(super) fn of_code(code: &str) -> Option<Self> {
        match code {
            "one" => Some(Self::One),
            "several" => Some(Self::Several),
            _ => None,
        }
    }
}

/// What the owner sent to a question back: the indices of the choices picked, in `Answer::choices`, and the text of
/// "Andere", empty where none was written.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chosen {
    #[serde(default)]
    pub picked: Vec<usize>,
    #[serde(default)]
    pub other: String,
}

/// The usual reading an answer took of a word with several, named under it, and the others it offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Reading {
    /// The reading taken in words, such as "Sommer als Juni bis August 2026".
    pub taken: String,
    #[serde(default)]
    pub offers: Vec<Offer>,
}

/// Another reading an answer offers: its label on the button and the question a click asks anew.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Offer {
    pub label: String,
    pub question: String,
}
