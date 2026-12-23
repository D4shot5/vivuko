# Public API + Batteries

> The one-crate battery set with ship dates, route file anatomy, action grammar, islands, escape hatch, CLI, type states.
> Sections: [§7](#7-batteries-included-one-crate), [§8](#8-public-api-surface). Part of the `vivuko` framework plan; index and § map in [README](README.md).

## 7. Batteries Included: One Crate

### User's whole `Cargo.toml` (one crate, two entries)
```toml
[dependencies]
vivuko = { version = "0.1", features = ["full"] }

[dev-dependencies]
vivuko = { version = "0.1", features = ["test"] }  # test kit stays out of release binaries
```
- `#[vivuko::main]` replaces `#[tokio::main]`. Re-exported (the allowlist from [§1](00-overview.md#1-vision--core-pillars)): `vivuko::tokio`, `vivuko::axum`, `vivuko::tower`, `vivuko::tower_http`, `vivuko::http`, `vivuko::serde`.
- Our derives set `#[serde(crate = "vivuko::serde")]`, so users don't add serde.
- `default = ["ssr", "router", "rpc", "agent", "db-postgres", "security", "otel-basic"]`. `full` = every battery **except** `test`.
- `vivuko new --template minimal` writes `default-features = false, features = ["ssr", "router", "security"]`: no sqlx, no agent layer.

### Core modules (pre-1.0)
"Ships" shows 1 dev · 2 devs where they differ ([§26](13-roadmap.md#26-roadmap-1-senior-dev-default-or-2)).

| Module | Gives the user | Wraps | Ships |
|---|---|---|---|
| `vivuko::db` | pool, per-request tx, `vivuko db new/migrate/reset/seed/prepare`, typed `query!`, test DBs, **batch loader** (`db.batch(…)`) so N+1 has an easy fix, **tenant scoping** (`Tenant` extractor → `TenantDb`; every query in a `#[repo(tenant)]` filters on the tenant: `S0611`), **type states** on repos (typed ids, `Can<P>` on mutating fns, `#[repo(versioned)]`, outbox via `tx.after_commit` / `tx.enqueue`; [§8.6](#86-type-states-bugs-that-dont-compile)), **expand/contract migrations** (N−1 code keeps working during rolling deploys; `G5-MIGRATION-COMPAT`; squawk-linted, Q26), applied once per deploy under an advisory lock, never on instance boot (`S0903`). **Offline by default**: `vivuko db prepare` writes `.sqlx/`, builds use `SQLX_OFFLINE=true`, so CI, Windows/macOS and `vivuko new` compile with no DB; stale `.sqlx/` → `G9-GENERATED-DRIFT` | `sqlx` 0.9 | v0.1 |
| `vivuko::config` | `Vivuko.toml` + env + `.env`, `#[derive(Config)]`, secret redaction | `toml` | v0.1 |
| `vivuko::security` | secure headers, hash-based CSP, token-free CSRF (`Origin` + `Sec-Fetch-Site`), idempotency keys (results in Postgres, so a retry on any instance replays them), sanitize, rate limits (security limits on a shared store, [§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)). **ON by default** ([§11](04-frontend-and-rendering.md#11-rendering-security-details)) | `ammonia`, `governor`, own GCRA on `redis` | v0.1 |
| `vivuko::otel` | dev logs, request ids → OTLP, `/metrics`, Sentry, client error reporting | opentelemetry 0.33, metrics, sentry 0.49 | v0.1 → v0.4 |
| `vivuko::time` | dates + timezones (`jiff`), `Timestamp` (UTC), an injected `Clock` (fake in tests) and an `Instant` that follows the test clock, plus `sleep` / `timeout` / `interval` (tokio) | `jiff` 1.1, tokio | v0.1 |
| `vivuko::rand` | injected `Rng`: seeded per test, seed printed on failure | `rand` 0.10 | v0.1 |
| `vivuko::types` | `Valid<T>`, `Secret<T>`, `TrustedHtml`, `Untrusted<T>`, `Money`, `#[derive(Id)]`, `#[derive(Permission)]`, `#[derive(StateMachine)]` ([§8.6](#86-type-states-bugs-that-dont-compile)), plus the pure derives (`Serialize`, `Deserialize`, `JsonSchema`); with `Timestamp`, the only `vivuko` items `src/domain/` may use | own (serde, schemars, sqlx impls) | v0.1 → v0.2 |
| `vivuko::sync` | async-safe `Mutex` / `RwLock` / `OnceCell` (tokio); `spawn` for tracked best-effort tasks, drained on shutdown (durable work is a `#[job]`) | tokio | v0.1 |
| `vivuko::test` | `TestApp::spawn()`, asserts, fake clock/mailer/jobs, DB per test, agent client, browser driver; `#[scenario]`, invariants after every test, `vivuko::test::data` generators, `cancel_each_await`, `Cluster::spawn(n)` ([§19](08-testing.md#19-testing-environments)) | axum-test, rmcp, chromiumoxide | v0.1 → grows |
| `vivuko::form` | `#[derive(Form, Validate)]`, no-JS forms, field errors; validators also compile to the action grammar (same rules client-side) | `garde` 0.23 | v0.2 |
| `vivuko::session` | sessions, signed/encrypted cookies; stores: memory (moka; dev and test only, `S0902` in production), postgres (sqlx), redis (own impl) | `tower-sessions` 0.15 + moka/sqlx stores, `cookie` | v0.2 |
| `vivuko::cache` | `#[cached(ttl = "5m")]`, tag invalidation, in-proc + redis with freshness from shared tag versions ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)); from v0.4 also the ISR render cache + `revalidate` / `invalidate_tag` ([§10](04-frontend-and-rendering.md#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa)) | `moka`, `redis` | v0.2 / v0.4 |
| `vivuko::auth` | password, magic link, OAuth presets; passkeys + TOTP later; on the core `vivuko-policy` engine: roles, resource policies (`#[require(can = "posts:delete", on = post)]`), agent scopes, issued and revocable agent tokens, tenant rules | `argon2`, `oauth2`, `webauthn-rs`, `totp-rs` | v0.2; passkeys + TOTP 1.1 · v0.5 |
| `vivuko::ai` | multi-provider LLM, streaming UI, the app's own `#[tool]` fns usable by its LLM features, embeddings (`ai.embed`) + `Vector` columns on pgvector ([§14.3](06-python-and-data.md#143-l1-in-process-no-python)) | `genai` 0.7, `pgvector` 0.4 | 1.1 · v0.3 |
| `vivuko::realtime` | SSE + WebSocket channels, pub/sub (in-proc for dev, redis, PG LISTEN/NOTIFY), SSE resume on any instance via `Last-Event-ID`, `live(signal)` | axum ws/sse | 1.1 · v0.3 |
| `vivuko::storage` | `Upload` extractor, S3/GCS/Azure/local (local: dev only, `S0902` in production), presigned direct uploads, signed URLs, image resize `?w=400&fmt=webp` | `object_store`, `image` | v0.4 |
| `vivuko::assets` | typed `assets::` module generated from `assets/`: hashed URLs, only referenced files ship, a missing file is `S0520`; build-time width variants (JPEG / PNG, lossless WebP) and minified CSS; counted in the route's `assets` budget ([§33.1](17-extensions-motion-3d.md#331-hooks-reserved-in-the-v1-specs)) | `image` 0.25, `lightningcss` | v0.4 |
| `vivuko::mail` | SMTP, `view!` templates → HTML + text, dev mail catcher `/_dev/mail` | `lettre` 0.11 | v0.4 |
| `vivuko::jobs` | `#[job]`, `#[cron("0 * * * *")]` (each slot enqueued once: `job_key = <cron>@<slot>`), retries with a `job_key` dedupe (safe to retry), `tx.enqueue` in the same transaction as the data ([§8.6](#86-type-states-bugs-that-dont-compile)); backends postgres + redis; tests use the `vivuko::test` fake runner; viewer in dev MCP; **foreign workers** (`#[job(worker = "python")]`, `#[job_done]`) over the `vivuko.jobs/1` lease protocol ([§14.4](06-python-and-data.md#144-l2-python-workers-over-vivukojobs1)) | `apalis` 1.3, `apalis-postgres`, `apalis-redis` | v0.4; Python SDK 1.1 · v0.5 |
| `vivuko::i18n` | locale routing `/{lang}/`, compile-checked keys, plurals | `rust-i18n` 4.2 | 1.1 · v0.5 |
| `vivuko::ui` | component behaviors (`use:dialog`, `use:popover`, …), `Variants`, `cn!`, tokens, `#[preview]`, `/_dev/ui` ([§12](05-ui-and-components.md#12-components--ui-library-shadcn-style)) | `tw_merge` 0.1.22, Tailwind v4 binary | v0.3 / v0.4 |
| `vivuko::pwa` | manifest, generated service worker, offline route; offline form queue + push in v1.1 ([§10](04-frontend-and-rendering.md#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa)) | `image` (icons), rolldown (sw.js) | v0.5 / v1.1 |

### Your choice: ours is the suggestion, not a condition
`vivuko new` starts with our batteries. Each one can be changed on its own (D32):

| You want | How | What you keep |
|---|---|---|
| our battery (suggested) | nothing to do | everything |
| our battery on another service | name an official adapter in `Vivuko.toml`: `[use] cache = "redis"` | everything; no code changes |
| your own adapter | implement the public port trait in your app or a crate, then name it: `[use] mail = "crate::mail::Postmark"` | everything, once it passes `vivuko::test::contract::mail!` |
| the crate under our battery | turn on its `raw` feature, named after the upstream major (`raw-sqlx-0-9`), and use `vivuko::raw` | everything; code that uses `raw` follows upstream's releases, not ours |
| another crate instead | turn the battery's feature off and pass your client in: `vivuko::app!().state(client)` | the core; the battery's own protections go, and `vivuko status` names them |

- **Another ORM or query builder:** `#[repo(external)]` lets a repo fn run any code, such as SeaORM or Diesel. The rules on its signature still hold: typed ids, `read = …`, `Can<P>`, `Page` ([§8.6](#86-type-states-bugs-that-dont-compile)). The rules that read our SQL can't run: `S0611`, `S0613`, and `S0615` for a literal `limit`.
- **Another login system:** implement the `Auth` extractor's provider port. `Can<P>`, scopes and audit work as before, because they're built on the policy core, not on our login.
- **Another template engine:** a raw axum route ([§8.4](#84-escape-hatch-raw-axumtower)) can return HTML from Maud or Askama. That page gets no SPA navigation, signals or `view!` checks.
- **Lost protections are listed, never silent.** When a choice switches off a row of the bug-class map ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)), that row appears as `uncovered` in `vivuko status --json` and `trust.json`. Adding an uncovered row is a G5 review item.
- **One way per app.** `Vivuko.toml` records the choice, and `vivuko sync` writes the app's `AGENTS.md`, skills and generators for it. Agents see one way to do each task in that app, whichever crate is behind it.
- **What can't be swapped:** tokio, axum, tower, the router, RPC, `view!`, the policy core and the type states. Everything else depends on them.

**The integration bar: as good as the alternative, or it isn't the default.** Before `vivuko new` turns a battery on, the battery has to show:
1. **Features:** its ADR names the strongest alternatives, in Rust and outside it, and compares the common tasks. What we don't do is published in the battery's docs.
2. **Cost:** at most 5% slower than using the wrapped crate directly (Q19).
3. **Agents:** on the same eval task (T20), the battery's pass rate is at least as high as with that crate wired up by hand, with fewer hand-written lines.
4. **Swapping:** the example apps pass their tests on every official adapter with only `Vivuko.toml` changed.

A battery below the bar still ships, marked `preview` and off by default. `cargo xtask release` checks the bar ([§22](10-stability-and-evergreen.md#22-stability-engineering)).

### Extensions (post-1.0, separate versions, `vivuko add <ext>`)
| Extension | Gives | Wraps |
|---|---|---|
| `vivuko-ext-billing` | Stripe checkout, verified webhooks, subscription sync | `async-stripe` 0.41 |
| `vivuko-ext-admin` | admin from `#[derive(Resource)]` + DB schema (`vivuko db pull`), generated as owned code ([§14.7](06-python-and-data.md#147-admin-for-django-users)) | own |
| `vivuko-ext-content` | typed markdown collections, RSS, sitemap | `comrak` 1.4 |
| `vivuko-ext-ml` | ONNX inference: `ml.model::<In, Out>()`, shape checks (`S0710`), two backends ([§14.3](06-python-and-data.md#143-l1-in-process-no-python)) | `ort` 2.0 rc, `ort-candle` |
| `vivuko-ext-data` | CSV / Parquet / XLSX exports, `vivuko data export` ([§14.3](06-python-and-data.md#143-l1-in-process-no-python)) | `arrow` 60, `parquet` 60, `rust_xlsxwriter` |
| `vivuko-ext-motion` | springs, reveal on scroll, layout animations, Lottie / Rive / Motion adapters ([§34.1](17-extensions-motion-3d.md#341-motion-the-platform-first-vivuko-ext-motion)) | the platform (CSS, View Transitions, WAAPI); `motion`, `@lottiefiles/dotlottie-web`, `@rive-app/canvas` as islands |
| `vivuko-ext-wasm` | Wasm islands: Rust components through `wasm-bindgen`, Yew / Leptos adapters, `#[web_worker]` fns ([§33.6](17-extensions-motion-3d.md#336-island-kinds-beyond-ts-11)) | `wasm-bindgen` 0.2.130; `yew` 0.23 and `leptos` 0.8 behind features |
| `vivuko-ext-3d` | typed scenes, a renderer port, the glTF pipeline, posters ([§34.3](17-extensions-motion-3d.md#343-3d-typed-scenes-loaded-on-demand-vivuko-ext-3d)) | three.js `WebGPURenderer`; `gltf` 1.4, `meshopt` 0.7 |

Every extension, official or not, is built on the extension contract `vivuko.ext/1` ([§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking)).

### Generators + templates
- `vivuko gen resource <name> <field:type>… [--crud] [--tool <scope>]` → a whole CRUD feature (migration, `#[repo]`, routes, form, server fns, tests) that passes every guard as generated ([§18.1](07-agent-layer.md#181-the-feature-loop-one-command-per-step)).
- `vivuko add auth|jobs|i18n|<extension>` → logic stays in the crate, while UI + config + migrations + tests are copied into the user's repo (shadcn style), recorded in `vivuko.lock` ([§24.4](10-stability-and-evergreen.md#244-generated-over-copied)) and the manifest is updated.
- `vivuko new --template minimal|api|agent|saas`. `minimal` turns default features off (no DB). `saas` includes the UI starter set ([§12](05-ui-and-components.md#12-components--ui-library-shadcn-style)) at 1.0 and gains billing + admin once the extensions ship. `agent` ships in 1.1 with 1 dev (it needs `vivuko::ai`).

### Free with every app
`/healthz` `/readyz` `/llms.txt` `/sitemap.xml` `robots.txt` (+ `/manifest.webmanifest` `/sw.js` with `pwa`) · `/metrics` on an internal port or behind auth, never public · `/mcp` only when at least one `#[tool]` exists **and** `agent.enabled = true` · dev MCP and `/_dev/*` are never compiled into release builds · graceful shutdown · timeouts · body limits · compression · ETags · CSRF · CSP · secure cookies · auth rate limits · structured logs · dev error overlay, mail catcher, job viewer, DB browser (all also in dev MCP)

---

## 8. Public API Surface

### 8.1 Route file
`src/routes/posts/{id}.rs` (zero comments: names, types and attributes say it all):
```rust
use vivuko::prelude::*;

#[derive(Search, Deserialize, Serialize, JsonSchema)]
pub struct PostSearch {
    tab: Option<String>,
}

/// Load a post by id.
#[loader]
async fn load(id: PostId, db: Db) -> Result<Post> {
    db.posts().find(id).await?.ok_or_else(vivuko::not_found)
}

/// Like a post. Returns new like count.
#[server]
#[tool(scope = "posts:write")]
async fn like(id: PostId, user: Auth, db: Db) -> Result<u32> {
    let can = user.can::<LikePost>(id)?;
    db.posts().like(can).await
}

/// Delete a post.
#[server]
#[tool(scope = "posts:write", confirm)]
#[effect(destructive)]
async fn delete(id: PostId, user: Auth, db: Db) -> Result<Redirect> {
    let post = db.posts().find(id).await?.ok_or_else(vivuko::not_found)?;
    let can = user.can::<DeletePost>(&post)?;
    db.posts().delete(can).await?;
    Ok(vivuko::redirect(routes::posts::index()))
}

#[page(search = PostSearch, cache = "public, max-age=60, stale-while-revalidate=300")]
fn page(post: Post) -> View {
    let likes = signal(post.likes);
    view! {
        <Title>{&post.title}</Title>
        <Meta name="description" content=&post.summary />

        <h1>{&post.title}</h1>

        <button on:click=call(like, post.id).optimistic(likes + 1).result(likes)>
            "♥ " {likes}
        </button>

        <form action=delete ask="Delete this post?">
            <button>"Delete"</button>
        </form>

        <Link to=routes::posts::index() prefetch="intent">"back"</Link>
    }
}
```
- `like` as a tool: on `/mcp` from v0.1. `delete` as a tool needs `confirm`, which ships in v0.3; until then `#[tool]` refuses a destructive fn (`S0304`, [§11](04-frontend-and-rendering.md#11-rendering-security-details)).
- `like` button: v0.3 action grammar (compiled to tiny JS, optimistic, resumable).
- `delete` form: v0.2 server-driven, works without JS. `ask=` is the browser-side "are you sure"; `#[tool(confirm)]` is the separate human approval for agents.
- `page` is snake_case, so no `non_snake_case` exception exists anywhere in expansions.
- `PostId`, `LikePost` and `DeletePost` come from `vivuko gen resource` ([§8.6](#86-type-states-bugs-that-dont-compile)). Mutating repo fns take a `Can<…>`, so a missing permission check doesn't compile. `user.can::<P>(target)` takes what the policy reads: `LikePost` needs only the id, `DeletePost` checks ownership on the loaded post.

### 8.2 Action grammar (what `on:*=` accepts, v0.3)
```
action := call(fn, args…) [.result(signal)] [.optimistic(expr)] [.pending(signal)] [.error(signal)] [.then(action)]
        | set(signal, expr) | toggle(signal) | push(signal, expr)
        | navigate(route) | submit(form) | swap(fragment_fn, "#target")
        | debounce(ms, action) | throttle(ms, action) | seq(action, action…)
        | <ext>.<op>(args…)
event  := on:<name>[.modifier…]
modifier := escape | enter | space | arrow_up | arrow_down | home | end | prevent | stop | outside | once
expr   := literal | signal | signal.field | !expr | expr op expr | if expr { expr } else { expr }
op     := + - * / % == != < <= > >= && ||
```
- Type-checked inside the macro (signals are typed). Out of grammar → `S0210` error with a fix: use an island.
- Extension ops are namespaced (`motion.play`, `x3d.orbit`) and need their extension: an op from one that isn't installed is `S0220`, fixed by the `vivuko add` command it prints ([§33.1](17-extensions-motion-3d.md#331-hooks-reserved-in-the-v1-specs)).
- `.result(likes)` stores what the call returns in `likes`. `.pending(busy)` sets `busy` while the call runs; the runtime also sets `aria-busy` on the trigger and disables submit buttons. `.error(err)` receives the diagnostic's user message when the call fails.
- `derived(expr)` declares a read-only computed signal from the same expression grammar; the browser recomputes it when its inputs change. It has no setter, so writing to it is a type error.
- `<form action=fn>`: field names and types are checked against the server fn's arguments (or its `Form` struct) at compile time. An unknown field, or a required argument with no field, is `S0320`.
- Compiled to JS by `vivuko-compiler` (oxc emit). No Rust→JS semantic gap.
- `garde` validators lower into the same grammar → identical client and server validation.

### 8.3 TS islands (complex client logic)
```rust
view! { <Island src="islands/chart.ts" props=ChartProps { points } fallback=chart_summary load="visible" /> }
```
`islands/chart.ts` (props type generated from Rust: schemars → `islands/chart.props.d.ts`):
```ts
import type { ChartProps } from "./chart.props";
export default function mount(el: HTMLElement, props: ChartProps): void {
  el.textContent = props.points.map(String).join(", ");
}
```
`fallback` is a component that renders the same props as static HTML on the server, so the island works without JS; an island without one is `G4-ISLAND-NO-FALLBACK`. `kind = "ts"` ships in 1.0; `"web-component"` and `"web-worker"` join the core in 1.1, and `"wasm"` arrives with `vivuko-ext-wasm` ([§33.6](17-extensions-motion-3d.md#336-island-kinds-beyond-ts-11)). `load = "idle" | "visible" | "interaction"`. Build: rolldown only (npm packages add `bun install`). Type-check: `tsc` via Bun; without Bun → `S0510` warning.

Islands also take server-rendered `children`: the island mounts around them and never re-renders them, so they stay opaque, are always present in the server HTML, and are shown or hidden with CSS. Several islands share page state by receiving the same signal as a prop.

### 8.4 Escape hatch (raw axum/tower)
```rust
#[vivuko::main]
async fn main() -> vivuko::Result<()> {
    let app = vivuko::app!()
        .route("/healthz-deep", vivuko::axum::routing::get(deep_health))
        .layer(vivuko::tower_http::timeout::TimeoutLayer::new(
            Duration::from_secs(10),
        ));
    vivuko::serve(app).await
}
```

### 8.5 CLI
```
vivuko new <app> [--template minimal|api|saas|agent]  (agent: 1.1 with 1 dev)
vivuko dev
vivuko build [--preset native|docker] [--prerender]
vivuko check [--json]           vivuko fmt           vivuko expand <file>
vivuko context <route> [--max-tokens N]
vivuko gen route <path> [--loader] [--action]
vivuko gen fn <route> <name> [--tool --scope S]
vivuko add <module|extension>
vivuko skills sync|lint|test      vivuko api --json    vivuko explain <code> [--cause <id>]
vivuko diagnose <request-id>|--load|--replay <request-id>    vivuko logs --request <id>
vivuko agent escalate <code>
vivuko guard --fast|--full [--json] [--profile agent]
vivuko db new|migrate|reset|seed|prepare|branch|rehearse
vivuko cache revalidate <route>    vivuko cache purge --tag <tag>
vivuko ui init|add|diff|update|list|spec
vivuko gen component <name> [--variants … --slots … --behavior …]
vivuko test [route]             vivuko manifest      vivuko doctor [--staleness]
vivuko upgrade [--edition <year>]
vivuko tools fetch [uv]         vivuko explain --list
vivuko gen client --lang python  vivuko gen worker --lang python [--out <dir>]
vivuko db pull                   vivuko data export <table> --csv|--parquet|--xlsx
vivuko test --contract jobs      vivuko learn
vivuko status [--json]           vivuko fix [--changed]         vivuko sync
vivuko gen resource <name> <field:type>… [--crud] [--tool <scope>]
vivuko guard dispute <code> --evidence <file>
vivuko guard ratchet [--tighten]  vivuko bug new "<title>"      vivuko doctor --deploy
vivuko test record <provider>     vivuko test record-traffic --from-otel     vivuko test replay <file>
vivuko ext new <name>             vivuko ext check
```
Route arguments accept the file path (`posts/{id}`) or the dotted name (`posts.id`); skills and docs use the dotted form, because fish expands `{id}`.

### 8.6 Type states: bugs that don't compile
Rule: if a bug class can be a compile error, it is one. Guards and tests back the types up; they don't replace them (bug-class map, [§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)). These types are public API, so they land in v0.1–v0.3: adding them after 1.0 would be a breaking change.

| Type | Only constructed by | Removes | Ships |
|---|---|---|---|
| `PostId`, `UserId`, … (`#[derive(Id)]`, sqlx-transparent) | `vivuko gen resource`, `vivuko db pull` | passing a `UserId` where a `PostId` belongs | v0.1 |
| `Valid<T>` | the RPC / form / tool extractors after garde, or `T::validate()` | services, jobs, CLI and agent paths running on unvalidated input | v0.1 |
| `Secret<T>` | `vivuko::config` | secrets in logs, errors, traces and MCP output: no `Debug` / `Display` / `Serialize`; `expose()` is a disallowed method outside registry-backed exceptions | v0.1 |
| `TrustedHtml` | `view!` escaping, or `sanitize()` (ammonia) | raw HTML injection: no constructor takes a plain `String` | v0.1 |
| `Can<P>` (`#[derive(Permission)]`) | `user.can::<P>(target)?` via `vivuko-policy` | mutations without an authorization check, and "authorize row A, change row B": mutating `#[repo]` fns take a `Can<P>` that carries the actor, the target and the tenant (`S0612` if a mutating repo fn takes none) | v0.1 |
| `#[repo(read = "public" \| "checked")]` | the repo's author; required, no default | reading a row the caller may not see: a repo without `read` doesn't compile (`S0614`). With `"checked"`, every reading fn also takes a `Can<P>`; `"public"` is an explicit choice, and changing a repo to it is a G5 review item | v0.1 |
| `Clock`, `Rng` (injected) | `vivuko::time`, `vivuko::rand`; fakes in `vivuko::test` | time- and randomness-dependent flakes; `SystemTime::now`, `Instant::now`, `rand::rng` and `rand::random` are disallowed ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code) G2) | v0.1 |
| `TenantDb` + `#[repo(tenant)]` | the `Tenant` extractor | cross-tenant reads and writes: tenant repos exist only on `TenantDb`, and `vivuko check` rejects any query in them that doesn't filter on the tenant (`S0611`, checked on the SQL) | v0.2 |
| `#[repo(versioned)]` + `Version` | `vivuko gen resource` (default) | lost updates: every `update` in the repo must compare and bump `version` (`S0613`); no matched row → `R2110 stale write`, which forms show as "changed by someone else, reload" | v0.2 |
| `#[derive(StateMachine)]` | the enum + `#[transitions(…)]` | illegal status jumps: `transition()` rejects them before any SQL runs, generated status updates compare-and-set on the old state, and a generated property test walks every allowed and forbidden transition | v0.2 |
| transactional outbox: `tx.after_commit(…)`, `tx.enqueue(…)` | `db.tx(…)` | "email sent, transaction rolled back" and jobs for rows that never committed. `after_commit` is for best-effort effects (cache bumps, realtime publish), `enqueue` for effects that must happen (mail, webhooks, payments); an effect that keeps failing ends as `R5130` with the transaction's id. Effects called directly inside a transaction body → `G4-EFFECT-IN-TX` | v0.2 (`after_commit`) · v0.4 (`enqueue`, with jobs) |
| `Money`, `Timestamp` | `vivuko::types`, `vivuko::time` | float money, unchecked totals, local-time bugs: `Money` is integer minor units + currency with checked arithmetic; columns are `timestamptz` only (`S0620`), float money-like columns fail `S0621` | v0.2 |
| `Untrusted<T>` | `vivuko::ai`, MCP inputs, webhooks | LLM, tool and webhook data reaching redirects, outbound URLs, tool arguments or SQL identifiers before `parse::<T>()` validates it (`S0311`) | v0.1 for tool inputs; webhooks and `vivuko::ai` with those features |
| `Confirmed<Op>` (framework-internal) | the approval flow only | a destructive tool running without human approval: the generated MCP dispatcher can't call an `#[effect(destructive)]` fn without one | v0.3 |

```rust
#[derive(Id)]
pub struct PostId(Uuid);

#[derive(Permission)]
#[permission(name = "posts:update", on = Post)]
pub struct EditPost;

#[derive(StateMachine, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[transitions(Draft -> Published, Published -> Archived, Draft -> Archived)]
pub enum PostStatus {
    Draft,
    Published,
    Archived,
}

#[repo(table = "posts", read = "public", versioned)]
impl Posts {
    pub async fn rename(
        &self,
        can: Can<EditPost>,
        title: Valid<Title>,
        seen: Version,
    ) -> Result<Version> {
        let row = query!(
            "update posts set title = $1, version = version + 1 where id = $2 and version = $3 returning version",
            title.as_str(),
            can.target(),
            seen.get(),
        )
        .fetch_optional(self.db())
        .await?;
        row.map(|r| Version::from(r.version))
            .ok_or_else(vivuko::stale_write)
    }
}
```
- `Can<EditPost>` is the only way into `rename`, and it names the post and the actor, so the row that was authorized is the row that changes.
- Posts are readable by anyone, so the repo says `read = "public"`. An `orders` repo says `read = "checked"`, and `find` takes a `Can<ViewOrder>`. Lists take one too and filter on its actor.
- A repo fn that returns a list takes a `Page` (a limit plus a cursor) or has a literal `limit` in its SQL; otherwise `vivuko check` reports `S0615`.
- With `#[repo(tenant)]`, every query in the repo must also filter on `can.tenant()` (`S0611`).
- System work (jobs, cron, seeds, CLI tasks) gets its `Can<P>` from a `System` actor, and only for the permissions listed on its attribute (`#[job_done(EmbedDocs, can = [WriteEmbeddings])]`, [§14.4](06-python-and-data.md#144-l2-python-workers-over-vivukojobs1)); the audit records `job:<name>` as the actor, and a new system permission is a G5 review item like a new scope.
- Missing traits and wrong types surface through `#[diagnostic::on_unimplemented]` marker traits ([§14.8](06-python-and-data.md#148-onboarding-python-developers)): ``S0311: `Untrusted<String>` can't be a redirect target; call `.parse::<T>()` first``.

**Pure domain layer (functional core).** `src/domain/` holds the resource types and business rules as plain functions: no `async`, no IO types, no clock or randomness (time is a parameter). The layer rule allows only `vivuko::types` and `Timestamp` there (G6, [§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)).
```rust
pub fn publish(post: &Post, now: Timestamp) -> Result<PostStatus, PublishError> {
    if post.title.trim().is_empty() {
        return Err(PublishError::MissingTitle);
    }
    if post.embargo_until.is_some_and(|until| until > now) {
        return Err(PublishError::Embargoed);
    }
    post.status
        .transition(PostStatus::Published)
        .map_err(PublishError::Transition)
}
```
Routes and services orchestrate (load → decide → persist); `domain` decides. Decision tables ([§17](07-agent-layer.md#17-agent-workflow--skill-lifecycle)), property tests and Kani proofs (Q12) target these functions because they are pure.
