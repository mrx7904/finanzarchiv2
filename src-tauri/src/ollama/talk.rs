//! The second way to ask the model, for the chat: a talk of messages by role, with tools the model may call, its
//! thinking, the context length the core sets, and what comes back told as it comes. The readers keep `ask`
//! (knowledge/decision-chat.md, "How the chat asks the model").
//!
//! Ollama 0.40.16 does not combine `format` with `tools`: a schema makes the model write it and never call a tool.
//! So a talk sends no schema and its answer is text.

use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use serde_json::{Value, json};

use super::{ModelError, Ollama, STATUS_BUSY, STATUS_NOT_FOUND, STATUS_OK, Spent, Tokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    System,
    User,
    Assistant,
    /// The result of a tool the model called.
    Tool,
}

impl Role {
    fn code(self) -> &'static str {
        match self {
            Role::System => "system",
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::Tool => "tool",
        }
    }
}

/// A tool the model called, with its arguments as the model wrote them.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub name: String,
    pub arguments: Value,
}

/// One message of a talk.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub role: Role,
    pub content: String,
    /// The calls of a message of the model.
    pub calls: Vec<Call>,
    /// The tool a message of the role `Tool` answers for.
    pub tool: Option<String>,
}

impl Said {
    pub fn by(role: Role, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
            calls: Vec::new(),
            tool: None,
        }
    }

    pub fn calls(calls: Vec<Call>) -> Self {
        Self {
            calls,
            ..Self::by(Role::Assistant, "")
        }
    }

    pub fn result(tool: &str, content: impl Into<String>) -> Self {
        Self {
            tool: Some(tool.to_owned()),
            ..Self::by(Role::Tool, content)
        }
    }

    fn json(&self) -> Value {
        let mut said = json!({ "role": self.role.code(), "content": self.content });
        if !self.calls.is_empty() {
            said["tool_calls"] = self
                .calls
                .iter()
                .map(|call| json!({ "function": { "name": call.name, "arguments": call.arguments } }))
                .collect();
        }
        if let Some(tool) = &self.tool {
            said["tool_name"] = json!(tool);
        }
        said
    }
}

/// A tool named to the model: its name, what it does in German, and the JSON schema of its parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub parameters: Value,
}

impl ToolSpec {
    pub fn json(&self) -> Value {
        json!({
            "type": "function",
            "function": { "name": self.name, "description": self.description, "parameters": self.parameters },
        })
    }
}

/// Whether and how much the model thinks: `think` of `/api/chat`. A level is a name the model itself defines
/// (`thinking.values` of `/api/show`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Think {
    Off,
    On,
    Level(String),
}

impl Think {
    fn json(&self) -> Value {
        match self {
            Think::Off => json!(false),
            Think::On => json!(true),
            Think::Level(level) => json!(level),
        }
    }
}

/// How the model picks its words: always the likeliest, so a run can be repeated, or at a temperature above 0, so like
/// questions get unlike sentences. Both keep the fixed seed, so a run at a temperature repeats too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sampling {
    Repeatable,
    Varied(f64),
}

impl Sampling {
    fn options(self, context: u64) -> Value {
        match self {
            Sampling::Repeatable => json!({ "temperature": 0, "seed": 1, "num_ctx": context }),
            Sampling::Varied(temperature) => {
                json!({ "temperature": temperature, "seed": 1, "num_ctx": context })
            }
        }
    }
}

/// One turn of a talk: what was said so far, the tools the model may call, its thinking, how it picks its words, the
/// context length in tokens, and the flag that stops it.
pub struct Talk<'a> {
    pub messages: &'a [Said],
    pub tools: &'a [ToolSpec],
    pub think: &'a Think,
    pub sampling: Sampling,
    pub context: u32,
    pub stop: &'a AtomicBool,
}

/// What the model gives while it works, as it comes.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Thinking(String),
    Text(String),
    Call(Call),
}

/// The whole of one turn of the model: its thinking, its text, its calls and the tokens it took.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reply {
    pub thinking: String,
    pub text: String,
    pub calls: Vec<Call>,
    pub tokens: Tokens,
}

impl Reply {
    fn hear(&mut self, chunk: &Value, on: &mut dyn FnMut(Heard)) {
        let message = &chunk["message"];
        if let Some(thinking) = message["thinking"].as_str().filter(|text| !text.is_empty()) {
            self.thinking.push_str(thinking);
            on(Heard::Thinking(thinking.to_owned()));
        }
        if let Some(text) = message["content"].as_str().filter(|text| !text.is_empty()) {
            self.text.push_str(text);
            on(Heard::Text(text.to_owned()));
        }
        for called in message["tool_calls"].as_array().into_iter().flatten() {
            let call = Call {
                name: called["function"]["name"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                arguments: called["function"]["arguments"].clone(),
            };
            self.calls.push(call.clone());
            on(Heard::Call(call));
        }
    }
}

/// The body of `/api/chat` for one turn of a talk with `context` tokens, streamed, picking its words as the talk says.
pub(super) fn body(model: &str, talk: &Talk, keep: &str, context: u64) -> Value {
    let mut body = json!({
        "model": model,
        "messages": talk.messages.iter().map(Said::json).collect::<Vec<_>>(),
        "stream": true,
        "think": talk.think.json(),
        "keep_alive": keep,
        "options": talk.sampling.options(context),
    });
    if !talk.tools.is_empty() {
        body["tools"] = talk.tools.iter().map(ToolSpec::json).collect();
    }
    body
}

/// The context a turn asks with: the one the model is loaded with where it holds at least `wanted`, so Ollama does not
/// load the model anew for another `num_ctx`, which costs some four seconds now and as much again for the next document
/// read with the context of Ollama (knowledge/decision-model.md, "Two models in one memory").
pub(super) fn context_to_ask(wanted: u32, loaded: Option<u64>) -> u64 {
    loaded
        .filter(|loaded| *loaded >= u64::from(wanted))
        .unwrap_or(u64::from(wanted))
}

impl Ollama {
    /// One turn of a talk after which the model stays loaded for `keep`, telling each piece as it comes. When
    /// `stop` is set, the stream is dropped at the next piece, which closes the connection, and Ollama cancels
    /// the generation (knowledge/decision-chat.md, "What Ollama was found to do").
    pub fn talk_keeping(
        &self,
        talk: &Talk,
        keep: &str,
        on: &mut dyn FnMut(Heard),
    ) -> Result<Reply, ModelError> {
        let started = Instant::now();
        let mut spent = Spent::default();
        let reply = self.stream(talk, keep, on, &mut spent);
        crate::log::timing_of(
            "model.talk",
            started.elapsed(),
            &[
                ("answered", u64::from(reply.is_ok())),
                ("context", u64::from(talk.context)),
                ("load_ms", spent.load_ms),
                ("prompt_ms", spent.prompt_ms),
                ("eval_ms", spent.eval_ms),
            ],
        );
        reply
    }

    fn stream(
        &self,
        talk: &Talk,
        keep: &str,
        on: &mut dyn FnMut(Heard),
        spent: &mut Spent,
    ) -> Result<Reply, ModelError> {
        let mut response = self
            .agent
            .post(format!("{}/api/chat", self.base))
            .send_json(body(
                &self.model,
                talk,
                keep,
                context_to_ask(talk.context, self.context_length()),
            ))
            .map_err(|error| self.failure(&error))?;
        let status = response.status().as_u16();
        if status != STATUS_OK {
            let text = response.body_mut().read_to_string().unwrap_or_default();
            return Err(self.refusal(status, &text));
        }
        let mut reply = Reply::default();
        for line in BufReader::new(response.body_mut().as_reader()).lines() {
            if talk.stop.load(Ordering::SeqCst) {
                return Err(ModelError::Stopped);
            }
            let line = line.map_err(|_| ModelError::Timeout)?;
            if line.trim().is_empty() {
                continue;
            }
            let chunk: Value = serde_json::from_str(&line)
                .map_err(|error| ModelError::BadAnswer(error.to_string()))?;
            if let Some(error) = chunk["error"].as_str() {
                return Err(ModelError::BadAnswer(error.to_owned()));
            }
            reply.hear(&chunk, on);
            if chunk["done"].as_bool() == Some(true) {
                *spent = Spent::of(&chunk);
                reply.tokens = Tokens::of(&chunk);
                return Ok(reply);
            }
        }
        Err(ModelError::BadAnswer("Antwort abgebrochen".into()))
    }

    /// The failure of an answer that is not 200, as `ask` reads it.
    fn refusal(&self, status: u16, text: &str) -> ModelError {
        if status == STATUS_BUSY {
            return ModelError::Busy(status);
        }
        if status == STATUS_NOT_FOUND {
            return ModelError::NotInstalled(self.model.clone());
        }
        let reason = serde_json::from_str::<Value>(text)
            .ok()
            .and_then(|answer| answer["error"].as_str().map(str::to_owned))
            .unwrap_or_else(|| "ohne Grund".to_owned());
        ModelError::BadAnswer(format!("{status}: {reason}"))
    }
}
