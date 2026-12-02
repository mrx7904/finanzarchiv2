//! A text layer a PDF split inside its words (#155): "I nvoice  n u mber  DADP-0001", "€1 8 .00".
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
        // A figure right after the euro goes on with the next group: "€1 07.10" (#155).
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

/// The lines of a document as they are read: mended when its text is split, else as stored.
pub fn mended(texts: Vec<String>) -> Vec<String> {
    if is_split(texts.iter().map(String::as_str)) {
        texts.iter().map(|text| mend(text)).collect()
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
            mend("€21 .42  d ue  Ma rch  1 8 2026"),
            "€21.42 due March 18 2026"
        );
        assert_eq!(
            mend("Ta x  (1 9%  o n  €1 8 .00)  €3 .42"),
            "Tax (19% on €18.00) €3.42"
        );
        assert_eq!(
            mend("Tota l  excl udi ng  ta x  €1 8 .00"),
            "Total excluding tax €18.00"
        );
        assert_eq!(mend("Beisp iel PBC Bill  to"), "Beispiel PBC Bill to");
        assert_eq!(mend("U nited  States Ge rm a ny"), "United States Germany");
        assert_eq!(mend("Tota l  €1 07.1 0"), "Total €107.10");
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
            "Date  d u e  M a rch  1 8",
            "S u btota l  €1 8 .00",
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
}
