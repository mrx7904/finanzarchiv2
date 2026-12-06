//! Patterns that stand in the code itself.

use regex::Regex;

/// A pattern written into the code. It is no input, so it cannot fail where its code is tested.
pub(crate) fn pattern(text: &str) -> Regex {
    Regex::new(text).unwrap_or_else(|_| unreachable!("a fixed pattern"))
}
