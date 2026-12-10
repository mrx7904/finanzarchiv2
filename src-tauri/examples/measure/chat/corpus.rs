//! The generated corpus read into an archive of its own, as the app reads files handed to it: the intake files every
//! PDF without the model, then the reader's model gives the parties their categories, as it does in the background.
//! The chat's model may be another, so every model of the chat is asked on the same archive.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use finanzarchiv2_lib::archive::{self, Opened};
use finanzarchiv2_lib::{categorize, documents, intake, ollama, pdf};

/// How long the intake may take for the corpus, and how often it is asked whether it ended.
const INTAKE_MOST: Duration = Duration::from_secs(300);
const INTAKE_ASKED_EVERY: Duration = Duration::from_millis(200);
/// How long the workers of the intake may take to stop once the corpus is read.
const WORKERS_STOP_WITHIN: Duration = Duration::from_secs(30);
/// The parties one pass of the categories asks, more than the corpus holds.
const PARTIES_PER_PASS: u32 = 200;

/// The archive in `dir`. Ends the command where it cannot be made or the corpus not read.
pub fn read_into_archive(corpus: &Path, dir: &Path) -> PathBuf {
    let path = dir.join(archive::FILE_NAME);
    let Ok(opened) = archive::open(&path, jiff::Timestamp::now()) else {
        eprintln!("Das Archiv für den Korpus ließ sich nicht anlegen");
        std::process::exit(1);
    };
    let archive = Arc::new(Mutex::new(opened));
    if !read_corpus(&archive, corpus) {
        eprintln!(
            "Der Korpus wurde nicht in {} s gelesen",
            INTAKE_MOST.as_secs()
        );
        std::process::exit(1);
    }
    let reader_name = finanzarchiv2_lib::readers::model::default_model();
    let reader = crate::open::model_or_exit(reader_name);
    give_categories(&archive, &reader);
    crate::open::unload(&reader, reader_name);
    path
}

/// Whether every PDF of the corpus went through the intake in time.
fn read_corpus(archive: &Arc<Mutex<Opened>>, corpus: &Path) -> bool {
    let pdfs: Vec<PathBuf> = documents::expand(&[corpus.to_path_buf()])
        .into_iter()
        .filter(|path| path.extension().is_some_and(|extension| extension == "pdf"))
        .collect();
    let intake = intake::Intake::new(Arc::clone(archive), Box::new(|| {}));
    intake.start(1, pdf::engine().ok());
    if intake.enqueue(&pdfs, documents::Source::Dialog).is_err() {
        return false;
    }
    let started = Instant::now();
    let mut done = false;
    while !done && started.elapsed() < INTAKE_MOST {
        std::thread::sleep(INTAKE_ASKED_EVERY);
        done = crate::timing::import_done(archive);
    }
    // Workers that do not stop in time hold no job any more, the corpus is read.
    let _ = intake.end(WORKERS_STOP_WITHIN);
    done
}

/// The model asked for the category of each party, as the app's background pass does. A pass the model does not
/// answer leaves the parties without one, which the questions of categories then leave out.
fn give_categories(archive: &Mutex<Opened>, model: &ollama::Ollama) {
    while let Ok(Some(asked)) = categorize::pass(archive, model, PARTIES_PER_PASS) {
        if asked == 0 {
            break;
        }
    }
}
