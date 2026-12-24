//! A logger that writes one JSON object per line.

use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Map, Value, json};

use crate::util::clock::{Clock, SystemClock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
    Silent,
}

impl LogLevel {
    fn name(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
            Self::Silent => "silent",
        }
    }
}

/// One line a recording logger kept.
#[derive(Clone, Debug)]
pub struct LogLine {
    pub level: LogLevel,
    pub message: String,
    pub fields: Value,
}

#[derive(Clone)]
pub struct Logger {
    threshold: LogLevel,
    recorded: Option<Arc<Mutex<Vec<LogLine>>>>,
}

impl Logger {
    /// Warnings and errors go to standard error, the rest to standard output.
    pub fn new(threshold: LogLevel) -> Self {
        Self { threshold, recorded: None }
    }

    /// Keeps every line instead of printing it, for a test to read with `lines`.
    pub fn recording() -> Self {
        Self { threshold: LogLevel::Debug, recorded: Some(Arc::default()) }
    }

    pub fn lines(&self) -> Vec<LogLine> {
        self.recorded
            .as_ref()
            .map(|lines| lines.lock().unwrap_or_else(PoisonError::into_inner).clone())
            .unwrap_or_default()
    }

    /// `fields` is a JSON object, written after the level, the time and the message.
    pub fn debug(&self, message: &str, fields: Value) {
        self.emit(LogLevel::Debug, message, fields);
    }

    pub fn info(&self, message: &str, fields: Value) {
        self.emit(LogLevel::Info, message, fields);
    }

    pub fn warn(&self, message: &str, fields: Value) {
        self.emit(LogLevel::Warn, message, fields);
    }

    pub fn error(&self, message: &str, fields: Value) {
        self.emit(LogLevel::Error, message, fields);
    }

    fn emit(&self, level: LogLevel, message: &str, fields: Value) {
        if level < self.threshold {
            return;
        }
        if let Some(lines) = &self.recorded {
            let line = LogLine { level, message: message.to_owned(), fields };
            lines.lock().unwrap_or_else(PoisonError::into_inner).push(line);
            return;
        }
        let line = render(level, message, fields);
        if level >= LogLevel::Warn {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
    }
}

fn render(level: LogLevel, message: &str, fields: Value) -> String {
    let mut line = Map::new();
    line.insert("level".into(), json!(level.name()));
    line.insert("time".into(), json!(SystemClock.now()));
    line.insert("message".into(), json!(message));
    if let Value::Object(fields) = fields {
        line.extend(fields);
    }
    Value::Object(line).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_level_time_message_then_fields() {
        let line = render(LogLevel::Info, "server listening", json!({ "port": 3000 }));
        assert!(line.starts_with("{\"level\":\"info\",\"time\":\"20"));
        assert!(line.ends_with("\"message\":\"server listening\",\"port\":3000}"));
    }
}
