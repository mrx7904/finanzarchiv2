//! The lines at the head of a letter or a mail: which of them names the sender and which address the
//! recipient.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::{Line, name, parse};

/// A postcode with its town at the start of a line: the last line of an address.
static POSTCODE: LazyLock<Regex> =
    LazyLock::new(|| crate::fixed::pattern(r"(?i)^\s*(?:d-)?\d{5}\s+\p{L}"));

/// A name of one word is looked for from this many letters on: a shorter one stands in too many lines.
const LONE_WORD_LETTERS: usize = 5;
/// How many words of a name a line has to show: a line may break a name after them.
const WORDS_COMPARED: usize = 2;
/// How many lines below a salutation or a name of the owner may still belong to the address. A line of
/// the other column may stand between the name and the street.
const ADDRESS_LINES: usize = 4;
/// The most words a name at the head has, and the most a firm with its legal form has.
const NAME_WORDS: usize = 6;
const FIRM_WORDS: usize = 9;
/// The fewest letters a name has.
const NAME_LETTERS: usize = 3;

/// The words of a name or a line as they are compared: lower case, letters and figures, without
/// legal forms.
fn name_words(text: &str) -> Vec<String> {
    const FORMS: &[&str] = &[
        "gmbh", "ggmbh", "mbh", "ag", "se", "kg", "co", "ohg", "ev", "eg", "ug", "kgaa", "gbr",
    ];
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty() && !FORMS.contains(word))
        .map(str::to_owned)
        .collect()
}

/// Whether a line names someone: the first words of the name stand side by side in it, or its only
/// word does when it is long enough.
pub(crate) fn names_in(line: &str, name: &str) -> bool {
    let wanted = name_words(name);
    let wanted = &wanted[..wanted.len().min(WORDS_COMPARED)];
    match wanted {
        [] => false,
        [one] if one.chars().count() < LONE_WORD_LETTERS => false,
        _ => name_words(line)
            .windows(wanted.len())
            .any(|window| window == wanted),
    }
}

/// The lines of page 1 that address the recipient: a salutation that stands alone or a line with one
/// of the owner's names, and the lines below it down to the postcode. Without a postcode in reach the
/// one line below belongs to it.
pub(crate) fn recipient_lines(lines: &[Line], own: &[String]) -> HashSet<usize> {
    let mut marked = HashSet::new();
    let first: Vec<usize> = (0..lines.len()).filter(|at| lines[*at].page == 1).collect();
    for (place, at) in first.iter().enumerate() {
        let text = &lines[*at].text;
        let opens_the_address = name::no_sender(text) == Some(name::NoSender::LoneSalutation)
            || own.iter().any(|name| names_in(text, name));
        if !opens_the_address {
            continue;
        }
        marked.insert(*at);
        let below = &first[place + 1..(place + 1 + ADDRESS_LINES).min(first.len())];
        match below
            .iter()
            .position(|next| POSTCODE.is_match(&lines[*next].text))
        {
            Some(end) => marked.extend(&below[..=end]),
            None => marked.extend(below.first()),
        }
    }
    marked
}

/// The first line of page 1 that is no date, no amount, no label with a code, no longer than a name
/// and does not start with one of the given words: on a letter the name of the sender stands at the
/// top. A salutation, a title, a label of the owner and an address are no sender, and
/// neither is the address of the recipient.
pub(crate) fn head_line<'a>(
    lines: &'a [Line],
    refused_starts: &[&str],
    own: &[String],
) -> Option<&'a Line> {
    let recipient = recipient_lines(lines, own);
    let head_of_mail = mail_head(lines);
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.page == 1)
        .find(|(at, line)| {
            *at >= head_of_mail
                && !recipient.contains(at)
                && name::no_sender(&line.text).is_none()
                && could_be_a_name(&line.text)
                && is_short_as_a_name(&line.text)
                && !starts_with_any(&line.text, refused_starts)
        })
        .map(|(_, line)| line)
}

fn is_short_as_a_name(line: &str) -> bool {
    let name = name::clean(line);
    let words = name.split_whitespace().count();
    words <= NAME_WORDS || (words <= FIRM_WORDS && name::has_legal_form(&name))
}

fn starts_with_any(line: &str, starts: &[&str]) -> bool {
    let lower = line.trim().to_lowercase();
    starts.iter().any(|start| lower.starts_with(start))
}

/// The label of the line of a mail kept as its text that names who sent it.
pub(super) const FROM: &str = "Von:";
pub(super) const SENT: &str = "Datum:";
pub(super) const SUBJECT: &str = "Betreff:";
/// The labels of the head of a mail kept as its text, in the order it writes them.
const MAIL_HEAD: &[&str] = &[FROM, "An:", SENT, SUBJECT, "Anhänge:"];

/// How many lines the head of a mail kept as its text takes, 0 for any other document: the head is
/// never the head of a letter.
pub(crate) fn mail_head(lines: &[Line]) -> usize {
    if !lines
        .first()
        .is_some_and(|line| line.text.starts_with(FROM))
    {
        return 0;
    }
    lines
        .iter()
        .take_while(|line| MAIL_HEAD.iter().any(|label| line.text.starts_with(label)))
        .count()
}

/// The sender of a mail kept as its text: the name its first line shows, "Beispiel Shop" of
/// "Von: Beispiel Shop <noreply@example.com>". A line that shows only an address names nobody.
pub(crate) fn mail_sender(lines: &[Line]) -> Option<(String, &Line)> {
    if mail_head(lines) == 0 {
        return None;
    }
    let line = lines.first()?;
    let from = line.text.strip_prefix(FROM)?.trim();
    let shown = match from.split_once('<') {
        Some((shown, _)) => shown,
        None if from.contains('@') => return None,
        None => from,
    };
    let name = name::clean(shown.trim().trim_matches(['"', '\'']).trim());
    could_be_a_name(&name).then_some((name, line))
}

/// Whether a text could name a person or a firm: letters, and no date, no amount and no label with
/// a code.
pub(crate) fn could_be_a_name(text: &str) -> bool {
    let text = text.trim();
    text.chars().filter(|c| c.is_alphabetic()).count() >= NAME_LETTERS
        && parse::first_date(text).is_none()
        && parse::last_amount(text).is_none()
        && !parse::labelled_code(text)
}
