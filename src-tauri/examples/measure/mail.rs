//! What is taken from the downloads and from the mailboxes, read only: each verdict of the core counted.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use finanzarchiv2_lib::mail::{self, round, secrets::Secrets};
use finanzarchiv2_lib::ollama::{self, LocalModel};
use finanzarchiv2_lib::pdf::Pdfium;
use serde_json::json;

use crate::open::{MODEL_BUDGET, OUT_OF_TIME, open_read_only};
use crate::tally::{Tallies, count, report, write};

/// The selector of the downloads on a folder: for each file at its top level, taken or left out and why. Within the
/// GPU budget, the model unloaded after.
pub fn measure_downloads(pdfium: &Pdfium, model_name: &str, folder: &Path, out: &Path) {
    let model = ollama::Ollama::from_env(model_name).ok();
    let started = std::time::Instant::now();
    let mut tallies = Tallies::new();
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && finanzarchiv2_lib::folders::wanted(path))
        .collect();
    files.sort();
    let mut stopped = None;
    for path in &files {
        if started.elapsed() > MODEL_BUDGET {
            stopped = Some(OUT_OF_TIME);
            break;
        }
        let verdict = finanzarchiv2_lib::downloads::select(
            Some(pdfium),
            model.as_ref().map(|model| model as &dyn LocalModel),
            path,
        );
        // The reason without the kind's word, so the count groups by the way of the decision.
        let reason = verdict
            .reason
            .split(" (")
            .next()
            .unwrap_or(&verdict.reason)
            .to_owned();
        let how = if verdict.take {
            format!(
                "taken: {}",
                verdict
                    .reason
                    .trim_start_matches("Aus den Downloads übernommen ")
                    .trim_matches(['(', ')', '.'])
            )
        } else {
            format!("left: {reason}")
        };
        count(&mut tallies, how, true);
    }
    unload_quietly(model.as_ref());
    let mut result = report("downloads", &tallies);
    result["reader"] = json!("downloads");
    result["files"] = json!(files.len());
    result["seconds"] = json!(started.elapsed().as_secs());
    result["stopped"] = json!(stopped);
    println!(
        "  {} Dateien, {} s",
        files.len(),
        started.elapsed().as_secs()
    );
    write(&out.join("private").join("files-downloads.json"), &result);
}

#[derive(Default)]
struct Rounds {
    asked: u32,
    waiting: u32,
    failed: u32,
    stopped: Option<&'static str>,
}

/// One round through each mailbox of a copy of the owner's database over the last days, read only: the addresses
/// from the copy, the app passwords from the keychain. Nothing is staged or kept. Within the GPU budget, the model
/// unloaded after.
pub fn measure_mail(model_name: &str, database: &Path, days: i64, out: &Path) {
    let mailboxes = mailboxes_of(database);
    let model = ollama::Ollama::from_env(model_name).ok();
    let started = std::time::Instant::now();
    let since = days_ago(days);
    let tallies: RefCell<Tallies> = RefCell::default();
    let note = |key: String| count(&mut tallies.borrow_mut(), key, true);
    let runtime = runtime_or_exit();
    let mut rounds = Rounds::default();
    for mailbox in &mailboxes {
        let Ok(Some(password)) = mail::secrets::Keychain.get(mailbox) else {
            rounds.failed += 1;
            continue;
        };
        let left = MODEL_BUDGET.saturating_sub(started.elapsed());
        let outcome = runtime.block_on(async {
            tokio::time::timeout(left, async {
                let stream = mail::connect_gmail().await?;
                round::read(
                    stream,
                    mailbox,
                    &password,
                    &round::Place::default(),
                    since,
                    model.as_ref().map(|model| model as &dyn LocalModel),
                    &mut MeasureBook {
                        note: &note,
                        codes: Vec::new(),
                    },
                )
                .await
            })
            .await
        });
        match outcome {
            Ok(Ok((_, counts))) => {
                rounds.asked += counts.asked;
                rounds.waiting += counts.waiting;
            }
            Ok(Err(_)) => rounds.failed += 1,
            Err(_) => {
                rounds.stopped = Some(OUT_OF_TIME);
                break;
            }
        }
    }
    unload_quietly(model.as_ref());
    let mut result = report("mail", &tallies.into_inner());
    result["reader"] = json!("mail");
    result["mailboxes"] = json!(mailboxes.len());
    result["days"] = json!(days);
    rounds.add_to(&mut result, started.elapsed().as_secs());
    rounds.print(mailboxes.len(), started.elapsed().as_secs());
    write(&out.join("private").join("archive-mail.json"), &result);
}

impl Rounds {
    fn print(&self, mailboxes: usize, seconds: u64) {
        println!(
            "  {mailboxes} Postfächer, {} an das Modell, {} warten, {} ohne Erfolg, {seconds} s",
            self.asked, self.waiting, self.failed
        );
    }

    fn add_to(&self, result: &mut serde_json::Value, seconds: u64) {
        result["asked_model"] = json!(self.asked);
        result["waiting"] = json!(self.waiting);
        result["failed_mailboxes"] = json!(self.failed);
        result["seconds"] = json!(seconds);
        result["stopped"] = json!(self.stopped);
    }
}

/// The day `days` before now, in UTC.
fn days_ago(days: i64) -> jiff::civil::Date {
    jiff::Timestamp::now()
        .checked_sub(jiff::SignedDuration::from_hours(24 * days))
        .unwrap_or(jiff::Timestamp::UNIX_EPOCH)
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .date()
}

fn runtime_or_exit() -> tokio::runtime::Runtime {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        eprintln!("Kein Laufzeitsystem");
        std::process::exit(1);
    };
    runtime
}

/// The verdicts are counted, whatever becomes of the model after.
fn unload_quietly(model: Option<&ollama::Ollama>) {
    if let Some(model) = model {
        let _ = model.unload();
    }
}

/// The addresses of the mailboxes of the copy. Only the addresses, so a copy of an older version of the archive
/// serves too. Ends the command when there are none.
fn mailboxes_of(database: &Path) -> Vec<String> {
    let Ok(conn) = open_read_only(database) else {
        eprintln!("Die Kopie der Datenbank ließ sich nicht öffnen");
        std::process::exit(1);
    };
    let mailboxes: Vec<String> = conn
        .prepare("SELECT address FROM mailboxes ORDER BY address")
        .and_then(|mut statement| {
            statement
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()
        })
        .unwrap_or_default();
    if mailboxes.is_empty() {
        eprintln!("Die Kopie kennt keine Postfächer");
        std::process::exit(1);
    }
    mailboxes
}

/// The ledger of a measuring round: it knows no mail, keeps nothing and counts every verdict.
struct MeasureBook<'a> {
    note: &'a dyn Fn(String),
    codes: Vec<String>,
}

impl round::Ledger for MeasureBook<'_> {
    fn known(&self, _hash: &str) -> Result<bool, mail::MailError> {
        Ok(false)
    }

    fn paid_before(&self, code: &str) -> Result<bool, mail::MailError> {
        Ok(self.codes.iter().any(|known| known == code))
    }

    fn orders_read(&self, _hash: &str) -> Result<bool, mail::MailError> {
        Ok(true)
    }

    fn note(&mut self, looked: &round::Looked) -> Result<(), mail::MailError> {
        let how = if looked.files.is_empty() {
            format!("left: {}", looked.verdict.split(" (").next().unwrap_or(""))
        } else if looked.verdict.contains("PayPal-Zahlung") {
            "taken: a PayPal payment, read by code".to_owned()
        } else if looked.verdict.contains("Text der Mail") {
            "taken: the mail as its text".to_owned()
        } else {
            "taken: PDF attachments".to_owned()
        };
        (self.note)(how);
        if looked.verdict.contains("PayPal-Zahlung") && !looked.files.is_empty() {
            (self.note)(match &looked.paypal_code {
                Some(_) => "paypal: with its transaction code".to_owned(),
                None => "paypal: without a transaction code".to_owned(),
            });
        }
        if let Some(code) = &looked.paypal_code
            && !looked.files.is_empty()
        {
            self.codes.push(code.clone());
        }
        for order in &looked.orders {
            (self.note)("amazon: orders told".to_owned());
            if order.total.is_some() {
                (self.note)("amazon: orders with their total".to_owned());
            }
        }
        Ok(())
    }

    fn note_orders(&mut self, _hash: &str, _orders: &[finanzarchiv2_lib::orders::Order]) {}
}
