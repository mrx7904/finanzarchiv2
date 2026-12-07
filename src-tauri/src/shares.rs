//! A share of a whole and the change from a period before, in percent, as the views of money write them. Money stays
//! whole cents: only the percent is reckoned in floating point, by the same steps the window took before, so every
//! rounded figure reads as it did, to the last digit.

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

const PERCENT: f64 = 100.0;
const TENTHS_OF_PERCENT: f64 = 1_000.0;

/// `part` of `whole` in whole percent, a half rounded up. None when the whole is no amount to share.
pub fn percent(part: i64, whole: i64) -> Option<i64> {
    (whole > 0).then(|| rounded(part as f64 / whole as f64 * PERCENT) as i64)
}

/// The change from `before` to `now` in tenths of a percent, a half rounded up. None from nothing before.
pub fn change(now: i64, before: i64, better: BetterWhen) -> Option<Change> {
    if before == 0 {
        return None;
    }
    let tenths = rounded((now - before) as f64 / before.abs() as f64 * TENTHS_OF_PERCENT);
    let tone = if tenths == 0.0 {
        ChangeTone::Same
    } else if (tenths > 0.0) == (better == BetterWhen::Up) {
        ChangeTone::Better
    } else {
        ChangeTone::Worse
    };
    Some(Change {
        text: format!("{} %", tenths_text(tenths)),
        tone,
    })
}

/// The nearest whole number, a half towards the greater: -2.5 is -2, and -0.4 is -0.
fn rounded(value: f64) -> f64 {
    let floor = value.floor();
    let whole = if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    };
    whole.copysign(value)
}

/// "+1.234,5", "-0,3", "0": a sign before a rise, digits grouped by points and a tenth only where there is one. A
/// change that rounds to nothing from below keeps its minus, "-0".
fn tenths_text(tenths: f64) -> String {
    let magnitude = tenths.abs() as u64;
    let sign = if tenths > 0.0 {
        "+"
    } else if tenths.is_sign_negative() {
        "-"
    } else {
        ""
    };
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
    fn a_share_is_rounded_to_whole_percent_as_the_window_rounded_it() {
        assert_eq!(percent(29, 200), Some(14));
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
    fn a_change_that_rounds_to_nothing_from_below_keeps_its_minus() {
        assert_eq!(
            said(99_999, 100_000, BetterWhen::Up),
            Some(("-0 %".into(), ChangeTone::Same))
        );
    }
}
