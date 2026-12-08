//! What a choice of the owner on a booking holds for, where a command offers both.

use serde::Deserialize;
use specta::Type;

/// The booking alone, or every booking of its party ("Für alle von …").
#[derive(Debug, Clone, Copy, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    Booking,
    Party,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scope_is_sent_as_booking_or_party() {
        for (scope, text) in [(Scope::Booking, "booking"), (Scope::Party, "party")] {
            assert_eq!(serde_json::from_value::<Scope>(text.into()).unwrap(), scope);
        }
    }
}
