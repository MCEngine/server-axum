//! What the three endpoints share: the `action` of a body, and money as text.

use serde::Serializer;
use serde_json::{Value, json};

use crate::error::Error;
use crate::http::JsonBody;

/// The action a body names, or an empty text.
pub fn named(body: &JsonBody) -> &str {
    body.value.as_ref().and_then(|value| value.get("action")).and_then(Value::as_str).unwrap_or_default()
}

/// Says which action was not known, and which ones are.
pub fn unknown(body: &JsonBody, known: &[&str]) -> Error {
    let action = body.value.as_ref().and_then(|value| value.get("action"));
    Error::bad_request("unknown_action", format!("Unknown action: {}.", as_javascript_text(action)))
        .with(json!({ "known": known }))
}

/// `String(value)` of JavaScript, which the message was made with.
fn as_javascript_text(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Object(_)) => "[object Object]".to_owned(),
        Some(Value::Array(list)) => {
            let item = |item: &Value| if item.is_null() { String::new() } else { as_javascript_text(Some(item)) };
            list.iter().map(item).collect::<Vec<_>>().join(",")
        }
        Some(other) => other.to_string(),
    }
}

/// Money goes out as a text, the way the plugins read a Java `long`.
pub fn money<S: Serializer>(amount: &i64, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(amount)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_unknown_action_as_javascript_wrote_it() {
        let message = |value: Value| {
            let body = JsonBody { value: Some(value), ..JsonBody::default() };
            unknown(&body, &["a"]).to_string()
        };
        assert_eq!(unknown(&JsonBody::default(), &["a"]).to_string(), "Unknown action: undefined.");
        assert_eq!(message(json!({ "action": "x" })), "Unknown action: x.");
        assert_eq!(message(json!({ "action": null })), "Unknown action: null.");
        assert_eq!(message(json!({ "action": { "a": 1 } })), "Unknown action: [object Object].");
        assert_eq!(message(json!({ "action": [1, null, "b"] })), "Unknown action: 1,,b.");
    }
}
