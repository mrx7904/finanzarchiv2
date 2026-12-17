//! Calls the model wrote as its text in place of calling its tools, read as the calls they name: one or more
//! `name(argument=value, …)`, one JSON object of a name and its arguments, or `ablehnen` alone. Only a text that is
//! nothing but calls is read, in back ticks or a code fence or not, so prose that names a lookup stays the answer.

use serde_json::{Map, Value};

use super::{ASK_BACK, Ending, REFUSE, ending};
use crate::chat::lookups::Tool;
use crate::ollama::Call;

/// What a text of calls asks for.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::chat) enum Written {
    /// A refusal or a question back alone, or why it cannot be read.
    Ending(Result<Ending, String>),
    /// Lookups, run as calls of their tools would be, with any refusal or question back among them.
    Lookups(Vec<Call>),
}

/// The calls a whole text is, none for any other text.
pub(in crate::chat) fn written(text: &str) -> Option<Written> {
    let bare = without_fences(text);
    let calls = if bare == REFUSE {
        vec![Call {
            name: REFUSE.to_owned(),
            arguments: Value::Object(Map::new()),
        }]
    } else if bare.starts_with('{') {
        vec![object_call(bare)?]
    } else {
        calls_of(bare)?
    };
    if calls.iter().all(|call| ending(call).is_some()) {
        return calls.first().and_then(ending).map(Written::Ending);
    }
    Some(Written::Lookups(calls))
}

/// The text without its back ticks and the fence of a block of code, with the word of its language: "json",
/// "tool_code", "c++".
fn without_fences(text: &str) -> &str {
    let trimmed = text.trim();
    let inner = match trimmed.strip_prefix("```") {
        Some(rest) => {
            let rest = rest.strip_suffix("```").unwrap_or(rest);
            match rest.split_once('\n') {
                Some((language, body)) if is_a_language(language) => body,
                _ => rest,
            }
        }
        None => trimmed,
    };
    inner.trim().trim_matches('`').trim()
}

/// Whether the first line of a fence is the word of a language, which a call never is: it holds no bracket.
fn is_a_language(line: &str) -> bool {
    line.trim()
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '+' | '.'))
}

/// Whether the model can call it: a lookup, the refusal or the question back.
fn is_called(name: &str) -> bool {
    Tool::of(name).is_some() || name == REFUSE || name == ASK_BACK
}

/// One JSON object of a name, under "name" or "tool", and its arguments, under "arguments" or "parameters".
fn object_call(text: &str) -> Option<Call> {
    let Value::Object(object) = serde_json::from_str(text).ok()? else {
        return None;
    };
    let name = object
        .get("name")
        .or_else(|| object.get("tool"))
        .and_then(Value::as_str)
        .filter(|name| is_called(name))?;
    let arguments = object
        .get("arguments")
        .or_else(|| object.get("parameters"))
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));
    Some(Call {
        name: name.to_owned(),
        arguments,
    })
}

/// Every call of the text in its order, none where anything else stands between them.
fn calls_of(text: &str) -> Option<Vec<Call>> {
    let mut reader = Reader { rest: text };
    let mut calls = Vec::new();
    loop {
        reader.skip(|c| c.is_whitespace() || matches!(c, ';' | ','));
        if reader.rest.is_empty() {
            break;
        }
        let name = reader.name().filter(|name| is_called(name))?;
        reader.skip(char::is_whitespace);
        if !reader.eat('(') {
            return None;
        }
        calls.push(Call {
            name: name.to_owned(),
            arguments: Value::Object(reader.arguments()?),
        });
    }
    (!calls.is_empty()).then_some(calls)
}

/// What is left of a text of calls to read.
struct Reader<'a> {
    rest: &'a str,
}

impl<'a> Reader<'a> {
    fn skip(&mut self, skipped: impl Fn(char) -> bool) {
        self.rest = self.rest.trim_start_matches(skipped);
    }

    fn eat(&mut self, sign: char) -> bool {
        match self.rest.strip_prefix(sign) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    /// A name of letters, digits and underscores that begins with a letter.
    fn name(&mut self) -> Option<&'a str> {
        if !self.rest.starts_with(|c: char| c.is_alphabetic()) {
            return None;
        }
        let end = self
            .rest
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(self.rest.len());
        let (name, rest) = self.rest.split_at(end);
        self.rest = rest;
        Some(name)
    }

    /// The arguments up to the closing bracket: each a name, in quotes or not, then `=` or `:`, then its value.
    fn arguments(&mut self) -> Option<Map<String, Value>> {
        let mut arguments = Map::new();
        loop {
            self.skip(char::is_whitespace);
            if self.eat(')') {
                return Some(arguments);
            }
            let name = match self.quoted() {
                Some(quoted) => quoted,
                None => self.name()?.to_owned(),
            };
            self.skip(char::is_whitespace);
            if !(self.eat('=') || self.eat(':')) {
                return None;
            }
            self.skip(char::is_whitespace);
            arguments.insert(name, self.value()?);
            self.skip(char::is_whitespace);
            if !self.eat(',') && !self.rest.starts_with(')') {
                return None;
            }
        }
    }

    /// A text in single or double quotes.
    fn quoted(&mut self) -> Option<String> {
        let quote = self
            .rest
            .chars()
            .next()
            .filter(|c| matches!(c, '\'' | '"'))?;
        let inside = &self.rest[quote.len_utf8()..];
        let end = inside.find(quote)?;
        self.rest = &inside[end + quote.len_utf8()..];
        Some(inside[..end].to_owned())
    }

    /// A text in quotes, a list in square brackets, a number, `true` or `false`, or a word.
    fn value(&mut self) -> Option<Value> {
        if let Some(quoted) = self.quoted() {
            return Some(Value::String(quoted));
        }
        if self.eat('[') {
            return self.list();
        }
        let end = self
            .rest
            .find(|c: char| c.is_whitespace() || matches!(c, ',' | ')' | ']'))
            .unwrap_or(self.rest.len());
        let (bare, rest) = self.rest.split_at(end);
        if bare.is_empty() {
            return None;
        }
        self.rest = rest;
        match serde_json::from_str::<Value>(bare) {
            Ok(value @ (Value::Number(_) | Value::Bool(_))) => Some(value),
            _ => bare
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
                .then(|| Value::String(bare.to_owned())),
        }
    }

    /// The values of a list up to its closing bracket.
    fn list(&mut self) -> Option<Value> {
        let mut values = Vec::new();
        loop {
            self.skip(char::is_whitespace);
            if self.eat(']') {
                return Some(Value::Array(values));
            }
            values.push(self.value()?);
            self.skip(char::is_whitespace);
            if !self.eat(',') && !self.rest.starts_with(']') {
                return None;
            }
        }
    }
}
