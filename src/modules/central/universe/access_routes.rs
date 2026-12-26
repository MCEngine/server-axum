//! The access routes of one kind of place: its rules, and whether an account may enter.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use super::memberships;
use super::path::PathNames;
use crate::error::Result;
use crate::http::JsonBody;
use crate::modules::central::access::{self, AccessQuestion, RuleTable};
use crate::state::AppState;

/// A world or a realm somebody wants to enter.
pub struct Place {
    pub id: String,
    pub is_open: bool,
}

/// A kind of place with access rules.
pub trait AccessPlace: Send + Sync + 'static {
    const RULES: &'static RuleTable;

    /// The place a path names, which has to exist.
    fn find(app: &AppState, path: &PathNames) -> impl Future<Output = Result<Place>> + Send;
}

/// `{base}/access/rules` and `{base}/access/{accountType}/{accountUuid}`, and `all` for the
/// rules of every place of the kind.
pub fn access_routes<P: AccessPlace>(base: &str, all: &str) -> Router<AppState> {
    let rules = get(list::<P>).put(replace::<P>).post(add::<P>).delete(remove::<P>);
    Router::new()
        .route(&format!("{base}/access/rules"), rules)
        .route(&format!("{base}/access/{{accountType}}/{{accountUuid}}"), get(check::<P>))
        .route(all, get(list_all::<P>))
}

async fn list_all<P: AccessPlace>(State(app): State<AppState>) -> Result<Json<Value>> {
    Ok(Json(json!({ "access_rules": P::RULES.list_all(&app.db).await? })))
}

async fn list<P: AccessPlace>(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    let place = P::find(&app, &path).await?;
    Ok(Json(json!({ "rules": P::RULES.list(&app.db, &place.id).await? })))
}

async fn replace<P: AccessPlace>(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let place = P::find(&app, &path).await?;
    P::RULES.replace(&app.db, &place.id, &access::rules(&body)?, app.now()).await?;
    Ok(Json(json!({ "rules": P::RULES.list(&app.db, &place.id).await? })))
}

async fn add<P: AccessPlace>(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Response> {
    let place = P::find(&app, &path).await?;
    let added = P::RULES.add(&app.db, &place.id, &access::rule(&body)?, app.now()).await?;
    let status = if added { StatusCode::CREATED } else { StatusCode::OK };
    let rules = P::RULES.list(&app.db, &place.id).await?;
    Ok((status, Json(json!({ "added": added, "rules": rules }))).into_response())
}

async fn remove<P: AccessPlace>(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let place = P::find(&app, &path).await?;
    let removed = P::RULES.remove(&app.db, &place.id, &access::rule(&body)?).await?;
    Ok(Json(json!({ "removed": removed, "rules": P::RULES.list(&app.db, &place.id).await? })))
}

async fn check<P: AccessPlace>(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    let place = P::find(&app, &path).await?;
    let account = path.account()?;
    let rules = P::RULES.list(&app.db, &place.id).await?;
    let membership = memberships::active_type(&app.db, &account, app.now()).await?;
    let question =
        AccessQuestion { is_open: place.is_open, rules: &rules, account: &account, membership: membership.as_deref() };
    Ok(Json(json!({ "access": question.decide().view() })))
}
