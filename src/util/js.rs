//! JavaScript rules the HTTP contract and the environment still follow, because
//! clients and deployments were written against a server that applied them.

use serde_json::Value;

/// What `String.prototype.trim` removes: `trim` in Rust keeps a byte order mark
/// and removes U+0085, JavaScript does the opposite.
pub fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// The length JavaScript reports: UTF-16 code units.
pub fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `Number(text)`: an empty text is 0, and a text that is no number is NaN.
pub fn number(text: &str) -> f64 {
    let text = trim(text);
    if text.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(digits) = text.strip_prefix(prefix) {
            return u64::from_str_radix(digits, radix).map_or(f64::NAN, |n| n as f64);
        }
    }
    match text {
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        // Rust also reads `inf` and `nan`, which JavaScript does not.
        _ if text.chars().any(|c| c.is_ascii_alphabetic() && !matches!(c, 'e' | 'E')) => f64::NAN,
        _ => text.parse().unwrap_or(f64::NAN),
    }
}

/// A float as `JSON.stringify` writes it: without a fraction when it has none.
pub fn json_number(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() <= 9_007_199_254_740_991.0 {
        (value as i64).into()
    } else {
        value.into()
    }
}

/// Reads `64.0` as `64` throughout a value, because JavaScript has one kind of number.
pub fn whole_numbers(value: Value) -> Value {
    match value {
        Value::Number(number) => match number.as_f64() {
            Some(float) if number.is_f64() => json_number(float),
            _ => Value::Number(number),
        },
        Value::Array(list) => list.into_iter().map(whole_numbers).collect(),
        Value::Object(map) => map.into_iter().map(|(key, value)| (key, whole_numbers(value))).collect(),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_numbers_as_javascript_does() {
        assert_eq!(number(" 8080 "), 8080.0);
        assert_eq!(number(""), 0.0);
        assert_eq!(number("0x10"), 16.0);
        assert_eq!(number("1e3"), 1000.0);
        assert!(number("not-a-port").is_nan());
        assert!(number("inf").is_nan());
    }

    #[test]
    fn counts_and_trims_text_as_javascript_does() {
        assert_eq!(length("a\u{1F600}"), 3);
        assert_eq!(trim("\u{feff} a \n"), "a");
    }

    #[test]
    fn writes_a_whole_float_without_a_fraction() {
        assert_eq!(json_number(64.0).to_string(), "64");
        assert_eq!(json_number(64.5).to_string(), "64.5");
        let value = serde_json::from_str(r#"{"a":[1.0,2.5,9007199254740993]}"#).unwrap();
        assert_eq!(whole_numbers(value).to_string(), r#"{"a":[1,2.5,9007199254740993]}"#);
    }
}
