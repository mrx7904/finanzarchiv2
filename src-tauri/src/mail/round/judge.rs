//! The judging of a whole mail: code reads a payment of PayPal and the orders of Amazon, and the local model says
//! the kind of a mail that carries a PDF or names an invoice.

use std::time::Instant;

use mail_parser::{Message, MessageParser, MessagePart};
use serde_json::json;

use super::head::{Head, names_invoice};
use super::{Looked, MailError, Unanswered};
use crate::downloads::{is_of_money, kind_word};
use crate::kinds::Kind;
use crate::ollama::{LocalModel, ModelError, Question};

/// How the verdict of a mail begins that was taken as its text. `mail::hints` tells such a mail by it.
pub const TAKEN_AS_TEXT: &str = "Übernommen als Text der Mail";
pub(super) const NO_SIGN: &str = "Kein Zeichen einer Rechnung, nicht übernommen.";
pub(super) const UNREADABLE: &str = "Die Mail ließ sich nicht lesen.";
const MAX_CHARS_FOR_THE_MODEL: usize = 1500;
const SYSTEM: &str = "Du sortierst Mails. Sage nur, welche Art die Mail ist: eine Rechnung (invoice), \
eine Gehaltsabrechnung (payslip), ein Zahlungsbeleg oder eine Quittung (receipt), ein Kontoauszug (statement) \
oder etwas anderes (other), etwa Werbung, ein Newsletter, eine Versandbestätigung oder eine Nachricht. \
Eine Mail, die eine Rechnung im Anhang trägt, ist eine Rechnung. Erfinde nichts.";

/// The model of a round with the count of the mails that went to it.
pub(super) struct Asking<'a> {
    pub(super) model: Option<&'a dyn LocalModel>,
    pub(super) asked: &'a mut u32,
}

impl Asking<'_> {
    /// The kind the model gives a mail, counted and timed. Without a model the mail waits and is not counted.
    fn kind_of(
        &mut self,
        head: &Head,
        attachments: &[String],
        text: &str,
    ) -> Result<Kind, Unanswered> {
        let model = self.model.ok_or(Unanswered::Away)?;
        *self.asked += 1;
        let started = Instant::now();
        let kind = ask_kind(model, head, attachments, text);
        crate::log::timing_of(
            "mail.ask_kind",
            started.elapsed(),
            &[("answered", u64::from(kind.is_ok()))],
        );
        kind
    }
}

/// Judges a whole mail, or says why it has to wait for the model. `paid_before` answers whether a payment of PayPal
/// with a transaction code was taken before; its error is the error of the judging.
pub(super) fn judge(
    asking: &mut Asking<'_>,
    head: &Head,
    raw: &[u8],
    paid_before: &dyn Fn(&str) -> Result<bool, MailError>,
) -> Result<Result<Looked, Unanswered>, MailError> {
    let Some(message) = MessageParser::default().parse(raw) else {
        return Ok(Ok(looked(head, UNREADABLE)));
    };
    let whole = Whole::of(head, &message);
    if let Some(payment) = whole.payment_of_paypal(paid_before)? {
        return Ok(Ok(payment));
    }
    Ok(judged(asking, whole, &message))
}

/// The verdict of a mail that is no payment of PayPal: its orders, its PDFs and, where it can be an invoice, the kind
/// the model says.
fn judged(
    asking: &mut Asking<'_>,
    whole: Whole<'_>,
    message: &Message<'_>,
) -> Result<Looked, Unanswered> {
    let head = whole.head;
    let orders = whole.orders_of_amazon();
    let pdfs = pdfs_of(message);
    // Without a PDF a mail of Amazon that tells orders is no document.
    if pdfs.is_empty() && !orders.is_empty() {
        let numbers: Vec<&str> = orders.iter().map(|order| order.number.as_str()).collect();
        let verdict = format!(
            "Eine Bestellung bei Amazon ({}), die Rechnung lädst du bei Amazon herunter.",
            numbers.join(", ")
        );
        return Ok(Looked {
            orders,
            ..looked(head, &verdict)
        });
    }
    if pdfs.is_empty() && !names_invoice(head) {
        return Ok(looked(head, NO_SIGN));
    }
    let names: Vec<String> = pdfs.iter().map(|(name, _)| name.clone()).collect();
    let kind = asking.kind_of(head, &names, &whole.text)?;
    Ok(whole.judged_by_the_model(kind, pdfs, orders))
}

/// A mail that could be read, with its text as it is judged and kept.
struct Whole<'a> {
    head: &'a Head,
    text: String,
    /// The mail as a file of the archive: the mark, the head lines and the text.
    file: String,
}

impl<'a> Whole<'a> {
    fn of(head: &'a Head, message: &Message<'_>) -> Self {
        let text = crate::mail::text::body_of(message);
        let recipient = message
            .to()
            .and_then(|list| list.first())
            .and_then(|mailbox| mailbox.address())
            .unwrap_or("");
        let mut head_lines = vec![
            format!("Von: {}", head.from),
            format!("An: {recipient}"),
            format!("Datum: {}", day_and_time(message)),
            format!("Betreff: {}", head.subject),
        ];
        let attached: Vec<&str> = message
            .attachments()
            .filter_map(|part| part.attachment_name())
            .collect();
        if !attached.is_empty() {
            head_lines.push(format!("Anhänge: {}", attached.join(", ")));
        }
        let file = crate::mail::text::mail_file(&head_lines, &text);
        Self { head, text, file }
    }

    /// A payment mail of PayPal is read by code, never asked about, and taken once. `None` for any other mail.
    fn payment_of_paypal(
        &self,
        paid_before: &dyn Fn(&str) -> Result<bool, MailError>,
    ) -> Result<Option<Looked>, MailError> {
        let Some(payment) = crate::readers::paypal::read_payment(&lines_of(&self.file))
            .filter(|payment| payment.complete())
        else {
            return Ok(None);
        };
        let code = payment.code_text();
        let twice = match code.as_deref() {
            Some(code) => paid_before(code)?,
            None => false,
        };
        if twice {
            return Ok(Some(Looked {
                paypal_code: code,
                ..looked(
                    self.head,
                    "Eine zweite Mail derselben PayPal-Zahlung, nicht übernommen.",
                )
            }));
        }
        Ok(Some(Looked {
            verdict: format!("{TAKEN_AS_TEXT} (eine PayPal-Zahlung, vom Code gelesen)."),
            kind: Some(Kind::Receipt),
            files: vec![(self.text_name(), self.file.clone().into_bytes())],
            paypal_code: code,
            ..looked(self.head, "")
        }))
    }

    fn orders_of_amazon(&self) -> Vec<crate::orders::Order> {
        if !crate::orders::from_amazon(&self.head.from) {
            return Vec::new();
        }
        let texts: Vec<String> = self.file.lines().skip(1).map(str::to_owned).collect();
        crate::orders::read(&texts)
    }

    fn judged_by_the_model(
        self,
        kind: Kind,
        pdfs: Vec<(String, Vec<u8>)>,
        orders: Vec<crate::orders::Order>,
    ) -> Looked {
        if !is_of_money(kind) {
            return Looked {
                orders,
                ..looked(self.head, "Laut Modell kein Beleg, nicht übernommen.")
            };
        }
        let (verdict, files) = if pdfs.is_empty() {
            (
                format!("{TAKEN_AS_TEXT} (laut Modell {}).", kind_word(kind)),
                vec![(self.text_name(), self.file.into_bytes())],
            )
        } else {
            let attachments = match pdfs.len() {
                1 => "der PDF-Anhang".to_owned(),
                count => format!("{count} PDF-Anhänge"),
            };
            (
                format!(
                    "Übernommen: {attachments} (laut Modell {}).",
                    kind_word(kind)
                ),
                pdfs,
            )
        };
        Looked {
            verdict,
            kind: Some(kind),
            files,
            orders,
            ..looked(self.head, "")
        }
    }

    fn text_name(&self) -> String {
        file_name(
            Some(self.head.subject.as_str()).filter(|subject| !subject.trim().is_empty()),
            "Mail",
            "txt",
        )
    }
}

/// A mail looked at that gives no file, with its verdict.
pub(super) fn looked(head: &Head, verdict: &str) -> Looked {
    Looked {
        hash: head.hash.clone(),
        received_at: head.received_at.clone(),
        verdict: verdict.to_owned(),
        kind: None,
        files: Vec::new(),
        paypal_code: None,
        orders: Vec::new(),
    }
}

/// Asks the model for the kind of a mail, and says why when it gave none.
pub fn ask_kind(
    model: &dyn LocalModel,
    head: &Head,
    attachments: &[String],
    text: &str,
) -> Result<Kind, Unanswered> {
    let schema = json!({
        "type": "object",
        "properties": { "kind": { "type": "string", "enum": ["invoice", "payslip", "receipt", "statement", "other"] } },
        "required": ["kind"],
    });
    let start: String = text.chars().take(MAX_CHARS_FOR_THE_MODEL).collect();
    let prompt = format!(
        "Absender: {}\nBetreff: {}\nAnhänge: {}\nText:\n{}",
        head.from,
        head.subject,
        if attachments.is_empty() {
            "keine".to_owned()
        } else {
            attachments.join(", ")
        },
        start
    );
    let answer = model
        .ask(&Question {
            system: SYSTEM,
            prompt: &prompt,
            schema: &schema,
            images: &[],
        })
        .map_err(|error| match error {
            ModelError::Timeout | ModelError::BadAnswer(_) => Unanswered::Failed,
            _ => Unanswered::Away,
        })?;
    let answer: serde_json::Value =
        serde_json::from_str(&answer).map_err(|_| Unanswered::Failed)?;
    answer["kind"]
        .as_str()
        .map(Kind::from_code)
        .ok_or(Unanswered::Failed)
}

fn pdfs_of(message: &Message<'_>) -> Vec<(String, Vec<u8>)> {
    message
        .attachments()
        .filter(is_pdf)
        .map(|part| {
            (
                file_name(part.attachment_name(), "Anhang", "pdf"),
                part.decoded().into_owned(),
            )
        })
        .collect()
}

fn is_pdf(part: &MessagePart<'_>) -> bool {
    let named = part
        .attachment_name()
        .is_some_and(|name| name.to_ascii_lowercase().ends_with(".pdf"));
    (named || part.is_content_type("application", "pdf")) && part.decoded().starts_with(b"%PDF")
}

/// A safe file name with the extension, from a name or, where it is missing or nothing of it is safe, the fallback.
fn file_name(name: Option<&str>, fallback: &str, extension: &str) -> String {
    let base = name.unwrap_or(fallback);
    let dotted = format!(".{extension}");
    let base = if base.to_ascii_lowercase().ends_with(&dotted) {
        &base[..base.len() - dotted.len()]
    } else {
        base
    };
    let safe = crate::naming::safe_for_a_file(base);
    let safe = if safe.is_empty() {
        fallback.to_owned()
    } else {
        safe
    };
    format!("{safe}.{extension}")
}

/// Empty for a mail without a date, or with one that is no day of the calendar.
fn day_and_time(message: &Message<'_>) -> String {
    message
        .date()
        .and_then(|d| {
            jiff::civil::DateTime::new(
                i16::try_from(d.year).ok()?,
                i8::try_from(d.month).ok()?,
                i8::try_from(d.day).ok()?,
                i8::try_from(d.hour).ok()?,
                i8::try_from(d.minute).ok()?,
                0,
                0,
            )
            .ok()
        })
        .map(crate::days::german_with_time)
        .unwrap_or_default()
}

/// The lines of the file of a mail as a reader takes them. A mail has no page with places: its lines stand one
/// below the other from 0 downwards, each one unit high.
fn lines_of(file: &str) -> Vec<crate::readers::Line> {
    file.lines()
        .skip(1)
        .enumerate()
        .map(|(at, text)| crate::readers::Line {
            page: 1,
            text: text.to_owned(),
            left: 0.0,
            bottom: -(at as f64) - 1.0,
            right: 0.0,
            top: -(at as f64),
        })
        .collect()
}
