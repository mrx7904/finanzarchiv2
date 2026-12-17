//! Names by template: a filed document is named by the template of its kind, filled by
//! code from its values. A name the owner typed is kept. The file on disk keeps its hash name.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};

use crate::checks::{self, Seen};
use crate::kinds::Kind;
use crate::money::Cents;

/// A placeholder a template may use.
pub struct Placeholder {
    pub name: &'static str,
    /// What it means, for the owner.
    pub meaning: &'static str,
}

pub const PLACEHOLDERS: &[Placeholder] = &[
    Placeholder {
        name: "datum",
        meaning: "Datum des Dokuments, Jahr zuerst",
    },
    Placeholder {
        name: "monat",
        meaning: "Monat einer Abrechnung, Jahr zuerst",
    },
    Placeholder {
        name: "absender",
        meaning: "Absender oder Arbeitgeber ohne Rechtsform",
    },
    Placeholder {
        name: "thema",
        meaning: "Erster Posten einer Rechnung, sonst Art des Dokuments mit seiner Nummer",
    },
    Placeholder {
        name: "nummer",
        meaning: "Rechnungsnummer",
    },
    Placeholder {
        name: "betrag",
        meaning: "Bruttobetrag oder Netto",
    },
];

/// The default template of a kind, date first (knowledge/decision-names.md). `None`: the kind keeps
/// the name of its file.
pub fn default_template(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Invoice
        | Kind::Receipt
        | Kind::Payroll
        | Kind::Delivery
        | Kind::Notice
        | Kind::Contract => Some("{datum}_{absender}_{thema}"),
        Kind::Payslip => Some("{monat}_{absender}_Gehaltsabrechnung"),
        Kind::Statement => Some("{datum}_{absender}_Kontoauszug"),
        Kind::Other | Kind::Unknown => None,
    }
}

/// The kinds that have a template, in the order the owner sees them.
pub const NAMED_KINDS: [Kind; 8] = [
    Kind::Invoice,
    Kind::Receipt,
    Kind::Payslip,
    Kind::Statement,
    Kind::Payroll,
    Kind::Delivery,
    Kind::Notice,
    Kind::Contract,
];

/// The template of a kind: the owner's, else the default.
pub fn template(conn: &Connection, kind: Kind) -> rusqlite::Result<Option<String>> {
    let own: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [template_key(kind)],
            |row| row.get(0),
        )
        .optional()?;
    Ok(own
        .filter(|own| !own.trim().is_empty())
        .or_else(|| default_template(kind).map(str::to_owned)))
}

fn template_key(kind: Kind) -> String {
    format!("name.template.{}", kind.code())
}

/// Why a template was not taken. German, for the owner.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TemplateError {
    #[error("„{{{placeholder}}}“ ist kein Platzhalter. Möglich sind {possible}.")]
    Unknown {
        placeholder: String,
        possible: String,
    },
    #[error("Die Vorlage braucht mindestens einen Platzhalter.")]
    Empty,
    /// The archive refused to keep it. Why it did is dropped: the owner needs the sentence, not the cause.
    #[error("Die Vorlage ließ sich nicht sichern.")]
    Database,
}

/// Stores the owner's template of a kind, an empty one restores the default.
/// Stores the owner's template of a kind (empty restores the default) and names the filed documents of that kind
/// again, those the owner named excepted.
pub fn apply_template(conn: &Connection, kind: Kind, text: &str) -> Result<(), TemplateError> {
    set_template(conn, kind, text)?;
    let named = filed_by_template(conn, kind).map_err(|_| TemplateError::Database)?;
    for document in named {
        name_document(conn, document).map_err(|_| TemplateError::Database)?;
    }
    Ok(())
}

pub fn set_template(conn: &Connection, kind: Kind, text: &str) -> Result<(), TemplateError> {
    let text = text.trim();
    if text.is_empty() {
        conn.execute("DELETE FROM settings WHERE key = ?1", [template_key(kind)])
            .map_err(|_| TemplateError::Database)?;
        return Ok(());
    }
    let used = placeholders_in(text);
    if used.is_empty() {
        return Err(TemplateError::Empty);
    }
    if let Some(unknown) = used
        .iter()
        .find(|used| !PLACEHOLDERS.iter().any(|known| known.name == *used))
    {
        let possible: Vec<String> = PLACEHOLDERS
            .iter()
            .map(|known| format!("{{{}}}", known.name))
            .collect();
        return Err(TemplateError::Unknown {
            placeholder: unknown.clone(),
            possible: possible.join(", "),
        });
    }
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![template_key(kind), text],
    )
    .map_err(|_| TemplateError::Database)?;
    Ok(())
}

fn placeholders_in(template: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        let Some(end) = rest[start..].find('}') else {
            break;
        };
        found.push(rest[start + 1..start + end].to_owned());
        rest = &rest[start + end + 1..];
    }
    found
}

/// Legal forms left out of a sender, the longer first so "GmbH & Co. KG" goes as one.
const LEGAL_FORMS: &[&str] = &[
    "gmbh & co. kgaa",
    "s.à r.l.",
    "s.a r.l.",
    "s.à.r.l.",
    "s.a.r.l.",
    "sarl",
    "gmbh & co. kg",
    "ug (haftungsbeschränkt)",
    "gmbh",
    "mbh",
    "kgaa",
    "ag",
    "kg",
    "ohg",
    "eg",
    "gbr",
    "e.v.",
    "e. v.",
    "e.k.",
    "e. k.",
    "se",
    "ug",
    "ltd.",
    "ltd",
    "inc.",
    "inc",
    "llc",
];

/// "GmbH & Co. KG" as it is written otherwise: "GmbH & Co KG", "GmbH & Co.KG", "GmbH + Co. KG", "GmbH u. Co. KG".
static CO_KG: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    crate::fixed::pattern(r"(?i)\bgmbh\s*(?:&|\+|u\.|und)\s*co\.?\s*kg\b")
});

/// The sender without its legal form at the end: "Beispiel Stadtwerke GmbH" gives "Beispiel Stadtwerke".
pub fn without_legal_form(sender: &str) -> String {
    let written = CO_KG.replace_all(sender, "GmbH & Co. KG");
    let mut name = without_comma_at_the_end(&written).to_owned();
    loop {
        let lower = name.to_lowercase();
        let Some(form) = LEGAL_FORMS.iter().find(|form| {
            lower.ends_with(*form)
                && lower[..lower.len() - form.len()]
                    .chars()
                    .next_back()
                    .is_some_and(|before| before == ' ' || before == ',')
        }) else {
            break;
        };
        let cut = name.len() - form.len();
        name = without_comma_at_the_end(&name[..cut]).to_owned();
    }
    if name.is_empty() {
        sender.trim().to_owned()
    } else {
        name
    }
}

fn without_comma_at_the_end(text: &str) -> &str {
    text.trim().trim_end_matches(',').trim()
}

const LONGEST_NAME_CHARS: usize = 120;

/// Removes what a file system of Windows, macOS or Linux refuses in a name, and folds spaces.
pub fn safe_for_a_file(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            // A trademark's sign is no part of a name.
            '®' | '™' | '©' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let folded = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = folded.trim_matches([' ', '.']);
    trimmed
        .chars()
        .take(LONGEST_NAME_CHARS)
        .collect::<String>()
        .trim_end_matches([' ', '.'])
        .to_owned()
}

/// The sender or the employer that counts, cleaned as a reader cleans it: a value an older
/// reader or model stored follows too. The owner's name stays as typed.
pub fn sender_of(chosen: &BTreeMap<String, Seen>) -> Option<String> {
    let seen = chosen.get("sender").or_else(|| chosen.get("employer"))?;
    Some(if seen.family == "owner" {
        seen.value.clone()
    } else {
        crate::readers::name::clean(&seen.value)
    })
}

/// The name a template gives. A placeholder without a value is left out with its separator. A name
/// with no value of the document in it is no name: `None`, the file keeps its name.
pub fn render(template: &str, filled: &BTreeMap<&str, String>) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut any_value = false;
    for part in template.split('_') {
        let mut text = part.to_owned();
        for name in placeholders_in(part) {
            let value = filled
                .get(name.as_str())
                .map(|value| safe_for_a_file(value))
                .unwrap_or_default();
            // "thema" alone is the kind's word, no value of the document.
            any_value |= !value.is_empty()
                && (name != "thema" || !Kind::ALL.iter().any(|kind| kind.word() == value));
            text = text.replace(&format!("{{{name}}}"), &value);
        }
        let text = safe_for_a_file(&text);
        if !text.is_empty() {
            parts.push(text);
        }
    }
    (any_value && !parts.is_empty()).then(|| parts.join("_"))
}

/// The filed documents of a kind the owner did not name, which a new template of the kind names again.
pub fn filed_by_template(conn: &Connection, kind: Kind) -> rusqlite::Result<Vec<i64>> {
    conn.prepare(
        "SELECT id FROM documents WHERE kind = ?1 AND state = 'filed' AND name_by_owner = 0",
    )?
    .query_map([kind.code()], |row| row.get(0))?
    .collect()
}

/// Names a document by the template of its kind, unless the owner named it. Returns the name.
pub fn name_document(conn: &Connection, document: i64) -> rusqlite::Result<Option<String>> {
    let (kind, by_owner): (String, bool) = conn.query_row(
        "SELECT kind, name_by_owner FROM documents WHERE id = ?1",
        [document],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if by_owner {
        return Ok(None);
    }
    let kind = Kind::from_code(&kind);
    let Some(text) = template(conn, kind)? else {
        return Ok(None);
    };
    let name = render(
        &text,
        &filling(kind, &checks::chosen(&checks::values(conn, document)?)),
    );
    conn.execute(
        "UPDATE documents SET name = ?2 WHERE id = ?1",
        params![document, name],
    )?;
    Ok(name)
}

/// The values of the placeholders, from the values that count for each field.
fn filling(kind: Kind, chosen: &BTreeMap<String, Seen>) -> BTreeMap<&'static str, String> {
    let get = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
    let mut filled = BTreeMap::new();
    if let Some(date) = get("invoice_date")
        .or_else(|| get("date"))
        .or_else(|| get("period_to"))
        .or_else(|| get("period").map(|month| format!("{month}-01")))
    {
        filled.insert("datum", date);
    }
    if let Some(month) = get("period") {
        filled.insert("monat", month);
    }
    if let Some(sender) = sender_of(chosen) {
        filled.insert("absender", without_legal_form(&sender));
    }
    let number = get("invoice_number");
    // What was bought tells an invoice apart better than its number, what a paper is tells
    // it apart.
    let thema = get("item")
        .or_else(|| get("title"))
        .unwrap_or_else(|| match &number {
            Some(number) => format!("{} {number}", kind.word()),
            None => kind.word().to_owned(),
        });
    filled.insert("thema", thema);
    if let Some(number) = number {
        filled.insert("nummer", number);
    }
    // An amount that is no number of cents leaves its placeholder empty.
    if let Some(cents) = get("gross")
        .or_else(|| get("netto"))
        .and_then(|value| value.parse::<i64>().ok())
    {
        filled.insert("betrag", Cents::new(cents).to_string());
    }
    filled
}

/// The owner's name of a document, kept from now on. An empty name gives the document back to its
/// template.
pub fn rename(conn: &Connection, document: i64, name: &str) -> rusqlite::Result<Option<String>> {
    let name = safe_for_a_file(name);
    if name.is_empty() {
        conn.execute(
            "UPDATE documents SET name_by_owner = 0 WHERE id = ?1",
            [document],
        )?;
        let state: String = conn.query_row(
            "SELECT state FROM documents WHERE id = ?1",
            [document],
            |row| row.get(0),
        )?;
        if state == "filed" {
            return name_document(conn, document);
        }
        conn.execute("UPDATE documents SET name = NULL WHERE id = ?1", [document])?;
        return Ok(None);
    }
    conn.execute(
        "UPDATE documents SET name = ?2, name_by_owner = 1 WHERE id = ?1",
        params![document, name],
    )?;
    Ok(Some(name))
}

#[cfg(test)]
mod tests;
