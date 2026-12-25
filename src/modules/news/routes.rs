//! The routes under `/api/v1/news`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{NewNews, NewsRecord};
use super::service::{Edit, NewsService};
use crate::error::Result;
use crate::http::{JsonBody, Params, Query, RequestContext, Validated};
use crate::modules::audit::{AuditEntry, AuditService, SubjectType};
use crate::modules::auth::{Actor, MaybeActor, Session};
use crate::modules::identity::{IdentityService, public_account};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/news", get(list).post(create)).route("/news/{id}", get(read).patch(edit).delete(remove))
}

fn title(field: Validated<'_, String>) -> Validated<'_, String> {
    field.trim().min(1).max(200)
}

fn summary(field: Validated<'_, String>) -> Validated<'_, String> {
    field.trim().min(1).max(300)
}

fn text(field: Validated<'_, String>) -> Validated<'_, String> {
    field.min(1).max(100_000)
}

async fn list(
    State(news): State<NewsService>,
    State(identity): State<IdentityService>,
    reader: MaybeActor,
    query: Query,
) -> Result<Response> {
    let mut fields = query.fields();
    let limit = fields.query_int("limit").min(1).max(50).default(10);
    let cursor = fields.text("cursor").optional();
    fields.finish()?;

    let rows = news.list(limit, cursor.as_deref(), reader.person()).await?;
    let mut data = Vec::with_capacity(rows.len());
    for row in &rows {
        data.push(view(row, &identity).await?);
    }
    // Only a full page can have another one behind it.
    let next = rows.last().filter(|_| rows.len() as i64 == limit).map(|row| &row.id);
    Ok(Json(json!({ "data": data, "next_cursor": next })).into_response())
}

async fn read(
    State(news): State<NewsService>,
    State(identity): State<IdentityService>,
    reader: MaybeActor,
    Params(id): Params<String>,
) -> Result<Response> {
    let record = news.read(&id, reader.person()).await?;
    Ok(Json(view(&record, &identity).await?).into_response())
}

async fn create(
    State(news): State<NewsService>,
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    context: RequestContext,
    body: JsonBody,
) -> Result<Response> {
    news.assert_author(&actor.account_id)?;
    let mut fields = body.fields();
    let new = NewNews {
        author_account_id: actor.account_id.clone(),
        title: title(fields.text("title")).required(),
        summary: summary(fields.text("summary")).required(),
        body: text(fields.text("body")).required(),
    };
    fields.finish()?;

    let record = news.create(new).await?;
    record_event(&audit, &actor, "news.created", &record, context).await;
    Ok((StatusCode::CREATED, Json(view(&record, &identity).await?)).into_response())
}

async fn edit(
    State(news): State<NewsService>,
    State(identity): State<IdentityService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params(id): Params<String>,
    context: RequestContext,
    body: JsonBody,
) -> Result<Response> {
    news.assert_author(&actor.account_id)?;
    let mut fields = body.fields();
    let change = Edit {
        title: title(fields.text("title")).optional(),
        summary: summary(fields.text("summary")).optional(),
        body: text(fields.text("body")).optional(),
        hidden: fields.boolean("hidden").optional(),
    };
    fields.finish()?;
    let existing = news.changeable(&id, &actor.account_id, change.only_hides()).await?;

    let action = match change.hidden {
        None => "news.edited",
        Some(true) => "news.hidden",
        Some(false) => "news.shown",
    };
    let record = news.edit(&existing.id, change).await?;
    record_event(&audit, &actor, action, &record, context).await;
    Ok(Json(view(&record, &identity).await?).into_response())
}

async fn remove(
    State(news): State<NewsService>,
    State(audit): State<AuditService>,
    Session(actor): Session,
    Params(id): Params<String>,
    context: RequestContext,
) -> Result<Response> {
    news.assert_author(&actor.account_id)?;
    let existing = news.changeable(&id, &actor.account_id, false).await?;
    news.delete(&existing.id).await?;
    record_event(&audit, &actor, "news.deleted", &existing, context).await;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn record_event(audit: &AuditService, actor: &Actor, action: &str, news: &NewsRecord, context: RequestContext) {
    let entry = AuditEntry {
        actor: Some(actor),
        subject: (SubjectType::News, &news.id),
        action,
        metadata: Some(json!({ "title": news.title })),
        ip: context.ip,
    };
    audit.record(entry).await;
}

/// An item with its author. `hidden_at` is there only while the item is hidden.
async fn view(news: &NewsRecord, identity: &IdentityService) -> Result<Value> {
    let author = identity.require_account(&news.author_account_id).await?;
    let mut view = json!({
        "id": news.id,
        "title": news.title,
        "summary": news.summary,
        "body": news.body,
        "created_at": news.created_at,
        "updated_at": news.updated_at,
        "hidden": news.hidden_at.is_some(),
    });
    if let Some(hidden_at) = news.hidden_at {
        view["hidden_at"] = json!(hidden_at);
    }
    view["author"] = public_account(&author);
    Ok(view)
}
