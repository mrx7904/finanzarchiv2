//! The head of a mail and what code tells from it before the mail is fetched whole.

use async_imap::imap_proto::{BodyParams, BodyStructure};
use mail_parser::MessageParser;
use sha2::{Digest, Sha256};

/// Words of an invoice in a subject or a sender, folded to lower case.
const WORDS: &[&str] = &[
    "rechnung",
    "invoice",
    "beleg",
    "quittung",
    "receipt",
    "zahlung",
    "payment",
    "abrechnung",
    "gutschrift",
    "kontoauszug",
    "bestellung",
    "order",
    "billing",
    "faktura",
];

/// The words among `WORDS` that name much more than invoices. A mail that has only such a word, and no part
/// that can be a document, is judged by the start of its text before it is fetched whole.
const BROAD: &[&str] = &["zahlung", "payment", "order"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    pub hash: String,
    pub from: String,
    pub subject: String,
    pub received_at: Option<String>,
    /// Anything but plain text or text with its HTML: it may carry a PDF.
    pub attached: bool,
}

/// The head of a mail from its header lines. Lines that cannot be read give a head without sender and subject.
pub fn head_of(header: &[u8]) -> Head {
    let parser = MessageParser::default();
    let Some(message) = parser.parse(header) else {
        return Head {
            hash: hash_of(None, "", "", &String::from_utf8_lossy(header)),
            from: String::new(),
            subject: String::new(),
            received_at: None,
            attached: false,
        };
    };
    let from = sender(&message);
    let subject = message.subject().unwrap_or("").to_owned();
    let date = message.date().map(|date| date.to_rfc3339());
    let attached = message.content_type().is_none_or(|kind| {
        let main = kind.ctype().to_ascii_lowercase();
        let sub = kind.subtype().unwrap_or("").to_ascii_lowercase();
        !(main == "text" || (main == "multipart" && sub == "alternative"))
    });
    Head {
        hash: hash_of(
            message.message_id(),
            &from,
            date.as_deref().unwrap_or(""),
            &subject,
        ),
        from,
        subject,
        received_at: date,
        attached,
    }
}

/// The hash of a mail: of its Message-ID, or of sender, date and subject when it has none.
fn hash_of(message_id: Option<&str>, from: &str, date: &str, subject: &str) -> String {
    let source = match message_id.map(str::trim).filter(|id| !id.is_empty()) {
        Some(id) => format!("id:{id}"),
        None => format!("head:{from}\n{date}\n{subject}"),
    };
    crate::documents::hex(&Sha256::digest(source.as_bytes()))
}

fn sender(message: &mail_parser::Message<'_>) -> String {
    message
        .from()
        .and_then(|list| list.first())
        .map(|mailbox| match (mailbox.name(), mailbox.address()) {
            (Some(name), Some(address)) => format!("{name} <{address}>"),
            (None, Some(address)) => address.to_owned(),
            (Some(name), None) => name.to_owned(),
            (None, None) => String::new(),
        })
        .unwrap_or_default()
}

/// Whether subject or sender names an invoice, by a broad word too.
pub fn names_invoice(head: &Head) -> bool {
    let text = subject_and_sender(head);
    WORDS.iter().any(|word| text.contains(word))
}

/// Whether subject or sender names an invoice by a word that is not a broad one.
pub(super) fn names_invoice_itself(head: &Head) -> bool {
    names_a_narrow_word(&subject_and_sender(head))
}

fn subject_and_sender(head: &Head) -> String {
    format!("{} {}", head.subject, head.from).to_lowercase()
}

/// `text` in lower case.
fn names_a_narrow_word(text: &str) -> bool {
    WORDS
        .iter()
        .any(|word| !BROAD.contains(word) && text.contains(word))
}

/// Whether a mail has a part that can be an invoice, by its structure as the server tells it: a PDF, an XML
/// file, or a file of unknown type, which may be either.
pub(super) fn carries_document(structure: &BodyStructure<'_>) -> bool {
    match structure {
        BodyStructure::Multipart { bodies, .. } => bodies.iter().any(carries_document),
        BodyStructure::Message { body, .. } => carries_document(body),
        BodyStructure::Basic { common, .. } | BodyStructure::Text { common, .. } => {
            let main = common.ty.ty.to_ascii_lowercase();
            let sub = common.ty.subtype.to_ascii_lowercase();
            sub == "pdf"
                || sub == "xml"
                || (main == "application" && sub == "octet-stream")
                || names_document(&common.ty.params)
                || common
                    .disposition
                    .as_ref()
                    .is_some_and(|disposition| names_document(&disposition.params))
        }
    }
}

/// Whether a name among the parameters of a part is that of a PDF or an XML file. A name in an encoded word cannot
/// be read here, so it may be one.
fn names_document(params: &BodyParams<'_>) -> bool {
    params.iter().flatten().any(|(_, value)| {
        let value = value.to_ascii_lowercase();
        value.ends_with(".pdf") || value.ends_with(".xml") || value.starts_with("=?")
    })
}

/// Whether the start of the text of a mail speaks of an invoice: a word of one that is not broad, or an amount
/// in euro. `header` and `start` are the head of the mail and the first bytes after it, read together as a mail cut
/// short.
pub(super) fn text_names_invoice(header: &[u8], start: &[u8]) -> bool {
    let mut raw = header.to_vec();
    raw.extend_from_slice(start);
    let Some(message) = MessageParser::default().parse(raw.as_slice()) else {
        return false;
    };
    let text = crate::mail::text::body_of(&message).to_lowercase();
    names_euro(&text) || names_a_narrow_word(&text)
}

/// Whether a text in lower case names an amount in euro: the sign, or "eur" beside a number.
pub(super) fn names_euro(text: &str) -> bool {
    text.contains('€')
        || text.match_indices("eur").any(|(at, word)| {
            let before = text[..at].trim_end().chars().next_back();
            let after = &text[at + word.len()..];
            before.is_some_and(|sign| sign.is_ascii_digit())
                || (after.starts_with(' ')
                    && after
                        .trim_start()
                        .chars()
                        .next()
                        .is_some_and(|sign| sign.is_ascii_digit()))
        })
}
