//! The readers by the local model: on the text of the corpus or of a copy of the archive, and on the page images of
//! the scans. Each within the GPU budget, the model unloaded after.

use std::fs;
use std::path::Path;

use finanzarchiv2_lib::ollama::LocalModel;
use finanzarchiv2_lib::pdf::Pdfium;
use finanzarchiv2_lib::{documents, kinds, ollama, readers};
use serde_json::{Value, json};

use crate::open::{
    MODEL_BUDGET, OUT_OF_TIME, document_ids, input_of, model_or_exit, open_read_only, unload,
};
use crate::tally::{Tallies, count, count_fields, documents, reader_lines, report, write};

/// Where a measurement reads: the generated corpus, or a copy of the owner's database.
pub enum Source<'a> {
    Corpus(&'a Path),
    Archive(&'a Path),
}

/// The model of the vision reader and the width its pages are rendered at, in pixels.
pub struct Vision<'a> {
    pub model_name: &'a str,
    pub width: u32,
}

#[derive(Default)]
struct ModelRun {
    tallies: Tallies,
    documents: u32,
    seconds: f64,
    findings: u32,
    stopped: Option<String>,
}

impl ModelRun {
    /// Asks the model for every field of the kind. `None` ends the run: the budget is spent or Ollama does not
    /// answer.
    fn ask(
        &mut self,
        model: &ollama::Ollama,
        started: std::time::Instant,
        kind: kinds::Kind,
        lines: &[readers::Line],
    ) -> Option<Vec<readers::Value>> {
        if started.elapsed() > MODEL_BUDGET {
            self.stopped = Some(OUT_OF_TIME.into());
            return None;
        }
        let asked = std::time::Instant::now();
        let read = readers::model::ask(model, kind, readers::model::fields_of(kind), lines);
        self.seconds += asked.elapsed().as_secs_f64();
        self.documents += 1;
        match read {
            Ok(read) => {
                self.findings += u32::try_from(read.findings.len()).unwrap_or(u32::MAX);
                Some(read.values)
            }
            Err(error) if error.should_wait() => {
                self.stopped = Some(error.to_string());
                None
            }
            Err(_) => {
                self.findings += 1;
                Some(Vec::new())
            }
        }
    }

    /// The result of the run, its line of times printed under the tallies.
    fn result(&self, name: &str, model: &ollama::Ollama, gpu: Option<u64>) -> Value {
        let mut result = report(name, &self.tallies);
        let per_document = if self.documents == 0 {
            0.0
        } else {
            self.seconds / f64::from(self.documents)
        };
        let memory = gpu.map_or_else(
            || "?".to_owned(),
            |bytes| format!("{:.1} GB", bytes as f64 / 1e9),
        );
        println!(
            "  {} Dokumente, {per_document:.1} s je Dokument, {} Befunde, GPU {memory}",
            self.documents, self.findings
        );
        result["reader"] = json!("model");
        result["model"] = json!(model.name());
        result["documents"] = json!(self.documents);
        result["seconds_per_document"] = json!((per_document * 10.0).round() / 10.0);
        result["findings"] = json!(self.findings);
        result["gpu_bytes"] = json!(gpu);
        result["stopped"] = json!(self.stopped);
        result
    }
}

/// The reader `model` on the corpus or on a copy of the archive: writes the result and unloads the model.
pub fn run_model(pdfium: &Pdfium, model_name: &str, source: Source, out: &Path) {
    let model = model_or_exit(model_name);
    let (name, path, (run, gpu)) = match source {
        Source::Archive(database) => (
            "archive",
            out.join("private")
                .join(format!("archive-model-{}.json", file_part(model_name))),
            archive_model(&model, database),
        ),
        Source::Corpus(corpus) => (
            "synthetic",
            out.join(format!("synthetic-model-{}.json", file_part(model_name))),
            measure_model(pdfium, &model, corpus),
        ),
    };
    unload(&model, model_name);
    let result = run.result(name, &model, gpu);
    if let Some(reason) = &run.stopped {
        eprintln!("Abgebrochen: {reason}");
    }
    write(&path, &result);
}

/// Every field of each document with text, right when it equals the truth as printed.
fn measure_model(
    pdfium: &Pdfium,
    model: &ollama::Ollama,
    corpus: &Path,
) -> (ModelRun, Option<u64>) {
    let started = std::time::Instant::now();
    let mut run = ModelRun::default();
    let mut gpu = None;
    for (pdf, truth) in documents(corpus) {
        let kind = kinds::Kind::from_code(truth["kind"].as_str().unwrap_or("unknown"));
        if !truth["text_layer"].as_bool().unwrap_or(true)
            || readers::model::fields_of(kind).is_empty()
        {
            continue;
        }
        let Some(found) = run.ask(model, started, kind, &reader_lines(pdfium, &pdf)) else {
            break;
        };
        gpu = gpu.or_else(|| model.loaded_bytes());
        count_fields(&mut run.tallies, kind.code(), &truth, &found);
    }
    (run, gpu)
}

/// How often the model finds each field in a copy of the owner's database, and how often it agrees with code where
/// both found one. Counts only.
fn archive_model(model: &ollama::Ollama, database: &Path) -> (ModelRun, Option<u64>) {
    let started = std::time::Instant::now();
    let mut run = ModelRun::default();
    let mut gpu = None;
    let Ok(conn) = open_read_only(database) else {
        return (run, gpu);
    };
    for id in document_ids(&conn) {
        let texts = documents::lines_of(&conn, id).unwrap_or_default();
        let kind = kinds::classify(texts.iter().map(String::as_str)).kind;
        if readers::model::fields_of(kind).is_empty() {
            continue;
        }
        let input = input_of(kind, readers::lines_of(&conn, id).unwrap_or_default());
        let by_code: Vec<readers::Value> = readers::for_kind(kind)
            .iter()
            .flat_map(|reader| reader.read(&input))
            .collect();
        let Some(by_model) = run.ask(model, started, kind, &input.lines) else {
            break;
        };
        gpu = gpu.or_else(|| model.loaded_bytes());
        for field in readers::model::fields_of(kind)
            .iter()
            .map(|field| field.name)
        {
            let mine = by_model.iter().find(|value| value.field == field);
            let code = by_code.iter().find(|value| value.field == field);
            count(
                &mut run.tallies,
                format!("{}.{field} found", kind.code()),
                mine.is_some(),
            );
            if let (Some(mine), Some(code)) = (mine, code) {
                count(
                    &mut run.tallies,
                    format!("{}.{field} agrees with code", kind.code()),
                    mine.value == code.value,
                );
            }
        }
    }
    (run, gpu)
}

/// A model name as part of a file name: what is no letter, digit or point becomes "-".
pub fn file_part(model: &str) -> String {
    model
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// The reader `image` on the scans of the corpus: the vision model names the kind and reads every field of it from
/// the page images at the given width.
pub fn measure_image(pdfium: &Pdfium, vision: &Vision, corpus: &Path, out: &Path) {
    let model = model_or_exit(vision.model_name);
    let started = std::time::Instant::now();
    let mut run = ModelRun::default();
    let mut gpu = None;
    let mut page_count = 0_u32;
    for (pdf, truth) in documents(corpus) {
        if truth["text_layer"].as_bool().unwrap_or(true) {
            continue;
        }
        if started.elapsed() > MODEL_BUDGET {
            run.stopped = Some(OUT_OF_TIME.into());
            break;
        }
        let bytes = fs::read(&pdf).unwrap_or_default();
        let pngs = readers::image::pages_of(pdfium, &bytes, documents::FileType::Pdf, vision.width);
        page_count += u32::try_from(pngs.len()).unwrap_or(0);
        let Some(read) = read_images(&mut run, &model, &pngs) else {
            break;
        };
        gpu = gpu.or_else(|| model.loaded_bytes());
        run.findings += u32::try_from(read.findings.len()).unwrap_or(0);
        let expected_kind = truth["kind"].as_str().unwrap_or("unknown");
        count(
            &mut run.tallies,
            format!("{expected_kind}.kind"),
            read.kind.map(kinds::Kind::code) == Some(expected_kind),
        );
        count_fields(&mut run.tallies, expected_kind, &truth, &read.values);
    }
    unload(&model, vision.model_name);
    let mut result = run.result("synthetic", &model, gpu);
    result["reader"] = json!("image");
    result["width"] = json!(vision.width);
    result["pages"] = json!(page_count);
    if let Some(reason) = &run.stopped {
        eprintln!("Abgebrochen: {reason}");
    }
    write(
        &out.join(format!(
            "synthetic-image-{}-{}.json",
            file_part(vision.model_name),
            vision.width
        )),
        &result,
    );
}

/// What the model read from the page images of one document, timed into `run`. `None` ends the run: Ollama does not
/// answer.
fn read_images(
    run: &mut ModelRun,
    model: &ollama::Ollama,
    pngs: &[Vec<u8>],
) -> Option<readers::image::Read> {
    let asked = std::time::Instant::now();
    let read = readers::image::ask(model, None, &[], pngs);
    run.seconds += asked.elapsed().as_secs_f64();
    run.documents += 1;
    match read {
        Ok(read) => Some(read),
        Err(error) if error.should_wait() => {
            run.stopped = Some(error.to_string());
            None
        }
        Err(_) => {
            run.findings += 1;
            Some(readers::image::Read::default())
        }
    }
}
