//! A share of a whole and the change from a period before, in percent, as the views of money write them. Everything
//! is reckoned in whole numbers: money is whole cents, and a percent is rounded once, a half up, from the exact
//! fraction (`knowledge/decision-evaluations.md`).

use serde::Serialize;
use specta::Type;

/// Which way a figure moves for the better: up for income and a balance, down for spending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BetterWhen {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ChangeTone {
    Better,
    Worse,
    Same,
}

/// "+12,3 %" from the period before, and whether that is better, worse or the same.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
pub struct Change {
    pub text: String,
    pub tone: ChangeTone,
}

const PERCENT: i128 = 100;
const TENTHS_OF_PERCENT: i128 = 1_000;

/// `part` of `whole` in whole percent, a half rounded up. None when the whole is no amount to share.
pub fn percent(part: i64, whole: i64) -> Option<i64> {
    (whole > 0).then(|| half_up(i128::from(part) * PERCENT, i128::from(whole)))
}

/// The change from `before` to `now` in tenths of a percent, a half rounded up. None from nothing before. A change
/// that rounds to nothing is "0 %", whichever side it came from.
pub fn change(now: i64, before: i64, better: BetterWhen) -> Option<Change> {
    if before == 0 {
        return None;
    }
    let moved = (i128::from(now) - i128::from(before)) * TENTHS_OF_PERCENT;
    let tenths = half_up(moved, i128::from(before).abs());
    let tone = match tenths.signum() {
        0 => ChangeTone::Same,
        sign if (sign > 0) == (better == BetterWhen::Up) => ChangeTone::Better,
        _ => ChangeTone::Worse,
    };
    Some(Change {
        text: format!("{} %", tenths_text(tenths)),
        tone,
    })
}

/// `top / bottom` to the nearest whole number, a half towards the greater: 14,5 is 15 and -2,5 is -2. `bottom` is
/// above zero. A figure beyond `i64` is cut to its end, no share of money comes near it.
fn half_up(top: i128, bottom: i128) -> i64 {
    let rounded = (2 * top + bottom).div_euclid(2 * bottom);
    i64::try_from(rounded).unwrap_or(if rounded > 0 { i64::MAX } else { i64::MIN })
}

/// "+1.234,5", "-0,3", "0": a sign before a rise and a fall, digits grouped by points and a tenth only where there
/// is one.
fn tenths_text(tenths: i64) -> String {
    let sign = match tenths.signum() {
        1 => "+",
        -1 => "-",
        _ => "",
    };
    let magnitude = tenths.unsigned_abs();
    let wholes = (magnitude / 10).to_string();
    let mut grouped = String::with_capacity(wholes.len() + wholes.len() / 3);
    for (index, digit) in wholes.chars().enumerate() {
        if index > 0 && (wholes.len() - index).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }
    match magnitude % 10 {
        0 => format!("{sign}{grouped}"),
        tenth => format!("{sign}{grouped},{tenth}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(now: i64, before: i64, better: BetterWhen) -> Option<(String, ChangeTone)> {
        change(now, before, better).map(|change| (change.text, change.tone))
    }

    #[test]
    fn a_share_is_rounded_once_a_half_up_from_its_exact_fraction() {
        assert_eq!(percent(2_900, 20_000), Some(15));
        assert_eq!(percent(29, 200), Some(15));
        assert_eq!(percent(1, 8), Some(13));
        assert_eq!(percent(1, 3), Some(33));
        assert_eq!(percent(2, 3), Some(67));
        assert_eq!(percent(1_000, 1_000), Some(100));
        assert_eq!(percent(5, 0), None);
    }

    #[test]
    fn a_change_says_its_percent_in_tenths_and_whether_it_is_better() {
        use ChangeTone::*;
        assert_eq!(
            said(110, 100, BetterWhen::Up),
            Some(("+10 %".into(), Better))
        );
        assert_eq!(
            said(9_877, 10_000, BetterWhen::Down),
            Some(("-1,2 %".into(), Better))
        );
        assert_eq!(said(100, 100, BetterWhen::Up), Some(("0 %".into(), Same)));
        assert_eq!(said(5, 0, BetterWhen::Up), None);
        assert_eq!(
            said(2_345_678, 100, BetterWhen::Up),
            Some(("+2.345.578 %".into(), Better))
        );
        assert_eq!(
            said(-500, 1_000, BetterWhen::Up),
            Some(("-150 %".into(), Worse))
        );
        assert_eq!(
            said(1_500, -1_000, BetterWhen::Up),
            Some(("+250 %".into(), Better))
        );
        assert_eq!(
            said(10_005, 10_000, BetterWhen::Down),
            Some(("+0,1 %".into(), Worse))
        );
    }

    #[test]
    fn a_change_that_rounds_to_nothing_from_below_reads_0_without_a_sign() {
        assert_eq!(
            said(99_999, 100_000, BetterWhen::Up),
            Some(("0 %".into(), ChangeTone::Same))
        );
    }
}
