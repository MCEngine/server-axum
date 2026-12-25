//! The whole server on a fresh database, with a fixed clock, files in memory and a fake
//! internet.
//!
//! ```ignore
//! let editor = server.register("editor").await;
//! let created = server.post("/api/v1/news").by(&editor).json(json!({ ... })).expect(201).await;
//! assert_eq!(created["hidden"], false);
//! server.get("/api/mcrealm/worlds").with_master_key().expect(200).await;
//! ```

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::extract::FromRef;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use bytes::Bytes;
use futures_util::{StreamExt, stream};
use http_body_util::BodyExt;
use serde_json::Value;
use server_axum::app::app;
use server_axum::config::DatabaseProvider;
use server_axum::modules::auth::{AuthService, Device, Registration};
use server_axum::modules::central::keys::{ApiKeyService, KeyMaterial, SignedRequest, sign_request};
use server_axum::modules::identity::{IdentityService, NewAccount};
use server_axum::state::AppState;
use server_axum::storage::MemoryStorage;
use server_axum::util::clock::{FixedClock, Timestamp};
use server_axum::util::digest::sha256_hex;
use server_axum::util::ids::secret_token;
use server_axum::util::logger::Logger;
use server_axum::util::net::{Fetched, Internet};
use tower::ServiceExt;
use url::Url;

use super::database::{OnDatabase, TestDatabase};

/// When every test starts.
pub const START: &str = "2026-01-01T00:00:00.000Z";
/// The master key of the central routes, which are on in every test.
pub const SECRET: &str = "a-central-secret-of-sufficient-length";
pub const PASSWORD: &str = "a sufficiently long passphrase";

pub struct TestServer {
    pub state: AppState,
    pub clock: FixedClock,
    pub storage: Arc<MemoryStorage>,
    pub internet: Arc<FakeInternet>,
    router: Router,
    /// Dropped last, with the database itself.
    database: TestDatabase,
}

/// Somebody with an account and a session.
pub struct Person {
    pub id: String,
    pub handle: String,
    pub access_token: String,
    pub refresh_token: String,
}

impl OnDatabase for TestServer {
    async fn open(provider: DatabaseProvider) -> Option<Self> {
        TestDatabase::open(provider).await.map(|database| Self::on(database, &[]))
    }
}

impl TestServer {
    /// A server on SQLite with these environment variables.
    pub async fn with(overrides: &[(&str, &str)]) -> Self {
        let database = TestDatabase::open(DatabaseProvider::Sqlite).await.expect("SQLite is always there");
        Self::on(database, overrides)
    }

    /// The same server started again with other environment variables, on the same data.
    pub fn restarted(self, overrides: &[(&str, &str)]) -> Self {
        Self::on(self.database, overrides)
    }

    fn on(database: TestDatabase, overrides: &[(&str, &str)]) -> Self {
        let mut keys = vec![("MCCENTRAL_SERVER_API_KEY", SECRET)];
        keys.extend(overrides);
        let clock = FixedClock::new(Timestamp::parse(START).expect("a timestamp"));
        let (storage, internet) = (Arc::new(MemoryStorage::default()), Arc::new(FakeInternet::default()));
        let state = AppState::new(
            database.config(&keys),
            Logger::recording(),
            Arc::new(clock.clone()),
            database.db.clone(),
            storage.clone(),
            internet.clone(),
        );
        Self { router: app(state.clone()), state, clock, storage, internet, database }
    }

    /// A service, as a handler would extract it.
    pub fn service<S: FromRef<AppState>>(&self) -> S {
        S::from_ref(&self.state)
    }

    pub async fn register(&self, handle: &str) -> Person {
        let account = NewAccount {
            handle: handle.to_owned(),
            display_name: handle.to_owned(),
            email: format!("{handle}@example.com"),
        };
        let registration = Registration { account, password: PASSWORD.to_owned() };
        let session = self.service::<AuthService>().register(registration, Device::default()).await;
        let session = session.expect("the account is accepted");
        let account = self.service::<IdentityService>().by_handle(handle).await.expect("the account exists");
        Person {
            id: account.id,
            handle: account.handle,
            access_token: session.access_token,
            refresh_token: session.refresh_token,
        }
    }

    /// The text of a new central key.
    pub async fn issue_central_key(&self, name: &str, scopes: &[&str]) -> String {
        let scopes: Vec<_> = scopes.iter().map(|&scope| scope.to_owned()).collect();
        let issued = self.service::<ApiKeyService>().issue(name, &scopes).await.expect("the database answers");
        issued.expect("the name is free").key
    }

    pub fn request(&self, method: Method, path: &str) -> TestRequest<'_> {
        TestRequest {
            server: self,
            method,
            path: path.to_owned(),
            headers: Vec::new(),
            body: Bytes::new(),
            central_key: None,
        }
    }

    pub fn get(&self, path: &str) -> TestRequest<'_> {
        self.request(Method::GET, path)
    }

    pub fn post(&self, path: &str) -> TestRequest<'_> {
        self.request(Method::POST, path)
    }

    pub fn put(&self, path: &str) -> TestRequest<'_> {
        self.request(Method::PUT, path)
    }

    pub fn patch(&self, path: &str) -> TestRequest<'_> {
        self.request(Method::PATCH, path)
    }

    pub fn delete(&self, path: &str) -> TestRequest<'_> {
        self.request(Method::DELETE, path)
    }
}

/// A request being put together. Nothing happens before `send` or `expect`.
#[must_use]
pub struct TestRequest<'a> {
    server: &'a TestServer,
    method: Method,
    path: String,
    headers: Vec<(String, String)>,
    body: Bytes,
    central_key: Option<String>,
}

impl TestRequest<'_> {
    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn bearer(self, token: &str) -> Self {
        self.header("authorization", &format!("Bearer {token}"))
    }

    pub fn by(self, person: &Person) -> Self {
        self.bearer(&person.access_token)
    }

    /// As a game server that holds the master key.
    pub fn with_master_key(self) -> Self {
        self.bearer(SECRET)
    }

    /// As a game server that signs with an issued key.
    pub fn signed_by(mut self, key: &str) -> Self {
        self.central_key = Some(key.to_owned());
        self
    }

    pub fn json(self, value: Value) -> Self {
        self.bytes("application/json", value.to_string())
    }

    pub fn bytes(mut self, content_type: &str, body: impl Into<Bytes>) -> Self {
        self.body = body.into();
        self.header("content-type", content_type)
    }

    /// Uploads one file, with other fields before it.
    pub fn multipart(self, fields: &[(&str, &str)], file: (&str, &str, &[u8])) -> Self {
        let mut body = Vec::new();
        for (name, value) in fields {
            body.extend(
                format!("--limit\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").bytes(),
            );
        }
        let (field, name, content) = file;
        let disposition = format!("form-data; name=\"{field}\"; filename=\"{name}\"");
        let head =
            format!("--limit\r\nContent-Disposition: {disposition}\r\nContent-Type: application/octet-stream\r\n\r\n");
        body.extend(head.bytes());
        body.extend(content);
        body.extend(b"\r\n--limit--\r\n");
        self.bytes("multipart/form-data; boundary=limit", body)
    }

    pub async fn send(self) -> Answer {
        let mut request = Request::builder().method(&self.method).uri(&self.path);
        if !self.body.is_empty() {
            request = request.header("content-length", self.body.len());
        }
        for (name, value) in &self.headers {
            request = request.header(name, value);
        }
        if let Some(key) = &self.central_key {
            request = request.header("authorization", self.signature(key));
        }
        let request = request.body(Body::from(self.body)).expect("a valid request");
        let response = self.server.router.clone().oneshot(request).await.expect("a router cannot fail");
        let (status, headers) = (response.status(), response.headers().clone());
        let body = response.into_body().collect().await.expect("a whole body").to_bytes();
        Answer { status, headers, body }
    }

    /// Sends it, checks the status, and answers the JSON body.
    pub async fn expect(self, status: u16) -> Value {
        let what = format!("{} {}", self.method, self.path);
        let answer = self.send().await;
        assert_eq!(answer.status.as_u16(), status, "{what} answered {}", String::from_utf8_lossy(&answer.body));
        answer.json()
    }

    /// Sends it, and checks the status and the error code.
    pub async fn expect_error(self, status: u16, code: &str) -> Value {
        let body = self.expect(status).await;
        assert_eq!(body["error"]["code"], code, "{body}");
        body["error"].clone()
    }

    /// The `Authorization` header `signed_by` sends.
    pub fn signature(&self, key: &str) -> String {
        let signed = SignedRequest {
            method: self.method.as_str(),
            path: &self.path,
            timestamp: self.server.state.now().millis(),
            nonce: &secret_token(),
            body_sha256: &sha256_hex(&self.body),
        };
        sign_request(&KeyMaterial::parse(key).expect("a key"), &signed).expect("a signature")
    }
}

pub struct Answer {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Bytes,
}

impl Answer {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name)?.to_str().ok()
    }

    /// The JSON body, or null when there is none.
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_default()
    }
}

/// Every host is public, and only the URLs a test put there answer.
#[derive(Default)]
pub struct FakeInternet {
    pages: Mutex<HashMap<String, (u16, Bytes)>>,
    redirects: Mutex<HashMap<String, String>>,
    hosts: Mutex<HashMap<String, Vec<IpAddr>>>,
}

impl FakeInternet {
    pub fn serve(&self, url: &str, status: u16, body: impl Into<Bytes>) {
        self.pages.lock().unwrap().insert(url.to_owned(), (status, body.into()));
    }

    pub fn redirect(&self, url: &str, location: &str) {
        self.redirects.lock().unwrap().insert(url.to_owned(), location.to_owned());
    }

    pub fn resolve_to(&self, host: &str, addresses: &[&str]) {
        let addresses = addresses.iter().map(|address| address.parse().expect("an address")).collect();
        self.hosts.lock().unwrap().insert(host.to_owned(), addresses);
    }
}

#[async_trait]
impl Internet for FakeInternet {
    async fn resolve(&self, host: &str) -> std::io::Result<Vec<IpAddr>> {
        let public = || vec![IpAddr::from([93, 184, 215, 14])];
        Ok(self.hosts.lock().unwrap().get(host).cloned().unwrap_or_else(public))
    }

    async fn get(&self, url: &Url) -> Result<Fetched, String> {
        let location = self.redirects.lock().unwrap().get(url.as_str()).cloned();
        let page = self.pages.lock().unwrap().get(url.as_str()).cloned();
        let redirect = location.as_ref().map(|_| (302, Bytes::new()));
        let (status, body) = redirect.or(page).ok_or("connection refused")?;
        Ok(Fetched {
            status,
            location,
            content_length: Some(body.len() as u64),
            body: stream::once(async move { Ok(body) }).boxed(),
        })
    }
}
