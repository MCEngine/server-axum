//! The artifact catalogue: products, versions and files.

mod jar;
mod repository;
mod routes;
mod service;
mod validation;
mod view;

pub use jar::{inspect_jar, safe_file_name};
pub use routes::routes;
pub use service::ProductService;
pub use validation::KINDS;
pub use view::jar_response;
