//! What a handler can ask about its request.

use std::convert::Infallible;
use std::net::IpAddr;

use axum::extract::{FromRequestParts, Path};
use axum::http::Method;
use axum::http::request::Parts;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::error::Error;
use crate::http::validate::Fields;

/// The request as it arrived, before a router took a prefix off its path.
#[derive(Clone, Debug)]
pub struct RequestContext {
    pub id: String,
    pub method: Method,
    pub path_and_query: String,
    /// The address of the connection, or the one the trusted proxies saw.
    pub ip: Option<String>,
}

impl RequestContext {
    pub fn path(&self) -> &str {
        self.path_and_query.split('?').next().unwrap_or_default()
    }

    /// Whom to count a failed login against. One home has a whole /64 network of IPv6
    /// addresses, so those count as one.
    pub fn origin(&self) -> String {
        match self.ip.as_deref().and_then(|ip| ip.parse().ok()) {
            Some(IpAddr::V6(address)) => {
                let [a, b, c, d, ..] = address.segments();
                format!("{a:x}:{b:x}:{c:x}:{d:x}::/64")
            }
            Some(IpAddr::V4(address)) => address.to_string(),
            None => "unknown".to_owned(),
        }
    }
}

impl<S: Sync> FromRequestParts<S> for RequestContext {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Error> {
        parts.extensions.get().cloned().ok_or_else(|| Error::internal("the request pipeline did not run"))
    }
}

/// The query string: every value is a text, and a key given twice is a list.
pub struct Query(Value);

impl Query {
    pub fn parse(query: &str) -> Self {
        let mut values = Map::new();
        for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
            let value = Value::from(value.into_owned());
            match values.get_mut(key.as_ref()) {
                None => {
                    values.insert(key.into_owned(), value);
                }
                Some(Value::Array(list)) => list.push(value),
                Some(first) => *first = Value::Array(vec![first.take(), value]),
            }
        }
        Self(Value::Object(values))
    }

    pub fn fields(&self) -> Fields<'_> {
        Fields::new(Some(&self.0))
    }

    /// One value as text, when the key was given exactly once.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.0.get(key)?.as_str()
    }
}

impl<S: Sync> FromRequestParts<S> for Query {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(Self::parse(parts.uri.query().unwrap_or_default()))
    }
}

/// Path parameters, decoded. One is `Params<String>`, two are `Params<(String, String)>`.
pub struct Params<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned + Send> FromRequestParts<S> for Params<T> {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Error> {
        match Path::<T>::from_request_parts(parts, state).await {
            Ok(Path(params)) => Ok(Self(params)),
            Err(_) => Err(Error::bad_request("invalid_path_parameter", "The path parameter is not valid.")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_addresses_of_one_network_as_one() {
        let origin = |ip: &str| {
            let ip = Some(ip.to_owned());
            RequestContext { id: String::new(), method: Method::GET, path_and_query: "/".to_owned(), ip }.origin()
        };
        assert_eq!(origin("203.0.113.9"), "203.0.113.9");
        assert_eq!(origin("2001:db8:1:2::1"), origin("2001:db8:1:2:ffff::9"));
        assert_ne!(origin("2001:db8:1:2::1"), origin("2001:db8:1:3::1"));
    }

    #[test]
    fn reads_a_query_string() {
        let Query(values) = Query::parse("a=1&b=x+y%21&a=2&c=");
        assert_eq!(values, serde_json::json!({ "a": ["1", "2"], "b": "x y!", "c": "" }));
    }
}
