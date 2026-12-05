//! The name of a sender, an employer or a bank as a person would write it. A head line of a
//! letter carries more than the name: the phone and the mail beside it, the address, the page, a
//! personnel number before it, and a text layer may space its letters apart. The rules are general,
//! never by brand (knowledge/decision-names.md).

use std::sync::LazyLock;

use regex::Regex;

/// Where a name ends at the latest: contact data, a separator, a page, a postcode, a street with a
/// number or a branch.
static END_OF_NAME: LazyLock<Regex> = LazyLock::new(|| {
    crate::fixed::pattern(concat!(
        r"(?i)",
        r"\s(?:t|tel|telefon|fon|fax|phone|mobil)\.?:?\s*[+(]?\d",
        r"|\+\s?\d{2}",
        r"|[\w.+-]+@[\w-]+\.\w",
        // A handle beside a name: "Beispiel PBC @beispiel", "(@beispiel)".
        r"|\s\(?@\w",
        r"|\bwww\.",
        r"|\bhttps?:",
        r"|\s[·|•]\s",
        r"|\bseite\s+\d",
        r"|\b(?:d-)?\d{5}\b",
        r"|(?:^|\s)[\p{L}.\-]*(?:straße|strasse|str\.|weg|allee|platz|gasse|damm|ring|ufer|chaussee)\s*\d",
        r"|,?\s(?:zweig)?niederlassung\b",
    ))
});

/// A legal form, the longer first so "GmbH & Co. KG" is kept as one. The short forms count only in
/// their own case, so a word "Ag" or "se" is none.
static LEGAL_FORM: LazyLock<Regex> = LazyLock::new(|| {
    crate::fixed::pattern(concat!(
        r"(?:^|\s)(",
        r"(?i:(?:gmbh|ag|se) & co\.? (?:kgaa|kg|ohg))",
        r"|UG \(haftungsbeschränkt\)",
        r"|(?i:s\.[àa] ?r\.l\.|s\.[àa]\.r\.l\.|sarl)",
        r"|(?i:ggmbh|gmbh|mbh|kgaa|ohg|gbr|llc|ltd\.?|inc\.?)",
        r"|(?i:e\. ?v\.|e\. ?k\.)",
        r"|B\.V\.|AG|SE|KG|eG|EG|UG",
        r")(?:$|[\s,;)])",
    ))
});

/// The least letters of a name.
const NAME_LETTERS: usize = 2;
/// The least letters of a word that can name a firm in an address of the web.
const FIRM_WORD_LETTERS: usize = 3;
/// A fragment of letters spaced apart has at most this many letters.
const FRAGMENT_LETTERS: usize = 3;
/// A line was spaced apart when it holds at least this many single letters and words going on in lower case.
const SPACED_SIGNS: usize = 2;
/// Capitals of their own stand before a word from this many capitals in a row on.
const CAPITALS_BEFORE_A_WORD: usize = 3;
/// A number before a name has at least this many figures.
const NUMBER_FIGURES: usize = 4;
const POSTCODE_FIGURES: usize = 5;

/// The forms that may stand glued to the end of a name whose letters were spaced apart.
const GLUED_FORMS: &[&str] = &["GmbH", "KGaA", "OHG", "GbR", "AG", "SE", "KG", "eG", "UG"];

/// The name in a line as read: letters spaced apart joined again, a personnel or customer number
/// before it dropped, cut at its contact data, its address, a separator, a page or a branch, and
/// ended after its legal form. A result of fewer than two letters gives back the line as it was.
pub fn clean(text: &str) -> String {
    let before = text.trim();
    // The head of a mail is no part of a name: "Von: Beispiel <noreply@example.com>".
    let unlabelled = ["von:", "from:"]
        .iter()
        .find_map(|label| {
            before
                .get(..label.len())
                .filter(|start| start.eq_ignore_ascii_case(label))
                .map(|_| before[label.len()..].trim_start())
        })
        .unwrap_or(before);
    let joined = rejoined(unlabelled).unwrap_or_else(|| unlabelled.to_owned());
    let mut words: Vec<&str> = joined.split_whitespace().collect();
    // A number of five figures before a town is its postcode, before a firm a personnel number.
    while words.len() > 1
        && words.first().is_some_and(|word| {
            word.len() >= NUMBER_FIGURES
                && word.chars().all(|c| c.is_ascii_digit())
                && (word.len() != POSTCODE_FIGURES || has_legal_form(&words[1..].join(" ")))
        })
    {
        words.remove(0);
    }
    let mut name = words.join(" ");
    if let Some(found) = END_OF_NAME.find(&name) {
        name.truncate(found.start());
    }
    let end_of_form = legal_forms_of(&name).next().map(|form| form.end());
    if let Some(end) = end_of_form {
        name.truncate(end);
    }
    // A cut address leaves its bracket: "Beispiel <", "Beispiel Verein (".
    let name = name
        .trim_end_matches(|c: char| c.is_whitespace() || ",;:·|•-–/<([".contains(c))
        .trim();
    if letter_count(name) < NAME_LETTERS {
        before.to_owned()
    } else {
        name.to_owned()
    }
}

/// Whether a name carries its legal form, so its line is complete.
pub fn has_legal_form(name: &str) -> bool {
    legal_forms_of(name).next().is_some()
}

/// The legal forms in a text that stand after a name.
fn legal_forms_of(name: &str) -> impl Iterator<Item = regex::Match<'_>> {
    LEGAL_FORM
        .captures_iter(name)
        .filter_map(|found| found.get(1))
        .filter(move |form| letter_count(&name[..form.start()]) >= NAME_LETTERS)
}

/// Words a line starts with that address the reader, never the sender ("Herrn" above the owner's
/// address).
const SALUTATIONS: &[&str] = &["herrn", "herr", "frau", "an"];
/// The titles of a document, which stand at its top in place of a sender.
const TITLES: &[&str] = &[
    "rechnung",
    "quittung",
    "beleg",
    "ausgabenbeleg",
    "zahlungsbeleg",
    "gutschrift",
    "kassenbon",
    "auftragsbestätigung",
    "bestellbestätigung",
    "lieferschein",
    "bestätigung",
    "datum",
    "überweisungsinformationen",
    "überweisung",
];
/// Labels of a form whose value is the owner or a recipient, never the sender.
const LABELS: &[&str] = &[
    "kontoinhaber",
    "abgefragt von",
    "auftraggeber",
    "zahlungsempfänger",
    "empfänger",
    "mitarbeiter",
    "name",
    "kunde",
    "unser zeichen",
    "kontakt",
    // The same label in Spanish and English.
    "contactos",
    "contacto",
    "contact",
    "ihr zeichen",
    "auftragsart",
];

/// What a head line is when it names no sender.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoSender {
    /// A salutation that stands alone: the next line is the name of the recipient.
    LoneSalutation,
    Other,
}

/// `None` for a line that can name a sender.
pub(crate) fn no_sender(text: &str) -> Option<NoSender> {
    let lower = text.trim().to_lowercase();
    let first = lower
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_end_matches([':', ',', '.']);
    if SALUTATIONS.contains(&first) {
        return Some(if lower.split_whitespace().count() == 1 {
            NoSender::LoneSalutation
        } else {
            NoSender::Other
        });
    }
    let label = LABELS.iter().any(|label| {
        lower
            .strip_prefix(label)
            .is_some_and(|rest| rest.is_empty() || !rest.starts_with(char::is_alphanumeric))
    });
    // A request to the reader ("Bitte … angeben") is no name either.
    let request = lower.split_whitespace().any(|word| word == "bitte");
    (TITLES.contains(&first) || label || request || is_address(text)).then_some(NoSender::Other)
}

/// Services whose addresses name no firm: a customer's mail, a shop's mail at a service.
const MAIL_SERVICES: &[&str] = &[
    "gmail",
    "googlemail",
    "gmx",
    "web",
    "outlook",
    "hotmail",
    "live",
    "yahoo",
    "icloud",
    "me",
    "t-online",
    "posteo",
    "aol",
    "freenet",
    "mail",
    "protonmail",
    "proton",
];

/// A firm named only by its addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebFirm {
    /// The name of its host as a person reads it: "Ejemplo Coches" of `www.ejemplo-coches.es`.
    pub name: String,
    /// The index of the line of its web address.
    pub line: usize,
}

/// The firm the addresses of a document name. The host a
/// web address and a mail address share; else the one host of every web address, when the document
/// also has a mail of a firm, since a firm may write from the host of its group. A web address
/// without any mail is no firm: a link printed in a footer would be taken for it.
pub fn firm_of_web<'a>(texts: impl IntoIterator<Item = &'a str>) -> Option<WebFirm> {
    static WEB: LazyLock<Regex> = LazyLock::new(|| {
        crate::fixed::pattern(r"(?i)(?:\bwww\.|\bhttps?://)([a-z0-9][a-z0-9.\-]*\.[a-z]{2,})")
    });
    static MAIL: LazyLock<Regex> =
        LazyLock::new(|| crate::fixed::pattern(r"(?i)[\w.+\-]+@([a-z0-9][a-z0-9.\-]*\.[a-z]{2,})"));
    let texts: Vec<&str> = texts.into_iter().collect();
    let mailed: Vec<String> = texts
        .iter()
        .flat_map(|text| MAIL.captures_iter(text))
        .filter_map(|found| label_of(found.get(1)?.as_str()))
        .collect();
    let webs: Vec<(usize, String)> = texts
        .iter()
        .enumerate()
        .flat_map(|(at, text)| {
            WEB.captures_iter(text)
                .filter_map(|found| label_of(found.get(1)?.as_str()))
                .map(move |label| (at, label))
        })
        .collect();
    let shared = webs.iter().find(|(_, label)| mailed.contains(label));
    let sole = webs
        .first()
        .filter(|(_, first)| !mailed.is_empty() && webs.iter().all(|(_, label)| label == first));
    let (at, label) = shared.or(sole)?;
    let name = label
        .split('-')
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ");
    Some(WebFirm { name, line: *at })
}

/// Whether a name and the firm of an address are the same: a word of the name stands in the
/// address, or the address in the name ("Praxis Beispiel" and `praxis-beispiel.de`).
pub fn names_the_firm(name: &str, firm: &str) -> bool {
    let compact = |text: &str| -> String {
        text.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let firm = compact(firm);
    compact(name).contains(&firm)
        || name
            .split(|c: char| !c.is_alphanumeric())
            .map(compact)
            .any(|word| letter_count(&word) >= FIRM_WORD_LETTERS && firm.contains(&word))
}

/// A text layer that spaced the letters of a line apart ("M MS  E -Com merce  G mbH"): fragments of
/// one to three letters, single letters among them, words going on in lower case. Joined again, a
/// run of two or more spaces between words; a line without such runs is one word.
fn rejoined(text: &str) -> Option<String> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let single = tokens
        .iter()
        .filter(|token| token.chars().count() == 1 && letter_count(token) == 1)
        .count();
    let going_on = tokens
        .iter()
        .filter(|token| token.chars().next().is_some_and(char::is_lowercase))
        .count();
    let short = tokens
        .iter()
        .filter(|token| {
            letter_count(token) <= FRAGMENT_LETTERS
                && token
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '.')
        })
        .count();
    let mostly_fragments = short * 2 >= tokens.len();
    if single < SPACED_SIGNS || going_on < SPACED_SIGNS || !mostly_fragments {
        return None;
    }
    static WIDE: LazyLock<Regex> = LazyLock::new(|| crate::fixed::pattern(r"\s{2,}"));
    let words: Vec<String> = WIDE
        .split(text.trim())
        .map(|word| word.split_whitespace().collect::<String>())
        .filter(|word| !word.is_empty())
        .collect();
    if words.len() > 1 {
        return Some(words.join(" "));
    }
    let word = capitals_apart(&words.into_iter().next()?);
    Some(
        GLUED_FORMS
            .iter()
            .find(|form| word.ends_with(*form) && letter_count(&word) > form.len() + 1)
            .map_or_else(
                || word.clone(),
                |form| format!("{} {form}", &word[..word.len() - form.len()]),
            ),
    )
}

/// Capitals at the start of a word joined to a word of its own apart again: letters spaced
/// apart lose the space between "VR" and "Bank", so "VRBankeG" is "VR BankeG".
fn capitals_apart(word: &str) -> String {
    let chars: Vec<char> = word.chars().collect();
    let run = chars.iter().take_while(|c| c.is_uppercase()).count();
    if run >= CAPITALS_BEFORE_A_WORD && chars.get(run).is_some_and(|c| c.is_lowercase()) {
        let split = run - 1;
        let (head, tail) = chars.split_at(split);
        return format!(
            "{} {}",
            head.iter().collect::<String>(),
            tail.iter().collect::<String>()
        );
    }
    word.to_owned()
}

/// Whether a line is an address: a street with its number or a postcode with its town.
fn is_address(text: &str) -> bool {
    static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
        crate::fixed::pattern(concat!(
            r"(?i)^(?:d-)?\d{5}\s+\p{L}",
            r"|^(?:(?:am|an der|im|in der|auf der|zum|zur|alte|große|kleine|neue|hohe|lange)\s+)?",
            r"[\p{L}.\-]*(?:straße|strasse|str\.|weg|allee|platz|gasse|damm|ring|ufer|chaussee)\s*\d",
            // A street with its number after a comma, as Spain and Italy write it: "Via Roma, 12".
            r"|^[\p{L}.'\- ]+,\s*\d{1,4}\b",
        ))
    });
    ADDRESS.is_match(text.trim()) && !has_legal_form(text)
}

/// The name of a host without its top level: "ejemplo-coches" of "www.ejemplo-coches.es".
fn label_of(host: &str) -> Option<String> {
    let parts: Vec<&str> = host.trim_end_matches('.').split('.').collect();
    let label = parts.len().checked_sub(2).and_then(|at| parts.get(at))?;
    let label = label.to_lowercase();
    (letter_count(&label) >= FIRM_WORD_LETTERS && !MAIL_SERVICES.contains(&label.as_str()))
        .then_some(label)
}

fn letter_count(text: &str) -> usize {
    text.chars().filter(|c| c.is_alphabetic()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_firm_is_named_by_the_host_its_web_and_mail_addresses_share() {
        assert_eq!(
            firm_of_web([
                "Alquiler de vehículos sin conductor",
                "Contactos: reservas@example.com",
                "www.example.com",
            ]),
            Some(WebFirm {
                name: "Example".into(),
                line: 2
            })
        );
        assert_eq!(
            firm_of_web(["https://www.example.org/kontakt", "Mail: info@example.org"]),
            Some(WebFirm {
                name: "Example".into(),
                line: 0
            })
        );
        assert_eq!(
            firm_of_web([
                "Contactos: reservas@example.com / www.ejemplo-coches.es",
                "Oficina: oficina@example.com",
            ]),
            Some(WebFirm {
                name: "Ejemplo Coches".into(),
                line: 0
            }),
            "a firm writes from the host of its group"
        );
        assert_eq!(
            firm_of_web(["www.ejemplo-coches.es"]),
            None,
            "a web address alone is no firm"
        );
        assert_eq!(
            firm_of_web(["Kunde: kunde@example.com", "www.gmx.de"]),
            None,
            "a mail service is no firm"
        );
        assert_eq!(
            firm_of_web([
                "info@example.com",
                "www.ejemplo-coches.es",
                "www.ejemplo-motos.es",
            ]),
            None,
            "two web hosts and no mail of either are no firm"
        );
    }

    #[test]
    fn a_name_that_holds_the_firm_of_its_address_is_that_firm() {
        assert!(names_the_firm("Praxis Beispiel", "Praxis Beispiel"));
        assert!(names_the_firm("Dr. Anna Muster", "Hausarzt Musterstadt"));
        assert!(names_the_firm("Ejemplocoches", "Ejemplo Coches"));
        assert!(!names_the_firm(
            "Alquiler de vehículos sin conductor",
            "Ejemplo Coches"
        ));
    }

    #[test]
    fn contact_data_beside_a_name_goes() {
        assert_eq!(
            clean("Beispiel Dental AG  T +49 40 000000-000  service@example.com"),
            "Beispiel Dental AG"
        );
        assert_eq!(
            clean("Beispiel Dental AG  +49 40 000000-000"),
            "Beispiel Dental AG"
        );
        assert_eq!(
            clean("Praxis Beispiel  Tel. 040 000000  www.beispiel.de"),
            "Praxis Beispiel"
        );
        assert_eq!(clean("Muster Versand  info@example.com"), "Muster Versand");
    }

    #[test]
    fn letters_spaced_apart_are_joined_again() {
        assert_eq!(
            clean("M MS  E -Com merce  G mbH  M ed i a -Bei spi el -Str.  1  85046  I ng ol stadt"),
            "MMS E-Commerce GmbH"
        );
        assert_eq!(clean("B e i s p i e l B a n k e G"), "BeispielBank eG");
        assert_eq!(
            clean("V R B a n k e G"),
            "VR Bank eG",
            "capitals of their own"
        );
        assert_eq!(
            clean("A B C Immobilien GmbH"),
            "A B C Immobilien GmbH",
            "capitals alone are no spaced letters"
        );
    }

    #[test]
    fn an_address_and_a_page_glued_on_go() {
        assert_eq!(
            clean("BEISPIEL Reisen GmbH · 60424 Frankfurt/Main Seite 1 von 5"),
            "BEISPIEL Reisen GmbH"
        );
        assert_eq!(
            clean("Zahnarztpraxis Beispiel Musterweg 12 12345 Musterstadt"),
            "Zahnarztpraxis Beispiel"
        );
        assert_eq!(clean("Beispiel Werkstatt | Seite 2"), "Beispiel Werkstatt");
    }

    #[test]
    fn a_number_before_and_a_branch_after_the_name_go() {
        assert_eq!(
            clean("1008508  Beispiel Berufskleidungs-Service GmbH"),
            "Beispiel Berufskleidungs-Service GmbH"
        );
        assert_eq!(
            clean("Beispiel Marktplatz EU S.à r.l., Niederlassung Deutschland"),
            "Beispiel Marktplatz EU S.à r.l."
        );
        assert_eq!(
            clean("Beispiel Bank, Zweigniederlassung Musterstadt"),
            "Beispiel Bank"
        );
        assert_eq!(
            clean("Beispiel Pflege gGmbH Geschäftsführer Erika Beispiel"),
            "Beispiel Pflege gGmbH"
        );
    }

    #[test]
    fn an_ordinary_name_stays_as_it_is() {
        for name in [
            "Beispiel Stadtwerke GmbH",
            "Zahnarztpraxis Beispiel",
            "Beispiel Marktplatz S.à r.l.",
            "Muster Bau GmbH & Co. KG",
            "Beispielverein e.V.",
            "Beispielverein e. V.",
            "Beispiel Haendler UG (haftungsbeschränkt)",
            "Dr. med. Erika Beispiel",
            "Beispiel von der Heide KG",
            "Agentur Muster",
            "Beispiel Software Ltd.",
            "Muster AG",
        ] {
            assert_eq!(clean(name), name);
        }
    }

    #[test]
    fn nothing_left_gives_back_the_line() {
        assert_eq!(clean("12345 Musterstadt"), "12345 Musterstadt");
        assert_eq!(clean("GmbH"), "GmbH");
        assert_eq!(clean("  "), "");
    }

    #[test]
    fn salutations_titles_labels_and_addresses_name_no_sender() {
        assert_eq!(no_sender("Herrn"), Some(NoSender::LoneSalutation));
        assert_eq!(no_sender("Frau Erika Musterfrau"), Some(NoSender::Other));
        assert_eq!(no_sender("Ausgabenbeleg"), Some(NoSender::Other));
        assert_eq!(no_sender("Gutschrift"), Some(NoSender::Other));
        assert_eq!(
            no_sender("Kontoinhaber  Erika Musterfrau  Abgefragt von  Erika Musterfrau"),
            Some(NoSender::Other)
        );
        assert_eq!(no_sender("Musterweg 1"), Some(NoSender::Other));
        assert_eq!(no_sender("12345 Musterstadt"), Some(NoSender::Other));
        assert_eq!(no_sender("Am Beispielplatz 3"), Some(NoSender::Other));
        assert_eq!(no_sender("Beispiel Stadtwerke GmbH"), None);
        assert_eq!(no_sender("Beispiel Haustechnik Musterweg 1"), None);
        assert_eq!(no_sender("Anwaltskanzlei Beispiel"), None);
        assert_eq!(no_sender("Herrmann Beispiel GmbH"), None);
    }

    #[test]
    fn what_only_addresses_a_name_goes() {
        assert_eq!(clean("Von: Beispiel <noreply@example.com>"), "Beispiel");
        assert_eq!(
            clean("Beispiel Verein (service@example.org)"),
            "Beispiel Verein"
        );
        assert_eq!(clean("Beispiel Zahlungen <"), "Beispiel Zahlungen");
        assert_eq!(clean("Beispiel PBC @beispiel"), "Beispiel PBC");
        assert_eq!(clean("Beispiel PBC (@beispiel)"), "Beispiel PBC");
        assert_eq!(
            clean("service@example.com <service@example.com>"),
            "service@example.com <service@example.com>",
            "an address alone stays as it was"
        );
    }

    #[test]
    fn a_street_with_its_number_after_a_comma_is_an_address() {
        assert_eq!(
            no_sender("Via Esempio, 12 PR 1, 00100 Roma"),
            Some(NoSender::Other)
        );
        assert_eq!(
            no_sender("Beispiel Werke GmbH, 12 Filialen"),
            None,
            "a firm stays"
        );
    }
}
