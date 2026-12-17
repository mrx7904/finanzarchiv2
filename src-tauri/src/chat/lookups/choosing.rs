//! The bound for a question back: of the things the words of a question name, which give answers so far apart that
//! a guess between them matters (knowledge/decision-chat.md, "Asking back"). Below it the lookup names them all and
//! the chat answers.
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "the lookups that ask back take it in the change after this one")
)]

/// The smaller of two sums must be at least this share of the larger, in percent.
pub(super) const CLEARLY_SHARE_PERCENT: i64 = 10;
/// The smaller of two sums must be at least this, in cents: 10,00 €.
pub(super) const CLEARLY_CENTS: i64 = 1_000;
/// The most choices a question back of the app holds, the largest. "Andere" names any other.
pub(super) const MAX_CHOICES: usize = 8;

/// Whether two sums are each so large that taking one for the other would give a clearly other answer: the smaller,
/// signs ignored, is at least `CLEARLY_SHARE_PERCENT` of the larger and at least `CLEARLY_CENTS`.
pub(super) fn clearly_other(one: i64, other: i64) -> bool {
    let (one, other) = (one.unsigned_abs(), other.unsigned_abs());
    let (larger, smaller) = (one.max(other), one.min(other));
    smaller >= CLEARLY_CENTS.unsigned_abs()
        && smaller * 100 >= larger * CLEARLY_SHARE_PERCENT.unsigned_abs()
}

/// The indices of the sums that are clearly other against the largest, the largest first and equal sums in their
/// order, at most `MAX_CHOICES`. None where fewer than two are.
pub(super) fn among(sums: &[i64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..sums.len()).collect();
    order.sort_by_key(|at| std::cmp::Reverse(sums[*at].unsigned_abs()));
    let Some(largest) = order.first().map(|at| sums[*at]) else {
        return Vec::new();
    };
    let chosen: Vec<usize> = order
        .into_iter()
        .filter(|at| clearly_other(largest, sums[*at]))
        .take(MAX_CHOICES)
        .collect();
    if chosen.len() < 2 {
        return Vec::new();
    }
    chosen
}
