//! What an invoice sold: the first item of its table.

use super::super::parse::{amounts, has_label, last_amount};
use super::super::{Line, Value};

/// The head of the table of items: a word that names the item and one of a column of quantity or
/// price.
const ITEM_HEAD: &[&str] = &[
    "beschreibung",
    "bezeichnung",
    "artikelbezeichnung",
    "artikel",
];
const ITEM_COLUMNS: &[&str] = &[
    "menge",
    "anzahl",
    "stückpreis",
    "einzelpreis",
    "preis",
    "betrag",
    "zwischensumme",
];
/// Lines below the head that are no item: the table had none.
const NO_ITEM: &[&str] = &[
    "versand",
    "gesamt",
    "summe",
    "zwischensumme",
    "netto",
    "rabatt",
];
/// The longest topic a name takes from an item.
const ITEM_LENGTH: usize = 40;
/// The fewest letters an item has.
const ITEM_LETTERS: usize = 3;

/// The first item of the table of an invoice, the topic of its name: what was bought.
pub(super) fn item(lines: &[Line]) -> Option<Value> {
    let head = lines.iter().position(|line| {
        let lower = line.text.to_lowercase();
        ITEM_HEAD.iter().any(|word| has_label(&lower, word))
            && ITEM_COLUMNS.iter().any(|word| has_label(&lower, word))
    })?;
    // A head broken over two lines goes on with column words and without an amount.
    let line = lines[head + 1..]
        .iter()
        .take_while(|line| line.page == lines[head].page)
        .find(|line| {
            let lower = line.text.to_lowercase();
            line.text.chars().filter(|c| c.is_alphabetic()).count() >= ITEM_LETTERS
                && !line.text.trim_start().starts_with('(')
                && !(ITEM_COLUMNS.iter().any(|word| has_label(&lower, word))
                    && last_amount(&line.text).is_none())
        })?;
    let lower = line.text.to_lowercase();
    if NO_ITEM.iter().any(|word| has_label(&lower, word)) {
        return None;
    }
    Some(Value::text_on("item", shortened(&line.text)?, line))
}

/// An item shortened to what names it: up to its first "," or "|", before its amounts, without a
/// number of its position or its quantity, at most `ITEM_LENGTH` characters at a word.
pub(super) fn shortened(text: &str) -> Option<String> {
    // Before the amounts first, since an amount carries a comma of its own.
    let mut cut = text;
    if let Some(at) = amounts(cut)
        .first()
        .and_then(|(printed, _)| cut.find(printed.as_str()))
    {
        cut = &cut[..at];
    }
    let cut = cut.split([',', '|']).next().unwrap_or(cut);
    let is_count = |word: &&str| {
        word.trim_end_matches(['.', 'x', '×'])
            .chars()
            .all(|c| c.is_ascii_digit())
    };
    let mut words: Vec<&str> = cut.split_whitespace().collect();
    while words.first().is_some_and(is_count) {
        words.remove(0);
    }
    while words
        .last()
        .is_some_and(|word| is_count(word) || *word == "€")
    {
        words.pop();
    }
    let mut short = String::new();
    for word in words {
        let longer = if short.is_empty() {
            word.to_owned()
        } else {
            format!("{short} {word}")
        };
        if longer.chars().count() > ITEM_LENGTH {
            if short.is_empty() {
                short = word.chars().take(ITEM_LENGTH).collect();
            }
            break;
        }
        short = longer;
    }
    (short.chars().filter(|c| c.is_alphabetic()).count() >= ITEM_LETTERS).then_some(short)
}
