//! What narrows a search of bookings as the model is told it and writes it: an amount in euros as a number or as a
//! German or a machine's text, the words of an account or of categories, and the side of the money.

use serde_json::{Map, Value, json};

use super::text;
use crate::chat::lookups::{Narrow, Step};
use crate::evaluations::Side;
use crate::money::Cents;

/// The words of the sides, as the model is told them.
const DIRECTIONS: [(&str, Side); 2] = [("einnahmen", Side::Income), ("ausgaben", Side::Spending)];

/// The name of a parameter and its schema, described in German.
pub(super) fn described(narrow: Narrow) -> (&'static str, Value) {
    let name = name_of(narrow);
    let schema = match narrow {
        Narrow::MinAmount => {
            json!({ "type": "number", "description": "Nur Buchungen ab diesem Betrag in Euro, ohne Vorzeichen" })
        }
        Narrow::MaxAmount => {
            json!({ "type": "number", "description": "Nur Buchungen bis zu diesem Betrag in Euro, ohne Vorzeichen" })
        }
        Narrow::Account => {
            json!({ "type": "string", "description": "Nur Buchungen des Kontos mit diesem Namen oder dieser IBAN" })
        }
        Narrow::Category => {
            json!({ "type": "string", "description": "Nur Buchungen der Kategorien mit diesen Wörtern im Namen" })
        }
        Narrow::Direction => {
            json!({ "type": "string", "enum": direction_words(), "description": "Nur Einnahmen oder nur Ausgaben" })
        }
    };
    (name, schema)
}

fn name_of(narrow: Narrow) -> &'static str {
    match narrow {
        Narrow::MinAmount => "min_amount",
        Narrow::MaxAmount => "max_amount",
        Narrow::Account => "account",
        Narrow::Category => "category",
        Narrow::Direction => "direction",
    }
}

/// Reads one parameter of the call into the step, or says why it cannot be read.
pub(super) fn read(
    step: &mut Step,
    narrow: Narrow,
    arguments: &Map<String, Value>,
) -> Result<(), String> {
    let name = name_of(narrow);
    match narrow {
        Narrow::MinAmount => step.min_cents = amount(arguments, name)?,
        Narrow::MaxAmount => step.max_cents = amount(arguments, name)?,
        Narrow::Account => step.account = text(arguments, name),
        Narrow::Category => step.category = text(arguments, name),
        Narrow::Direction => step.direction = direction(arguments, name)?,
    }
    Ok(())
}

fn direction_words() -> Vec<&'static str> {
    DIRECTIONS.iter().map(|(word, _)| *word).collect()
}

/// An amount in euros without its sign, in cents: 500, 500.5, "500", "1.234,56 €" and "1234.56" alike.
fn amount(arguments: &Map<String, Value>, name: &str) -> Result<Option<i64>, String> {
    let read = match arguments.get(name) {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(text)) if text.trim().is_empty() => return Ok(None),
        Some(Value::Number(number)) => Cents::parse_decimal(&number.to_string()),
        Some(Value::String(text)) => Cents::parse_de(text)
            .ok()
            .or_else(|| Cents::parse_decimal(text)),
        Some(_) => None,
    };
    read.map(|cents| Some(cents.value().abs()))
        .ok_or_else(|| format!("{name} muss ein Betrag in Euro sein, etwa 250 oder 99,90."))
}

/// Money in or money out, by its word in any case.
fn direction(arguments: &Map<String, Value>, name: &str) -> Result<Option<Side>, String> {
    let Some(word) = text(arguments, name) else {
        return Ok(None);
    };
    let word = word.to_lowercase();
    DIRECTIONS
        .iter()
        .find(|(named, _)| *named == word)
        .map(|(_, side)| Some(*side))
        .ok_or_else(|| format!("{name} ist eines von: {}.", direction_words().join(", ")))
}
