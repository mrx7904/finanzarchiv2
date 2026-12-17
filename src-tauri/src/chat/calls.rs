//! The lookups named to the model as its tools, and a call of the model read into a step. A call that cannot be
//! read gets the reason in German, which goes back to the model as the tool's answer (knowledge/decision-chat.md).

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use super::lookups::{Param, Step, Tool};
use crate::fixed;
use crate::money::Cents;
use crate::ollama::{Call, ToolSpec};

mod filters;
mod period;

/// The years a lookup can be asked for: a month written into the year, such as 202605, is none of them.
const YEARS: std::ops::RangeInclusive<i64> = 1900..=2999;
const MONTHS: std::ops::RangeInclusive<i64> = 1..=12;
/// How many of the largest a lookup gives at most.
const MAX_COUNT: i64 = 20;

/// The tool that refuses a question for advice or one about nothing of the archive.
const REFUSE: &str = "ablehnen";
/// The tool that asks the owner back with choices.
const ASK_BACK: &str = "rueckfrage";
const CHOICES: std::ops::RangeInclusive<usize> = 2..=4;

/// A call that ends the question in place of an answer of the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Ending {
    /// The fixed sentence of the refusal.
    Refused(&'static str),
    AskBack {
        question: String,
        choices: Vec<String>,
    },
}

/// Every lookup as a tool of the model, in the order the model is told them, then the refusal and the question
/// back.
pub(super) fn specs() -> Vec<ToolSpec> {
    let mut specs: Vec<ToolSpec> = Tool::ALL.into_iter().map(spec).collect();
    specs.push(ToolSpec {
        name: REFUSE,
        description: "Lehnt ab, ohne nachzuschlagen. grund beratung: die Frage will eine Empfehlung, was der Besitzer tun soll. grund fremd: die Frage hat nichts mit seinen Finanzen und Dokumenten zu tun oder will eine Vorhersage. Nicht für Fragen, deren Antwort im Archiv stehen kann.",
        parameters: json!({ "type": "object", "properties": { "grund": { "type": "string", "enum": ["beratung", "fremd"] } }, "required": ["grund"] }),
    });
    specs.push(ToolSpec {
        name: ASK_BACK,
        description: "Stellt dem Besitzer eine Frage mit 2 bis 4 Antworten zur Auswahl, statt zu antworten. Nur wenn die Frage zwei Dinge im Archiv meinen kann, die zu verschiedenen Antworten führen. Nicht für einen fehlenden Zeitraum: ohne Zeitraum gilt das laufende Jahr.",
        parameters: json!({ "type": "object", "properties": {
            "frage": { "type": "string", "description": "Die Frage an den Besitzer" },
            "auswahl": { "type": "array", "items": { "type": "string" }, "description": "2 bis 4 kurze Antworten, aus denen er wählt" },
        }, "required": ["frage", "auswahl"] }),
    });
    specs
}

/// The ending a call asks for, or why it cannot be read. None for a call of a lookup.
pub(super) fn ending(call: &Call) -> Option<Result<Ending, String>> {
    match call.name.as_str() {
        REFUSE => Some(arguments_of(&call.arguments).map(|arguments| {
            Ending::Refused(if text(&arguments, "grund").as_deref() == Some("fremd") {
                super::OUTSIDE
            } else {
                super::ADVICE
            })
        })),
        ASK_BACK => {
            Some(arguments_of(&call.arguments).and_then(|arguments| asked_back(&arguments)))
        }
        _ => None,
    }
}

/// A call of the refusal or of the question back that the model wrote as its text in place of calling the tool, as
/// in `ablehnen(grund='beratung')`, read as the call it names. None for any other text.
pub(super) fn written_ending(text: &str) -> Option<Result<Ending, String>> {
    let found = WRITTEN_CALL.captures(text.trim())?;
    let (name, inside) = (&found[1], &found[2]);
    let mut arguments = Map::new();
    for pair in WRITTEN_ARGUMENT.captures_iter(inside) {
        let value = pair
            .get(2)
            .or_else(|| pair.get(3))
            .map_or("", |at| at.as_str());
        arguments.insert(pair[1].to_owned(), Value::String(value.to_owned()));
    }
    if let Some(list) = WRITTEN_CHOICES.captures(inside) {
        let choices = QUOTED
            .captures_iter(&list[1])
            .filter_map(|quoted| quoted.get(1).or_else(|| quoted.get(2)))
            .map(|choice| Value::String(choice.as_str().to_owned()))
            .collect();
        arguments.insert("auswahl".to_owned(), Value::Array(choices));
    }
    ending(&Call {
        name: name.to_owned(),
        arguments: Value::Object(arguments),
    })
}

/// A whole text that is one call of the refusal or the question back, in back ticks or not.
static WRITTEN_CALL: LazyLock<Regex> =
    LazyLock::new(|| fixed::pattern(r"(?s)^`*\s*(ablehnen|rueckfrage)\s*\((.*)\)\s*`*$"));
/// A named argument of a written call with its value in quotes.
static WRITTEN_ARGUMENT: LazyLock<Regex> =
    LazyLock::new(|| fixed::pattern(r#"(\w+)\s*[=:]\s*(?:'([^']*)'|"([^"]*)")"#));
static WRITTEN_CHOICES: LazyLock<Regex> =
    LazyLock::new(|| fixed::pattern(r"auswahl\s*[=:]\s*\[([^\]]*)\]"));
static QUOTED: LazyLock<Regex> = LazyLock::new(|| fixed::pattern(r#"'([^']*)'|"([^"]*)""#));

/// A question back with its choices: a question and two to four choices, more are cut.
fn asked_back(arguments: &Map<String, Value>) -> Result<Ending, String> {
    let question = text(arguments, "frage");
    let mut choices: Vec<String> = arguments
        .get("auswahl")
        .and_then(Value::as_array)
        .map(|all| {
            all.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|choice| !choice.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    choices.truncate(*CHOICES.end());
    match question {
        Some(question) if CHOICES.contains(&choices.len()) => {
            Ok(Ending::AskBack { question, choices })
        }
        _ => Err(format!(
            "{ASK_BACK} braucht frage und auswahl mit {} bis {} Antworten.",
            CHOICES.start(),
            CHOICES.end()
        )),
    }
}

fn spec(tool: Tool) -> ToolSpec {
    let mut properties = Map::new();
    let mut required = Vec::new();
    for param in tool.params() {
        let (name, schema) = described(*param);
        properties.insert(name.into(), schema);
        if is_required(*param) {
            required.push(name);
        }
    }
    ToolSpec {
        name: tool.code(),
        description: tool.takes(),
        parameters: json!({ "type": "object", "properties": properties, "required": required }),
    }
}

fn is_required(param: Param) -> bool {
    matches!(
        param,
        Param::Query { required: true } | Param::What(_) | Param::Amounts
    )
}

/// The name of a parameter and its schema, described in German.
fn described(param: Param) -> (&'static str, Value) {
    match param {
        Param::Query { .. } => (
            "query",
            json!({ "type": "string", "description": "Die Wörter, nach denen gesucht wird" }),
        ),
        Param::Year => (
            "year",
            json!({ "type": "integer", "description": "Das Jahr, vierstellig. Ohne Jahr das laufende" }),
        ),
        Param::Month => (
            "month",
            json!({ "type": "integer", "description": "Der Monat als Zahl von 1 bis 12, getrennt vom Jahr" }),
        ),
        Param::Quarter => (
            "quarter",
            json!({ "type": "integer", "description": "Quartal 1 bis 4 im Jahr, geht month vor" }),
        ),
        Param::From => (
            "from",
            json!({ "type": "string", "description": "Erster Monat des Zeitraums, etwa 2026-03. Ohne to bis heute. from und to gehen year, quarter und month vor" }),
        ),
        Param::To => (
            "to",
            json!({ "type": "string", "description": "Letzter Monat des Zeitraums" }),
        ),
        Param::All => (
            "all",
            json!({ "type": "boolean", "description": "true für alle Jahre des Archivs, geht allem anderen vor" }),
        ),
        Param::OtherYear => (
            "other_year",
            json!({ "type": "integer", "description": "Das Jahr des zweiten Zeitraums, vierstellig. Ohne: dasselbe Jahr bei einem anderen Monat, sonst das Vorjahr" }),
        ),
        Param::OtherMonth => (
            "other_month",
            json!({ "type": "integer", "description": "Der Monat des zweiten Zeitraums als Zahl von 1 bis 12" }),
        ),
        Param::OtherQuarter => (
            "other_quarter",
            json!({ "type": "integer", "description": "Das Quartal des zweiten Zeitraums, 1 bis 4" }),
        ),
        Param::What(words) => (
            "what",
            json!({ "type": "string", "enum": words, "description": format!("Eines von: {}", words.join(", ")) }),
        ),
        Param::Count => (
            "count",
            json!({ "type": "integer", "description": format!("Wie viele, von 1 bis {MAX_COUNT}") }),
        ),
        Param::Amounts => (
            "amounts",
            json!({ "type": "array", "items": { "type": "string" }, "description": "Die Beträge genau so, wie eine Abfrage sie geliefert hat, etwa \"1.234,56 €\"" }),
        ),
        Param::Narrow(narrow) => filters::described(narrow),
    }
}

/// The step a call asks for, or why it cannot be run.
pub(super) fn read(call: &Call) -> Result<Step, String> {
    let Some(tool) = Tool::of(&call.name) else {
        let known: Vec<&str> = Tool::ALL.iter().map(|tool| tool.code()).collect();
        return Err(format!(
            "Die Abfrage „{}“ gibt es nicht. Es gibt: {}.",
            call.name,
            known.join(", ")
        ));
    };
    let arguments = arguments_of(&call.arguments)?;
    let mut step = Step {
        tool: Some(tool.code().to_owned()),
        ..Step::default()
    };
    if let Some(largest) = largest_of_unnamed(tool, &arguments) {
        step.tool = Some(Tool::Largest.code().to_owned());
        step.what = Some(largest.to_owned());
        let of_the_period = Tool::Largest
            .params()
            .iter()
            .filter(|param| !matches!(param, Param::What(_) | Param::Count));
        for param in of_the_period {
            read_param(&mut step, Tool::Largest, *param, &arguments)?;
        }
        return Ok(step);
    }
    for param in tool.params() {
        read_param(&mut step, tool, *param, &arguments)?;
    }
    Ok(step)
}

/// What the largest are asked of where a category or a party is asked for with empty words: which one it is, is the
/// question itself, as in "An wen ging am meisten?".
fn largest_of_unnamed(tool: Tool, arguments: &Map<String, Value>) -> Option<&'static str> {
    let empty = arguments
        .get("query")
        .and_then(Value::as_str)
        .is_some_and(|query| query.trim().is_empty());
    match tool {
        Tool::Category if empty => Some("kategorien"),
        Tool::Party if empty => Some("parteien"),
        _ => None,
    }
}

/// Reads one parameter of the call into the step, or says why it cannot be read.
fn read_param(
    step: &mut Step,
    tool: Tool,
    param: Param,
    arguments: &Map<String, Value>,
) -> Result<(), String> {
    match param {
        Param::Query { required } => {
            step.query = text(arguments, "query");
            if required && step.query.is_none() {
                return Err(format!(
                    "{} braucht query: die Wörter, nach denen gesucht wird.",
                    tool.code()
                ));
            }
        }
        Param::Year => step.year = year(arguments, "year")?,
        Param::OtherYear => step.other_year = year(arguments, "other_year")?,
        Param::Month => step.month = month(arguments, "month")?,
        Param::OtherMonth => step.other_month = month(arguments, "other_month")?,
        Param::Quarter => step.quarter = period::quarter(arguments, "quarter")?,
        Param::OtherQuarter => step.other_quarter = period::quarter(arguments, "other_quarter")?,
        Param::From => step.from = period::month_text(arguments, "from")?,
        Param::To => step.to = period::month_text(arguments, "to")?,
        Param::All => step.all = period::flag(arguments, "all"),
        Param::What(words) => step.what = Some(one_of(tool, arguments, words)?),
        Param::Count => {
            step.count = number(arguments, "count")?
                .map(|count| count.clamp(1, MAX_COUNT))
                .and_then(|count| u8::try_from(count).ok());
        }
        Param::Amounts => step.amounts = amounts(tool, arguments)?,
        Param::Narrow(narrow) => filters::read(step, narrow, arguments)?,
    }
    Ok(())
}

fn text(arguments: &Map<String, Value>, name: &str) -> Option<String> {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn year(arguments: &Map<String, Value>, name: &str) -> Result<Option<i32>, String> {
    let year = number(arguments, name)?;
    if let Some(year) = year.filter(|year| !YEARS.contains(year)) {
        return Err(format!(
            "{year} ist kein Jahr. Gib {name} vierstellig an und den Monat getrennt als {}.",
            name.replace("year", "month")
        ));
    }
    Ok(year.and_then(|year| i32::try_from(year).ok()))
}

fn month(arguments: &Map<String, Value>, name: &str) -> Result<Option<i8>, String> {
    let month = number(arguments, name)?;
    if let Some(month) = month.filter(|month| !MONTHS.contains(month)) {
        return Err(format!(
            "{month} ist kein Monat. Gib {name} als Zahl von 1 bis 12 an."
        ));
    }
    Ok(month.and_then(|month| i8::try_from(month).ok()))
}

/// One of the fixed words, in small letters.
fn one_of(tool: Tool, arguments: &Map<String, Value>, words: &[&str]) -> Result<String, String> {
    text(arguments, "what")
        .map(|word| word.to_lowercase())
        .filter(|word| words.contains(&word.as_str()))
        .ok_or_else(|| {
            format!(
                "{} braucht what, eines von: {}.",
                tool.code(),
                words.join(", ")
            )
        })
}

/// The amounts as texts: a list of texts or numbers, or one text. A number is written as code writes an amount.
fn amounts(tool: Tool, arguments: &Map<String, Value>) -> Result<Vec<String>, String> {
    let as_text = |value: &Value| match value {
        Value::String(text) => Some(text.trim().to_owned()),
        Value::Number(number) => {
            Cents::parse_decimal(&number.to_string()).map(|cents| cents.to_string())
        }
        _ => None,
    };
    let read: Option<Vec<String>> = match arguments.get("amounts") {
        Some(Value::Array(values)) => values.iter().map(as_text).collect(),
        Some(value @ (Value::String(_) | Value::Number(_))) => as_text(value).map(|one| vec![one]),
        _ => None,
    };
    read.filter(|all| all.iter().any(|one| !one.is_empty()))
        .ok_or_else(|| {
            format!(
                "{} braucht amounts: eine Liste der Beträge, genau wie eine Abfrage sie geliefert hat.",
                tool.code()
            )
        })
}

/// The arguments as an object: none is an empty one, and a text that holds an object is read as it.
fn arguments_of(arguments: &Value) -> Result<Map<String, Value>, String> {
    let unreadable = || "Die Angaben der Abfrage sind kein JSON-Objekt.".to_owned();
    match arguments {
        Value::Null => Ok(Map::new()),
        Value::Object(object) => Ok(object.clone()),
        Value::String(text) if text.trim().is_empty() => Ok(Map::new()),
        Value::String(text) => match serde_json::from_str(text) {
            Ok(Value::Object(object)) => Ok(object),
            _ => Err(unreadable()),
        },
        _ => Err(unreadable()),
    }
}

/// A whole number under `name`, also written as a text.
fn number(arguments: &Map<String, Value>, name: &str) -> Result<Option<i64>, String> {
    let whole = match arguments.get(name) {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(text)) if text.trim().is_empty() => return Ok(None),
        Some(Value::Number(number)) => number.as_i64(),
        Some(Value::String(text)) => text.trim().parse().ok(),
        Some(_) => None,
    };
    whole
        .map(Some)
        .ok_or_else(|| format!("{name} muss eine ganze Zahl sein."))
}
