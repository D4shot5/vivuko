import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

export const GROUPS = [
  ["posts", "Post"],
  ["users", "User"],
  ["comments", "Comment"],
  ["tags", "Tag"],
  ["orders", "Order"],
  ["products", "Product"],
  ["invoices", "Invoice"],
  ["teams", "Team"],
  ["projects", "Project"],
  ["events", "Event"],
] as const;
export const SECTIONS = ["", "archive", "drafts", "stats"] as const;
export const LEAVES = ["index", "new", "{id}", "{id}/edit", "{id}/history"] as const;

export type Layout = "single" | "groups";
export type EditKind = "text" | "logic" | "struct" | "param" | "add" | "shared";
export const EDIT_KINDS: readonly EditKind[] = ["text", "logic", "struct", "param", "add", "shared"];

export const EDITED_ROUTE = "app/src/routes/posts/drafts/{id}/history.rs";
export const SHARED = "app/src/domain.rs";
const EDITED_URL = "/posts/drafts/7/history?tab=mark";

const SOURCE = join(import.meta.dir, "..", "fixture");
const COPIED = [
  "fw/Cargo.toml",
  "fw/src/lib.rs",
  "fw-dylib/Cargo.toml",
  "fw-dylib/src/lib.rs",
  "codegen/Cargo.toml",
  "codegen/src/lib.rs",
  "codegen/src/bin/split.rs",
  "app/build.rs",
];

const DERIVES = `#[serde(crate = "fw::serde")]\n#[schemars(crate = "fw::schemars")]`;
const SERVE = `fw::tokio::runtime::Runtime::new().unwrap().block_on(async {
        fw::serve(router().with_state(app::db::connect())).await;
    });`;

function entity(group: number): readonly [string, string] {
  const found = GROUPS[group % GROUPS.length];
  if (found === undefined) {
    throw new Error(`no group ${group}`);
  }
  return found;
}

export function routeSource(group: number, section: string, param: boolean, label: string): string {
  const [folder, name] = entity(group);
  const [otherFolder] = entity(group + 1);
  const scope = section === "" ? folder : `${folder}::${section}`;
  const table = section === "" ? folder : `${folder}_${section}`;
  const loaded = param ? `load(&db, ${name}Id(row.try_get("id")?).into())` : "load(&db)";
  return `use app::db::Db;
use app::domain::{${name}, ${name}Id, REVISION};
use app::layouts::shell;
use app::routes;
use fw::axum::{
    Json,
    extract::{${param ? "Path, " : ""}Query, State},
    response::Html,
    routing::{MethodRouter, get},
};
use fw::schemars::JsonSchema;
use fw::serde::{Deserialize, Serialize};
use fw::sqlx::Row;
use fw::{Error, Result, escape};
use std::fmt::Write;

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug)]
${DERIVES}
pub struct Item {
    pub entity: ${name},
    pub tags: Vec<String>,
    pub likes: i64,
}

#[derive(Deserialize, JsonSchema, Debug)]
${DERIVES}
pub struct Search {
    pub tab: Option<String>,
    pub page: Option<u32>,
}

#[derive(Deserialize, Serialize, JsonSchema, Debug)]
${DERIVES}
pub struct New {
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
}

pub async fn load(db: &Db${param ? `, id: ${name}Id` : ""}) -> Result<Item> {
    let id = ${param ? `${name}Id::from(id)` : `${name}Id(1)`};
    let row = fw::sqlx::query("select * from ${table} where id=$1")
        .bind(id.0)
        .fetch_one(db)
        .await?;
    Ok(Item {
        entity: ${name}::from_row(&row)?,
        tags: vec!["${label}".into()],
        likes: row.try_get("likes")?,
    })
}

fn view(item: &Item, search: &Search) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "<main><h1>{}</h1><p>{}</p>",
        escape(&item.entity.title),
        escape(&item.entity.body)
    );
    for tag in &item.tags {
        let _ = write!(out, "<a href=\\"/tags/{0}\\">{0}</a>", escape(tag));
    }
    if let Some(author) = &item.entity.meta.created_by {
        let _ = write!(out, "<em>{}</em>", escape(author));
    }
    let _ = write!(
        out,
        "<a href=\\"{}\\">all</a><a href=\\"{}\\">this</a><a href=\\"{}\\">related</a>",
        routes::${folder}::index(),
        routes::${scope}::by_id(item.entity.id),
        routes::${otherFolder}::by_id(item.entity.related)
    );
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
    shell(&item.entity.title, &out)
}

async fn page(
    State(db): State<Db>,
${param ? `    Path(id): Path<${name}Id>,\n` : ""}    Query(search): Query<Search>,
) -> Result<Html<String>> {
    if search.tab.as_deref() == Some("mark") {
        return Ok(Html(marker()));
    }
    Ok(Html(view(&load(&db${param ? ", id.into()" : ""}).await?, &search)))
}

async fn create(State(db): State<Db>, Json(input): Json<New>) -> Result<Json<Item>> {
    if input.title.trim().is_empty() {
        return Err(Error(
            fw::axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            "title".into(),
        ));
    }
    let row = fw::sqlx::query("insert into ${table}(title,body) values($1,$2) returning id")
        .bind(&input.title)
        .bind(&input.body)
        .fetch_one(&db)
        .await?;
    let _: i64 = row.try_get("id")?;
    Ok(Json(${loaded}.await?))
}

async fn like(State(db): State<Db>, Json(id): Json<${name}Id>) -> Result<Json<i64>> {
    let row = fw::sqlx::query("update ${table} set likes=likes+1 where id=$1 returning likes")
        .bind(id.0)
        .fetch_one(&db)
        .await?;
    Ok(Json(row.try_get("likes")?))
}

async fn schema() -> Json<fw::serde_json::Value> {
    Json(
        fw::serde_json::json!({"item":fw::schemars::schema_for!(Item),"new":fw::schemars::schema_for!(New),"search":fw::schemars::schema_for!(Search)}),
    )
}

fn marker() -> String {
    let n: u64 = 0;
    format!("MARK-0-{} {}", n, REVISION)
}

pub fn route() -> MethodRouter<Db> {
    get(page).post(create).patch(like).put(schema)
}
`;
}

function domainSource(): string {
  const entities = GROUPS.map(([, name], index) => {
    const [, other] = entity(index + 1);
    return `
#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(crate = "fw::serde", transparent)]
#[schemars(crate = "fw::schemars")]
pub struct ${name}Id(pub i64);

impl fmt::Display for ${name}Id {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(out)
    }
}

impl From<i64> for ${name}Id {
    fn from(id: i64) -> Self {
        Self(id)
    }
}

impl From<${name}Id> for i64 {
    fn from(id: ${name}Id) -> Self {
        id.0
    }
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug)]
${DERIVES}
pub struct ${name} {
    pub id: ${name}Id,
    pub title: String,
    pub body: String,
    pub related: ${other}Id,
    pub meta: Meta,
}

impl ${name} {
    pub fn from_row(row: &PgRow) -> fw::Result<Self> {
        Ok(Self {
            id: ${name}Id(row.try_get("id")?),
            title: row.try_get("title")?,
            body: row.try_get("body")?,
            related: ${other}Id(row.try_get("related")?),
            meta: Meta::from_row(row)?,
        })
    }
}
`;
  });
  return `use fw::schemars::JsonSchema;
use fw::serde::{Deserialize, Serialize};
use fw::sqlx::Row;
use fw::sqlx::postgres::PgRow;
use std::fmt;

pub const REVISION: &str = "REV-0";

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug)]
${DERIVES}
pub struct Meta {
    pub created_by: Option<String>,
    pub revision: i64,
}

impl Meta {
    pub fn from_row(row: &PgRow) -> fw::Result<Self> {
        Ok(Self {
            created_by: row.try_get("created_by")?,
            revision: row.try_get("revision")?,
        })
    }
}
${entities.join("")}`;
}

function layoutsSource(): string {
  const items = GROUPS.map(
    ([folder]) => `        ("${folder}", routes::${folder}::index()),\n`,
  ).join("");
  return `use crate::routes;
use fw::escape;
use std::fmt::Write;

pub fn nav() -> String {
    let mut out = String::from("<nav>");
    for (name, link) in [
${items}    ] {
        let _ = write!(out, "<a href=\\"{link}\\">{name}</a>");
    }
    out.push_str("</nav>");
    out
}

pub fn shell(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html><head><title>{}</title></head><body>{}{}</body></html>",
        escape(title),
        nav(),
        body
    )
}
`;
}

const DB = `pub type Db = fw::sqlx::PgPool;

pub fn connect() -> Db {
    fw::sqlx::postgres::PgPoolOptions::new()
        .connect_lazy("postgres://127.0.0.1:1/none")
        .unwrap()
}
`;

const SHARED_MODULES = `pub mod db;
pub mod domain;
pub mod layouts;
use domain::*;
include!(concat!(env!("OUT_DIR"), "/links.rs"));
`;
const ROUTE_MODULES = `include!(concat!(env!("OUT_DIR"), "/routes.rs"));\n`;
const DYLIB = `#[cfg(feature = "dynamic")]\nextern crate fw_dylib as _;\n`;
const PROFILE = `[profile.dev]\ndebug = "line-tables-only"\n\n[profile.dev.package."*"]\nopt-level = 1\n`;
const APP_MANIFEST = `[package]
name = "app"
version = "0.0.0"
edition = "2024"

[features]
dynamic = ["dep:fw-dylib"]

[dependencies]
fw = { path = "../fw" }
fw-dylib = { path = "../fw-dylib", optional = true }

[build-dependencies]
codegen = { path = "../codegen" }
`;

export function workspace(split: boolean): string {
  const crates = split
    ? [...GROUPS.map(([folder]) => `dev/crates/g_${folder}`), "dev/crates/bin"]
    : [];
  const members = ["fw", "fw-dylib", "codegen", "app", ...crates];
  const list = members.map((member) => `"${member}"`).join(", ");
  return `[workspace]\nresolver = "3"\nmembers = [${list}]\n\n${PROFILE}`;
}

export function fixtureFiles(layout: Layout, split = false): Map<string, string> {
  const files = new Map(
    COPIED.map((path) => [path, readFileSync(join(SOURCE, path), "utf8")] as const),
  );
  for (const [group, [folder]] of GROUPS.entries()) {
    for (const section of SECTIONS) {
      for (const leaf of LEAVES) {
        const path = [folder, section, leaf].filter((part) => part !== "").join("/");
        const label = path.replace(/[{}]/g, "").replaceAll("/", "_");
        files.set(
          `app/src/routes/${path}.rs`,
          routeSource(group, section, leaf.includes("{"), label),
        );
      }
    }
  }
  files.set("app/src/db.rs", DB);
  files.set("app/src/domain.rs", domainSource());
  files.set("app/src/layouts.rs", layoutsSource());
  files.set("app/Cargo.toml", APP_MANIFEST);
  files.set("Cargo.toml", workspace(split));
  if (layout === "single") {
    files.set(
      "app/src/main.rs",
      `${DYLIB}extern crate self as app;\n${SHARED_MODULES}${ROUTE_MODULES}\nfn main() {\n    ${SERVE}\n}\n`,
    );
    return files;
  }
  files.set("app/src/lib.rs", SHARED_MODULES);
  files.set("app/src/main.rs", `${DYLIB}${ROUTE_MODULES}\nfn main() {\n    ${SERVE}\n}\n`);
  return files;
}

export function writeFiles(root: string, files: Map<string, string>): void {
  for (const [path, text] of files) {
    const target = join(root, path);
    if (existsSync(target) && readFileSync(target, "utf8") === text) {
      continue;
    }
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, text);
  }
}

export function writeFixture(root: string, layout: Layout): void {
  const lock = join(root, "Cargo.lock");
  if (!existsSync(lock)) {
    mkdirSync(root, { recursive: true });
    writeFileSync(lock, readFileSync(join(SOURCE, "Cargo.lock")));
  }
  const split = existsSync(join(root, "dev", "crates", "bin", "Cargo.toml"));
  writeFiles(root, fixtureFiles(layout, split));
}

function replaceOnce(text: string, from: string, to: string): string {
  if (text.split(from).length !== 2) {
    throw new Error(`expected exactly one match for: ${from}`);
  }
  return text.replace(from, () => to);
}

export type Edit = {
  files: Map<string, string>;
  url: string;
  marker: string;
  regenerates: boolean;
};

export function editOf(
  kind: EditKind,
  revision: number,
  flip: boolean,
  route: string,
  shared: string,
): Edit {
  const marked = replaceOnce(route, "MARK-0-", `MARK-${revision}-`);
  const body = (text: string): Edit => ({
    files: new Map([
      [EDITED_ROUTE, text],
      [SHARED, shared],
    ]),
    url: EDITED_URL,
    marker: `MARK-${revision}-`,
    regenerates: false,
  });
  switch (kind) {
    case "text":
      return body(marked);
    case "logic":
      return body(
        replaceOnce(
          replaceOnce(
            marked,
            "let n: u64 = 0;",
            `let n: u64 = (0..${revision}u64).map(|x| x * x).sum();`,
          ),
          "unwrap_or(1)",
          `unwrap_or(${(revision % 7) + 2})`,
        ),
      );
    case "struct":
      return body(
        replaceOnce(
          replaceOnce(
            marked,
            "    pub likes: i64,\n",
            `    pub likes: i64,\n    #[serde(default)]\n    pub f${revision}: Option<u32>,\n`,
          ),
          `likes: row.try_get("likes")?,\n`,
          `likes: row.try_get("likes")?,\n        f${revision}: None,\n`,
        ),
      );
    case "param":
      return {
        ...body(
          flip
            ? replaceOnce(marked, "id: PostId) -> Result<Item>", "id: i64) -> Result<Item>")
            : marked,
        ),
        regenerates: true,
      };
    case "add":
      return {
        files: new Map([
          [EDITED_ROUTE, route],
          [SHARED, shared],
          [
            `app/src/routes/posts/drafts/extra${revision}.rs`,
            replaceOnce(
              routeSource(0, "drafts", false, `posts_drafts_extra${revision}`),
              "MARK-0-",
              `MARK-${revision}-`,
            ),
          ],
        ]),
        url: `/posts/drafts/extra${revision}?tab=mark`,
        marker: `MARK-${revision}-`,
        regenerates: true,
      };
    case "shared":
      return {
        files: new Map([
          [EDITED_ROUTE, route],
          [
            SHARED,
            replaceOnce(
              replaceOnce(
                replaceOnce(shared, `"REV-0"`, `"REV-${revision}"`),
                "    pub revision: i64,\n",
                `    pub revision: i64,\n    #[serde(default)]\n    pub f${revision}: Option<u32>,\n`,
              ),
              `revision: row.try_get("revision")?,\n`,
              `revision: row.try_get("revision")?,\n            f${revision}: None,\n`,
            ),
          ],
        ]),
        url: EDITED_URL,
        marker: `REV-${revision}`,
        regenerates: false,
      };
  }
}
