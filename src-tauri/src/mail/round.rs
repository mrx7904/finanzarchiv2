//! One round through a mailbox (#31, FA-35): every new mail is looked at once. Code filters first
//! by its head: a mail whose subject or sender names an invoice, or that carries attachments, is
//! fetched whole. Only a mail with a PDF attachment or a word of an invoice goes to the local
//! model, which says its kind from sender, subject, names of attachments and the start of the
//! text. The model is never asked how sure it is.

use std::collections::HashMap;
use std::fmt::Debug;
use std::time::Instant;

use async_imap::imap_proto::{BodyParams, BodyStructure};
use futures_util::TryStreamExt;
use mail_parser::{MessageParser, MessagePart};
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncRead, AsyncWrite};

use super::guard::ReadOnly;
use super::{MailError, classify};
use crate::downloads::{is_of_money, kind_word};
use crate::kinds::Kind;
use crate::ollama::{LocalModel, ModelError, Question};

/// How far back the first round of a mailbox reads.
pub const REACH_DAYS: i64 = 365;
/// Heads fetched in one command.
const BATCH: usize = 50;
/// A larger mail is not fetched (Gmail takes 25 MB).
const LARGEST: u32 = 30 * 1024 * 1024;
/// The start of the text the model reads.
const TEXT_START: usize = 1500;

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

/// The words among `WORDS` that name much more than invoices (#162). A mail that has only such a word, and no part
/// that can be a document, is judged by the start of its text before it is fetched whole.
const BROAD: &[&str] = &["zahlung", "payment", "order"];
/// How much of the text of such a mail is fetched to judge it.
const PEEK: usize = 32 * 1024;
/// After the model failed on a mail in this many rounds, the mail is kept with its reason and not asked about again.
pub const GIVE_UP: u32 = 3;
const GAVE_UP: &str = "Das Modell gab in drei Runden keine Antwort, nicht übernommen.";

/// Where a mailbox was left: the folder, its UIDVALIDITY and the last UID looked at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    pub folder: Option<String>,
    pub uid_validity: Option<u32>,
    pub last_uid: u32,
}

/// A mail looked at, with its verdict in German and the files it gives to the intake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Looked {
    pub hash: String,
    pub received_at: Option<String>,
    pub verdict: String,
    /// The kind the model gave a mail it took, the hint for the intake.
    pub kind: Option<Kind>,
    pub files: Vec<(String, Vec<u8>)>,
    /// PayPal's transaction code of a payment mail (#32).
    pub paypal_code: Option<String>,
    /// The orders an Amazon mail tells (#32).
    pub orders: Vec<crate::orders::Order>,
}

/// What a round asks of the archive and tells it (#31, #32).
pub trait Ledger {
    /// Whether a mail was looked at before, by its hash.
    fn known(&self, hash: &str) -> bool;
    /// Whether a PayPal payment with this transaction code was taken before.
    fn paid_before(&self, code: &str) -> bool;
    /// Whether the orders of a mail looked at before were read.
    fn orders_read(&self, hash: &str) -> bool;
    /// Keeps a mail looked at now.
    fn note(&mut self, looked: &Looked);
    /// Keeps the orders of a mail looked at before.
    fn note_orders(&mut self, hash: &str, orders: &[crate::orders::Order]);
    /// Keeps where the round is after each batch, so a round cut off goes on from there (#152).
    fn reached(&mut self, _place: &Place) {}
    /// The model failed on this mail (#162). Returns in how many rounds it did so far, this one counted.
    fn failed(&mut self, _hash: &str) -> u32 {
        1
    }
}

/// Why a mail got no verdict (#162).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unanswered {
    /// There is no model, or it is not there now: this mail and every later one wait.
    Away,
    /// The model was there and failed on this mail, with no usable answer or none in time: the mail waits alone.
    Failed,
}

/// What a round did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub looked: u32,
    pub taken: u32,
    pub left_out: u32,
    /// Mails left for the next round, since the model did not answer.
    pub waiting: u32,
    /// Mails judged by the start of their text before a whole fetch (#162).
    pub peeked: u32,
    /// Mails that went to the model.
    pub asked: u32,
    /// Orders of Amazon the mails told (#32).
    pub orders: u32,
    /// Heads read, of known mails too (#161).
    pub heads: u32,
    /// Mails fetched whole (#161).
    pub fetched: u32,
}

fn number(count: usize) -> u64 {
    u64::try_from(count).unwrap_or(u64::MAX)
}

/// The sum of a round (#161): one line of the log when the round ends, however it ends. A round cut by its time
/// limit is dropped where it stands, so the line is written at the drop.
struct Sum {
    started: Instant,
    counts: Counts,
    /// Mails the search found that the round did not pass yet.
    ahead: u32,
}

impl Sum {
    fn passed(&mut self) {
        self.ahead = self.ahead.saturating_sub(1);
    }

    fn whole_fetched(&mut self, since: Instant, bytes: usize) {
        self.counts.fetched += 1;
        crate::log::timing_of("mail.fetch", since.elapsed(), &[("bytes", number(bytes))]);
    }
}

impl Drop for Sum {
    fn drop(&mut self) {
        crate::log::timing_of(
            "mail.round",
            self.started.elapsed(),
            &[
                ("heads", u64::from(self.counts.heads)),
                ("fetches", u64::from(self.counts.fetched)),
                ("peeks", u64::from(self.counts.peeked)),
                ("model", u64::from(self.counts.asked)),
                ("looked", u64::from(self.counts.looked)),
                ("taken", u64::from(self.counts.taken)),
                ("left_out", u64::from(self.counts.left_out)),
                (
                    "waiting",
                    u64::from(self.counts.waiting) + u64::from(self.ahead),
                ),
            ],
        );
    }
}

/// "26.11.2026" of an RFC 3339 time, "2026-11-26T10:15:00+01:00".
fn day_of_rfc(time: &str) -> String {
    let day = time.get(..10).unwrap_or("");
    let mut parts = day.split('-');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(year), Some(month), Some(day)) => format!("{day}.{month}.{year}"),
        _ => String::new(),
    }
}

/// The head of a mail, as code judges it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    pub hash: String,
    pub from: String,
    pub subject: String,
    pub received_at: Option<String>,
    /// Anything but plain text or text with its HTML: it may carry a PDF.
    pub attached: bool,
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

/// Reads the head of a mail from its header lines.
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

/// Whether subject or sender names an invoice.
pub fn names_invoice(head: &Head) -> bool {
    let text = format!("{} {}", head.subject, head.from).to_lowercase();
    WORDS.iter().any(|word| text.contains(word))
}

/// Whether subject or sender names an invoice by a word that is not a broad one (#162).
fn names_invoice_itself(head: &Head) -> bool {
    let text = format!("{} {}", head.subject, head.from).to_lowercase();
    WORDS
        .iter()
        .any(|word| !BROAD.contains(word) && text.contains(word))
}

/// Whether a name among the parameters of a part is that of a PDF or an XML file. A name in an encoded word cannot
/// be read here, so it may be one.
fn names_document(params: &BodyParams<'_>) -> bool {
    params.iter().flatten().any(|(_, value)| {
        let value = value.to_ascii_lowercase();
        value.ends_with(".pdf") || value.ends_with(".xml") || value.starts_with("=?")
    })
}

/// Whether a mail has a part that can be an invoice (#162), by its structure as the server tells it: a PDF, an XML
/// file, or a file of unknown type, which may be either.
fn carries_document(structure: &BodyStructure<'_>) -> bool {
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

/// Whether a text in lower case names an amount in euro: the sign, or "eur" beside a number.
fn names_euro(text: &str) -> bool {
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

/// Whether the start of the text of a mail speaks of an invoice (#162): a word of one that is not broad, or an amount
/// in euro. `header` and `start` are the head of the mail and the first bytes after it, read together as a mail cut
/// short.
fn text_names_invoice(header: &[u8], start: &[u8]) -> bool {
    let mut raw = header.to_vec();
    raw.extend_from_slice(start);
    let Some(message) = MessageParser::default().parse(raw.as_slice()) else {
        return false;
    };
    let text = super::text::body_of(&message).to_lowercase();
    names_euro(&text)
        || WORDS
            .iter()
            .any(|word| !BROAD.contains(word) && text.contains(word))
}

/// What the round knows of a mail from the batch of heads.
struct Seen {
    size: u32,
    head: Head,
    /// The head as the server gave it, to read the start of the text with it.
    header: Vec<u8>,
    /// Whether a part can be an invoice. `None` when the server told no structure.
    document: Option<bool>,
}

fn is_pdf(part: &MessagePart<'_>) -> bool {
    let named = part
        .attachment_name()
        .is_some_and(|name| name.to_ascii_lowercase().ends_with(".pdf"));
    (named || part.is_content_type("application", "pdf")) && part.decoded().starts_with(b"%PDF")
}

fn pdf_name(name: Option<&str>, fallback: &str) -> String {
    file_name(name, fallback, "pdf")
}

/// A safe file name with the extension, from a name or the fallback.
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

const SYSTEM: &str = "Du sortierst Mails. Sage nur, welche Art die Mail ist: eine Rechnung (invoice), \
eine Gehaltsabrechnung (payslip), ein Zahlungsbeleg oder eine Quittung (receipt), ein Kontoauszug (statement) \
oder etwas anderes (other), etwa Werbung, ein Newsletter, eine Versandbestätigung oder eine Nachricht. \
Eine Mail, die eine Rechnung im Anhang trägt, ist eine Rechnung. Erfinde nichts.";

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
    let start: String = text.chars().take(TEXT_START).collect();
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

fn looked(head: &Head, verdict: &str) -> Looked {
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

fn day_and_time(message: &mail_parser::Message<'_>) -> String {
    message
        .date()
        .map(|d| {
            format!(
                "{:02}.{:02}.{} {:02}:{:02}",
                d.day, d.month, d.year, d.hour, d.minute
            )
        })
        .unwrap_or_default()
}

/// The lines of the text of a mail as a reader takes them.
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

/// Judges a whole mail, or says why it has to wait for the model.
pub fn judge(
    model: Option<&dyn LocalModel>,
    head: &Head,
    raw: &[u8],
    asked: &mut u32,
    paid_before: &dyn Fn(&str) -> bool,
) -> Result<Looked, Unanswered> {
    let parser = MessageParser::default();
    let Some(message) = parser.parse(raw) else {
        return Ok(looked(head, "Die Mail ließ sich nicht lesen."));
    };
    let text = super::text::body_of(&message);
    let recipient = message
        .to()
        .and_then(|list| list.first())
        .and_then(|mailbox| mailbox.address())
        .unwrap_or("")
        .to_owned();
    let mut head_lines = vec![
        format!("Von: {}", head.from),
        format!("An: {recipient}"),
        format!("Datum: {}", day_and_time(&message)),
        format!("Betreff: {}", head.subject),
    ];
    let attached: Vec<&str> = message
        .attachments()
        .filter_map(|part| part.attachment_name())
        .collect();
    if !attached.is_empty() {
        head_lines.push(format!("Anhänge: {}", attached.join(", ")));
    }
    let file = super::text::mail_file(&head_lines, &text);
    let lines = lines_of(&file);
    let text_name = || {
        file_name(
            Some(head.subject.as_str()).filter(|subject| !subject.trim().is_empty()),
            "Mail",
            "txt",
        )
    };
    // A payment mail of PayPal is read by code, never asked about, and taken once (#32).
    if let Some(payment) = crate::readers::paypal::read_payment(&lines)
        && payment.complete()
    {
        let code = payment.code_text();
        if code.as_deref().is_some_and(paid_before) {
            return Ok(Looked {
                paypal_code: code,
                ..looked(
                    head,
                    "Eine zweite Mail derselben PayPal-Zahlung, nicht übernommen.",
                )
            });
        }
        return Ok(Looked {
            verdict: "Übernommen als Text der Mail (eine PayPal-Zahlung, vom Code gelesen).".into(),
            kind: Some(Kind::Receipt),
            files: vec![(text_name(), file.clone().into_bytes())],
            paypal_code: code,
            ..looked(head, "")
        });
    }
    // A mail of Amazon tells its orders (#32); without a PDF it is no document.
    let orders = if crate::orders::from_amazon(&head.from) {
        let texts: Vec<String> = file.lines().skip(1).map(str::to_owned).collect();
        crate::orders::read(&texts)
    } else {
        Vec::new()
    };
    let pdfs: Vec<(String, Vec<u8>)> = message
        .attachments()
        .filter(is_pdf)
        .map(|part| {
            (
                pdf_name(part.attachment_name(), "Anhang"),
                part.decoded().into_owned(),
            )
        })
        .collect();
    if pdfs.is_empty() && !orders.is_empty() {
        let numbers: Vec<&str> = orders.iter().map(|order| order.number.as_str()).collect();
        return Ok(Looked {
            orders: orders.clone(),
            ..looked(
                head,
                &format!(
                    "Eine Bestellung bei Amazon ({}), die Rechnung lädst du bei Amazon herunter.",
                    numbers.join(", ")
                ),
            )
        });
    }
    if pdfs.is_empty() && !names_invoice(head) {
        return Ok(looked(
            head,
            "Kein Zeichen einer Rechnung, nicht übernommen.",
        ));
    }
    let names: Vec<String> = pdfs.iter().map(|(name, _)| name.clone()).collect();
    let model = model.ok_or(Unanswered::Away)?;
    *asked += 1;
    let since = Instant::now();
    let kind = ask_kind(model, head, &names, &text);
    crate::log::timing_of(
        "mail.ask_kind",
        since.elapsed(),
        &[("answered", u64::from(kind.is_ok()))],
    );
    let kind = kind?;
    if !is_of_money(kind) {
        return Ok(Looked {
            orders,
            ..looked(head, "Laut Modell kein Beleg, nicht übernommen.")
        });
    }
    if !pdfs.is_empty() {
        let count = pdfs.len();
        return Ok(Looked {
            verdict: format!(
                "Übernommen: {} (laut Modell {}).",
                if count == 1 {
                    "der PDF-Anhang".to_owned()
                } else {
                    format!("{count} PDF-Anhänge")
                },
                kind_word(kind)
            ),
            kind: Some(kind),
            files: pdfs,
            orders,
            ..looked(head, "")
        });
    }
    let name = text_name();
    Ok(Looked {
        verdict: format!(
            "Übernommen als Text der Mail (laut Modell {}).",
            kind_word(kind)
        ),
        kind: Some(kind),
        files: vec![(name, file.into_bytes())],
        orders,
        ..looked(head, "")
    })
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// A date as `SEARCH SINCE` takes it, `1-Nov-2026`.
pub fn imap_date(date: jiff::civil::Date) -> String {
    let month = MONTHS[usize::try_from(date.month() - 1).unwrap_or(0)];
    format!("{}-{month}-{}", date.day(), date.year())
}

/// Reads one mailbox from where it was left, asking and telling the archive through `ledger`.
/// Returns where the mailbox is left and what the round did.
pub async fn read<S>(
    stream: S,
    address: &str,
    password: &str,
    place: &Place,
    since: jiff::civil::Date,
    model: Option<&dyn LocalModel>,
    ledger: &mut dyn Ledger,
) -> Result<(Place, Counts), MailError>
where
    S: AsyncRead + AsyncWrite + Unpin + Debug + Send,
{
    let mut round = Sum {
        started: Instant::now(),
        counts: Counts::default(),
        ahead: 0,
    };
    let mut client = async_imap::Client::new(ReadOnly::new(stream));
    match client.read_response().await {
        Ok(Some(_greeting)) => {}
        Ok(None) | Err(_) => return Err(MailError::Lost),
    }
    let mut session = client
        .login(address, password)
        .await
        .map_err(|(error, _)| classify(error))?;

    // Gmail keeps every mail under "All Mail", whatever its labels, in the language of the account.
    let names: Vec<_> = session
        .list(Some(""), Some("*"))
        .await
        .map_err(classify)?
        .try_collect()
        .await
        .map_err(classify)?;
    let folder = names
        .iter()
        .find(|name| {
            name.attributes()
                .iter()
                .any(|attribute| matches!(attribute, async_imap::types::NameAttribute::All))
        })
        .map_or_else(|| "INBOX".to_owned(), |name| name.name().to_owned());
    let opened = session.examine(&folder).await.map_err(classify)?;
    let same = place.folder.as_deref() == Some(folder.as_str())
        && place.uid_validity.is_some()
        && place.uid_validity == opened.uid_validity
        && place.last_uid > 0;
    let mut last = if same { place.last_uid } else { 0 };
    let query = if same {
        format!("UID {}:*", last + 1)
    } else {
        format!("SINCE {}", imap_date(since))
    };
    let mut uids: Vec<u32> = session
        .uid_search(&query)
        .await
        .map_err(classify)?
        .into_iter()
        .filter(|uid| *uid > last)
        .collect();
    uids.sort_unstable();
    round.ahead = u32::try_from(uids.len()).unwrap_or(u32::MAX);
    crate::log::timing_of(
        "mail.open",
        round.started.elapsed(),
        &[("found", number(uids.len()))],
    );

    // A mail the model failed on waits (#162): from it on the place does not move, whatever is looked at after it.
    let mut held = false;
    'round: for batch in uids.chunks(BATCH) {
        let set: Vec<String> = batch.iter().map(u32::to_string).collect();
        let since = Instant::now();
        let fetched: Vec<_> = session
            .uid_fetch(
                set.join(","),
                "(UID RFC822.SIZE BODYSTRUCTURE BODY.PEEK[HEADER])",
            )
            .await
            .map_err(classify)?
            .try_collect()
            .await
            .map_err(classify)?;
        crate::log::timing_of(
            "mail.heads",
            since.elapsed(),
            &[("mails", number(fetched.len()))],
        );
        round.counts.heads += u32::try_from(fetched.len()).unwrap_or(0);
        let heads: HashMap<u32, Seen> = fetched
            .iter()
            .filter_map(|fetch| {
                let header = fetch.header()?;
                Some((
                    fetch.uid?,
                    Seen {
                        size: fetch.size.unwrap_or(0),
                        head: head_of(header),
                        header: header.to_vec(),
                        document: fetch.bodystructure().map(carries_document),
                    },
                ))
            })
            .collect();
        for uid in batch {
            let Some(seen) = heads.get(uid) else {
                // Gone since the search: nothing to look at.
                if !held {
                    last = *uid;
                }
                round.passed();
                continue;
            };
            let (size, head) = (&seen.size, &seen.head);
            let amazon = crate::orders::from_amazon(&head.from);
            if ledger.known(&head.hash) {
                // A mail of Amazon looked at before #32 is read once more for its orders.
                if amazon && *size <= LARGEST && !ledger.orders_read(&head.hash) {
                    let since = Instant::now();
                    let whole: Vec<_> = session
                        .uid_fetch(uid.to_string(), "(UID BODY.PEEK[])")
                        .await
                        .map_err(classify)?
                        .try_collect()
                        .await
                        .map_err(classify)?;
                    round.whole_fetched(
                        since,
                        whole
                            .first()
                            .and_then(|fetch| fetch.body())
                            .map_or(0, <[u8]>::len),
                    );
                    let orders = whole
                        .first()
                        .and_then(|fetch| fetch.body())
                        .and_then(|raw| {
                            MessageParser::default()
                                .parse(raw)
                                .map(|message| super::text::body_of(&message))
                        })
                        .map(|body| {
                            let mut texts = vec![format!(
                                "Datum: {}",
                                head.received_at
                                    .as_deref()
                                    .map(day_of_rfc)
                                    .unwrap_or_default()
                            )];
                            texts.extend(body.lines().map(str::to_owned));
                            crate::orders::read(&texts)
                        })
                        .unwrap_or_default();
                    round.counts.orders += u32::try_from(orders.len()).unwrap_or(0);
                    ledger.note_orders(&head.hash, &orders);
                }
                if !held {
                    last = *uid;
                }
                round.passed();
                continue;
            }
            let paypal = head.from.to_lowercase().contains("paypal");
            // Fetched whole only what can be an invoice (#162): a part that can be one, a word of an invoice, or a
            // sender code reads. Where the server told no structure, anything but text may carry a PDF, as before.
            let whole = seen.document.unwrap_or(head.attached)
                || names_invoice_itself(head)
                || amazon
                || paypal;
            let whole = if whole || *size > LARGEST || !names_invoice(head) {
                whole
            } else {
                // Only a broad word: the start of the text says whether the mail is worth its whole body.
                let since = Instant::now();
                let peeked: Vec<_> = session
                    .uid_fetch(uid.to_string(), format!("(UID BODY.PEEK[TEXT]<0.{PEEK}>)"))
                    .await
                    .map_err(classify)?
                    .try_collect()
                    .await
                    .map_err(classify)?;
                let start = peeked
                    .first()
                    .and_then(|fetch| fetch.text())
                    .unwrap_or_default();
                crate::log::timing_of(
                    "mail.peek",
                    since.elapsed(),
                    &[("bytes", number(start.len()))],
                );
                round.counts.peeked += 1;
                text_names_invoice(&seen.header, start)
            };
            let verdict = if *size > LARGEST {
                Ok(looked(head, "Zu groß zum Lesen, nicht übernommen."))
            } else if whole {
                let since = Instant::now();
                let whole: Vec<_> = session
                    .uid_fetch(uid.to_string(), "(UID BODY.PEEK[])")
                    .await
                    .map_err(classify)?
                    .try_collect()
                    .await
                    .map_err(classify)?;
                let raw = whole.first().and_then(|fetch| fetch.body());
                round.whole_fetched(since, raw.map_or(0, <[u8]>::len));
                match raw {
                    Some(raw) => {
                        let since = Instant::now();
                        let verdict = judge(model, head, raw, &mut round.counts.asked, &|code| {
                            ledger.paid_before(code)
                        });
                        crate::log::timing("mail.judge", since.elapsed());
                        verdict
                    }
                    None => Ok(looked(head, "Die Mail ließ sich nicht lesen.")),
                }
            } else {
                Ok(looked(
                    head,
                    "Kein Zeichen einer Rechnung, nicht übernommen.",
                ))
            };
            let verdict = match verdict {
                Ok(verdict) => verdict,
                Err(Unanswered::Away) => {
                    // The model is not there: this mail and every later one wait for the next round.
                    round.counts.waiting += round.ahead;
                    round.ahead = 0;
                    break 'round;
                }
                Err(Unanswered::Failed) => {
                    // The model failed on this one mail (#162): it waits alone and the round goes on. The place
                    // stays before it, so the next round asks about it again and passes the later mails as known.
                    if ledger.failed(&head.hash) < GIVE_UP {
                        round.counts.waiting += 1;
                        held = true;
                        round.passed();
                        continue;
                    }
                    looked(head, GAVE_UP)
                }
            };
            let since = Instant::now();
            ledger.note(&verdict);
            crate::log::timing("mail.note", since.elapsed());
            round.counts.looked += 1;
            round.counts.orders += u32::try_from(verdict.orders.len()).unwrap_or(0);
            if verdict.files.is_empty() {
                round.counts.left_out += 1;
            } else {
                round.counts.taken += 1;
            }
            if !held {
                last = *uid;
            }
            round.passed();
        }
        ledger.reached(&Place {
            folder: Some(folder.clone()),
            uid_validity: opened.uid_validity,
            last_uid: last,
        });
    }
    let _ = session.logout().await;
    Ok((
        Place {
            folder: Some(folder),
            uid_validity: opened.uid_validity,
            last_uid: last,
        },
        round.counts,
    ))
}

#[cfg(test)]
mod tests;
