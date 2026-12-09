//! The lookups named to the model as its tools, and a call of the model read into a step. A call that cannot be
//! read gets the reason in German, which goes back to the model as the tool's answer (knowledge/decision-chat.md).

use serde_json::{Map, Value, json};

use super::lookups::{Step, Tool};
use crate::ollama::{Call, ToolSpec};

/// The years a lookup can be asked for: a month written into the year, such as 202605, is none of them.
const YEARS: std::ops::RangeInclusive<i64> = 1900..=2999;
const MONTHS: std::ops::RangeInclusive<i64> = 1..=12;

/// Every lookup as a tool of the model, in the order the model is told them.
pub(super) fn specs() -> Vec<ToolSpec> {
    Tool::ALL.into_iter().map(spec).collect()
}

fn spec(tool: Tool) -> ToolSpec {
    let mut properties = Map::new();
    let mut required = Vec::new();
    if tool.needs_query() {
        properties.insert(
            "query".into(),
            json!({ "type": "string", "description": "Die Wörter, nach denen gesucht wird" }),
        );
        required.push("query");
    }
    if !tool.has_no_year() {
        properties.insert(
            "year".into(),
            json!({ "type": "integer", "description": "Das Jahr, vierstellig, etwa 2026. Ohne Jahr das laufende" }),
        );
    }
    if tool.takes_month() {
        properties.insert(
            "month".into(),
            json!({ "type": "integer", "description": "Der Monat als Zahl von 1 bis 12, getrennt vom Jahr" }),
        );
    }
    ToolSpec {
        name: tool.code(),
        description: tool.takes(),
        parameters: json!({ "type": "object", "properties": properties, "required": required }),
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
    let query = arguments
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|query| !query.is_empty())
        .map(str::to_owned);
    if tool.needs_query() && query.is_none() {
        return Err(format!(
            "{} braucht query: die Wörter, nach denen gesucht wird.",
            tool.code()
        ));
    }
    let year = number(&arguments, "year")?;
    if let Some(year) = year.filter(|year| !YEARS.contains(year)) {
        return Err(format!(
            "{year} ist kein Jahr. Gib year vierstellig an und den Monat getrennt als month."
        ));
    }
    let month = number(&arguments, "month")?;
    if let Some(month) = month.filter(|month| !MONTHS.contains(month)) {
        return Err(format!(
            "{month} ist kein Monat. Gib month als Zahl von 1 bis 12 an."
        ));
    }
    Ok(Step {
        tool: Some(tool.code().to_owned()),
        query: query.filter(|_| tool.needs_query()),
        year: year
            .filter(|_| !tool.has_no_year())
            .and_then(|year| i32::try_from(year).ok()),
        month: month
            .filter(|_| tool.takes_month())
            .and_then(|month| i8::try_from(month).ok()),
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
