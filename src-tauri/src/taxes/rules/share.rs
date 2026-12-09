//! What a rule says is refunded: a share of each document, typed as a fraction, a percent or in words.

/// A share as parts of a whole, `0/1` for nothing refunded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Share {
    pub parts: i64,
    pub whole: i64,
}

/// The hundredths of a percent a typed percent may have, so "66,67 %" is a share of 10 000.
const PERCENT_WHOLE: i64 = 10_000;
const HUNDREDTHS: i64 = 100;

/// The words of a share the owner may type, "zwei Drittel" among them.
const WORDS: &[(&str, i64, i64)] = &[
    ("die hälfte", 1, 2),
    ("hälfte", 1, 2),
    ("halb", 1, 2),
    ("ein drittel", 1, 3),
    ("zwei drittel", 2, 3),
    ("ein viertel", 1, 4),
    ("drei viertel", 3, 4),
    ("alles", 1, 1),
];

impl Share {
    pub const NONE: Share = Share { parts: 0, whole: 1 };

    /// Reads "2/3", "50 %", "66,67 %", "zwei Drittel" or nothing for no refund. None where the text is no share of at
    /// most the whole.
    pub fn parse_de(text: &str) -> Option<Share> {
        let typed = text.trim().to_lowercase();
        if typed.is_empty() || typed == "0" {
            return Some(Share::NONE);
        }
        let share = WORDS
            .iter()
            .find(|(words, _, _)| *words == typed)
            .map(|(_, parts, whole)| Share {
                parts: *parts,
                whole: *whole,
            })
            .or_else(|| fraction(&typed))
            .or_else(|| percent(&typed))?;
        share.is_valid().then_some(share)
    }

    pub fn is_valid(self) -> bool {
        self.whole > 0 && (0..=self.whole).contains(&self.parts)
    }

    /// The share of an amount in cents, rounded half up as `taxes::counted` rounds.
    pub fn of(self, cents: i64) -> i64 {
        (2 * cents * self.parts + self.whole) / (2 * self.whole)
    }

    /// As the owner reads it: "2/3", "50 %", empty for none.
    pub fn text(self) -> String {
        if self.parts == 0 {
            return String::new();
        }
        if self.whole == PERCENT_WHOLE {
            let whole = self.parts / HUNDREDTHS;
            let rest = self.parts % HUNDREDTHS;
            return if rest == 0 {
                format!("{whole} %")
            } else {
                format!("{whole},{rest:02} %")
            };
        }
        format!("{}/{}", self.parts, self.whole)
    }
}

fn fraction(typed: &str) -> Option<Share> {
    let (parts, whole) = typed.split_once('/')?;
    Some(Share {
        parts: parts.trim().parse().ok()?,
        whole: whole.trim().parse().ok()?,
    })
}

fn percent(typed: &str) -> Option<Share> {
    let number = typed.strip_suffix('%')?.trim();
    let (whole, rest) = number.split_once(',').unwrap_or((number, ""));
    if rest.len() > 2 || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let hundredths = format!("{rest:0<2}").parse::<i64>().ok()?;
    Some(Share {
        parts: whole.trim().parse::<i64>().ok()? * HUNDREDTHS + hundredths,
        whole: PERCENT_WHOLE,
    })
}

#[cfg(test)]
mod tests {
    use super::Share;

    #[test]
    fn a_share_is_read_as_a_fraction_a_percent_or_in_words() {
        let two_thirds = Share { parts: 2, whole: 3 };
        assert_eq!(Share::parse_de("2/3"), Some(two_thirds));
        assert_eq!(Share::parse_de(" zwei Drittel "), Some(two_thirds));
        assert_eq!(
            Share::parse_de("50 %"),
            Some(Share {
                parts: 5_000,
                whole: 10_000
            })
        );
        assert_eq!(
            Share::parse_de("66,67 %").map(Share::text).as_deref(),
            Some("66,67 %")
        );
        assert_eq!(Share::parse_de(""), Some(Share::NONE));
        assert_eq!(Share::parse_de("4/3"), None);
        assert_eq!(Share::parse_de("150 %"), None);
        assert_eq!(Share::parse_de("viel"), None);
        assert_eq!(Share::parse_de("1/0"), None);
    }

    #[test]
    fn a_share_of_cents_is_rounded_half_up() {
        let two_thirds = Share { parts: 2, whole: 3 };
        assert_eq!(two_thirds.of(100), 67);
        assert_eq!(two_thirds.of(12_345), 8_230);
        assert_eq!(Share::NONE.of(12_345), 0);
    }
}
