//! What every route shares: the request pipeline, extractors, validation and uploads.

mod body;
mod context;
mod multipart;
mod pipeline;
mod validate;

pub use body::{BodyLimit, JsonBody, MEGABYTE, carries_json, read_body};
pub use context::{Params, Query, RequestContext};
pub use multipart::{Multipart, UploadedFile, json_field, read_multipart};
pub use pipeline::{no_route, serve_with};
pub use validate::{Fields, Slot, Validated};
