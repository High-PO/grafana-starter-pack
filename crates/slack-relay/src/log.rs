//! One JSON object per line on stdout. Values are JSON-encoded, so control characters in a value
//! cannot forge log lines. Only static messages and explicitly passed fields are logged.

use std::io::Write;

use serde_json::{Map, Value};

use crate::clock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    Error,
    Warn,
    Info,
    Debug,
}

impl Level {
    pub(crate) fn parse(raw: &str) -> Option<Self> {
        match raw {
            "error" => Some(Self::Error),
            "warn" => Some(Self::Warn),
            "info" => Some(Self::Info),
            "debug" => Some(Self::Debug),
            _ => None,
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Field<'a> {
    Str(&'a str),
    Num(u64),
    Bool(bool),
}

impl From<Field<'_>> for Value {
    fn from(field: Field<'_>) -> Self {
        match field {
            Field::Str(s) => Value::String(s.to_owned()),
            Field::Num(n) => Value::from(n),
            Field::Bool(b) => Value::Bool(b),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Logger {
    level: Level,
}

impl Logger {
    pub(crate) const fn new(level: Level) -> Self {
        Self { level }
    }

    pub(crate) fn log(self, level: Level, msg: &'static str, fields: &[(&'static str, Field<'_>)]) {
        if level > self.level {
            return;
        }
        let mut obj = Map::new();
        let _ = obj.insert(
            "time".to_owned(),
            Value::String(clock::rfc3339(clock::system_now()).unwrap_or_default()),
        );
        let _ = obj.insert("level".to_owned(), Value::String(level.as_str().to_owned()));
        let _ = obj.insert("msg".to_owned(), Value::String(msg.to_owned()));
        for (key, value) in fields {
            let _ = obj.insert((*key).to_owned(), (*value).into());
        }
        let Ok(mut line) = serde_json::to_vec(&Value::Object(obj)) else {
            return;
        };
        line.push(b'\n');
        let _ = std::io::stdout().lock().write_all(&line);
    }

    pub(crate) fn info(self, msg: &'static str, fields: &[(&'static str, Field<'_>)]) {
        self.log(Level::Info, msg, fields);
    }

    pub(crate) fn warn(self, msg: &'static str, fields: &[(&'static str, Field<'_>)]) {
        self.log(Level::Warn, msg, fields);
    }
}
