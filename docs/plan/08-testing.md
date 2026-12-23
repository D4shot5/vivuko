# Testing

> Test layers T1–T28, tests that match reality (scenarios, invariants, realistic data), test config files, test topology, CI matrix.
> Sections: [§19](#19-testing-environments). Part of the `vivuko` framework plan; index and § map in [README](README.md).

## 19. Testing Environments

### Layers
| # | Layer | Tool | Runs in |
|---|---|---|---|
| T1 | unit | `cargo nextest` | every PR, all OS |
| T2 | macro UI (compile-fail, incl. action grammar errors, `S0230` / `S0231` / `S0320`); a 2,000-node `view!` must compile without `#![recursion_limit]` | `trybuild` | every PR |
| T3 | snapshots: HTML, manifest, diag JSON, `vivuko expand`, OpenAPI, TS types | `insta` | every PR |
| T4 | property: route parsing, search roundtrip, **state escaping**, HTML escape, validators, state-machine transitions (generated) | `proptest`, `arbitrary` | every PR |
| T5 | HTTP in-process | `tower::ServiceExt::oneshot`, `axum-test` | every PR, all OS |
| T6 | HTTP real socket / streaming / SSE / ws / **version skew** / ISR fresh-stale-miss; cross-instance revalidation runs in the `db` job (Redis) | `reqwest` on `127.0.0.1:0` | every PR |
| T7 | DB | `#[sqlx::test]` + `testcontainers` Postgres | PR linux |
| T8 | external API mocks, recorded from real provider sandboxes (`vivuko test record`); fixtures expire after 90 days (`G8-FIXTURE-EXPIRED`) | `wiremock` | every PR |
| T9 | CLI: `vivuko new → check → build` in a temp dir | `assert_cmd`, `predicates`, `tempfile` | every PR, all OS |
| T10 | MCP: tools/list snapshot, scope deny, **redaction**, untrusted marking (from v0.1); confirm, audit table, N−1 clients (from v0.3) | `rmcp` client | every PR |
| T11 | JS runtime | `bun test` + `happy-dom` (kept small; real behavior lives in e2e) | every PR |
| T12 | JS budgets: runtime ≤ 2048 B gz; per-route budgets in `js`, `wasm` and `assets` categories ([§33.1](17-extensions-motion-3d.md#331-hooks-reserved-in-the-v1-specs)) | `cargo xtask size` | every PR |
| T13 | TS SDK + Query hooks: `tsc --noEmit` + `bun test` vs live server | Bun | every PR |
| T14 | browser e2e Chrome: no-JS forms, resume, optimistic, SPA nav (layout state kept), prefetch, HMR, streaming, every streaming mode with JS off, event-delegation edge cases (`focusin` / `focusout`, `mouseenter`, implicit submit, shadow-DOM retargeting, `stopPropagation` inside islands), `<Deferred>`, SW offline + cache wipe, UI previews: axe + keyboard + visual (dssim); browser-reality profiles: 4× CPU throttle + slow 4G, JS off, bfcache back / forward, double-click submit, navigating away mid-submit | `chromiumoxide` | PR (e2e job) |
| T15 | cross-browser Firefox + Safari | `fantoccini` (WebDriver) | nightly |
| T16 | web vitals: LCP / CLS / INP on example apps, fail on regression; frame time while a route animates ([§34.2](17-extensions-motion-3d.md#342-motion-that-agents-can-verify)) | `chromiumoxide` + `PerformanceObserver` | PR (e2e job) |
| T17 | perf: SSR bench, load, compile-time budgets ([§2](01-toolchain-and-dependencies.md#2-toolchain)), inner-loop budgets ([§18.4](07-agent-layer.md#184-budgets-that-keep-the-loop-short)), startup < 2 s + drain budget ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)) | `divan`, `oha`, xtask | nightly |
| T18 | coverage | `cargo llvm-cov nextest` | nightly |
| T19 | docs examples | `mdbook test` + doctests | every PR |
| T20 | agent eval: agent adds a feature via dev MCP, guards must pass | scripted | weekly |
| T21 | Python unit: `vivuko-py`, generated contracts + client, `vivuko-django` | `pytest` 9.2 via `uv run --locked` | every PR (`py` job) |
| T22 | `vivuko.jobs/1` contract: lease, heartbeat, expiry, complete, `R5110` on a bad result, retry + `job_key` dedupe | Rust `TestApp` ↔ `vivuko-py` worker (`vivuko test --contract jobs`) | every PR (`py` job) |
| T23 | paved road: every `vivuko new` template × `vivuko gen` / `vivuko add` / `vivuko ui add` output → `vivuko guard --full` green with zero edits; regenerate → identical bytes ([§18.2](07-agent-layer.md#182-the-paved-road-invariant)) | `assert_cmd` + `vivuko guard` | every PR (default template); nightly (full matrix) |
| T24 | multi-instance: 3 instances behind a round-robin proxy on shared Postgres + Redis; sessions, idempotency, approvals, cache freshness, cron slots and SSE resume hold while instances are killed and restarted ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)) | `vivuko::test::Cluster` | PR (`db` job) from v0.2; jobs + ISR from v0.4 |
| T25 | cancellation: every mutating server fn, tool and job future is dropped after each `.await`, then the invariants are checked | `vivuko::test::cancel_each_await` | every PR (`db` job from v0.2) |
| T26 | model-based: the transitions of each Q25 model drive the real implementation, and results are compared with the model | `proptest-state-machine` | every PR (db-backed models in the `db` job) |
| T27 | migration rehearsal: new migrations applied to a production-sized copy while N−1 code runs; lock waits and duration within budget | Postgres 18 + `vivuko db rehearse` | nightly from v0.2 |
| T28 | extension conformance: capabilities match registrations, contract tests, generators green as generated, budgets, evals ([§33.4](17-extensions-motion-3d.md#334-conformance-and-tiers)) | `vivuko ext check` | every PR of an extension (from 1.1) |

### Tests that match reality
- **Scenario catalog.** `scenarios.toml` lists the real-world scenarios each battery and each generated resource must survive. Every name maps to a test tagged `#[scenario("…")]`; a missing one fails `G8-SCENARIO-MISSING`. The file is protected, so scenarios can be added but not quietly dropped.
- **`vivuko gen resource` writes the resource's scenario tests**: double submit, back after POST, concurrent edit (`R2110`), cross-tenant read, unauthorized read and write, validation edges, pagination with a row deleted between pages, unicode content, cancel mid-request, instance restart.
- **Invariants after every test.** `TestApp` runs `tests/invariants.sql` after each integration test; every query must return zero rows ("no orphan rows", "no negative balances", "one active session per device"). Logic bugs that no test asserted still fail.
- **Realistic data.** `vivuko::test::data` (`Arbitrary` impls + generators) defaults to nasty strings, RTL, combining and zero-width characters, emoji, boundary sizes, and DST and leap-day timestamps. `TZ` and locale are randomized per run from the printed seed.
- **Cancellation.** `vivuko::test::cancel_each_await` drops every mutating server fn, tool and job future after each `.await`, then checks the invariants (T25). This is the "client disconnected mid-request" bug class.
- **Several instances.** `vivuko::test::Cluster::spawn(3)` runs the app three times behind a round-robin proxy on shared Postgres + Redis; instances are killed mid-suite or restarted between steps (T24).
- **Recorded fixtures.** Wiremock fixtures are recorded from real provider sandboxes (`vivuko test record <provider>`) and carry `recorded_at`; after 90 days they fail `G8-FIXTURE-EXPIRED` and a refresh task opens.
- **Production-shaped load.** `vivuko test record-traffic --from-otel` turns dogfood traces into PII-free scenario files (route templates, parameter shapes, sizes, pacing); `vivuko test replay` drives soak and load with them.
- **Browsers as users have them.** T14 runs with 4× CPU throttling and a slow-4G profile, JS off, bfcache back/forward, double-click submits and navigating away mid-submit.
- **Seeds are tests.** Every randomized failure prints its seed. `proptest-regressions/**` and `fuzz/corpus/**` are protected: deleting one counts as deleting a test (G8).
- **No mocks of our own ports.** App tests use the in-memory adapters, which pass the same contract tests as the real ones; wiremock is only for third-party HTTP.

```toml
[resource.posts]
scenarios = [
  "double-submit",
  "back-after-post",
  "concurrent-edit",
  "cross-tenant-read",
  "unauthorized-write",
  "validation-edges",
  "pagination-row-deleted",
  "unicode-content",
  "cancel-mid-request",
  "instance-restart",
]

[battery.session]
scenarios = ["rotate-on-login", "expire-in-sql", "store-down", "two-instances", "cookie-tampered"]
```
```rust
#[vivuko::test]
#[scenario("double-submit")]
async fn double_submit_creates_one_post(app: TestApp) -> Result<()> {
    let form = app.form(routes::posts::new()).field("title", "Hello");
    let (first, second) = vivuko::tokio::join!(form.clone().submit(), form.submit());
    assert_eq!(first?.status(), StatusCode::SEE_OTHER);
    assert_eq!(second?.status(), StatusCode::SEE_OTHER);
    assert_eq!(app.db().posts().count().await?, 1);
    Ok(())
}
```

### Environment config
```toml
# Vivuko.toml
[env.test]
log = "warn"
database_url = "${DATABASE_URL}"
hmr = false
agent.tokens.signing_key = "test-only-not-secret"   # signs the tokens vivuko::auth issues (v0.2)
agent.confirm = "auto-approve"     # test only; anywhere else → hard error S0901
```
- `VIVUKO_ENV=test` selects `[env.test]`. `TEST_LOG=1` → `with_test_writer()`.
- Never fixed ports: bind `127.0.0.1:0`. No network except localhost + wiremock.

### `.config/nextest.toml`
```toml
[profile.default]
slow-timeout = { period = "30s", terminate-after = 4 }
fail-fast = true

[profile.ci]
fail-fast = false
retries = 0
[profile.ci.junit]
path = "junit.xml"

[test-groups]
db      = { max-threads = 4 }
browser = { max-threads = 2 }
cluster = { max-threads = 1 }

[[profile.default.overrides]]
filter = "package(blog-sqlx) | test(/::db::/)"
test-group = "db"

[[profile.default.overrides]]
filter = "test(/cluster::/)"
test-group = "cluster"
slow-timeout = { period = "120s", terminate-after = 2 }

[[profile.default.overrides]]
filter = "package(vivuko-e2e)"
test-group = "browser"
retries = 2
slow-timeout = { period = "60s", terminate-after = 3 }
```

### `docker-compose.test.yml`
The postgres 18+ image keeps its data under `/var/lib/postgresql/18/docker` and declares its volume at `/var/lib/postgresql`, so the tmpfs goes there:
```yaml
services:
  postgres:
    image: postgres:18-alpine
    environment: { POSTGRES_USER: vivuko, POSTGRES_PASSWORD: vivuko, POSTGRES_DB: vivuko_test }
    ports: ["5432:5432"]
    tmpfs: [/var/lib/postgresql]
  redis:
    image: redis:8-alpine
    ports: ["6379:6379"]
```
Postgres from week 2; Redis from week 11 (sessions, shared rate limits, tag versions, T24).

### `js/package.json` + `js/bunfig.toml`
```json
{
  "name": "vivuko-js",
  "private": true,
  "packageManager": "bun@1.4.5",
  "workspaces": ["runtime-js", "tests"],
  "scripts": { "typecheck": "tsc --noEmit -p .", "test": "bun test", "lint": "biome check ." },
  "devDependencies": {
    "typescript": "7.0.2",
    "happy-dom": "21.0.4",
    "@happy-dom/global-registrator": "21.0.4",
    "@types/bun": "1.4.5",
    "@biomejs/biome": "2.6.10",
    "axe-core": "4.14.1"
  }
}
```
```toml
[test]
preload = ["./tests/happydom.ts"]
coverage = true
coverageThreshold = { lines = 0.9, functions = 0.9 }
```

### `py/pyproject.toml` (uv workspace root; tested end to end: lock, sync, format, lint, types, tests, audit, build)
```toml
[tool.uv.workspace]
members = ["vivuko-py", "vivuko-django"]

[tool.uv.sources]
vivuko-py = { workspace = true }
vivuko-django = { workspace = true }

[dependency-groups]
dev = ["vivuko-py", "vivuko-django", "pytest==9.2.0", "ruff==0.17.6", "ty==1.2.0"]

[tool.uv]
exclude-newer = "7 days"

[tool.ruff]
line-length = 100
target-version = "py313"

[tool.ruff.lint]
select = ["ALL"]
ignore = ["D", "COM812", "CPY001"]

[tool.ruff.lint.per-file-ignores]
"tests/**" = ["S101", "PLR2004", "INP001"]

[tool.ty.terminal]
error-on-warning = true

[tool.pytest]
strict = true
testpaths = ["tests"]
```
`py/vivuko-py/pyproject.toml`:
```toml
[project]
name = "vivuko-py"
version = "0.1.0"
requires-python = ">=3.13"
dependencies = ["pydantic>=2.14,<3"]

[project.scripts]
vivuko-py = "vivuko_py.cli:main"

[build-system]
requires = ["uv_build>=0.13.14,<0.14.0"]
build-backend = "uv_build"
```
`D` (docstring rules) is off because docstrings are optional; they're allowed only on the public `vivuko-py` / `vivuko-django` API ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)). `COM812` conflicts with the formatter; `CPY001` (copyright headers) would demand comments.

### Test topology
```
 RUST  (cargo nextest, default-members)
 ├─ T1 unit · T2 trybuild · T3 insta · T4 proptest        → crate internals
 ├─ T5 oneshot / axum-test                                → generated axum::Router (no socket)
 ├─ T6 reqwest → 127.0.0.1:0                              → live server (stream · SSE · ws · skew)
 ├─ T7 #[sqlx::test]                                      → Postgres (testcontainers / CI service)
 ├─ T8 wiremock                                           → fake external APIs
 ├─ T9 assert_cmd + tempfile                              → `vivuko new → check → build`
 ├─ T23 assert_cmd + vivuko guard                         → generators: green as generated
 ├─ T24 vivuko::test::Cluster                            → 3 instances · proxy · shared Postgres + Redis
 ├─ T25 cancel_each_await · T26 proptest-state-machine   → server fns · jobs · Q25 protocol models
 └─ T10 rmcp client                                       → dev MCP + /mcp

 RUST  (explicit -p vivuko-e2e)
 ├─ T14 + T16 chromiumoxide → headless Chrome             → live server (+ web vitals)
 └─ T15 fantoccini → Firefox · Safari                     → live server (nightly)

 BUN  (js/ only)
 ├─ T11 bun test + happy-dom                              → runtime-js
 └─ T13 tsc --noEmit + bun test                           → sdk.ts + query hooks → live server

 PYTHON  (py/ only, uv)
 ├─ T21 pytest                                           → vivuko-py, contracts, client, vivuko-django
 └─ T22 vivuko test --contract jobs                      → Rust TestApp ↔ vivuko-py worker

 XTASK + DB
 ├─ T12 size budgets · T17 compile/perf budgets
 └─ T27 vivuko db rehearse                               → production-sized Postgres copy (nightly)
```

### CI matrix
| Job | OS | Runs |
|---|---|---|
| `guard` | ubuntu | `vivuko guard --full` (G0–G9) |
| `test` | ubuntu x86_64, ubuntu arm64, macos arm64 (tier T1) | T1–T6, T8–T10, T12, T19, T23 (default template), T26 (in-process models) |
| `test-windows` | windows x86_64 (tier T2) | build + T1 + T9 |
| `db` | ubuntu | T7, T24 multi-instance lane, T25, T26 db-backed models, T6 cross-instance ISR (postgres:18 + redis services) |
| `js` | ubuntu | T11, T13 |
| `py` | ubuntu; CPython 3.13, 3.15, 3.15t | T21, T22, `ruff format --check`, `ruff check`, `ty check`, `uv audit` |
| `e2e` | ubuntu + Chrome | T14, T16 |
| `beta` | ubuntu | T1–T6 on Rust beta (allowed to fail) |
| `quality` | ubuntu | Q3 docs, Q4 feature powerset depth 1, Q6 MSRV, Q7/Q8 public API, Q13–Q17, Q26 squawk, Q27 unsafe ratchet + `[bans.build]`, skills lint + test |
| `bench` | ubuntu | Q19 CodSpeed instruction counts |
| `ext` (from 1.1) | ubuntu | T28 for every official extension; T14 + T16 on their example routes |
| `nightly.yml` | ubuntu, macos | T15, T17, T18, T23 full matrix, Q4 depth 2, Q5, Q9 fuzz 1 h, Q10 loom, Q11 turmoil, Q20, Q22, Q23 Miri, Q25 deep model runs, T27 migration rehearsal, traffic replay, chaos, compat suite, ecosystem run |
| `future.yml` | ubuntu | [§24.6](10-stability-and-evergreen.md#246-a-future-lane-in-ci-see-breakage-months-before-it-ships) future lane: Rust beta/nightly + next-edition preview, foundation deps' pre-releases, Tailwind/TS/Bun next, MCP draft, browser beta channels (never blocks PRs) |
| `weekly.yml` | ubuntu | soak 6 h, Q18 unmaintained, T20 skill evals (2 agents; 3 with 2 devs); Q12 Kani security proofs from v0.3 |
