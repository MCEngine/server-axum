//! Reading fields of a request, with the issues the contract documents.
//!
//! ```ignore
//! let mut fields = body.fields();
//! let title = fields.text("title").trim().min(1).max(200).required();
//! let hidden = fields.boolean("hidden").optional();
//! fields.finish()?; // Err: 400 validation_failed, with every issue
//! ```
//!
//! A field that is not valid reads as an empty value, so a handler reads all of them
//! first and uses none before `finish` answered. The messages are those of zod, which
//! clients already show.

use std::collections::HashSet;
use std::fmt::Display;
use std::sync::{Mutex, MutexGuard, PoisonError};

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::error::Error;
use crate::util::clock::Timestamp;
use crate::util::{checks, js};

/// Every issue of one validation. The lock is never waited for: it is there because a
/// handler has to be able to move between threads.
#[derive(Default)]
struct Issues {
    list: Mutex<Vec<Value>>,
}

impl Issues {
    fn list(&self) -> MutexGuard<'_, Vec<Value>> {
        self.list.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, path: &str, message: impl Display) {
        self.list().push(json!({ "path": path, "message": message.to_string() }));
    }

    fn into_error(self) -> Result<(), Error> {
        let issues = self.list.into_inner().unwrap_or_else(PoisonError::into_inner);
        if issues.is_empty() {
            return Ok(());
        }
        Err(Error::bad_request("validation_failed", "The request body or query is not valid.")
            .with(json!({ "issues": issues })))
    }
}

/// The issues of a request, or of nobody when only a stand-in value is needed.
enum Sink<'a> {
    Own(Issues),
    Shared(&'a Issues),
}

impl Sink<'_> {
    fn issues(&self) -> &Issues {
        match self {
            Self::Own(issues) => issues,
            Self::Shared(issues) => issues,
        }
    }
}

/// An object being read: a body, a query or an object inside one.
pub struct Fields<'a> {
    values: Option<&'a Map<String, Value>>,
    path: String,
    sink: Sink<'a>,
    known: HashSet<String>,
}

impl<'a> Fields<'a> {
    /// Starts on a whole body. One that is no object is an issue of its own.
    pub fn new(value: Option<&'a Value>) -> Self {
        let sink = Sink::Own(Issues::default());
        let values = value.and_then(Value::as_object);
        if values.is_none() {
            sink.issues().add("", type_message("object", value));
        }
        Self { values, path: String::new(), sink, known: HashSet::new() }
    }

    /// The place of one field, to say what kind of value belongs there.
    pub fn field(&mut self, name: &str) -> Slot<'_> {
        self.known.insert(name.to_owned());
        // Without an object there is one issue, about the object, and none per field.
        Slot {
            value: self.values.and_then(|values| values.get(name)),
            path: join(&self.path, name),
            issues: self.values.is_some().then(|| self.sink.issues()),
        }
    }

    pub fn text(&mut self, name: &str) -> Validated<'_, String> {
        self.field(name).text()
    }

    /// A whole number sent as a JSON number.
    pub fn int(&mut self, name: &str) -> Validated<'_, i64> {
        self.field(name).int()
    }

    /// A number with or without a fraction.
    pub fn number(&mut self, name: &str) -> Validated<'_, f64> {
        self.field(name).number()
    }

    pub fn boolean(&mut self, name: &str) -> Validated<'_, bool> {
        self.field(name).boolean()
    }

    /// One of the given texts.
    pub fn choice(&mut self, name: &str, options: &'static [&'static str]) -> Validated<'_, &'static str> {
        self.field(name).choice(options)
    }

    /// A whole number in a query string, where every value is text. In a body it also
    /// takes a JSON number, as `z.coerce.number()` did.
    pub fn query_int(&mut self, name: &str) -> Validated<'_, i64> {
        self.field(name).query_int()
    }

    /// A whole number sent as a JSON number or as a text, which is how the plugins send
    /// a Java `long`.
    pub fn whole_number(&mut self, name: &str) -> Validated<'_, i64> {
        self.field(name).whole_number()
    }

    /// The text that says which shape the rest has. A wrong one ends the validation, or in
    /// an object inside a body that of this object.
    pub fn discriminator(&mut self, name: &str, options: &'static [&'static str]) -> Result<&'static str, Error> {
        if self.values.is_some() {
            let value = self.values.and_then(|values| values.get(name)).and_then(Value::as_str);
            self.known.insert(name.to_owned());
            if let Some(option) = options.iter().find(|option| Some(**option) == value) {
                return Ok(option);
            }
            let message = format!("Invalid discriminator value. Expected {}", quoted(options, " | "));
            self.sink.issues().add(&join(&self.path, name), message);
        }
        let sink = std::mem::replace(&mut self.sink, Sink::Own(Issues::default()));
        match sink {
            Sink::Own(issues) => issues.into_error()?,
            shared @ Sink::Shared(_) => {
                self.sink = shared;
                // The one issue is said, and the fields of no shape are missing.
                self.values = None;
            }
        }
        Ok(options.first().copied().unwrap_or_default())
    }

    /// Adds an issue about a rule between fields. An empty name is the object itself.
    pub fn issue(&mut self, name: &str, message: impl Display) {
        if self.values.is_some() {
            self.sink.issues().add(&join(&self.path, name), message);
        }
    }

    /// Whether every field so far was valid, for a rule that only then makes sense.
    pub fn is_valid(&self) -> bool {
        self.sink.issues().list().is_empty()
    }

    /// Refuses every field that was not asked for. Call it after reading the fields.
    pub fn strict(&mut self) {
        let unknown: Vec<&str> = self
            .values
            .into_iter()
            .flat_map(Map::keys)
            .map(String::as_str)
            .filter(|key| !self.known.contains(*key))
            .collect();
        if !unknown.is_empty() {
            let message = format!("Unrecognized key(s) in object: {}", quoted(&unknown, ", "));
            self.sink.issues().add(&self.path, message);
        }
    }

    /// Fails with every issue there was.
    pub fn finish(self) -> Result<(), Error> {
        match self.sink {
            Sink::Own(issues) => issues.into_error(),
            Sink::Shared(_) => Ok(()),
        }
    }
}

/// A place in a request that a value belongs in.
pub struct Slot<'a> {
    value: Option<&'a Value>,
    path: String,
    /// Absent when nobody wants to hear about issues here.
    issues: Option<&'a Issues>,
}

impl<'a> Slot<'a> {
    /// Splits the value into missing, null and there, and reads the last.
    fn read<T>(self, expected: String, fallback: T, read: impl FnOnce(&'a Value) -> Option<T>) -> Validated<'a, T> {
        let state = match self.value {
            None => State::Missing,
            Some(Value::Null) => State::Null,
            Some(value) => match read(value) {
                Some(value) => State::Valid(value),
                None => {
                    if let Some(issues) = self.issues {
                        issues.add(&self.path, type_message(&expected, self.value));
                    }
                    State::Invalid
                }
            },
        };
        self.validated(state, fallback, &expected)
    }

    fn validated<T>(self, state: State<T>, fallback: T, expected: &str) -> Validated<'a, T> {
        Validated {
            state,
            fallback,
            if_missing: "Required".to_owned(),
            if_null: type_message(expected, Some(&Value::Null)),
            path: self.path,
            issues: self.issues,
        }
    }

    fn refuse<T>(&self, message: impl Display) -> Option<T> {
        if let Some(issues) = self.issues {
            issues.add(&self.path, message);
        }
        None
    }

    /// For a value whose own reader reports what is wrong with it.
    fn read_reporting<T>(
        self,
        expected: String,
        fallback: T,
        valid: impl FnOnce(&Self, &'a Value) -> Option<T>,
    ) -> Validated<'a, T> {
        let state = match self.value {
            None => State::Missing,
            Some(Value::Null) => State::Null,
            Some(value) => valid(&self, value).map_or(State::Invalid, State::Valid),
        };
        self.validated(state, fallback, &expected)
    }

    pub fn text(self) -> Validated<'a, String> {
        self.read("string".into(), String::new(), |value| value.as_str().map(str::to_owned))
    }

    pub fn number(self) -> Validated<'a, f64> {
        self.read("number".into(), 0.0, Value::as_f64)
    }

    pub fn boolean(self) -> Validated<'a, bool> {
        self.read("boolean".into(), false, Value::as_bool)
    }

    pub fn int(self) -> Validated<'a, i64> {
        self.read_reporting("number".into(), 0, |slot, value| match value {
            Value::Number(number) => number.as_i64().or_else(|| slot.refuse("Expected integer, received float")),
            other => slot.refuse(type_message("number", Some(other))),
        })
    }

    pub fn query_int(self) -> Validated<'a, i64> {
        let read = self.read_reporting("number".into(), 0, |slot, value| {
            let number = match value {
                Value::String(text) => js::number(text),
                Value::Number(number) => number.as_f64().unwrap_or(f64::NAN),
                Value::Bool(flag) => f64::from(u8::from(*flag)),
                _ => f64::NAN,
            };
            if number.is_nan() {
                return slot.refuse("Expected number, received nan");
            }
            if number.fract() != 0.0 || number.is_infinite() {
                return slot.refuse("Expected integer, received float");
            }
            Some(number as i64)
        });
        Validated { if_missing: "Expected number, received nan".to_owned(), ..read }
    }

    pub fn whole_number(self) -> Validated<'a, i64> {
        const INVALID: &str = "Invalid input";
        let read = self.read_reporting("number".into(), 0, |slot, value| match value {
            Value::Number(number) => number.as_i64().or_else(|| slot.refuse("Expected integer, received float")),
            Value::String(text) => {
                let digits = text.strip_prefix('-').unwrap_or(text);
                if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                    return slot.refuse(INVALID);
                }
                text.parse().ok().or_else(|| slot.refuse("Out of range."))
            }
            _ => slot.refuse(INVALID),
        });
        Validated { if_missing: INVALID.to_owned(), if_null: INVALID.to_owned(), ..read }
    }

    pub fn choice(self, options: &'static [&'static str]) -> Validated<'a, &'static str> {
        let expected = quoted(options, " | ");
        self.read_reporting(expected.clone(), options.first().copied().unwrap_or_default(), |slot, value| match value {
            Value::String(text) => options
                .iter()
                .find(|option| *option == text)
                .copied()
                .or_else(|| slot.refuse(format!("Invalid enum value. Expected {expected}, received '{text}'"))),
            other => slot.refuse(type_message(&expected, Some(other))),
        })
    }

    /// Any JSON at all.
    pub fn any(self) -> Validated<'a, Value> {
        self.read("value".into(), Value::Null, |value| Some(value.clone()))
    }

    /// A list, whose items `Validated::each` reads.
    pub fn list(self) -> Validated<'a, &'a [Value]> {
        self.read("array".into(), &[], |value| value.as_array().map(Vec::as_slice))
    }

    /// An object with its own fields.
    pub fn object<T>(self, mut read: impl FnMut(&mut Fields<'_>) -> T) -> Validated<'a, T> {
        let ignored = Issues::default();
        let fallback = read(&mut Fields {
            values: None,
            path: String::new(),
            sink: Sink::Shared(&ignored),
            known: HashSet::new(),
        });
        let (path, issues) = (self.path.clone(), self.issues);
        self.read("object".into(), fallback, |value| {
            let sink = issues.map_or_else(|| Sink::Own(Issues::default()), Sink::Shared);
            Some(read(&mut Fields { values: Some(value.as_object()?), path, sink, known: HashSet::new() }))
        })
    }

    /// An object used as a map, each value read the same way.
    pub fn map<T>(self, mut read: impl FnMut(Slot<'_>) -> T) -> Validated<'a, Vec<(String, T)>> {
        let (path, issues) = (self.path.clone(), self.issues);
        self.read("object".into(), Vec::new(), |value| {
            let entry = |(key, value): (&String, &Value)| {
                (key.clone(), read(Slot { value: Some(value), path: join(&path, key), issues }))
            };
            Some(value.as_object()?.iter().map(entry).collect())
        })
    }
}

enum State<T> {
    Missing,
    Null,
    Invalid,
    Valid(T),
}

/// A value of the right type, on its way through checks to `required`, `optional`,
/// `nullable`, `nullish`, `patch` or `default`.
#[must_use]
pub struct Validated<'a, T> {
    state: State<T>,
    fallback: T,
    if_missing: String,
    if_null: String,
    path: String,
    issues: Option<&'a Issues>,
}

impl<'a, T> Validated<'a, T> {
    fn issue(&self, message: impl Display) {
        if let Some(issues) = self.issues {
            issues.add(&self.path, message);
        }
    }

    /// Checks a value that has the right type, and goes on with it either way.
    pub fn check(self, is_right: impl FnOnce(&T) -> bool, message: impl Display) -> Self {
        if let State::Valid(value) = &self.state
            && !is_right(value)
        {
            self.issue(message);
        }
        self
    }

    /// Changes a value that has the right type.
    pub fn map<U>(self, fallback: U, change: impl FnOnce(T) -> U) -> Validated<'a, U> {
        self.try_map(fallback, "", |value| Some(change(value)))
    }

    /// Changes a value that has the right type into another, or refuses it.
    pub fn try_map<U>(self, fallback: U, message: &str, change: impl FnOnce(T) -> Option<U>) -> Validated<'a, U> {
        let state = match self.state {
            State::Missing => State::Missing,
            State::Null => State::Null,
            State::Invalid => State::Invalid,
            State::Valid(value) => match change(value) {
                Some(value) => State::Valid(value),
                None => {
                    if let Some(issues) = self.issues {
                        issues.add(&self.path, message);
                    }
                    State::Invalid
                }
            },
        };
        let Self { if_missing, if_null, path, issues, .. } = self;
        Validated { state, fallback, if_missing, if_null, path, issues }
    }

    /// The value, which must be there.
    pub fn required(self) -> T {
        match self.state {
            State::Missing => self.issue(&self.if_missing),
            State::Null => self.issue(&self.if_null),
            State::Invalid => {}
            State::Valid(value) => return value,
        }
        self.fallback
    }

    /// The value, or nothing when the field is absent. Null is an issue.
    pub fn optional(self) -> Option<T> {
        if matches!(self.state, State::Null) {
            self.issue(&self.if_null);
        }
        self.into_valid()
    }

    /// The value or null. An absent field is an issue.
    pub fn nullable(self) -> Option<T> {
        if matches!(self.state, State::Missing) {
            self.issue(&self.if_missing);
        }
        self.into_valid()
    }

    /// The value, or nothing when the field is absent or null.
    pub fn nullish(self) -> Option<T> {
        self.into_valid()
    }

    /// For a change: nothing leaves the stored value alone, `Some(None)` clears it.
    pub fn patch(self) -> Option<Option<T>> {
        match self.state {
            State::Missing | State::Invalid => None,
            State::Null => Some(None),
            State::Valid(value) => Some(Some(value)),
        }
    }

    /// The value, or another when the field is absent. Null is an issue.
    pub fn default(self, value: T) -> T {
        self.optional().unwrap_or(value)
    }

    fn into_valid(self) -> Option<T> {
        match self.state {
            State::Valid(value) => Some(value),
            _ => None,
        }
    }
}

impl<'a> Validated<'a, String> {
    pub fn trim(self) -> Self {
        self.map(String::new(), |text| js::trim(&text).to_owned())
    }

    pub fn lower(self) -> Self {
        self.map(String::new(), |text| text.to_lowercase())
    }

    pub fn min(self, characters: usize) -> Self {
        self.check(
            |text| js::length(text) >= characters,
            format_args!("String must contain at least {characters} character(s)"),
        )
    }

    pub fn max(self, characters: usize) -> Self {
        self.check(
            |text| js::length(text) <= characters,
            format_args!("String must contain at most {characters} character(s)"),
        )
    }

    /// A pattern with the message its author gave it. Without one, zod says `Invalid`.
    pub fn matches(self, pattern: &Regex, message: &str) -> Self {
        self.check(|text| pattern.is_match(text), message)
    }

    pub fn email(self) -> Self {
        self.check(|text| checks::is_email(text), "Invalid email")
    }

    pub fn url(self) -> Self {
        self.check(|text| checks::is_url(text), "Invalid url")
    }

    /// A moment with its offset, such as `2026-01-01T00:00:00Z`.
    pub fn datetime(self) -> Validated<'a, Timestamp> {
        self.try_map(Timestamp::EPOCH, "Invalid datetime", |text| Timestamp::parse(&text))
    }
}

impl Validated<'_, i64> {
    pub fn min(self, least: i64) -> Self {
        self.check(|number| *number >= least, format_args!("Number must be greater than or equal to {least}"))
    }

    pub fn max(self, most: i64) -> Self {
        self.check(|number| *number <= most, format_args!("Number must be less than or equal to {most}"))
    }

    pub fn positive(self) -> Self {
        self.check(|number| *number > 0, "Number must be greater than 0")
    }
}

impl<'a> Validated<'a, &'a [Value]> {
    pub fn min(self, items: usize) -> Self {
        self.check(|list| list.len() >= items, format_args!("Array must contain at least {items} element(s)"))
    }

    pub fn max(self, items: usize) -> Self {
        self.check(|list| list.len() <= items, format_args!("Array must contain at most {items} element(s)"))
    }

    /// Reads every item the same way: `.each(|item| item.text().min(1).required())`.
    pub fn each<T>(self, mut read: impl FnMut(Slot<'_>) -> T) -> Validated<'a, Vec<T>> {
        let (path, issues) = (self.path.clone(), self.issues);
        self.map(Vec::new(), |list| {
            let slot = |(index, value): (usize, &'a Value)| Slot {
                value: Some(value),
                path: join(&path, &index.to_string()),
                issues,
            };
            list.iter().enumerate().map(|item| read(slot(item))).collect()
        })
    }
}

fn join(path: &str, name: &str) -> String {
    match (path, name) {
        ("", name) => name.to_owned(),
        (path, "") => path.to_owned(),
        (path, name) => format!("{path}.{name}"),
    }
}

fn quoted(options: &[&str], separator: &str) -> String {
    options.iter().map(|option| format!("'{option}'")).collect::<Vec<_>>().join(separator)
}

fn type_message(expected: &str, value: Option<&Value>) -> String {
    let received = match value {
        None => return "Required".to_owned(),
        Some(Value::Null) => "null",
        Some(Value::Bool(_)) => "boolean",
        Some(Value::Number(_)) => "number",
        Some(Value::String(_)) => "string",
        Some(Value::Array(_)) => "array",
        Some(Value::Object(_)) => "object",
    };
    format!("Expected {expected}, received {received}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The issues of a value as `path: message`.
    fn issues<T>(value: Option<Value>, read: impl FnOnce(&mut Fields<'_>) -> T) -> Vec<String> {
        let mut fields = Fields::new(value.as_ref());
        read(&mut fields);
        let Err(Error::Api(error)) = fields.finish() else { return Vec::new() };
        assert_eq!((error.status.as_u16(), error.code), (400, "validation_failed"));
        let details = error.details.expect("details");
        let text = |issue: &Value, key: &str| issue[key].as_str().expect("a text").to_owned();
        details["issues"]
            .as_array()
            .expect("a list")
            .iter()
            .map(|issue| format!("{}: {}", text(issue, "path"), text(issue, "message")))
            .collect()
    }

    #[test]
    fn reads_every_kind_of_field() {
        let value = json!({
            "title": " Hello ", "count": 3, "ratio": 0.5, "on": true, "kind": "b", "long": "9223372036854775807",
            "gone": null, "tags": ["x", "y"], "nested": { "at": "2026-01-01T00:00:00+01:00" }, "map": { "k": 1 },
        });
        let mut fields = Fields::new(Some(&value));
        assert_eq!(fields.text("title").trim().min(1).max(5).required(), "Hello");
        assert_eq!(fields.int("count").min(1).required(), 3);
        assert_eq!(fields.number("ratio").required(), 0.5);
        assert!(fields.boolean("on").required());
        assert_eq!(fields.choice("kind", &["a", "b"]).required(), "b");
        assert_eq!(fields.whole_number("long").required(), i64::MAX);
        assert_eq!(fields.whole_number("count").required(), 3);
        assert_eq!(fields.query_int("count").required(), 3);
        assert_eq!(fields.text("gone").patch(), Some(None));
        assert_eq!(fields.text("absent").patch(), None);
        assert_eq!(fields.text("absent").default("x".into()), "x");
        assert_eq!(fields.field("tags").list().max(2).each(|tag| tag.text().required()).required(), ["x", "y"]);
        let at = fields.field("nested").object(|nested| nested.text("at").datetime().required()).required();
        assert_eq!(at.to_string(), "2025-12-31T23:00:00.000Z");
        assert_eq!(fields.field("map").map(|item| item.int().required()).required(), [("k".to_owned(), 1)]);
        fields.strict();
        assert!(fields.finish().is_ok());
    }

    #[test]
    fn says_what_is_wrong_as_zod_does() {
        let body = json!({
            "short": "", "long": "abcdef", "number": "1", "float": 1.5, "small": 0, "kind": "c", "other_kind": 4,
            "null": null, "list": [1, "a"], "mail": "x", "extra": 1, "more": 2,
        });
        let found = issues(Some(body), |fields| {
            fields.text("missing").required();
            fields.text("short").min(1).required();
            fields.text("long").max(5).optional();
            fields.int("number").required();
            fields.int("float").required();
            fields.int("small").min(1).required();
            fields.choice("kind", &["a", "b"]).required();
            fields.choice("other_kind", &["a", "b"]).required();
            fields.text("null").optional();
            fields.field("list").list().min(3).each(|item| item.text().required()).required();
            fields.text("mail").email().required();
            fields.whole_number("absent").required();
            fields.query_int("absent").required();
            fields.strict();
        });
        assert_eq!(
            found,
            [
                "missing: Required",
                "short: String must contain at least 1 character(s)",
                "long: String must contain at most 5 character(s)",
                "number: Expected number, received string",
                "float: Expected integer, received float",
                "small: Number must be greater than or equal to 1",
                "kind: Invalid enum value. Expected 'a' | 'b', received 'c'",
                "other_kind: Expected 'a' | 'b', received number",
                "null: Expected string, received null",
                "list: Array must contain at least 3 element(s)",
                "list.0: Expected string, received number",
                "mail: Invalid email",
                "absent: Invalid input",
                "absent: Expected number, received nan",
                ": Unrecognized key(s) in object: 'extra', 'more'",
            ]
        );
    }

    #[test]
    fn speaks_once_about_a_body_that_is_no_object() {
        let read = |fields: &mut Fields<'_>| {
            fields.text("title").required();
            fields.strict();
        };
        assert_eq!(issues(None, read), [": Required"]);
        assert_eq!(issues(Some(json!([])), read), [": Expected object, received array"]);
    }

    #[test]
    fn ends_at_an_unknown_discriminator() {
        let value = json!({ "action": "c" });
        let mut fields = Fields::new(Some(&value));
        let error = fields.discriminator("action", &["a", "b"]).unwrap_err();
        let Error::Api(error) = error else { panic!("an answer for the caller") };
        assert_eq!(
            error.details.expect("details"),
            json!({ "issues": [{ "path": "action", "message": "Invalid discriminator value. Expected 'a' | 'b'" }] })
        );
    }

    #[test]
    fn says_nothing_more_about_an_item_with_an_unknown_discriminator() {
        let body = json!({ "list": [{ "action": "c", "x": 1 }, { "action": "b" }] });
        let found = issues(Some(body), |fields| {
            let item = |item: &mut Fields<'_>| {
                item.discriminator("action", &["a", "b"]).expect("a shared answer");
                item.text("name").required();
                item.strict();
            };
            fields.field("list").list().each(|slot| slot.object(item).required()).required();
        });
        assert_eq!(found, ["list.0.action: Invalid discriminator value. Expected 'a' | 'b'", "list.1.name: Required"]);
    }
}
