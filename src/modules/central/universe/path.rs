//! Path parameters by name, because one handler serves paths of different depth.

use std::collections::HashMap;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;

use crate::error::{Error, Result};
use crate::http::Params;
use crate::modules::central::http::{AccountKey, uuid_param};

pub struct PathNames(HashMap<String, String>);

impl PathNames {
    pub fn text(&self, name: &str) -> &str {
        self.0.get(name).map_or("", String::as_str)
    }

    pub fn uuid(&self, name: &str) -> Result<String> {
        uuid_param(name, self.text(name))
    }

    pub fn account(&self) -> Result<AccountKey> {
        AccountKey::from_path(self.text("accountType"), self.text("accountUuid"))
    }

    /// The number of a page, from 1 to 1000.
    pub fn page(&self) -> Result<i64> {
        digits(self.text("page"), 4)
            .filter(|page| (1..=1000).contains(page))
            .ok_or_else(|| Error::bad_request("invalid_page", "page is not a page number from 1 to 1000."))
    }

    /// A block coordinate, which may be negative.
    pub fn coordinate(&self, name: &str) -> Result<i64> {
        let text = self.text(name);
        let number = match text.strip_prefix('-') {
            Some(rest) => digits(rest, 9).map(|number| -number),
            None => digits(text, 9),
        };
        number.ok_or_else(|| Error::bad_request("invalid_coordinate", format!("{name} is not a block coordinate.")))
    }
}

/// A text of 1 to `most` digits as a number.
fn digits(text: &str, most: usize) -> Option<i64> {
    let is_number = (1..=most).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit());
    if is_number { text.parse().ok() } else { None }
}

impl<S: Send + Sync> FromRequestParts<S> for PathNames {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self> {
        Params::from_request_parts(parts, state).await.map(|Params(names)| Self(names))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(name: &str, value: &str) -> PathNames {
        PathNames(HashMap::from([(name.to_owned(), value.to_owned())]))
    }

    #[test]
    fn reads_pages_and_coordinates() {
        assert_eq!(path("page", "0012").page().unwrap(), 12);
        for wrong in ["", "0", "1001", "00001", "-1", "1.5", "+1"] {
            assert_eq!(path("page", wrong).page().unwrap_err().code(), Some("invalid_page"));
        }
        assert_eq!(path("x", "-999999999").coordinate("x").unwrap(), -999_999_999);
        for wrong in ["", "-", "--1", "1234567890", "1.5"] {
            assert_eq!(path("x", wrong).coordinate("x").unwrap_err().code(), Some("invalid_coordinate"));
        }
    }
}
