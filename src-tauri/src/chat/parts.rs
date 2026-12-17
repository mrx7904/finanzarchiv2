//! An answer in parts: text, a list or a table with named columns. The model writes them as Markdown, since a
//! schema beside tools leaves the tools unused (knowledge/decision-chat.md, "What Ollama was found to do"), and code
//! reads them back. What the model writes besides, bold letters and headings, is dropped.

/// One part of an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Text(String),
    List(Vec<String>),
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
}

/// A line of the text the model wrote, by what it begins with.
enum Line<'a> {
    Blank,
    Row(Vec<String>),
    /// The line under the head of a table, "|---|---|".
    Rule,
    Item(&'a str),
    Words(&'a str),
}

/// The parts of a text. A text without a list or a table is one part, or one per paragraph.
pub fn of(text: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut paragraph: Vec<&str> = Vec::new();
    let mut items: Vec<String> = Vec::new();
    let mut rows: Vec<Vec<String>> = Vec::new();
    for line in text.lines() {
        let line = line_of(line);
        if !matches!(line, Line::Words(_)) {
            close_paragraph(&mut parts, &mut paragraph);
        }
        if !matches!(line, Line::Item(_) | Line::Blank) {
            close_list(&mut parts, &mut items);
        }
        if !matches!(line, Line::Row(_) | Line::Rule) {
            close_table(&mut parts, &mut rows);
        }
        match line {
            Line::Blank | Line::Rule => {}
            Line::Row(cells) => rows.push(cells),
            Line::Item(item) => items.push(clean(item)),
            Line::Words(words) => paragraph.push(words),
        }
    }
    close_paragraph(&mut parts, &mut paragraph);
    close_list(&mut parts, &mut items);
    close_table(&mut parts, &mut rows);
    parts
}

/// The parts written back as the text an answer keeps, each part apart by an empty line.
pub fn written(parts: &[Part]) -> String {
    parts
        .iter()
        .map(|part| match part {
            Part::Text(text) => text.clone(),
            Part::List(items) => items
                .iter()
                .map(|item| format!("- {item}"))
                .collect::<Vec<_>>()
                .join("\n"),
            Part::Table { columns, rows } => {
                let mut lines = vec![
                    row_line(columns),
                    row_line(&vec!["---".to_owned(); columns.len()]),
                ];
                lines.extend(rows.iter().map(|row| row_line(row)));
                lines.join("\n")
            }
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The parts without each sentence, item and row `wrong` holds against. A part left empty goes.
pub fn without(parts: Vec<Part>, wrong: &dyn Fn(&str) -> bool) -> Vec<Part> {
    parts
        .into_iter()
        .filter_map(|part| match part {
            Part::Text(text) => {
                let kept: String = sentences(&text)
                    .into_iter()
                    .filter(|sentence| !wrong(sentence))
                    .collect();
                let kept = kept.trim();
                (!kept.is_empty()).then(|| Part::Text(kept.to_owned()))
            }
            Part::List(items) => {
                let kept: Vec<String> = items.into_iter().filter(|item| !wrong(item)).collect();
                (!kept.is_empty()).then_some(Part::List(kept))
            }
            Part::Table { columns, rows } => {
                let kept: Vec<Vec<String>> = rows
                    .into_iter()
                    .filter(|row| !wrong(&row.join(" ")))
                    .collect();
                (!kept.is_empty()).then_some(Part::Table {
                    columns,
                    rows: kept,
                })
            }
        })
        .collect()
}

/// The sentences of a text with the space after each, so they join back as they stood. A sentence ends at a point,
/// a question or an exclamation mark followed by a space or the end, never at the point inside "2.594,40 €".
pub fn sentences(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, letter)) = chars.next() {
        let ends = matches!(letter, '.' | '!' | '?')
            && chars.peek().is_none_or(|(_, next)| next.is_whitespace());
        if !ends {
            continue;
        }
        let mut end = at + letter.len_utf8();
        while let Some((next_at, next)) = chars.peek().copied() {
            if !next.is_whitespace() {
                break;
            }
            end = next_at + next.len_utf8();
            chars.next();
        }
        found.push(&text[start..end]);
        start = end;
    }
    if start < text.len() {
        found.push(&text[start..]);
    }
    found
}

fn line_of(line: &str) -> Line<'_> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Line::Blank;
    }
    if let Some(inner) = trimmed.strip_prefix('|') {
        let inner = inner.strip_suffix('|').unwrap_or(inner);
        if inner.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) {
            return Line::Rule;
        }
        return Line::Row(inner.split('|').map(clean).collect());
    }
    for mark in ["- ", "* ", "• ", "+ "] {
        if let Some(item) = trimmed.strip_prefix(mark) {
            return Line::Item(item);
        }
    }
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    if digits > 0
        && let Some(item) = trimmed[digits..]
            .strip_prefix(". ")
            .or_else(|| trimmed[digits..].strip_prefix(") "))
    {
        return Line::Item(item);
    }
    Line::Words(trimmed.trim_start_matches('#').trim_start())
}

/// The words without the marks of bold letters.
fn clean(text: &str) -> String {
    text.replace("**", "").replace("__", "").trim().to_owned()
}

fn close_paragraph(parts: &mut Vec<Part>, paragraph: &mut Vec<&str>) {
    if !paragraph.is_empty() {
        parts.push(Part::Text(clean(&paragraph.join("\n"))));
        paragraph.clear();
    }
}

fn close_list(parts: &mut Vec<Part>, items: &mut Vec<String>) {
    if !items.is_empty() {
        parts.push(Part::List(std::mem::take(items)));
    }
}

/// A table of a head and its rows, each row as wide as the head. A head alone is a line of text.
fn close_table(parts: &mut Vec<Part>, rows: &mut Vec<Vec<String>>) {
    if rows.is_empty() {
        return;
    }
    let mut taken = std::mem::take(rows).into_iter();
    let columns = taken.next().unwrap_or_default();
    let rows: Vec<Vec<String>> = taken
        .map(|mut row| {
            row.resize(columns.len(), String::new());
            row
        })
        .collect();
    if rows.is_empty() {
        parts.push(Part::Text(columns.join(" ")));
    } else {
        parts.push(Part::Table { columns, rows });
    }
}

fn row_line(cells: &[String]) -> String {
    format!("| {} |", cells.join(" | "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_text_is_one_part_and_reads_back_as_it_was() {
        let text = "Im Mai 2026 gingen 1.231,93 € weg.";
        assert_eq!(of(text), [Part::Text(text.into())]);
        assert_eq!(written(&of(text)), text);
    }

    #[test]
    fn a_list_and_a_table_are_read_as_parts_and_written_back() {
        let text = "Die Monate:\n\n1. Mai\n2) Juni\n\n| Monat | Betrag |\n|:--|--:|\n| Mai | 1,00 € |\n| Juni |";
        let parts = of(text);
        assert_eq!(
            parts,
            [
                Part::Text("Die Monate:".into()),
                Part::List(vec!["Mai".into(), "Juni".into()]),
                Part::Table {
                    columns: vec!["Monat".into(), "Betrag".into()],
                    rows: vec![
                        vec!["Mai".into(), "1,00 €".into()],
                        vec!["Juni".into(), String::new()],
                    ],
                },
            ]
        );
        assert_eq!(of(&written(&parts)), parts);
    }

    #[test]
    fn only_the_sentences_items_and_rows_held_wrong_go() {
        let parts = of("Gut. Falsch 9,99 €. Auch gut.\n\n- gut\n- falsch 9,99 €");
        let kept = without(parts, &|said| said.contains("9,99"));
        assert_eq!(
            kept,
            [
                Part::Text("Gut. Auch gut.".into()),
                Part::List(vec!["gut".into()])
            ]
        );
    }

    #[test]
    fn a_sentence_does_not_end_at_the_point_inside_an_amount() {
        assert_eq!(
            sentences("Es waren 2.594,40 €. Danke."),
            ["Es waren 2.594,40 €. ", "Danke."]
        );
    }
}
