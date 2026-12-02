//! A text layer a PDF split inside its words (#155): "I nvoice  n u mber  ABCD-0001", "€1 1 .00".
//! Such a PDF parts its words by two spaces or more and breaks inside a word with one. The stored
//! text stays as the PDF gave it; what reads a document reads it mended.

/// The lone small letters a document needs before it counts as split, at least this many and at
/// least one in `SPLIT_SHARE` of its words. A statement's "S" and "H" and a till's "A" and "B" are
/// capitals and never count.
const SPLIT_LETTERS: usize = 10;
const SPLIT_SHARE: usize = 12;

/// Whether the text of a document is split inside its words.
pub fn is_split<'a>(texts: impl IntoIterator<Item = &'a str>) -> bool {
    let (mut words, mut lone) = (0, 0);
    for word in texts.into_iter().flat_map(str::split_whitespace) {
        words += 1;
        let mut chars = word.chars();
        if chars.next().is_some_and(char::is_lowercase) && chars.next().is_none() {
            lone += 1;
        }
    }
    lone >= SPLIT_LETTERS && lone * SPLIT_SHARE >= words
}

/// Whether a piece of a split word goes on the piece before it without a space.
fn joins(before: &str, piece: &str) -> bool {
    let mut chars = piece.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let alone = chars.next().is_none();
    let lone_before = before.chars().count() == 1;
    let figures = piece.chars().take_while(char::is_ascii_digit).count();
    (alone && first.is_alphabetic())
        || first.is_lowercase()
        || ".,%)-–".contains(first)
        || (lone_before && before.chars().all(char::is_alphabetic))
        || before.ends_with(['(', '€'])
        // A figure right after the euro goes on with the next group: "€9 5.20" (#155).
        || (figures > 0
            && before
                .strip_prefix('€')
                .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit())))
        || (before.ends_with(|c: char| c.is_ascii_digit()) && figures == 1)
}

/// A line of a split text, mended: parts at two spaces or more, pieces inside a part joined. A line
/// with neither two spaces nor a lone letter was set whole and stays as it is: "datum MwSt netto
/// brutto" in a table of a split PDF.
pub fn mend(text: &str) -> String {
    let lone_letter = text.split_whitespace().any(|piece| {
        let mut chars = piece.chars();
        chars.next().is_some_and(char::is_alphabetic) && chars.next().is_none()
    });
    if !text.contains("  ") && !lone_letter {
        return text.to_owned();
    }
    text.split("  ")
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut mended = String::new();
            for piece in part.split(' ').filter(|piece| !piece.is_empty()) {
                let last = mended.rsplit(' ').next().unwrap_or("");
                if !mended.is_empty() && !joins(last, piece) {
                    mended.push(' ');
                }
                mended.push_str(piece);
            }
            mended
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A word with letters a PDF set twice (#157): a capital with its small letter repeated at once
/// ("ReRechnung"), or a letter with its point repeated at once ("Nr.r.").
fn doubled_at(word: &str) -> Option<usize> {
    let chars: Vec<char> = word.chars().collect();
    (0..chars.len().saturating_sub(3)).find(|&at| {
        let pair = (chars[at], chars[at + 1]);
        let syllable = pair.0.is_uppercase() && pair.1.is_lowercase();
        let pointed = pair.0.is_alphabetic() && pair.1 == '.';
        (syllable || pointed) && (chars[at + 2], chars[at + 3]) == pair
    })
}

/// The words with letters set twice a document needs before it is read with them once.
const DOUBLED_WORDS: usize = 3;

/// Whether a document's PDF set letters twice.
pub fn is_doubled<'a>(texts: impl IntoIterator<Item = &'a str>) -> bool {
    texts
        .into_iter()
        .flat_map(str::split_whitespace)
        .filter(|word| doubled_at(word).is_some())
        .count()
        >= DOUBLED_WORDS
}

/// A line with the letters set twice set once: "BeispielReReich" reads "BeispielReich".
pub fn undouble(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let mut chars: Vec<char> = word.chars().collect();
            while let Some(at) = doubled_at(&chars.iter().collect::<String>()) {
                chars.drain(at..at + 2);
            }
            chars.into_iter().collect::<String>()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The lines of a document as they are read: mended when its text is split, with letters set
/// twice set once, else as stored.
pub fn mended(texts: Vec<String>) -> Vec<String> {
    let texts = if is_split(texts.iter().map(String::as_str)) {
        texts.iter().map(|text| mend(text)).collect()
    } else {
        texts
    };
    if is_doubled(texts.iter().map(String::as_str)) {
        texts.iter().map(|text| undouble(text)).collect()
    } else {
        texts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_split_line_is_mended_at_its_single_spaces() {
        // Invented, in the shapes of #155.
        assert_eq!(
            mend("I nvoice  n u mber  ABCD12 -0001"),
            "Invoice number ABCD12-0001"
        );
        assert_eq!(
            mend("€13 .09  d ue  Ma rch  1 4 2027"),
            "€13.09 due March 14 2027"
        );
        assert_eq!(
            mend("Ta x  (1 9%  o n  €1 1 .00)  €2 .09"),
            "Tax (19% on €11.00) €2.09"
        );
        assert_eq!(
            mend("Tota l  excl udi ng  ta x  €1 1 .00"),
            "Total excluding tax €11.00"
        );
        assert_eq!(mend("Beisp iel PBC Bill  to"), "Beispiel PBC Bill to");
        assert_eq!(mend("U nited  States Ge rm a ny"), "United States Germany");
        assert_eq!(mend("Tota l  €9 5.2 0"), "Total €95.20");
        assert_eq!(
            mend("datum MwSt netto brutto"),
            "datum MwSt netto brutto",
            "set whole"
        );
    }

    #[test]
    fn only_a_text_with_many_lone_small_letters_is_split() {
        let split = [
            "I nvoice  n u mber  1",
            "Date  d u e  M a rch  1 4",
            "S u btota l  €1 1 .00",
        ];
        let many: Vec<&str> = split.iter().copied().cycle().take(9).collect();
        assert!(is_split(many.iter().copied()));
        let statement = [
            "Buchungstag Valuta Vorgang Betrag",
            "01.03. 01.03. Lastschrift Beispiel 12,50 S",
            "02.03. 02.03. Gutschrift Beispiel 100,00 H",
        ];
        let long: Vec<&str> = statement.iter().copied().cycle().take(60).collect();
        assert!(
            !is_split(long.iter().copied()),
            "capitals of a statement are no split"
        );
        let mut lines = vec!["Rechnung".to_owned(), "Summe 12,50 €".to_owned()];
        lines = mended(lines);
        assert_eq!(
            lines,
            ["Rechnung", "Summe 12,50 €"],
            "a text not split is kept"
        );
    }

    #[test]
    fn letters_set_twice_are_read_once() {
        // Invented, in the shape of #157.
        let lines: Vec<String> = [
            "BeispielReReich",
            "TeTel.: 0123456789",
            "ReRechnungsnr.r.: RE1234",
            "Kundennr.r.: 4321",
            "z.B. Musterweg 7",
        ]
        .iter()
        .map(|text| (*text).to_owned())
        .collect();
        assert_eq!(
            mended(lines),
            [
                "BeispielReich",
                "Tel.: 0123456789",
                "Rechnungsnr.: RE1234",
                "Kundennr.: 4321",
                "z.B. Musterweg 7"
            ]
        );
        let once = vec![
            "Beispiel Barbara GmbH".to_owned(),
            "Rechnungsnr.: 12".to_owned(),
        ];
        assert_eq!(
            mended(once.clone()),
            once,
            "a text without such words is kept"
        );
    }
}
