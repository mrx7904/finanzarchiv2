//! A mail that is the document itself is kept as its prepared text (knowledge/decision-mail.md):
//! a head with sender, recipient, date, subject and attachments, then the text, in
//! lines as code and the model read best. A table row of an HTML mail is one line with its cells
//! side by side, so "Gesamt 23,80 €" stands together as on a printed invoice. Styles, scripts,
//! images, links and hidden padding are dropped, nothing of the mail is ever loaded.

use mail_parser::Message;

use crate::documents::MAIL_MARK;

/// Tags that end a line.
const BLOCKS: &[&str] = &[
    "p",
    "div",
    "br",
    "tr",
    "li",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "table",
    "tbody",
    "thead",
    "tfoot",
    "section",
    "article",
    "header",
    "footer",
    "blockquote",
    "hr",
    "ul",
    "ol",
    "center",
    "dt",
    "dd",
    "pre",
    "address",
    "main",
    "nav",
    "form",
];

/// Blocks that stand apart from the text around them by an empty line.
const PARAGRAPHS: &[&str] = &[
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "table",
    "blockquote",
    "ul",
    "ol",
    "hr",
];

/// Tags whose whole content is left out.
const DROPPED: &[&str] = &[
    "style", "script", "head", "title", "noscript", "template", "svg",
];

/// Tags that stand alone, without content and without a closing tag.
const EMPTY: &[&str] = &["br", "hr", "img", "meta", "link", "input"];
/// No entity this code knows has a longer name, so a `&` in a text is not read on to a far `;`.
const MAX_ENTITY_LETTERS: usize = 10;
/// A line of nothing but these is a rule drawn with characters and is left out.
const DECORATION: &str = "-_=*#~|.•·";

/// The text of a mail: its plain text where it has one, else its HTML in lines.
pub fn body_of(message: &Message<'_>) -> String {
    let html_only = message
        .text_body()
        .next()
        .is_none_or(|part| part.is_content_type("text", "html"));
    if html_only && let Some(html) = message.body_html(0) {
        return html_to_text(&html);
    }
    tidy(&message.body_text(0).unwrap_or_default())
}

/// The file of a mail: the mark, the head lines, an empty line, the text.
pub fn mail_file(head: &[String], body: &str) -> String {
    let mut file = String::from(MAIL_MARK);
    file.push('\n');
    for line in head {
        file.push_str(&tidy_line(line));
        file.push('\n');
    }
    file.push('\n');
    file.push_str(body);
    file.push('\n');
    file
}

/// The text of an HTML mail in lines: a line per block, a table row per line with its cells
/// side by side.
pub fn html_to_text(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    let mut dropping: Option<Dropping> = None;
    while !rest.is_empty() {
        let Some(open) = rest.find('<') else {
            if dropping.is_none() {
                out.push_str(&flat(rest));
            }
            break;
        };
        // As HTML reads it, a `<` that no letter, `/`, `!` or `?` follows is text: "Preis < 5 €".
        if !starts_tag(&rest[open + 1..]) {
            if dropping.is_none() {
                out.push_str(&flat(&rest[..=open]));
            }
            rest = &rest[open + 1..];
            continue;
        }
        if dropping.is_none() {
            out.push_str(&flat(&rest[..open]));
        }
        rest = &rest[open..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        let Some(close) = rest.find('>') else {
            break;
        };
        let tag = Tag::of(&rest[1..close]);
        rest = &rest[close + 1..];
        dropping = match dropping {
            Some(inside) => inside.after(&tag),
            None if tag.opens_dropped_content() => Some(Dropping {
                tag: tag.name,
                depth: 1,
            }),
            None => {
                tag.break_line(&mut out);
                None
            }
        };
    }
    tidy(&out)
}

/// A tag as it stands between `<` and `>`.
struct Tag<'a> {
    text: &'a str,
    name: String,
    closing: bool,
    empty: bool,
}

impl<'a> Tag<'a> {
    fn of(text: &'a str) -> Self {
        let name = tag_name(text);
        Self {
            text,
            closing: text.starts_with('/'),
            empty: text.ends_with('/') || EMPTY.contains(&name.as_str()),
            name,
        }
    }

    fn opens_dropped_content(&self) -> bool {
        !self.closing && !self.empty && (DROPPED.contains(&self.name.as_str()) || hides(self.text))
    }

    /// A block ends the line, a paragraph leaves an empty line, and a cell of a table stands beside the one before.
    fn break_line(&self, out: &mut String) {
        let name = self.name.as_str();
        if BLOCKS.contains(&name) {
            if PARAGRAPHS.contains(&name) && (self.closing || name != "p") {
                end_paragraph(out);
            } else {
                end_line(out);
            }
        } else if matches!(name, "td" | "th") && !self.closing {
            out.push(' ');
        }
    }
}

/// The tag whose content is being left out, and how deep it nests in itself.
struct Dropping {
    tag: String,
    depth: usize,
}

impl Dropping {
    /// What is left out after a tag inside it, `None` once its own closing tag came.
    fn after(self, tag: &Tag<'_>) -> Option<Self> {
        if tag.name != self.tag || tag.empty {
            return Some(self);
        }
        if !tag.closing {
            return Some(Self {
                depth: self.depth + 1,
                ..self
            });
        }
        (self.depth > 1).then(|| Self {
            depth: self.depth - 1,
            ..self
        })
    }
}

fn end_line(out: &mut String) {
    end_with(out, 1);
}

fn end_paragraph(out: &mut String) {
    end_with(out, 2);
}

/// Ends what stands in `out` with this many line ends, never at the start.
fn end_with(out: &mut String, line_ends: usize) {
    while out.ends_with(' ') {
        out.pop();
    }
    if out.is_empty() {
        return;
    }
    let present = out.chars().rev().take_while(|c| *c == '\n').count();
    for _ in present..line_ends {
        out.push('\n');
    }
}

/// The name of a tag, `td` of `<td class="x">` and of `</td>`, in lower case.
fn tag_name(tag: &str) -> String {
    tag.trim_start_matches('/')
        .split(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// Whether a tag hides its content (`display:none`, `hidden`), as a mail's preview padding does.
fn hides(tag: &str) -> bool {
    let tag = tag.to_ascii_lowercase();
    let packed = tag.replace(' ', "");
    packed.contains("display:none")
        || packed.contains("visibility:hidden")
        || tag.split_whitespace().skip(1).any(|word| word == "hidden")
}

/// Text of HTML as it shows: entities decoded, line ends and tabs of the source are spaces.
fn starts_tag(after: &str) -> bool {
    after
        .chars()
        .next()
        .is_some_and(|next| next.is_ascii_alphabetic() || matches!(next, '/' | '!' | '?'))
}

fn flat(text: &str) -> String {
    decode(&text.replace(['\r', '\n', '\t'], " "))
}

fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let decoded = rest
            .find(';')
            .filter(|end| *end <= MAX_ENTITY_LETTERS)
            .and_then(|end| entity(&rest[1..end]).map(|c| (c, end)));
        match decoded {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        return char::from_u32(code);
    }
    Some(match name {
        "nbsp" | "ensp" | "emsp" | "thinsp" => ' ',
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "euro" => '€',
        "auml" => 'ä',
        "ouml" => 'ö',
        "uuml" => 'ü',
        "Auml" => 'Ä',
        "Ouml" => 'Ö',
        "Uuml" => 'Ü',
        "szlig" => 'ß',
        "eacute" => 'é',
        "egrave" => 'è',
        "agrave" => 'à',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "bull" => '•',
        "middot" => '·',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "laquo" => '«',
        "raquo" => '»',
        "bdquo" => '„',
        "ldquo" => '“',
        "rdquo" => '”',
        "lsquo" => '‘',
        "rsquo" => '’',
        "sbquo" => '‚',
        "times" => '×',
        "deg" => '°',
        "sect" => '§',
        "para" => '¶',
        "shy" | "zwnj" | "zwj" | "lrm" | "rlm" => '\u{200b}',
        _ => return None,
    })
}

/// Lines as kept: each tidied, no line of only dashes or stars, at most one empty line in a row,
/// none at the start or end.
fn tidy(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = tidy_line(line);
        let decoration = !line.is_empty() && line.chars().all(|c| DECORATION.contains(c));
        let line = if decoration { String::new() } else { line };
        if line.is_empty() && lines.last().is_none_or(String::is_empty) {
            continue;
        }
        lines.push(line);
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n")
}

/// One line as kept: invisible characters gone, web addresses gone, spaces collapsed.
fn tidy_line(line: &str) -> String {
    let visible: String = line
        .chars()
        .filter(|c| !invisible(*c))
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .collect();
    visible
        .split(' ')
        .filter(|word| !word.is_empty() && !is_web_address(word))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Characters a mail pads with to hide its preview, or that only steer the direction of text.
fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{200b}'..='\u{200f}' | '\u{00ad}' | '\u{034f}' | '\u{2060}'..='\u{2064}' | '\u{feff}' | '\u{202a}'..='\u{202e}'
    )
}

/// Whether a web address, which neither code nor the model needs.
fn is_web_address(word: &str) -> bool {
    let word = word.trim_matches(['<', '>', '(', ')', '[', ']', '"', '\'']);
    word.starts_with("http://") || word.starts_with("https://") || word.starts_with("www.")
}
