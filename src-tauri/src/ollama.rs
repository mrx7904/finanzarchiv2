//! The local model on Ollama, behind the trait `LocalModel` so another runtime can
//! replace it without touching the readers (knowledge/decision-stack.md).
//!
//! Ollama is reached only at `OLLAMA_HOST`, by default `127.0.0.1:11434`, the one row for the model
//! in "Outside connections" (knowledge/conventions.md). The client is built without TLS, follows no
//! redirect and uses no proxy, so it cannot reach any other host.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

mod chat_model;
mod talk;
pub use chat_model::{Answering, answering, own_model};
pub use talk::{Call, Heard, Reply, Role, Said, Sampling, Talk, Think, ToolSpec};

pub const DEFAULT_HOST: &str = "127.0.0.1:11434";
/// The port of `DEFAULT_HOST`, for a host that names none.
const DEFAULT_PORT: u16 = 11434;
/// How long Ollama may take to accept the connection before it counts as not running.
const CONNECT_LIMIT: Duration = Duration::from_secs(2);
const STATUS_OK: u16 = 200;
const STATUS_NOT_FOUND: u16 = 404;
const STATUS_BUSY: u16 = 503;
const NANOS_PER_MS: u64 = 1_000_000;
/// How long a model stays loaded after the last document, so a game finds the GPU free soon.
pub const KEEP_ALIVE: &str = "1m";
/// How long a model stays loaded after a question while a mail round or the intake has work, so it is not
/// loaded anew for the next question. When the work ends, the model is given `KEEP_ALIVE` again (`settle`).
pub const KEEP_AT_WORK: &str = "5m";
/// The longest one answer may take before the job waits for the model.
pub const ANSWER_LIMIT: Duration = Duration::from_secs(180);

/// Why the model gave no answer. German, for the owner.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    #[error("Ollama antwortet nicht unter {0}. Ist Ollama gestartet?")]
    Unreachable(String),
    #[error("Ollama hat nicht rechtzeitig geantwortet.")]
    Timeout,
    #[error("Das Modell {0} ist in Ollama nicht installiert.")]
    NotInstalled(String),
    #[error("Die Antwort des Modells war unbrauchbar ({0}).")]
    BadAnswer(String),
    #[error("Ollama konnte gerade nicht antworten ({0}).")]
    Busy(u16),
    #[error("OLLAMA_HOST „{0}“ ist keine Adresse, die über http erreichbar ist.")]
    BadHost(String),
    #[error("Die Frage wurde angehalten.")]
    Stopped,
}

impl ModelError {
    /// Whether a reason a job keeps says the model is not installed: the text of [`ModelError::NotInstalled`].
    pub fn is_not_installed(reason: &str) -> bool {
        reason.ends_with("ist in Ollama nicht installiert.")
    }

    /// Whether the job should wait for the model and try again, rather than go on without it.
    pub fn should_wait(&self) -> bool {
        matches!(
            self,
            Self::Unreachable(_) | Self::Timeout | Self::NotInstalled(_) | Self::Busy(_)
        )
    }
}

/// One question to the model: the instructions, the text, the JSON schema of the answer and, for
/// reading by image, the pages as base64 PNG.
pub struct Question<'a> {
    pub system: &'a str,
    pub prompt: &'a str,
    pub schema: &'a Value,
    pub images: &'a [String],
}

pub trait LocalModel: Send + Sync {
    /// The name of the model, as stored with each value it read (`model:<name>`).
    fn name(&self) -> String;
    /// The answer of the model, a JSON text in the form of the schema.
    fn ask(&self, question: &Question) -> Result<String, ModelError>;
    /// One turn of a talk, each piece told to `on` as it comes. A runtime that cannot talk refuses.
    fn talk(&self, _talk: &Talk, _on: &mut dyn FnMut(Heard)) -> Result<Reply, ModelError> {
        Err(ModelError::BadAnswer("kein Gespräch möglich".into()))
    }
    /// Gives a loaded model its short time again, as after work that was stopped.
    fn settle(&self) {}
    /// Work that asks again and again begins: from now on the model is kept loaded between its questions.
    fn work_begins(&self) {}
    /// Such work ended. When no other is left, the model keeps only its short time again.
    fn work_ends(&self) {}
    /// Whether such work holds the model now.
    fn at_work(&self) -> bool {
        false
    }
    /// Whether the runtime has the model loaded now.
    fn loaded(&self) -> bool {
        false
    }
    /// Whether the model can think before it answers. A runtime that cannot tell says yes, so a refusal of the
    /// thinking still speaks.
    fn thinks(&self) -> bool {
        true
    }
}

/// Work that asks the model again and again: a round through the mailboxes, the intake while its queue has jobs.
/// While one is alive the model stays loaded between the questions, and the last one to go gives the GPU back
/// after `KEEP_ALIVE`.
pub struct AtWork(Option<Arc<dyn LocalModel>>);

/// Says that work with the model begins. It ends when the returned value is dropped.
pub fn at_work(model: Option<&Arc<dyn LocalModel>>) -> AtWork {
    if let Some(model) = model {
        model.work_begins();
    }
    AtWork(model.cloned())
}

impl Drop for AtWork {
    fn drop(&mut self) {
        if let Some(model) = &self.0 {
            model.work_ends();
        }
    }
}

/// The base address of Ollama from `OLLAMA_HOST`: `host:port` or `http://host:port`. `0.0.0.0`, the
/// address Ollama is told to listen on, is reached on the machine itself. Another scheme, a path or
/// credentials are refused.
pub fn base_url(host: &str) -> Result<String, ModelError> {
    let refused = || ModelError::BadHost(host.to_owned());
    let trimmed = host.trim().trim_end_matches('/');
    let rest = match trimmed.split_once("://") {
        Some(("http", rest)) => rest,
        Some(_) => return Err(refused()),
        None => trimmed,
    };
    if rest.is_empty() || rest.contains(['/', '@', '?', '#']) || rest.contains(char::is_whitespace)
    {
        return Err(refused());
    }
    let with_port = if rest
        .rsplit_once(':')
        .is_some_and(|(_, port)| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()))
        && !rest.ends_with(']')
    {
        rest.to_owned()
    } else {
        format!("{rest}:{DEFAULT_PORT}")
    };
    let local = with_port.replacen("0.0.0.0:", "127.0.0.1:", 1);
    Ok(format!("http://{local}"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub name: String,
    pub bytes: u64,
}

/// The model the owner chose, switched while the app runs: the workers, the mailboxes and the categories hold
/// this one, so a new choice counts from the next question on.
pub struct Chosen {
    current: std::sync::RwLock<Arc<Ollama>>,
    /// How many pieces of work hold the model now.
    at_work: AtomicUsize,
    /// A question was sent with the long time, so the model has to be given its short time when the work ends.
    kept: AtomicBool,
}

impl Chosen {
    pub fn new(model: Ollama) -> Self {
        Self {
            current: std::sync::RwLock::new(Arc::new(model)),
            at_work: AtomicUsize::new(0),
            kept: AtomicBool::new(false),
        }
    }

    pub fn switch(&self, model: Ollama) {
        if let Ok(mut current) = self.current.write() {
            *current = Arc::new(model);
        }
    }

    fn current(&self) -> Option<Arc<Ollama>> {
        self.current.read().ok().map(|current| Arc::clone(&current))
    }

    /// How long the model stays loaded after a question: long while work holds it, which then has to give it its
    /// short time back.
    fn keep(&self) -> &'static str {
        if self.at_work.load(Ordering::SeqCst) > 0 {
            self.kept.store(true, Ordering::SeqCst);
            KEEP_AT_WORK
        } else {
            KEEP_ALIVE
        }
    }
}

impl LocalModel for Chosen {
    fn name(&self) -> String {
        self.current().map(|model| model.name()).unwrap_or_default()
    }

    fn ask(&self, question: &Question) -> Result<String, ModelError> {
        let Some(model) = self.current() else {
            return Err(ModelError::Unreachable(String::new()));
        };
        model.ask_keeping(question, self.keep())
    }

    fn talk(&self, talk: &Talk, on: &mut dyn FnMut(Heard)) -> Result<Reply, ModelError> {
        let Some(model) = self.current() else {
            return Err(ModelError::Unreachable(String::new()));
        };
        model.talk_keeping(talk, self.keep(), on)
    }

    fn settle(&self) {
        if let Some(model) = self.current() {
            model.settle();
        }
    }

    fn work_begins(&self) {
        self.at_work.fetch_add(1, Ordering::SeqCst);
    }

    fn work_ends(&self) {
        let left = self
            .at_work
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |count| {
                Some(count.saturating_sub(1))
            })
            .map_or(0, |before| before.saturating_sub(1));
        if left == 0
            && self.kept.swap(false, Ordering::SeqCst)
            && let Some(model) = self.current()
        {
            model.settle();
        }
    }

    fn at_work(&self) -> bool {
        self.at_work.load(Ordering::SeqCst) > 0
    }

    fn loaded(&self) -> bool {
        self.current()
            .is_some_and(|model| model.loaded_bytes().is_some())
    }

    fn thinks(&self) -> bool {
        self.current().is_none_or(|model| model.thinks())
    }
}

pub struct Ollama {
    base: String,
    model: String,
    agent: ureq::Agent,
}

/// What Ollama says it spent on one answer, in milliseconds.
#[derive(Debug, Clone, Copy, Default)]
struct Spent {
    load_ms: u64,
    prompt_ms: u64,
    eval_ms: u64,
}

impl Spent {
    /// Ollama reports `load_duration`, `prompt_eval_duration` and `eval_duration` in nanoseconds.
    fn of(answer: &Value) -> Self {
        let ms = |name: &str| answer[name].as_u64().unwrap_or(0) / NANOS_PER_MS;
        Self {
            load_ms: ms("load_duration"),
            prompt_ms: ms("prompt_eval_duration"),
            eval_ms: ms("eval_duration"),
        }
    }
}

/// The tokens Ollama says one answer took: those of the prompt it read and those of the answer it wrote
/// (`prompt_eval_count`, `eval_count`). Zero where it said nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    pub prompt: u64,
    pub answer: u64,
}

impl Tokens {
    fn of(answer: &Value) -> Self {
        Self {
            prompt: answer["prompt_eval_count"].as_u64().unwrap_or(0),
            answer: answer["eval_count"].as_u64().unwrap_or(0),
        }
    }
}

struct Response {
    status: u16,
    body: String,
}

impl Ollama {
    pub fn new(host: &str, model: &str, limit: Duration) -> Result<Self, ModelError> {
        let config = ureq::Agent::config_builder()
            .timeout_connect(Some(CONNECT_LIMIT))
            .timeout_global(Some(limit))
            .max_redirects(0)
            .proxy(None)
            .http_status_as_error(false)
            .build();
        Ok(Self {
            base: base_url(host)?,
            model: model.to_owned(),
            agent: config.into(),
        })
    }

    /// Ollama at `OLLAMA_HOST`, or at the default when it is not set.
    pub fn from_env(model: &str) -> Result<Self, ModelError> {
        let host = std::env::var("OLLAMA_HOST")
            .ok()
            .filter(|host| !host.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_HOST.to_owned());
        Self::new(&host, model, ANSWER_LIMIT)
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    /// A question after which the model stays loaded for `keep` (`keep_alive` of the request).
    ///
    /// Every call is a timing line of the log: how long it took here, how many page images it carried, whether an
    /// answer came, and what Ollama says it spent on loading the model, reading the prompt and writing the answer.
    /// The rest of the time the call waited: for its turn in Ollama or on the way.
    pub fn ask_keeping(&self, question: &Question, keep: &str) -> Result<String, ModelError> {
        self.ask_counting(question, keep).0
    }

    /// `ask_keeping`, with the tokens Ollama says the answer took, for a measurement.
    pub fn ask_counting(
        &self,
        question: &Question,
        keep: &str,
    ) -> (Result<String, ModelError>, Tokens) {
        let started = Instant::now();
        let answer = self.chat(question, keep);
        let spent = answer.as_ref().map(Spent::of).unwrap_or_default();
        let tokens = answer.as_ref().map(Tokens::of).unwrap_or_default();
        let content = answer.and_then(|answer| {
            answer["message"]["content"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| ModelError::BadAnswer("keine Nachricht".into()))
        });
        crate::log::timing_of(
            if question.images.is_empty() {
                "model.text"
            } else {
                "model.image"
            },
            started.elapsed(),
            &[
                (
                    "pages",
                    u64::try_from(question.images.len()).unwrap_or(u64::MAX),
                ),
                ("answered", u64::from(content.is_ok())),
                ("load_ms", spent.load_ms),
                ("prompt_ms", spent.prompt_ms),
                ("eval_ms", spent.eval_ms),
            ],
        );
        (content, tokens)
    }

    /// Unloads the model at once, so the GPU is free (`keep_alive` 0).
    pub fn unload(&self) -> Result<(), ModelError> {
        self.post(
            "/api/generate",
            &json!({ "model": self.model, "keep_alive": 0 }),
        )
        .map(|_| ())
    }

    /// Gives a loaded model its short time again: a request without a prompt and with `keep_alive`
    /// (knowledge/decision-model.md). Such a request loads a model that is not loaded, so it is sent only to a
    /// loaded one.
    pub fn settle(&self) {
        if self.loaded_bytes().is_some() {
            // A request that fails costs nothing: the model then leaves when its long time ends.
            let _ = self.post(
                "/api/generate",
                &json!({ "model": self.model, "keep_alive": KEEP_ALIVE }),
            );
        }
    }

    /// Whether Ollama answers and has the model installed (`/api/tags`), for "Verbindung testen".
    pub fn installed(&self) -> Result<bool, ModelError> {
        Ok(self.models()?.iter().any(|model| model.name == self.model))
    }

    /// The models installed in Ollama with their size on disk (`GET /api/tags`), by name. A remote model, which
    /// Ollama runs on another host (`remote_host`), is left out: the text of a document must not leave the machine
    /// (`knowledge/conventions.md`, "Outside connections").
    pub fn models(&self) -> Result<Vec<Installed>, ModelError> {
        let mut response = self
            .agent
            .get(format!("{}/api/tags", self.base))
            .call()
            .map_err(|error| self.failure(&error))?;
        let tags: Value = response
            .body_mut()
            .read_json()
            .map_err(|error| ModelError::BadAnswer(error.to_string()))?;
        let mut found: Vec<Installed> = tags["models"]
            .as_array()
            .map(|models| {
                models
                    .iter()
                    .filter(|model| {
                        model["remote_host"].is_null() && model["remote_model"].is_null()
                    })
                    .filter_map(|model| {
                        Some(Installed {
                            name: model["name"].as_str()?.to_owned(),
                            bytes: model["size"].as_u64().unwrap_or(0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        found.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(found)
    }

    /// How many bytes of the model lie in GPU memory. `None` while it is not loaded or Ollama does not answer.
    pub fn loaded_bytes(&self) -> Option<u64> {
        self.running()?["size_vram"].as_u64()
    }

    /// The context length in tokens the loaded model runs with, as `/api/ps` says. `None` while it is not loaded or
    /// Ollama does not say.
    pub fn context_length(&self) -> Option<u64> {
        self.running()?["context_length"].as_u64()
    }

    /// Whether the model can think, as "thinking" in `capabilities` of `/api/show` says: Ollama refuses `think` for a
    /// model without it ("does not support thinking", status 400). Yes where Ollama does not say, so the talk tells why.
    pub fn thinks(&self) -> bool {
        self.post("/api/show", &json!({ "model": self.model }))
            .ok()
            .filter(|shown| shown.status == STATUS_OK)
            .and_then(|shown| serde_json::from_str::<Value>(&shown.body).ok())
            .and_then(|shown| shown["capabilities"].as_array().cloned())
            .is_none_or(|capabilities| {
                capabilities
                    .iter()
                    .any(|capability| capability == "thinking")
            })
    }

    /// What `/api/ps` says of this model while it is loaded.
    fn running(&self) -> Option<Value> {
        let mut response = self
            .agent
            .get(format!("{}/api/ps", self.base))
            .call()
            .ok()?;
        let running: Value = response.body_mut().read_json().ok()?;
        running["models"]
            .as_array()?
            .iter()
            .find(|model| model["name"].as_str() == Some(self.model.as_str()))
            .cloned()
    }

    /// The answer of `/api/chat` to one question, as Ollama gave it.
    fn chat(&self, question: &Question, keep: &str) -> Result<Value, ModelError> {
        let mut user = json!({ "role": "user", "content": question.prompt });
        if !question.images.is_empty() {
            user["images"] = json!(question.images);
        }
        let body = json!({
            "model": self.model,
            "messages": [{ "role": "system", "content": question.system }, user],
            "format": question.schema,
            "stream": false,
            "think": false,
            "keep_alive": keep,
            "options": { "temperature": 0, "seed": 1 },
        });
        let response = self.post("/api/chat", &body)?;
        // A busy server answers later, it gave no answer. Another failure of the server is the answer's finding, so
        // one document Ollama always fails on never holds the queue (knowledge/decision-model.md).
        if response.status == STATUS_BUSY {
            return Err(ModelError::Busy(response.status));
        }
        let answer: Value = serde_json::from_str(&response.body)
            .map_err(|error| ModelError::BadAnswer(error.to_string()))?;
        if response.status == STATUS_NOT_FOUND {
            return Err(ModelError::NotInstalled(self.model.clone()));
        }
        if response.status != STATUS_OK {
            let status = response.status;
            let reason = answer["error"].as_str().unwrap_or("ohne Grund").to_owned();
            return Err(ModelError::BadAnswer(format!("{status}: {reason}")));
        }
        Ok(answer)
    }

    fn post(&self, path: &str, body: &Value) -> Result<Response, ModelError> {
        let mut response = self
            .agent
            .post(format!("{}{path}", self.base))
            .send_json(body)
            .map_err(|error| self.failure(&error))?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|error| self.failure(&error))?;
        Ok(Response { status, body })
    }

    fn failure(&self, error: &ureq::Error) -> ModelError {
        match error {
            // On Windows a closed port is refused only when the connect times out: nobody listens.
            ureq::Error::Timeout(ureq::Timeout::Connect | ureq::Timeout::Resolve) => {
                ModelError::Unreachable(self.base.clone())
            }
            ureq::Error::Timeout(_) => ModelError::Timeout,
            ureq::Error::Json(error) => ModelError::BadAnswer(error.to_string()),
            _ => ModelError::Unreachable(self.base.clone()),
        }
    }
}

impl LocalModel for Ollama {
    fn name(&self) -> String {
        self.model.clone()
    }

    fn ask(&self, question: &Question) -> Result<String, ModelError> {
        self.ask_keeping(question, KEEP_ALIVE)
    }

    fn talk(&self, talk: &Talk, on: &mut dyn FnMut(Heard)) -> Result<Reply, ModelError> {
        self.talk_keeping(talk, KEEP_ALIVE, on)
    }

    fn settle(&self) {
        Ollama::settle(self);
    }

    fn loaded(&self) -> bool {
        self.loaded_bytes().is_some()
    }

    fn thinks(&self) -> bool {
        Ollama::thinks(self)
    }
}

#[cfg(test)]
mod tests;
