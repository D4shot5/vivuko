use fw::axum::{
    Json, Router,
    extract::{Path, Query, State},
    response::Html,
    routing::{get, post},
};
use fw::schemars::JsonSchema;
use fw::serde::{Deserialize, Serialize};
use fw::sqlx::Row;
use fw::{Db, Error, Result, escape};
use std::fmt::Write;

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug)]
#[serde(crate = "fw::serde")]
#[schemars(crate = "fw::schemars")]
pub struct Item__ID__ {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
    pub likes: i64,
    pub owner: Option<String>,
}

#[derive(Deserialize, JsonSchema, Debug)]
#[serde(crate = "fw::serde")]
#[schemars(crate = "fw::schemars")]
pub struct Search__ID__ {
    pub tab: Option<String>,
    pub page: Option<u32>,
}

#[derive(Deserialize, Serialize, JsonSchema, Debug)]
#[serde(crate = "fw::serde")]
#[schemars(crate = "fw::schemars")]
pub struct New__ID__ {
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
}

async fn load(db: &Db, id: i64) -> Result<Item__ID__> {
    let row = fw::sqlx::query("select id,title,body,likes,owner from items___ID__ where id=$1")
        .bind(id)
        .fetch_one(db)
        .await?;
    Ok(Item__ID__ {
        id: row.try_get("id")?,
        title: row.try_get("title")?,
        body: row.try_get("body")?,
        tags: vec!["t__ID__".into()],
        likes: row.try_get("likes")?,
        owner: row.try_get("owner")?,
    })
}

fn layout(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html><head><title>{}</title></head><body>{}</body></html>",
        escape(title),
        body
    )
}

fn view(item: &Item__ID__, search: &Search__ID__) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "<main><h1>{}</h1><p>{}</p>",
        escape(&item.title),
        escape(&item.body)
    );
    for tag in &item.tags {
        let _ = write!(out, "<a href=\"/tags/{0}\">{0}</a>", escape(tag));
    }
    if let Some(owner) = &item.owner {
        let _ = write!(out, "<em>{}</em>", escape(owner));
    }
    match search.tab.as_deref() {
        Some("likes") => {
            let _ = write!(out, "<b>{}</b>", item.likes);
        }
        Some(other) => {
            let _ = write!(out, "<i>{}</i>", escape(other));
        }
        None => {}
    }
    let _ = write!(out, "<nav>page {}</nav></main>", search.page.unwrap_or(1));
    layout(&item.title, &out)
}

async fn page(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(search): Query<Search__ID__>,
) -> Result<Html<String>> {
    Ok(Html(view(&load(&db, id).await?, &search)))
}

async fn create(State(db): State<Db>, Json(input): Json<New__ID__>) -> Result<Json<Item__ID__>> {
    if input.title.trim().is_empty() {
        return Err(Error(
            fw::axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            "title".into(),
        ));
    }
    let row = fw::sqlx::query("insert into items___ID__(title,body) values($1,$2) returning id")
        .bind(&input.title)
        .bind(&input.body)
        .fetch_one(&db)
        .await?;
    Ok(Json(load(&db, row.try_get("id")?).await?))
}

async fn like(State(db): State<Db>, Path(id): Path<i64>) -> Result<Json<i64>> {
    let row = fw::sqlx::query("update items___ID__ set likes=likes+1 where id=$1 returning likes")
        .bind(id)
        .fetch_one(&db)
        .await?;
    Ok(Json(row.try_get("likes")?))
}

async fn schema() -> Json<fw::serde_json::Value> {
    Json(
        fw::serde_json::json!({"item":fw::schemars::schema_for!(Item__ID__),"new":fw::schemars::schema_for!(New__ID__),"search":fw::schemars::schema_for!(Search__ID__)}),
    )
}

async fn marker() -> String {
    let n: u64 = 0;
    format!("MARK-0-{}", n)
}

pub fn router() -> Router<Db> {
    Router::new()
        .route("/r__ID__/{id}", get(page).post(like))
        .route("/r__ID__", post(create))
        .route("/r__ID__-schema", get(schema))
        .route("/r__ID__-mark", get(marker))
}
