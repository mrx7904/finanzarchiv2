//! Measures a reader on a corpus: per kind and field, how many values it got right.
//!
//!   cargo run --release --example measure -- --corpus ../fixtures/synthetic
//!
//! With `CORPUS_PRIVATE` set, the readers `text-layer`, `kind`, `code` and `e-invoice` measure the owner's documents
//! in that folder too, and their result goes only to `measurements/private/`, which git ignores. The other readers of
//! the corpus (`statements`, `model`, `image`) take the owner's archive by `--archive` where they can. A result holds
//! counts, never a value. A reader that is not in `READERS`, and a copy (`--archive`, `--files`) the reader has no
//! measurement of, are refused with what there is. Only the readers that read a PDF open PDFium.
//!
//! Readers: `text-layer` (a field counts as right when its printed value stands in a line of the text
//! PDFium reads, the floor for every reader of stage 2), `kind`, `code` and `e-invoice` (the XML an
//! invoice carries). `--archive <db>` counts on a copy of the owner's database, `--files <folder>`
//! counts the e-invoices among the PDFs of a copy of the owner's files. Both write to `private/`.
//! `--reader model --model <name>` asks the local model at `OLLAMA_HOST` for every field, within
//! 14 minutes, and unloads it afterwards. `--reader image --model <name> --width <px>` reads the
//! scans of the corpus as page images. `--reader checks --archive <copy>` runs the stages `read` to
//! `checked` on a writable copy of the archive and counts what is filed and why the rest waits.
//! `--reader mail --archive <copy> --days <n>` runs one round through each mailbox of the copy over
//! the last days, read only, with the app passwords of the keychain, and counts the verdicts.
//! `--reader commands --archive <copy> [--files <folder of PDFs> --count 200]` times the commands the views call at
//! start on the reading connection, and with `--files` the longest wait for the lock while that many copies are
//! imported, and whether the import ended within its 1 200 s. A time or a count that failed is null, never a number.
//! `--reader timing --log <finanzarchiv.log>` sums the timing lines of the app's log: per step how often and
//! how long, the time per mail of the rounds with and without the intake beside them, the waits for the model and the
//! lock. `--reader waiting --archive <copy>` counts the documents in "Prüfen" by reason and source. Both print their
//! result, write it to `private/` and need neither PDFium nor the model.
//! `--reader chat` asks the chat the set of questions of `chat::set` on the corpus, read into an archive of its own,
//! and writes questions, answers and counts to `measurements/`; with `--archive <copy>` it asks a copy of the owner's
//! archive and writes the counts alone to `private/`. `--think on` or `--think off` sets the thinking of the model, by
//! default the one the chat runs with, and a run with thinking writes its result beside the other. The questions are
//! asked on the day of `--today`, else on the day the corpus names in `corpus.json`, else on the local day.
//! `--part 1/2` asks every second chain from the first, a run of its own within the budget. `--set <file>` asks the
//! held-out set of that file on the corpus in place of the set made of it, and keeps no question and no answer.

#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "an example speaks on the console, the app does not"
)]

mod archive;
mod categories;
mod chat;
mod checks;
mod mail;
mod model;
mod open;
mod statements;
mod tally;
mod text;
mod timing;

use std::path::{Path, PathBuf};

use finanzarchiv2_lib::pdf::{self, Pdfium};
use finanzarchiv2_lib::readers;
use serde_json::json;

use crate::model::{Source, Vision};
use crate::tally::{Tallies, report, write};

/// The copies of PDFs imported by `--reader commands` without `--count`.
const IMPORTED_COPIES: usize = 200;
/// The days of mail `--reader mail` reads without `--days`.
const MAIL_DAYS: i64 = 30;
/// The reader without `--reader`.
const DEFAULT_READER: &str = "text-layer";

/// A reader, and which copies of the owner's data it measures: a database by `--archive`, a folder by `--files`.
struct Reader {
    name: &'static str,
    archive: bool,
    files: bool,
}

/// Every reader of the command.
const READERS: [Reader; 23] = [
    Reader {
        name: "text-layer",
        archive: false,
        files: false,
    },
    Reader {
        name: "kind",
        archive: true,
        files: false,
    },
    Reader {
        name: "code",
        archive: true,
        files: false,
    },
    Reader {
        name: "e-invoice",
        archive: false,
        files: true,
    },
    Reader {
        name: "statements",
        archive: true,
        files: false,
    },
    Reader {
        name: "model",
        archive: true,
        files: false,
    },
    Reader {
        name: "image",
        archive: false,
        files: false,
    },
    Reader {
        name: "timing",
        archive: false,
        files: false,
    },
    Reader {
        name: "waiting",
        archive: true,
        files: false,
    },
    Reader {
        name: "accounts",
        archive: true,
        files: false,
    },
    Reader {
        name: "page-timing",
        archive: true,
        files: true,
    },
    Reader {
        name: "commands",
        archive: true,
        files: true,
    },
    Reader {
        name: "documents-list",
        archive: true,
        files: false,
    },
    Reader {
        name: "chat",
        archive: true,
        files: false,
    },
    Reader {
        name: "hints",
        archive: true,
        files: false,
    },
    Reader {
        name: "balances",
        archive: true,
        files: false,
    },
    Reader {
        name: "salary",
        archive: true,
        files: false,
    },
    Reader {
        name: "recurring",
        archive: true,
        files: false,
    },
    Reader {
        name: "categories",
        archive: false,
        files: false,
    },
    Reader {
        name: "mail",
        archive: true,
        files: false,
    },
    Reader {
        name: "downloads",
        archive: false,
        files: true,
    },
    Reader {
        name: "csv",
        archive: false,
        files: true,
    },
    Reader {
        name: "checks",
        archive: true,
        files: false,
    },
];

fn main() {
    let args = Args(std::env::args().collect());
    if let Some(refused) = refusal(&args) {
        eprintln!("{refused}");
        std::process::exit(1);
    }
    let out = PathBuf::from(args.value("--out").unwrap_or_else(|| "measurements".into()));
    let reader = args.reader();
    if measure_without_pdf(&args, &reader, &out) {
        return;
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdfium");
    let Ok(pdfium) = pdf::init(&[pdf::platform_folder(&root)]) else {
        eprintln!("PDFium fehlt, bitte `node scripts/fetch-pdfium.mjs` ausführen");
        std::process::exit(1);
    };
    if measure_copy(&args, &reader, pdfium, &out) {
        return;
    }
    measure_corpus(&args, &reader, pdfium, &out);
}

/// Why the command does not measure what `args` ask: a reader that is not there, or a copy it has no measurement of.
fn refusal(args: &Args) -> Option<String> {
    let name = args.reader();
    let Some(reader) = READERS.iter().find(|reader| reader.name == name) else {
        let names: Vec<&str> = READERS.iter().map(|reader| reader.name).collect();
        return Some(format!(
            "Den Leser {name} gibt es nicht. Es gibt: {}",
            names.join(", ")
        ));
    };
    if let Some(copy) = args.value("--archive") {
        if !reader.archive {
            return Some(format!(
                "--reader {name} misst keine Kopie des Archivs, --archive gilt hier nicht"
            ));
        }
        // Opening a path that is not there would create an empty archive and measure nothing.
        if !Path::new(&copy).is_file() {
            return Some(format!("Die Kopie des Archivs {copy} gibt es nicht"));
        }
    }
    if let Some(refused) = refusal_of_chat_flags(args, name.as_str()) {
        return Some(refused);
    }
    if args.value("--files").is_some() && !reader.files {
        return Some(format!(
            "--reader {name} misst keinen Ordner von Dateien, --files gilt hier nicht"
        ));
    }
    None
}

/// Why the flags of the chat's measurement do not fit: they are given to another reader, or the held-out set, written
/// for the corpus, is to ask a copy.
fn refusal_of_chat_flags(args: &Args, name: &str) -> Option<String> {
    let given = |flag: &str| args.value(flag).is_some();
    if name != "chat" && ["--set", "--part", "--today"].into_iter().any(given) {
        return Some(format!(
            "--set, --part und --today gelten nur für --reader chat, nicht für --reader {name}"
        ));
    }
    if given("--set") && given("--archive") {
        return Some(
            "Der zurückgehaltene Satz ist für den Korpus geschrieben, --archive gilt mit --set nicht".into(),
        );
    }
    None
}

struct Args(Vec<String>);

impl Args {
    fn value(&self, flag: &str) -> Option<String> {
        self.0
            .iter()
            .position(|arg| arg == flag)
            .and_then(|index| self.0.get(index + 1))
            .cloned()
    }

    fn reader(&self) -> String {
        self.value("--reader")
            .unwrap_or_else(|| DEFAULT_READER.into())
    }

    /// The word after `flag`, which `reader` needs. Ends the command with what is missing when it is not there.
    fn required(&self, flag: &str, reader: &str, what: &str) -> String {
        let Some(value) = self.value(flag) else {
            eprintln!("--reader {reader} braucht {flag} {what}");
            std::process::exit(1);
        };
        value
    }

    fn archive(&self, reader: &str) -> String {
        self.required("--archive", reader, "<Kopie der Datenbank>")
    }

    /// The thinking of the chat by `--think on` or `--think off`, else the one the chat runs with.
    fn think(&self) -> finanzarchiv2_lib::ollama::Think {
        use finanzarchiv2_lib::ollama::Think;
        match self.value("--think").as_deref() {
            Some("on") => Think::On,
            Some("off") => Think::Off,
            Some(level) => Think::Level(level.to_owned()),
            None => finanzarchiv2_lib::chat::THINKING.clone(),
        }
    }

    /// What `--reader chat` asks of `source`. Ends the command where `--today` or `--part` cannot be read.
    fn chat<'a>(&self, source: Source<'a>) -> chat::Measured<'a> {
        let today = self.value("--today").map(|day| {
            day.parse().unwrap_or_else(|_| {
                eprintln!("--today braucht einen Tag wie 2025-04-14, nicht {day}");
                std::process::exit(1);
            })
        });
        let part = self.value("--part").map_or(chat::Part::WHOLE, |part| {
            chat::Part::parsed(&part).unwrap_or_else(|| {
                eprintln!("--part braucht einen Teil wie 1/2, nicht {part}");
                std::process::exit(1);
            })
        });
        chat::Measured {
            model_name: self.model_name(),
            source,
            think: self.think(),
            today,
            part,
            held_out: self.value("--set").map(PathBuf::from),
        }
    }

    fn model_name(&self) -> String {
        self.value("--model")
            .unwrap_or_else(|| readers::model::default_model().into())
    }

    fn number<T: std::str::FromStr>(&self, flag: &str, fallback: T) -> T {
        self.value(flag)
            .and_then(|value| value.parse().ok())
            .unwrap_or(fallback)
    }
}

/// The readers that read no PDF: of the log, of a copy of the archive, of the model and of CSV files. Whether `reader`
/// was one of them.
fn measure_without_pdf(args: &Args, reader: &str, out: &Path) -> bool {
    let files = args.value("--files").map(PathBuf::from);
    let copy = args.value("--archive");
    match reader {
        "timing" => {
            let log = args.required("--log", reader, "<finanzarchiv.log>");
            timing::measure_timing(Path::new(&log), out);
        }
        "waiting" => timing::measure_waiting(Path::new(&args.archive(reader)), out),
        "accounts" => archive::measure_accounts(Path::new(&args.archive(reader)), out),
        // With `--files` the commands are timed beside an import, which reads its PDFs.
        "commands" if files.is_none() => {
            let database = args.archive(reader);
            timing::measure_commands(Path::new(&database), None, 0, out);
        }
        "documents-list" => timing::measure_documents_list(Path::new(&args.archive(reader)), out),
        "chat" if copy.is_some() => {
            let database = args.archive(reader);
            chat::measure_chat(&args.chat(Source::Archive(Path::new(&database))), out);
        }
        "hints" => archive::measure_hints(Path::new(&args.archive(reader)), out),
        "balances" => archive::measure_balances(Path::new(&args.archive(reader)), out),
        "salary" => archive::measure_salary(Path::new(&args.archive(reader)), out),
        "recurring" => archive::measure_recurring(Path::new(&args.archive(reader)), out),
        "categories" => categories::measure_categories(&args.model_name(), out),
        "mail" => {
            let database = args.archive(reader);
            let days = args.number("--days", MAIL_DAYS);
            mail::measure_mail(&args.model_name(), Path::new(&database), days, out);
        }
        "csv" => {
            let folder = args.required("--files", reader, "<Ordner mit Kopien der CSV-Dateien>");
            statements::measure_csv(Path::new(&folder), out);
        }
        _ => return false,
    }
    true
}

/// The readers of a copy of the owner's archive or files that read its PDFs. Whether `reader` was one of them.
fn measure_copy(args: &Args, reader: &str, pdfium: &Pdfium, out: &Path) -> bool {
    let files = args.value("--files").map(PathBuf::from);
    match reader {
        "page-timing" => {
            let database = args.archive(reader);
            timing::measure_page_timing(pdfium, Path::new(&database), files.as_deref(), out);
        }
        "commands" => {
            let database = args.archive(reader);
            let count = args.number("--count", IMPORTED_COPIES);
            timing::measure_commands(Path::new(&database), files.as_deref(), count, out);
        }
        "downloads" => {
            let folder = args.required("--files", reader, "<Ordner>");
            mail::measure_downloads(pdfium, &args.model_name(), Path::new(&folder), out);
        }
        "checks" => {
            let model_name = args.model_name();
            let database = args.archive(reader);
            checks::measure_checks(pdfium, &model_name, Path::new(&database), out);
        }
        _ => return false,
    }
    true
}

/// The readers of the corpus, and the e-invoices, kinds and codes of a copy.
fn measure_corpus(args: &Args, reader: &str, pdfium: &Pdfium, out: &Path) {
    let corpus = PathBuf::from(
        args.value("--corpus")
            .unwrap_or_else(|| "fixtures/synthetic".into()),
    );
    let corpus = corpus.as_path();
    let archive = args.value("--archive");
    let source = archive
        .as_deref()
        .map_or(Source::Corpus(corpus), |database| {
            Source::Archive(Path::new(database))
        });
    match reader {
        "statements" => return statements::measure_statements(pdfium, &source, out),
        "image" => {
            let model_name = args.model_name();
            let vision = Vision {
                model_name: &model_name,
                width: args.number("--width", readers::image::WIDTH),
            };
            return model::measure_image(pdfium, &vision, corpus, out);
        }
        "model" => return model::run_model(pdfium, &args.model_name(), source, out),
        "chat" => return chat::measure_chat(&args.chat(source), out),
        _ => {}
    }
    if let Some(files) = args.value("--files") {
        let mut result = report("files", &text::files_e_invoice(pdfium, Path::new(&files)));
        result["reader"] = json!("e-invoice");
        write(&out.join("private").join("files-e-invoice.json"), &result);
    } else if let Some(database) = archive {
        let tallies = if reader == "code" {
            text::archive_code(Path::new(&database))
        } else {
            text::archive_kinds(Path::new(&database))
        };
        let mut result = report("archive", &tallies);
        result["reader"] = json!(reader);
        write(
            &out.join("private").join(format!("archive-{reader}.json")),
            &result,
        );
    } else {
        measure_text(pdfium, reader, corpus, out);
    }
}

/// A reader without a model on the corpus, and on the owner's documents of `CORPUS_PRIVATE` when it is set.
fn measure_text(pdfium: &Pdfium, reader: &str, corpus: &Path, out: &Path) {
    let run = |corpus: &Path| -> Tallies {
        match reader {
            "kind" => text::measure_kind(pdfium, corpus),
            "code" => text::measure_code(pdfium, corpus),
            "e-invoice" => text::measure_e_invoice(pdfium, corpus),
            _ => text::measure_text_layer(pdfium, corpus),
        }
    };
    let mut result = report("synthetic", &run(corpus));
    result["reader"] = json!(reader);
    write(&out.join(format!("synthetic-{reader}.json")), &result);
    if let Some(private) = std::env::var_os("CORPUS_PRIVATE").filter(|value| !value.is_empty()) {
        let mut result = report("private", &run(Path::new(&private)));
        result["reader"] = json!(reader);
        write(
            &out.join("private").join(format!("private-{reader}.json")),
            &result,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> Args {
        Args(
            std::iter::once("measure")
                .chain(words.iter().copied())
                .map(String::from)
                .collect(),
        )
    }

    #[test]
    fn an_unknown_reader_is_refused_with_the_list_of_readers() {
        let refused = refusal(&args(&["--reader", "text-lyaer"])).unwrap_or_default();
        assert!(
            refused.contains("text-layer")
                && refused.contains("statements")
                && refused.contains("timing"),
            "{refused}"
        );
    }

    #[test]
    fn a_copy_the_reader_has_no_measurement_of_is_refused() {
        assert!(refusal(&args(&["--reader", "text-layer", "--archive", "copy.db"])).is_some());
        assert!(refusal(&args(&["--reader", "e-invoice", "--archive", "copy.db"])).is_some());
        assert!(refusal(&args(&["--reader", "code", "--files", "folder"])).is_some());
        assert!(refusal(&args(&["--reader", "hints", "--files", "folder"])).is_some());
    }

    #[test]
    fn the_flags_of_the_chat_are_refused_for_another_reader_and_the_held_out_set_for_a_copy() {
        assert!(refusal(&args(&["--reader", "kind", "--part", "1/2"])).is_some());
        assert!(refusal(&args(&["--reader", "text-layer", "--set", "satz.json"])).is_some());
        assert_eq!(
            refusal(&args(&[
                "--reader",
                "chat",
                "--part",
                "1/2",
                "--set",
                "satz.json"
            ])),
            None
        );
        let dir = tempfile::tempdir().unwrap();
        let copy = dir.path().join("copy.db");
        std::fs::write(&copy, b"").unwrap();
        let copy = copy.to_str().unwrap();
        assert!(
            refusal(&args(&[
                "--reader",
                "chat",
                "--archive",
                copy,
                "--set",
                "satz.json"
            ]))
            .is_some()
        );
    }

    #[test]
    fn a_copy_that_is_not_there_is_named_and_refused() {
        let refused = refusal(&args(&["--reader", "kind", "--archive", "fehlt/copy.db"]));
        assert_eq!(
            refused.as_deref(),
            Some("Die Kopie des Archivs fehlt/copy.db gibt es nicht")
        );
    }

    #[test]
    fn a_copy_the_reader_measures_is_taken() {
        let dir = tempfile::tempdir().unwrap();
        let copy = dir.path().join("copy.db");
        std::fs::write(&copy, b"").unwrap();
        let copy = copy.to_str().unwrap();
        assert_eq!(refusal(&args(&[])), None);
        assert_eq!(
            refusal(&args(&["--reader", "kind", "--archive", copy])),
            None
        );
        assert_eq!(
            refusal(&args(&["--reader", "e-invoice", "--files", "folder"])),
            None
        );
        assert_eq!(
            refusal(&args(&[
                "--reader",
                "commands",
                "--archive",
                copy,
                "--files",
                "folder"
            ])),
            None
        );
    }
}
