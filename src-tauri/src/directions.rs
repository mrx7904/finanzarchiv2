//! Which way money goes: the direction of a category, which the archive stores, and the direction the filter of
//! Umsätze leaves. Each crosses the border as its code: `serde` writes each case in lower case, which is the code.

use serde::{Deserialize, Serialize};
use specta::Type;

/// The direction of a category, stored as "in" or "out".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    In,
    Out,
}

impl Direction {
    pub fn code(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Out => "out",
        }
    }

    /// Anything but "in" is money out, as a category is added and grouped.
    pub fn from_code(code: &str) -> Self {
        if code == Self::In.code() {
            Self::In
        } else {
            Self::Out
        }
    }
}

/// The bookings the filter of Umsätze leaves by their direction: money in and out as Auswertungen counts them (a
/// refund lowers the spending), or the moves between own accounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum BookingDirection {
    In,
    Out,
    Moves,
}

impl BookingDirection {
    /// The spelling the query of the filter reads.
    pub fn code(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Out => "out",
            Self::Moves => "moves",
        }
    }
}

impl From<Direction> for BookingDirection {
    fn from(direction: Direction) -> Self {
        match direction {
            Direction::In => Self::In,
            Direction::Out => Self::Out,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direction_crosses_the_border_as_the_code_it_is_stored_as() {
        for (direction, code) in [(Direction::In, "in"), (Direction::Out, "out")] {
            assert_eq!(direction.code(), code);
            assert_eq!(serde_json::to_value(direction).unwrap(), code);
            assert_eq!(Direction::from_code(code), direction);
        }
    }

    #[test]
    fn a_direction_this_version_does_not_know_is_money_out() {
        assert_eq!(Direction::from_code("sideways"), Direction::Out);
    }

    #[test]
    fn the_direction_of_the_filter_crosses_the_border_as_the_text_the_query_reads() {
        for (direction, code) in [
            (BookingDirection::In, "in"),
            (BookingDirection::Out, "out"),
            (BookingDirection::Moves, "moves"),
        ] {
            assert_eq!(direction.code(), code);
            assert_eq!(serde_json::to_value(direction).unwrap(), code);
            assert_eq!(
                serde_json::from_value::<BookingDirection>(code.into()).unwrap(),
                direction
            );
        }
    }
}
