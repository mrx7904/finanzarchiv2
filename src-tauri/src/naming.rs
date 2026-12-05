//! Names by template: a filed document is named by the template of its kind, filled by
//! code from its values. A name the owner typed is kept. The file on disk keeps its hash name.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};

use crate::checks::{self, Seen};
use crate::kinds::Kind;
use crate::money::Cents;

/// The placeholders a template may use, with what they mean, for the owner.
pub const PLACEHOLDERS: &[(&str, &str)] = &[
    ("datum", "Datum des Dokuments, Jahr zuerst"),
    ("monat", "Monat einer Abrechnung, Jahr zuerst"),
    ("absender", "Absender oder Arbeitgeber ohne Rechtsform"),
    (
        "thema",
        "Erster Posten einer Rechnung, sonst Art des Dokuments mit seiner Nummer",
    ),
    ("nummer", "Rechnungsnummer"),
    ("betrag", "Bruttobetrag oder Netto"),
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
        .find(|used| !PLACEHOLDERS.iter().any(|(name, _)| name == *used))
    {
        let possible: Vec<String> = PLACEHOLDERS
            .iter()
            .map(|(name, _)| format!("{{{name}}}"))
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

/// The longest name, in characters.
const LONGEST_NAME: usize = 120;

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
        .take(LONGEST_NAME)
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
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn filled(pairs: &[(&'static str, &str)]) -> BTreeMap<&'static str, String> {
        pairs
            .iter()
            .map(|(key, value)| (*key, (*value).to_owned()))
            .collect()
    }

    #[test]
    fn an_invoice_is_named_date_first_without_the_legal_form() {
        let name = render(
            "{datum}_{absender}_{thema}",
            &filled(&[
                ("datum", "2026-11-20"),
                ("absender", &without_legal_form("Beispiel Stadtwerke GmbH")),
                ("thema", "Rechnung R-2026/0042"),
            ]),
        );
        assert_eq!(
            name.as_deref(),
            Some("2026-11-20_Beispiel Stadtwerke_Rechnung R-2026 0042")
        );
    }

    fn chosen(pairs: &[(&str, &str)]) -> BTreeMap<String, Seen> {
        pairs
            .iter()
            .map(|(field, value)| {
                (
                    (*field).to_owned(),
                    Seen {
                        family: "code",
                        printed: (*value).to_owned(),
                        value: (*value).to_owned(),
                        on_a_line: true,
                    },
                )
            })
            .collect()
    }

    #[test]
    fn a_marketplace_invoice_is_named_by_its_seller_and_its_item() {
        let template = default_template(Kind::Invoice).unwrap();
        for (sender, named) in [
            ("Beispiel Händler GmbH", "Beispiel Händler"),
            ("Beispiel Marktplatz S.à r.l.", "Beispiel Marktplatz"),
        ] {
            let name = render(
                template,
                &filling(
                    Kind::Invoice,
                    &chosen(&[
                        ("invoice_date", "2026-11-10"),
                        ("sender", sender),
                        ("invoice_number", "DE6ABCDEFGH"),
                        ("item", "Beispiel Grafikkarte 16 GB"),
                    ]),
                ),
            );
            assert_eq!(
                name,
                Some(format!("2026-11-10_{named}_Beispiel Grafikkarte 16 GB"))
            );
        }
        let one_word = render(
            template,
            &filling(Kind::Invoice, &chosen(&[("item", "Grafikkarte")])),
        );
        assert_eq!(
            one_word.as_deref(),
            Some("Grafikkarte"),
            "an item of one word is a value"
        );
        let without_item = render(
            template,
            &filling(
                Kind::Invoice,
                &chosen(&[
                    ("invoice_date", "2026-11-20"),
                    ("sender", "Beispiel Stadtwerke GmbH"),
                    ("invoice_number", "R-1"),
                ]),
            ),
        );
        assert_eq!(
            without_item.as_deref(),
            Some("2026-11-20_Beispiel Stadtwerke_Rechnung R-1"),
            "an invoice without a table keeps the kind with its number"
        );
    }

    #[test]
    fn a_sender_stored_with_its_contact_data_or_its_branch_is_named_clean() {
        let template = default_template(Kind::Invoice).unwrap();
        let named = |family: &'static str, sender: &str| {
            let mut chosen = chosen(&[("invoice_date", "2026-11-10"), ("item", "Zahnreinigung")]);
            chosen.insert(
                "sender".into(),
                Seen {
                    family,
                    printed: sender.to_owned(),
                    value: sender.to_owned(),
                    on_a_line: true,
                },
            );
            render(template, &filling(Kind::Invoice, &chosen))
        };
        assert_eq!(
            named(
                "model",
                "Beispiel Dental AG  T +49 40 000000-000  service@example.com"
            )
            .as_deref(),
            Some("2026-11-10_Beispiel Dental_Zahnreinigung")
        );
        assert_eq!(
            named(
                "code",
                "Beispiel Marktplatz EU S.à r.l., Niederlassung Deutschland"
            )
            .as_deref(),
            Some("2026-11-10_Beispiel Marktplatz EU_Zahnreinigung"),
            "a branch after the legal form goes"
        );
        assert_eq!(
            named("owner", "Praxis Beispiel · Musterstadt").as_deref(),
            Some("2026-11-10_Praxis Beispiel · Musterstadt_Zahnreinigung"),
            "the owner's sender stays as typed"
        );
    }

    #[test]
    fn legal_forms_go_and_the_name_stays() {
        assert_eq!(without_legal_form("Muster Bau GmbH & Co. KG"), "Muster Bau");
        assert_eq!(without_legal_form("Beispielverein e.V."), "Beispielverein");
        assert_eq!(without_legal_form("Kirchengemeinde"), "Kirchengemeinde");
        assert_eq!(without_legal_form("Beispielverein e. V."), "Beispielverein");
        assert_eq!(without_legal_form("Muster AG,"), "Muster");
        assert_eq!(without_legal_form("Agentur Muster"), "Agentur Muster");
        assert_eq!(
            without_legal_form("GmbH"),
            "GmbH",
            "nothing left keeps the name"
        );
    }

    #[test]
    fn a_missing_value_leaves_its_part_out_and_no_value_gives_no_name() {
        let name = render(
            "{datum}_{absender}_{thema}",
            &filled(&[("absender", "Muster Shop"), ("thema", "Rechnung")]),
        );
        assert_eq!(name.as_deref(), Some("Muster Shop_Rechnung"));
        assert_eq!(render("{datum}_{absender}_Kontoauszug", &filled(&[])), None);
        assert_eq!(
            render(
                "{datum}_{absender}_{thema}",
                &filled(&[("thema", "Rechnung")])
            ),
            None
        );
    }

    #[test]
    fn a_template_with_an_unknown_placeholder_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let conn = Connection::open(dir.path().join("t.db")).unwrap();
        conn.execute_batch(include_str!("../migrations/0001_settings.sql"))
            .unwrap();
        let error = set_template(&conn, Kind::Invoice, "{datum}_{firma}").unwrap_err();
        assert!(
            error.to_string().contains("„{firma}“ ist kein Platzhalter"),
            "{error}"
        );
        assert_eq!(
            set_template(&conn, Kind::Invoice, "Rechnung"),
            Err(TemplateError::Empty)
        );
        set_template(&conn, Kind::Invoice, "{absender}_{datum}").unwrap();
        assert_eq!(
            template(&conn, Kind::Invoice).unwrap().as_deref(),
            Some("{absender}_{datum}")
        );
        set_template(&conn, Kind::Invoice, "").unwrap();
        assert_eq!(
            template(&conn, Kind::Invoice).unwrap().as_deref(),
            default_template(Kind::Invoice)
        );
    }

    proptest! {
        #[test]
        fn a_name_never_holds_a_separator_of_a_path(sender in "\\PC{0,40}", number in "\\PC{0,20}") {
            let name = render("{datum}_{absender}_{thema}", &filled(&[("datum", "2026-01-02"), ("absender", &sender), ("thema", &format!("Rechnung {number}"))]));
            if let Some(name) = name {
                prop_assert!(!name.contains('/') && !name.contains('\\'), "{}", name);
                prop_assert!(!name.chars().any(|c| c.is_control() || ":*?\"<>|".contains(c)), "{}", name);
                prop_assert!(!name.ends_with('.') && !name.ends_with(' '));
            }
        }
    }

    #[test]
    fn a_paper_is_named_by_its_date_sender_and_title() {
        for kind in [Kind::Payroll, Kind::Delivery, Kind::Notice, Kind::Contract] {
            let template = default_template(kind).unwrap();
            assert_eq!(
                render(
                    template,
                    &filling(
                        kind,
                        &chosen(&[
                            ("date", "2025-01-24"),
                            ("sender", "Beispielwerk GmbH"),
                            ("title", "SV-Meldung"),
                        ])
                    )
                )
                .as_deref(),
                Some("2025-01-24_Beispielwerk_SV-Meldung")
            );
        }
        assert_eq!(NAMED_KINDS.len(), 8);
    }

    #[test]
    fn a_trademarks_sign_is_no_part_of_a_name() {
        assert_eq!(
            safe_for_a_file("BEISPIEL KING®_Rechnung"),
            "BEISPIEL KING _Rechnung"
        );
        assert_eq!(
            render(
                "{datum}_{absender}_{thema}",
                &filling(
                    Kind::Invoice,
                    &chosen(&[("invoice_date", "2026-10-30"), ("sender", "BEISPIEL KING®")])
                )
            )
            .as_deref(),
            Some("2026-10-30_BEISPIEL KING_Rechnung")
        );
    }
}
