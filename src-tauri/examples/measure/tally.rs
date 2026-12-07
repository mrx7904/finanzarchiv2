//! What every measurement shares: the tallies, the documents of a corpus with their truth, the report and its file.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use finanzarchiv2_lib::pages;
use finanzarchiv2_lib::pdf::Pdfium;
use finanzarchiv2_lib::readers::{self, Normalized};
use serde_json::{Value, json};

#[derive(Default)]
pub struct Tally {
    pub right: u32,
    pub total: u32,
}

pub type Tallies = BTreeMap<String, Tally>;

/// One more counted under `key`, and one more right when `right`.
pub fn count(tallies: &mut Tallies, key: impl Into<String>, right: bool) {
    let tally = tallies.entry(key.into()).or_default();
    tally.total += 1;
    tally.right += u32::from(right);
}

/// Each field of the truth counted under `{prefix}.{field}`, right when a value found for it equals the truth as
/// printed.
pub fn count_fields(tallies: &mut Tallies, prefix: &str, truth: &Value, found: &[readers::Value]) {
    let Some(fields) = truth["fields"].as_object() else {
        return;
    };
    for (field, expected) in fields {
        let Some(expected) = expected.as_str() else {
            continue;
        };
        count(
            tallies,
            format!("{prefix}.{field}"),
            found
                .iter()
                .any(|value| value.field == *field && as_truth(value) == fold(expected)),
        );
    }
}

/// Whitespace folded, so a value broken over two runs still counts.
pub fn fold(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a reader found for a field, in the form the truth file prints it.
pub fn as_truth(value: &readers::Value) -> String {
    match &value.value {
        Normalized::Percent(rate) => rate.to_string(),
        _ => fold(&value.printed),
    }
}

pub fn lines_of(pdfium: &Pdfium, pdf: &Path) -> Vec<String> {
    fs::read(pdf)
        .ok()
        .and_then(|bytes| pages::read(pdfium, &bytes).ok())
        .map(|read| {
            read.iter()
                .flat_map(|page| page.lines.iter().map(|line| line.text.clone()))
                .collect()
        })
        .unwrap_or_default()
}

pub fn text_of(pdfium: &Pdfium, pdf: &Path) -> String {
    fold(&lines_of(pdfium, pdf).join("\n"))
}

pub fn reader_lines(pdfium: &Pdfium, pdf: &Path) -> Vec<readers::Line> {
    fs::read(pdf)
        .ok()
        .and_then(|bytes| pages::read(pdfium, &bytes).ok())
        .map(|read| {
            read.iter()
                .flat_map(|page| page.lines.iter().map(|line| line_of(page.number, line)))
                .collect()
        })
        .unwrap_or_default()
}

pub fn line_of(page: u32, line: &pages::Line) -> readers::Line {
    readers::Line {
        page,
        text: line.text.clone(),
        left: f64::from(line.left),
        bottom: f64::from(line.bottom),
        right: f64::from(line.right),
        top: f64::from(line.top),
    }
}

/// Whether `path` is a PDF by its extension, in any case: `.pdf` and `.PDF` alike.
pub fn is_pdf(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
}

/// The PDF beside a truth file, its extension in any case. Where none is there, the name it would have.
fn pdf_beside(truth: &Path) -> PathBuf {
    let stem = truth.file_stem();
    truth
        .parent()
        .and_then(|dir| fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.file_stem() == stem && is_pdf(path))
        .unwrap_or_else(|| truth.with_extension("pdf"))
}

/// Every truth file below `dir` with its PDF, in the order of their paths.
pub fn documents(dir: &Path) -> Vec<(PathBuf, Value)> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return found;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            found.extend(documents(&path));
        } else if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            let truth = fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
            if let Some(truth) = truth {
                found.push((pdf_beside(&path), truth));
            }
        }
    }
    found
}

/// Prints the tallies under `name` and gives them back as the result of a measurement.
pub fn report(name: &str, tallies: &Tallies) -> Value {
    println!("{name}");
    let mut fields = serde_json::Map::new();
    for (field, tally) in tallies {
        println!("  {field:<45} {:>4} von {:>4}", tally.right, tally.total);
        fields.insert(
            field.clone(),
            json!({ "right": tally.right, "total": tally.total }),
        );
    }
    json!({ "corpus": name, "fields": fields })
}

pub fn write(path: &Path, result: &Value) {
    if let Some(dir) = path.parent() {
        // A folder that cannot be made fails the write below, which says so.
        let _ = fs::create_dir_all(dir);
    }
    let text = serde_json::to_string_pretty(result).unwrap_or_default();
    if fs::write(path, format!("{text}\n")).is_err() {
        eprintln!("{} konnte nicht geschrieben werden", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pdf_written_in_capitals_is_found_beside_its_truth() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("rechnung.json"), "{}").unwrap();
        fs::write(dir.path().join("rechnung.PDF"), "").unwrap();
        let found: Vec<PathBuf> = documents(dir.path())
            .into_iter()
            .map(|(pdf, _)| pdf)
            .collect();
        assert_eq!(found, vec![dir.path().join("rechnung.PDF")]);
    }

    #[test]
    fn a_pdf_is_told_by_its_extension_in_any_case() {
        assert!(
            is_pdf(Path::new("a.pdf")) && is_pdf(Path::new("a.PDF")) && is_pdf(Path::new("a.Pdf"))
        );
        assert!(!is_pdf(Path::new("a.json")) && !is_pdf(Path::new("pdf")));
    }
}
