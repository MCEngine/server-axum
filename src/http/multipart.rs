//! Reading an upload: one file and a few text fields.

use std::collections::HashMap;

use axum::body::Body;
use axum::extract::Request;
use axum::http::header::CONTENT_TYPE;
use bytes::{Bytes, BytesMut};
use multer::Constraints;
use serde_json::{Value, json};

use crate::error::Error;
use crate::util::js;

const MAX_FIELDS: usize = 20;
const MAX_FIELD_BYTES: usize = 128 * 1024;

pub struct UploadedFile {
    pub field_name: String,
    pub file_name: String,
    pub bytes: Bytes,
}

/// A multipart request that was read to its end.
pub struct Multipart {
    pub fields: HashMap<String, String>,
    pub file: UploadedFile,
}

/// Reads a multipart request that carries exactly one file, refusing it as soon as the
/// file passes `max_file_bytes`: a hostile upload is never held in memory to be measured.
pub async fn read_multipart(request: Request<Body>, max_file_bytes: u64) -> Result<Multipart, Error> {
    let content_type = request.headers().get(CONTENT_TYPE).and_then(|value| value.to_str().ok()).unwrap_or_default();
    if !content_type.starts_with("multipart/form-data") {
        return Err(Error::bad_request("not_multipart", "This route expects a multipart/form-data request."));
    }
    let boundary = multer::parse_boundary(content_type).map_err(malformed)?;
    // The parts are measured below, so a reason can be given for each.
    let mut parts = multer::Multipart::with_constraints(
        request.into_body().into_data_stream(),
        boundary,
        Constraints::new(),
    );

    let mut fields = HashMap::new();
    let mut file = None;
    while let Some(mut part) = parts.next_field().await.map_err(malformed)? {
        let name = part.name().unwrap_or_default().to_owned();
        if let Some(file_name) = part.file_name().map(str::to_owned) {
            if file.is_some() {
                return Err(Error::bad_request("too_many_files", "Send exactly one file."));
            }
            let mut bytes = BytesMut::new();
            while let Some(chunk) = part.chunk().await.map_err(malformed)? {
                if (bytes.len() + chunk.len()) as u64 > max_file_bytes {
                    return Err(Error::payload_too_large("file_too_large", "That file is larger than the limit.")
                        .with(json!({ "limit": max_file_bytes })));
                }
                bytes.extend_from_slice(&chunk);
            }
            file = Some(UploadedFile { field_name: name, file_name, bytes: bytes.freeze() });
        } else {
            let mut value = BytesMut::new();
            while let Some(chunk) = part.chunk().await.map_err(malformed)? {
                // A longer value is cut, as this route has always done.
                let room = MAX_FIELD_BYTES - value.len();
                value.extend_from_slice(&chunk[..chunk.len().min(room)]);
            }
            if fields.len() < MAX_FIELDS {
                fields.insert(name, String::from_utf8_lossy(&value).into_owned());
            }
        }
    }
    let file = file.ok_or_else(|| Error::bad_request("no_file", "No file part was present in the request."))?;
    Ok(Multipart { fields, file })
}

fn malformed(error: multer::Error) -> Error {
    Error::bad_request("malformed_multipart", "That multipart body could not be read.")
        .with(json!({ "reason": error.to_string() }))
}

/// Parses a JSON field of an upload. Nothing when it is absent or blank.
pub fn json_field(fields: &HashMap<String, String>, name: &str) -> Result<Option<Value>, Error> {
    match fields.get(name).filter(|text| !js::trim(text).is_empty()) {
        None => Ok(None),
        Some(text) => serde_json::from_str(text)
            .map(|value| Some(js::whole_numbers(value)))
            .map_err(|_| Error::bad_request("malformed_field", format!("The {name} field is not valid JSON."))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(content_type: &str, body: &str) -> Request<Body> {
        Request::builder().header(CONTENT_TYPE, content_type).body(Body::from(body.to_owned())).expect("a request")
    }

    fn upload(parts: &[(&str, &str)]) -> Request<Body> {
        let mut body = String::new();
        for (disposition, content) in parts {
            body += &format!("--x\r\nContent-Disposition: form-data; {disposition}\r\n\r\n{content}\r\n");
        }
        request("multipart/form-data; boundary=x", &(body + "--x--\r\n"))
    }

    const JAR: (&str, &str) = ("name=\"file\"; filename=\"a.jar\"", "bytes");

    #[tokio::test]
    async fn reads_a_file_and_its_fields() {
        let read = read_multipart(upload(&[("name=\"meta\"", "{\"a\":1.0}"), JAR]), 5).await.unwrap();
        assert_eq!((read.file.file_name.as_str(), &read.file.bytes[..]), ("a.jar", &b"bytes"[..]));
        assert_eq!(json_field(&read.fields, "meta").unwrap(), Some(json!({ "a": 1 })));
        assert_eq!(json_field(&read.fields, "absent").unwrap(), None);
    }

    #[tokio::test]
    async fn names_what_is_wrong_with_an_upload() {
        for (request, code) in [
            (request("application/json", "{}"), "not_multipart"),
            (upload(&[("name=\"meta\"", "x")]), "no_file"),
            (upload(&[JAR, JAR]), "too_many_files"),
            (upload(&[("name=\"file\"; filename=\"a.jar\"", "123456")]), "file_too_large"),
            (request("multipart/form-data; boundary=x", "--x\r\nnothing"), "malformed_multipart"),
        ] {
            let error = read_multipart(request, 5).await.err().expect("a refusal");
            assert_eq!(error.code(), Some(code));
        }
    }
}
