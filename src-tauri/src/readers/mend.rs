//! A text layer a PDF split inside its words: "I nvoice  n u mber  ABCD-0001", "€1 1 .00".
//! Such a PDF parts its words by two spaces or more and breaks inside a word with one. The stored
//! text stays as the PDF gave it; what reads a document reads it mended.

/// The lone small letters a document needs before it counts as split, at least this many and at
/// least one in `SPLIT_ONE_IN` of its words. A statement's "S" and "H" and a till's "A" and "B" are
/// capitals and never count.
const SPLIT_LETTERS: usize = 10;
const SPLIT_ONE_IN: usize = 12;
/// What parts two words in a split text.
const WORD_BREAK: &str = "  ";
/// Marks that go on what stands before them.
const CLOSING_MARKS: &str = ".,%)-–";
/// The words with letters set twice a document needs before it is read with them once.
const DOUBLED_WORDS: usize = 3;
/// A capital with its small letter, or a letter with its point: what a PDF sets twice.
const PAIR: usize = 2;

/// The lines of a document as they are read: mended when its text is split, with letters set
/// twice set once, else as stored.
pub fn mended(texts: Vec<String>) -> Vec<String> {
    let texts = if is_split(texts.iter().map(String::as_str)) {
        texts.iter().map(|text| mend_line(text)).collect()
    } else {
        texts
    };
    if is_doubled(texts.iter().map(String::as_str)) {
        texts.iter().map(|text| undouble(text)).collect()
    } else {
        texts
    }
}

pub fn is_split<'a>(texts: impl IntoIterator<Item = &'a str>) -> bool {
    let (mut words, mut lone) = (0, 0);
    for word in texts.into_iter().flat_map(str::split_whitespace) {
        words += 1;
        if lone_char(word).is_some_and(char::is_lowercase) {
            lone += 1;
        }
    }
    lone >= SPLIT_LETTERS && lone * SPLIT_ONE_IN >= words
}

/// A line of a split text, mended: parts at two spaces or more, pieces inside a part joined. A line
/// with neither two spaces nor a lone letter was set whole and stays as it is: "datum MwSt netto
/// brutto" in a table of a split PDF.
pub fn mend_line(text: &str) -> String {
    let lone_letter = text
        .split_whitespace()
        .any(|piece| lone_char(piece).is_some_and(char::is_alphabetic));
    if !text.contains(WORD_BREAK) && !lone_letter {
        return text.to_owned();
    }
    text.split(WORD_BREAK)
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut word = String::new();
            for piece in part.split(' ').filter(|piece| !piece.is_empty()) {
                let last = word.rsplit(' ').next().unwrap_or("");
                if !word.is_empty() && !joins(last, piece) {
                    word.push(' ');
                }
                word.push_str(piece);
            }
            word
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether a piece of a split word goes on the piece before it without a space.
fn joins(before: &str, piece: &str) -> bool {
    let Some(first) = piece.chars().next() else {
        return false;
    };
    let goes_on_a_word = lone_char(piece).is_some_and(char::is_alphabetic)
        || first.is_lowercase()
        || CLOSING_MARKS.contains(first);
    let after_a_lone_letter = lone_char(before).is_some_and(char::is_alphabetic);
    let after_an_opening_mark = before.ends_with(['(', '€']);
    goes_on_a_word
        || after_a_lone_letter
        || after_an_opening_mark
        || goes_on_a_number(before, piece)
}

fn goes_on_a_number(before: &str, piece: &str) -> bool {
    let figures = piece.chars().take_while(char::is_ascii_digit).count();
    // A figure right after the euro goes on with the next group: "€9 5.20".
    let after_the_euro = figures > 0
        && before
            .strip_prefix('€')
            .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit()));
    let one_more_figure = before.ends_with(|c: char| c.is_ascii_digit()) && figures == 1;
    after_the_euro || one_more_figure
}

/// The letter of a word that is one character and no more.
fn lone_char(word: &str) -> Option<char> {
    let mut chars = word.chars();
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}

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
                chars.drain(at..at + PAIR);
            }
            chars.into_iter().collect::<String>()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Where a word holds letters a PDF set twice: a capital with its small letter repeated at once
/// ("ReRechnung"), or a letter with its point repeated at once ("Nr.r.").
fn doubled_at(word: &str) -> Option<usize> {
    let chars: Vec<char> = word.chars().collect();
    chars.windows(2 * PAIR).position(|window| {
        let (first, second) = (window[0], window[1]);
        let syllable = first.is_uppercase() && second.is_lowercase();
        let pointed = first.is_alphabetic() && second == '.';
        (syllable || pointed) && (window[2], window[3]) == (first, second)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_split_line_is_mended_at_its_single_spaces() {
        assert_eq!(
            mend_line("I nvoice  n u mber  ABCD12 -0001"),
            "Invoice number ABCD12-0001"
        );
        assert_eq!(
            mend_line("€13 .09  d ue  Ma rch  1 4 2027"),
            "€13.09 due March 14 2027"
        );
        assert_eq!(
            mend_line("Ta x  (1 9%  o n  €1 1 .00)  €2 .09"),
            "Tax (19% on €11.00) €2.09"
        );
        assert_eq!(
            mend_line("Tota l  excl udi ng  ta x  €1 1 .00"),
            "Total excluding tax €11.00"
        );
        assert_eq!(mend_line("Beisp iel PBC Bill  to"), "Beispiel PBC Bill to");
        assert_eq!(
            mend_line("U nited  States Ge rm a ny"),
            "United States Germany"
        );
        assert_eq!(mend_line("Tota l  €9 5.2 0"), "Total €95.20");
        assert_eq!(
            mend_line("datum MwSt netto brutto"),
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
