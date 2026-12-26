//! The routes of inventory pages, ender chest pages, equipment and snapshots.

use axum::extract::State;
use axum::routing::{delete, get, put};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::contents::contents;
use super::pages::{Deletion, NewPage, PageKind, PageStore, PageTables, SessionClaim, Snapshot};
use super::parcel_routes::{self, account, ids, parcels};
use super::path::PathNames;
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Slot};
use crate::modules::central::http::uuid;
use crate::state::AppState;

/// A plugin with pages.
pub trait PageFamily: Send + Sync + 'static {
    const TABLES: &'static PageTables;

    /// The realm whose pages a path names, which has to exist. Nothing for a plugin
    /// whose pages are the same everywhere.
    fn realm(app: &AppState, path: &PathNames) -> impl Future<Output = Result<Option<String>>> + Send;
}

/// `{base}/accounts/{accountType}/{accountUuid}/` and `inventory`, `enderchest`,
/// `equipment` or `snapshot`.
pub fn page_routes<F: PageFamily>(base: &str) -> Router<AppState> {
    let account = format!("{base}/accounts/{{accountType}}/{{accountUuid}}");
    let kinds = [("inventory", PageKind::Inventory), ("enderchest", PageKind::Enderchest)];
    let routes = Router::new()
        .route(&format!("{account}/equipment"), get(read_equipment::<F>).put(save_equipment::<F>))
        .route(&format!("{account}/snapshot"), put(save_snapshot::<F>))
        .route(&format!("{account}/item-parcels"), get(parcel_routes::list::<F>));
    kinds.into_iter().fold(routes, |routes, (name, kind)| {
        let list = get(move |app: State<AppState>, path: PathNames| list::<F>(app, path, kind));
        let page = get(move |app: State<AppState>, path: PathNames| read_page::<F>(app, path, kind))
            .put(move |app: State<AppState>, path: PathNames, body: JsonBody| save_page::<F>(app, path, body, kind));
        routes.route(&format!("{account}/{name}"), list).route(&format!("{account}/{name}/{{page}}"), page)
    })
}

/// `DELETE /accounts/{accountType}/{accountUuid}`, which deletes what a plugin keeps of an account.
pub fn delete_routes<F: PageFamily>() -> Router<AppState> {
    Router::new().route("/accounts/{accountType}/{accountUuid}", delete(delete_account::<F>))
}

async fn delete_account<F: PageFamily>(
    State(app): State<AppState>,
    path: PathNames,
    body: JsonBody,
) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let deletion = Deletion {
        server_id: uuid(fields.text("server_id")).required(),
        heir: account(fields.field("heir")),
        sent: parcels(fields.field("sent"), F::TABLES.parcels.has_realms),
    };
    fields.strict();
    fields.finish()?;
    F::TABLES.delete_account(&app.db, &path.account()?, &deletion, app.now()).await?;
    Ok(Json(json!({ "deleted": true })))
}

async fn store<F: PageFamily>(app: &AppState, path: &PathNames) -> Result<PageStore> {
    Ok(PageStore { tables: F::TABLES, realm_id: F::realm(app, path).await? })
}

async fn list<F: PageFamily>(State(app): State<AppState>, path: PathNames, kind: PageKind) -> Result<Json<Value>> {
    let store = store::<F>(&app, &path).await?;
    Ok(Json(json!({ "pages": store.list(&app.db, kind, &path.account()?).await? })))
}

async fn read_page<F: PageFamily>(State(app): State<AppState>, path: PathNames, kind: PageKind) -> Result<Json<Value>> {
    let store = store::<F>(&app, &path).await?;
    let page = store.page(&app.db, kind, &path.account()?, path.page()?).await?;
    let page = page.ok_or_else(|| Error::not_found("page_not_found", "No such page is stored."))?;
    Ok(Json(json!({ "page": page })))
}

async fn save_page<F: PageFamily>(
    State(app): State<AppState>,
    path: PathNames,
    body: JsonBody,
    kind: PageKind,
) -> Result<Json<Value>> {
    let store = store::<F>(&app, &path).await?;
    let (contents, session) = read_contents(&body)?;
    let (account, page_number, now) = (path.account()?, path.page()?, app.now());
    let answer = json!({ "page": { "page_number": page_number, "contents": contents, "updated_at": now } });

    let page = vec![NewPage { page_number, contents }];
    let snapshot = match kind {
        PageKind::Inventory => Snapshot { inventory: page, ..Snapshot::default() },
        PageKind::Enderchest => Snapshot { enderchest: page, ..Snapshot::default() },
    };
    store.save(&app.db, &account, &snapshot, &session, now).await?;
    Ok(Json(answer))
}

async fn read_equipment<F: PageFamily>(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    let store = store::<F>(&app, &path).await?;
    let equipment = store.equipment(&app.db, &path.account()?).await?;
    let equipment = equipment.ok_or_else(|| Error::not_found("equipment_not_found", "No equipment is stored."))?;
    Ok(Json(json!({ "equipment": equipment })))
}

async fn save_equipment<F: PageFamily>(
    State(app): State<AppState>,
    path: PathNames,
    body: JsonBody,
) -> Result<Json<Value>> {
    let store = store::<F>(&app, &path).await?;
    let (contents, session) = read_contents(&body)?;
    let (account, now) = (path.account()?, app.now());
    let answer = json!({ "equipment": { "contents": contents, "updated_at": now } });
    let snapshot = Snapshot { equipment: Some(contents), ..Snapshot::default() };
    store.save(&app.db, &account, &snapshot, &session, now).await?;
    Ok(Json(answer))
}

async fn save_snapshot<F: PageFamily>(
    State(app): State<AppState>,
    path: PathNames,
    body: JsonBody,
) -> Result<Json<Value>> {
    let store = store::<F>(&app, &path).await?;
    let (snapshot, session) = read_snapshot(&body, F::TABLES.parcels.has_realms)?;
    store.save(&app.db, &path.account()?, &snapshot, &session, app.now()).await?;
    Ok(Json(json!({ "saved": true })))
}

fn read_contents(body: &JsonBody) -> Result<(String, SessionClaim)> {
    let mut fields = body.fields();
    let read = (contents(fields.text("contents")).required(), session(&mut fields));
    fields.strict();
    fields.finish()?;
    Ok(read)
}

fn read_snapshot(body: &JsonBody, has_realms: bool) -> Result<(Snapshot, SessionClaim)> {
    let mut fields = body.fields();
    let snapshot = Snapshot {
        inventory: pages(fields.field("inventory")),
        equipment: contents(fields.text("equipment")).nullish(),
        enderchest: pages(fields.field("enderchest")),
        sent: parcels(fields.field("sent"), has_realms),
        received: ids(fields.field("received")),
    };
    let session = session(&mut fields);
    fields.strict();
    fields.finish()?;
    Ok((snapshot, session))
}

fn session(fields: &mut Fields<'_>) -> SessionClaim {
    let read = |session: &mut Fields<'_>| {
        let server_id = uuid(session.text("server_id")).required();
        let is_released = session.boolean("release").default(false);
        session.strict();
        SessionClaim { server_id, is_released }
    };
    fields.field("session").object(read).required()
}

fn pages(field: Slot<'_>) -> Vec<NewPage> {
    let page = |item: Slot<'_>| {
        item.object(|page| {
            let page_number = page.int("page_number").min(1).max(1000).required();
            let contents = contents(page.text("contents")).required();
            page.strict();
            NewPage { page_number, contents }
        })
        .required()
    };
    field.list().max(1000).each(page).default(Vec::new())
}
