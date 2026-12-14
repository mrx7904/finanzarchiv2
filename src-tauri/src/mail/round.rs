//! One round through a mailbox: every new mail is looked at once. Code filters first
//! by its head: a mail whose subject or sender names an invoice, or that carries attachments, is
//! fetched whole. Only a mail with a PDF attachment or a word of an invoice goes to the local
//! model, which says its kind from sender, subject, names of attachments and the start of the
//! text. The model is never asked how sure it is.

mod head;
mod judge;
mod sum;

use std::collections::HashMap;
use std::fmt::Debug;
use std::time::Instant;

use async_imap::Session;
use async_imap::types::Fetch;
use futures_util::TryStreamExt;
use mail_parser::MessageParser;
use tokio::io::{AsyncRead, AsyncWrite};

use super::guard::ReadOnly;
use super::{MailError, classify};
use crate::kinds::Kind;
use crate::ollama::LocalModel;
#[cfg(test)]
use head::names_euro;
pub use head::{Head, head_of, names_invoice};
use head::{carries_document, names_invoice_itself, text_names_invoice};
use judge::{Asking, NO_SIGN, UNREADABLE, judge, looked};
pub use judge::{TAKEN_AS_TEXT, ask_kind};
use sum::{Sum, as_number};

/// How far back the first round of a mailbox reads.
pub const REACH_DAYS: i64 = 365;
const HEADS_PER_FETCH: usize = 50;
/// A larger mail is not fetched (Gmail takes 25 MB).
const LARGEST: u32 = 30 * 1024 * 1024;
/// How much of the text of a mail with only a broad word is fetched to judge it.
const PEEK: usize = 32 * 1024;
/// After the model failed on a mail in this many rounds, the mail is kept with its reason and not asked about again.
pub const GIVE_UP: u32 = 3;
const GAVE_UP: &str = "Das Modell gab in drei Runden keine Antwort, nicht übernommen.";
const TOO_LARGE: &str = "Zu groß zum Lesen, nicht übernommen.";
const SIZE_UNTOLD: &str = "Das Postfach nannte die Größe nicht, nicht übernommen.";
const ISO_DAY_LETTERS: usize = 10;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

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
    /// Each file as its name and its bytes.
    pub files: Vec<(String, Vec<u8>)>,
    /// PayPal's transaction code of a payment mail.
    pub paypal_code: Option<String>,
    /// The orders an Amazon mail tells.
    pub orders: Vec<crate::orders::Order>,
}

/// What a round asks of the archive and tells it.
pub trait Ledger {
    /// Whether a mail was looked at before, by its hash. An error stops the round before the mail, so its place
    /// does not pass a mail no one looked at.
    fn known(&self, hash: &str) -> Result<bool, MailError>;
    /// Whether a PayPal payment with this transaction code was taken before. An error stops the round before the
    /// mail, as `known` does.
    fn paid_before(&self, code: &str) -> Result<bool, MailError>;
    /// Whether the orders of a mail looked at before were read. An error stops the round before the mail.
    fn orders_read(&self, hash: &str) -> Result<bool, MailError>;
    /// Keeps a mail looked at now with the jobs of its files. An error keeps nothing and stops the round before its
    /// place passes the mail.
    fn note(&mut self, looked: &Looked) -> Result<(), MailError>;
    /// Keeps the orders of a mail looked at before.
    fn note_orders(&mut self, hash: &str, orders: &[crate::orders::Order]);
    /// Keeps where the round is after each batch, so a round cut off goes on from there.
    fn reached(&mut self, _place: &Place) {}
    /// The model failed on this mail. Returns in how many rounds it did so far, this one counted.
    fn failed(&mut self, _hash: &str) -> u32 {
        1
    }
}

/// Why a mail got no verdict.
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
    /// Mails judged by the start of their text before a whole fetch.
    pub peeked: u32,
    /// Mails that went to the model.
    pub asked: u32,
    /// Orders of Amazon the mails told.
    pub orders: u32,
    /// Heads read, of known mails too.
    pub heads: u32,
    /// Mails fetched whole.
    pub fetched: u32,
}

/// Reads one mailbox from where it was left, asking and telling the archive through `ledger`. `since` is the day a
/// first round reaches back to. Returns where the mailbox is left and what the round did.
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
    let sum = Sum::begun();
    let mut session = logged_in(stream, address, password).await?;
    let folder = folder_of_all_mail(&mut session).await?;
    let opened = session.examine(&folder).await.map_err(classify)?;
    let mut walk = Walk {
        session,
        model,
        ledger,
        sum,
        folder,
        uid_validity: opened.uid_validity,
        last: 0,
        held: false,
    };
    let uids = walk.new_since(place, since).await?;
    walk.through(&uids).await?;
    // A failed logout changes nothing: the server ends the session by itself.
    let _ = walk.session.logout().await;
    Ok((walk.place(), walk.sum.counts))
}

async fn logged_in<S>(
    stream: S,
    address: &str,
    password: &str,
) -> Result<Session<ReadOnly<S>>, MailError>
where
    S: AsyncRead + AsyncWrite + Unpin + Debug + Send,
{
    let mut client = async_imap::Client::new(ReadOnly::new(stream));
    match client.read_response().await {
        Ok(Some(_greeting)) => {}
        Ok(None) | Err(_) => return Err(MailError::Lost),
    }
    client
        .login(address, password)
        .await
        .map_err(|(error, _)| classify(error))
}

/// Gmail keeps every mail under "All Mail", whatever its labels, in the language of the account. A server without
/// such a folder is read from its inbox.
async fn folder_of_all_mail<S>(session: &mut Session<ReadOnly<S>>) -> Result<String, MailError>
where
    S: AsyncRead + AsyncWrite + Unpin + Debug + Send,
{
    let names: Vec<_> = session
        .list(Some(""), Some("*"))
        .await
        .map_err(classify)?
        .try_collect()
        .await
        .map_err(classify)?;
    Ok(names
        .iter()
        .find(|name| {
            name.attributes()
                .iter()
                .any(|attribute| matches!(attribute, async_imap::types::NameAttribute::All))
        })
        .map_or_else(|| "INBOX".to_owned(), |name| name.name().to_owned()))
}

/// What the round knows of a mail from the batch of heads.
struct Seen {
    /// `None` where the server told none.
    size: Option<u32>,
    head: Head,
    /// The head as the server gave it, to read the start of the text with it.
    header: Vec<u8>,
    /// Whether a part can be an invoice. `None` when the server told no structure.
    document: Option<bool>,
}

/// Whether the round goes on to the next mail.
#[derive(PartialEq, Eq)]
enum Model {
    There,
    /// This mail and every later one wait for the next round.
    Away,
}

/// The walk of one round through the folder of a mailbox.
struct Walk<'a, S: AsyncRead + AsyncWrite + Unpin + Debug + Send> {
    session: Session<ReadOnly<S>>,
    model: Option<&'a dyn LocalModel>,
    ledger: &'a mut dyn Ledger,
    sum: Sum,
    folder: String,
    uid_validity: Option<u32>,
    /// The last UID the place moved to.
    last: u32,
    /// A mail the model failed on waits: from it on the place does not move, whatever is looked at after it. So the
    /// next round asks about it again and passes the later mails as known.
    held: bool,
}

impl<S> Walk<'_, S>
where
    S: AsyncRead + AsyncWrite + Unpin + Debug + Send,
{
    fn place(&self) -> Place {
        Place {
            folder: Some(self.folder.clone()),
            uid_validity: self.uid_validity,
            last_uid: self.last,
        }
    }

    /// The UIDs to look at, in order: those after `place` where the folder is the one it was left in, else those
    /// since the day `since`.
    async fn new_since(
        &mut self,
        place: &Place,
        since: jiff::civil::Date,
    ) -> Result<Vec<u32>, MailError> {
        let same = place.folder.as_deref() == Some(self.folder.as_str())
            && place.uid_validity.is_some()
            && place.uid_validity == self.uid_validity
            && place.last_uid > 0;
        self.last = if same { place.last_uid } else { 0 };
        let query = if same {
            format!("UID {}:*", self.last + 1)
        } else {
            format!("SINCE {}", imap_date(since))
        };
        let mut uids: Vec<u32> = self
            .session
            .uid_search(&query)
            .await
            .map_err(classify)?
            .into_iter()
            .filter(|uid| *uid > self.last)
            .collect();
        uids.sort_unstable();
        self.sum.ahead = u32::try_from(uids.len()).unwrap_or(u32::MAX);
        crate::log::timing_of(
            "mail.open",
            self.sum.started.elapsed(),
            &[("found", as_number(uids.len()))],
        );
        Ok(uids)
    }

    async fn through(&mut self, uids: &[u32]) -> Result<(), MailError> {
        for batch in uids.chunks(HEADS_PER_FETCH) {
            let heads = self.heads_of(batch).await?;
            for uid in batch {
                if self.look_at(*uid, heads.get(uid)).await? == Model::Away {
                    // A round cut by its time after this keeps the place all the same.
                    self.ledger.reached(&self.place());
                    return Ok(());
                }
            }
            self.ledger.reached(&self.place());
        }
        Ok(())
    }

    async fn fetch(&mut self, uids: String, items: &str) -> Result<Vec<Fetch>, MailError> {
        self.session
            .uid_fetch(uids, items)
            .await
            .map_err(classify)?
            .try_collect()
            .await
            .map_err(classify)
    }

    async fn heads_of(&mut self, batch: &[u32]) -> Result<HashMap<u32, Seen>, MailError> {
        let set: Vec<String> = batch.iter().map(u32::to_string).collect();
        let started = Instant::now();
        let fetched = self
            .fetch(
                set.join(","),
                "(UID RFC822.SIZE BODYSTRUCTURE BODY.PEEK[HEADER])",
            )
            .await?;
        crate::log::timing_of(
            "mail.heads",
            started.elapsed(),
            &[("mails", as_number(fetched.len()))],
        );
        self.sum.counts.heads += u32::try_from(fetched.len()).unwrap_or(0);
        Ok(fetched
            .iter()
            .filter_map(|fetch| {
                let header = fetch.header()?;
                Some((
                    fetch.uid?,
                    Seen {
                        size: fetch.size,
                        head: head_of(header),
                        header: header.to_vec(),
                        document: fetch.bodystructure().map(carries_document),
                    },
                ))
            })
            .collect())
    }

    /// Looks at one mail of a batch. `seen` is `None` for a mail gone since the search, which has nothing to look at.
    async fn look_at(&mut self, uid: u32, seen: Option<&Seen>) -> Result<Model, MailError> {
        let Some(seen) = seen else {
            self.pass(uid);
            return Ok(Model::There);
        };
        let head = &seen.head;
        if self.ledger.known(&head.hash)? {
            self.read_orders_of_known(uid, seen).await?;
            self.pass(uid);
            return Ok(Model::There);
        }
        let verdict = match self.verdict_of(uid, seen).await? {
            Ok(verdict) => verdict,
            Err(Unanswered::Away) => {
                self.sum.counts.waiting += self.sum.ahead;
                self.sum.ahead = 0;
                return Ok(Model::Away);
            }
            Err(Unanswered::Failed) if self.ledger.failed(&head.hash) < GIVE_UP => {
                self.sum.counts.waiting += 1;
                self.held = true;
                self.pass(uid);
                return Ok(Model::There);
            }
            Err(Unanswered::Failed) => looked(head, GAVE_UP),
        };
        self.note(&verdict)?;
        self.pass(uid);
        Ok(Model::There)
    }

    fn pass(&mut self, uid: u32) {
        if !self.held {
            self.last = uid;
        }
        self.sum.passed();
    }

    /// A mail of Amazon looked at before its orders were read is read once more for them.
    async fn read_orders_of_known(&mut self, uid: u32, seen: &Seen) -> Result<(), MailError> {
        let head = &seen.head;
        let readable =
            crate::orders::from_amazon(&head.from) && seen.size.is_some_and(|size| size <= LARGEST);
        if !readable || self.ledger.orders_read(&head.hash)? {
            return Ok(());
        }
        let fetched = self.fetch_whole(uid).await?;
        let orders = fetched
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
        self.sum.counts.orders += u32::try_from(orders.len()).unwrap_or(0);
        self.ledger.note_orders(&head.hash, &orders);
        Ok(())
    }

    /// The verdict of a mail not looked at before, or why it waits for the model.
    async fn verdict_of(
        &mut self,
        uid: u32,
        seen: &Seen,
    ) -> Result<Result<Looked, Unanswered>, MailError> {
        let head = &seen.head;
        match seen.size {
            None => return Ok(Ok(looked(head, SIZE_UNTOLD))),
            Some(size) if size > LARGEST => return Ok(Ok(looked(head, TOO_LARGE))),
            Some(_) => {}
        }
        if !self.is_worth_its_body(uid, seen).await? {
            return Ok(Ok(looked(head, NO_SIGN)));
        }
        let fetched = self.fetch_whole(uid).await?;
        let Some(raw) = fetched.first().and_then(|fetch| fetch.body()) else {
            return Ok(Ok(looked(head, UNREADABLE)));
        };
        let started = Instant::now();
        let mut asking = Asking {
            model: self.model,
            asked: &mut self.sum.counts.asked,
        };
        let verdict = judge(&mut asking, head, raw, &|code| {
            self.ledger.paid_before(code)
        });
        crate::log::timing("mail.judge", started.elapsed());
        verdict
    }

    /// Fetched whole is only what can be an invoice: a part that can be one, a word of an invoice, or a sender code
    /// reads. Where the server told no structure, anything but text may carry a PDF. A mail with only a broad word
    /// is judged by the start of its text.
    async fn is_worth_its_body(&mut self, uid: u32, seen: &Seen) -> Result<bool, MailError> {
        let head = &seen.head;
        let read_by_code =
            crate::orders::from_amazon(&head.from) || head.from.to_lowercase().contains("paypal");
        if seen.document.unwrap_or(head.attached) || names_invoice_itself(head) || read_by_code {
            return Ok(true);
        }
        if !names_invoice(head) {
            return Ok(false);
        }
        let started = Instant::now();
        let peeked = self
            .fetch(uid.to_string(), &format!("(UID BODY.PEEK[TEXT]<0.{PEEK}>)"))
            .await?;
        let start = peeked
            .first()
            .and_then(|fetch| fetch.text())
            .unwrap_or_default();
        crate::log::timing_of(
            "mail.peek",
            started.elapsed(),
            &[("bytes", as_number(start.len()))],
        );
        self.sum.counts.peeked += 1;
        Ok(text_names_invoice(&seen.header, start))
    }

    async fn fetch_whole(&mut self, uid: u32) -> Result<Vec<Fetch>, MailError> {
        let started = Instant::now();
        let fetched = self.fetch(uid.to_string(), "(UID BODY.PEEK[])").await?;
        let bytes = fetched
            .first()
            .and_then(|fetch| fetch.body())
            .map_or(0, <[u8]>::len);
        self.sum.whole_was_fetched(started, bytes);
        Ok(fetched)
    }

    fn note(&mut self, verdict: &Looked) -> Result<(), MailError> {
        let started = Instant::now();
        self.ledger.note(verdict)?;
        crate::log::timing("mail.note", started.elapsed());
        self.sum.counts.looked += 1;
        self.sum.counts.orders += u32::try_from(verdict.orders.len()).unwrap_or(0);
        if verdict.files.is_empty() {
            self.sum.counts.left_out += 1;
        } else {
            self.sum.counts.taken += 1;
        }
        Ok(())
    }
}

/// "26.11.2026" of an RFC 3339 time, "2026-11-26T10:15:00+01:00". Empty for a text that is none.
fn day_of_rfc(time: &str) -> String {
    let day = time.get(..ISO_DAY_LETTERS).unwrap_or("");
    let mut parts = day.split('-');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(year), Some(month), Some(day)) => format!("{day}.{month}.{year}"),
        _ => String::new(),
    }
}

/// A date as `SEARCH SINCE` takes it, `1-Nov-2026`.
pub fn imap_date(date: jiff::civil::Date) -> String {
    let month = MONTHS[usize::try_from(date.month() - 1).unwrap_or(0)];
    format!("{}-{month}-{}", date.day(), date.year())
}

#[cfg(test)]
mod tests;
