//! The values a statement binds.

use crate::util::clock::Timestamp;

/// One bound value. An absent value keeps its type, which PostgreSQL asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(Option<String>),
    Int(Option<i64>),
    Real(Option<f64>),
    Bool(Option<bool>),
    Time(Option<Timestamp>),
    Json(Option<serde_json::Value>),
}

macro_rules! from {
    ($variant:ident: $($source:ty => $convert:expr),+ $(,)?) => {$(
        impl From<$source> for Value {
            fn from(value: $source) -> Self {
                Self::$variant(Some($convert(value)))
            }
        }

        impl From<Option<$source>> for Value {
            fn from(value: Option<$source>) -> Self {
                Self::$variant(value.map($convert))
            }
        }
    )+};
}

from!(Text: &str => str::to_owned, String => |text| text, &String => String::clone);
from!(Int: i64 => |n| n, i32 => i64::from, u32 => i64::from);
from!(Real: f64 => |n| n);
from!(Bool: bool => |b| b);
from!(Time: Timestamp => |at| at);
from!(Json: serde_json::Value => |json| json);
