# Python + Data Interop

> Vector search, ONNX serving, exports, Python workers and clients, admin, onboarding Python devs.
> Sections: [§14](#14-python--data-interop). Part of the `vivuko` framework plan; index and § map in [README](README.md).

## 14. Python & Data Interop

> Don't compete with Python, host it. Python keeps what it does best (training, notebooks, research). `vivuko` becomes the best place to **serve** what Python produces and to **run Python as a worker**. Python never sits in the request path, and apps that don't use it need no Python at all ([§2.2](01-toolchain-and-dependencies.md#22-python-policy-uv-as-the-single-entry-point-only-when-python-is-used)).

### 14.1 Four layers
| Layer | What | Python at runtime | Ships (1 dev · 2 devs) |
|---|---|---|---|
| **L1 in-process Rust** | embeddings + `Vector` columns (pgvector), ONNX inference, CSV / Parquet / XLSX exports | none | `Vector` + embed 1.1 · 1.0; `vivuko-ext-ml`, `vivuko-ext-data` 1.2 · 1.1 |
| **L2 Python workers** | `#[job(worker = "python")]`: a Python process leases the job over `vivuko.jobs/1` and returns a typed result | sidecar process | protocol v0.4; SDK 1.1 · 1.0 |
| **L3 Python callers** | generated typed client for every `#[server]` fn; `/mcp` for Python agent frameworks | caller side | client v0.5; `/mcp` v0.1 |
| **L4 embedded CPython** | PyO3 inside the app process | in-process | `vivuko-labs` only, never default |

**Rule: train in Python → export ONNX → serve in Rust.** Most web-app ML (classifiers, embeddings, ranking, spam, moderation) then runs with no Python in production.

### 14.2 Topology
```
 Browser · agent ──HTTP──► app binary (Rust) ───────────────► Postgres + pgvector
                             │  ▲    └── ONNX models (vivuko-ext-ml, in-process)
            internal port    │  │
            + worker token   ▼  │  vivuko.jobs/1: lease · heartbeat · complete · fail
                           Python workers (uv · vivuko-py) ── no DB credentials

 Notebook · FastAPI · Python agent ──► generated client (bearer token) / /mcp ──► app binary
```

**Worker flow** `EmbedDocs`
```
1 server fn       reindex() → jobs.enqueue(EmbedDocs { docs }) → row in the framework-owned jobs table
2 worker          POST /_internal/jobs/lease { queues: ["ml"] }   (internal port, worker token, long-poll)
3 worker          handler runs; POST …/heartbeat every lease_ttl / 3
4 worker          POST …/complete { result }  |  POST …/fail { diag }
5 app             result validated against the Embedded schema → R5110 on mismatch, retry rules apply
6 app             #[job_done(EmbedDocs)] fn persists the result (Rust is the only DB writer)
7 lease expiry    no heartbeat → job re-queued, attempt + 1, job_key dedupes effects → R5111 (symptom)
```

### 14.3 L1: in-process, no Python
**Vector search** (`vivuko::ai` + `vivuko::db`):
```rust
#[derive(Search, Deserialize, Serialize, JsonSchema)]
pub struct DocSearch {
    q: String,
}

/// Find documents similar to the query.
#[loader]
async fn load(search: DocSearch, db: Db, ai: Ai) -> Result<Vec<DocHit>> {
    let v: Vector = ai.embed(&search.q).await?;
    query_as!(
        DocHit,
        "select id, title from docs order by embedding <=> $1 limit 10",
        v
    )
    .fetch_all(&db)
    .await
}
```
- `Vector` maps to a pgvector `vector(N)` column (`pgvector` crate, sqlx feature). Queries stay compile-checked SQL, no ORM (D14).
- `ai.embed()` goes through the LLM port (provider API) or a local ONNX model from `vivuko-ext-ml`; `Vivuko.toml [ai.embed]` picks one.

**ONNX inference** (`vivuko-ext-ml`):
```rust
#[derive(ModelInput)]
pub struct SpamIn {
    pub input_ids: Vec<i64>,
}

#[derive(ModelOutput)]
pub struct SpamOut {
    pub score: f32,
}

/// Score a message for spam.
#[server]
async fn spam_score(text: String, ml: Ml) -> Result<f32> {
    let model = ml.model::<SpamIn, SpamOut>("spam")?;
    let out = model
        .run(SpamIn {
            input_ids: tokenize(&text),
        })
        .await?;
    Ok(out.score)
}
```
```toml
[ml.models.spam]
path = "models/spam.onnx"
backend = "onnxruntime"
max_concurrency = 4
timeout = "2s"
```
- One `Ml` port, two adapters ([§24.1](10-stability-and-evergreen.md#241-ports-and-adapters-for-everything-fast-moving)): `ort` 2.0.0-rc.15 on ONNX Runtime 1.31 (native, fastest) and the `ort-candle` backend (pure Rust, no native library, fewer operators). Both pass the same contract tests on fixture models.
- The ONNX Runtime library is pinned + checksummed in `tools.toml` and fetched by `vivuko tools fetch` (`ORT_LIB_LOCATION`), like Tailwind, so builds stay offline. Build scripts never download it.
- `vivuko check` reads each model's input/output names, dtypes and ranks and compares them with the derives → `S0710`. The same check runs at boot, so a mismatched model never serves traffic.
- Inference runs on the blocking pool with `max_concurrency` + `timeout` (Q21 `G4-NO-TIMEOUT` applies).
- Model files are hashed into the manifest. A new or changed hash → `G5-MODEL-CHANGE`, reviewed like a migration.

**Data exports** (`vivuko-ext-data`):
- `Export::csv(rows)` / `Export::parquet(rows)` / `Export::xlsx(rows)` response for any `Vec<T: Serialize + JsonSchema>`, streamed, with the route's auth and tenant scoping. `vivuko data export <table> --csv|--parquet|--xlsx` for notebooks; runs against production config are audited.
- Wraps `arrow` 60 + `parquet` 60 + `rust_xlsxwriter` 0.105. **Not Polars in Rust:** `polars` 0.55 pulls `object_store` 0.13 next to our 0.14 (admission rule 5). Polars stays on the Python side and reads the same Parquet.

### 14.4 L2: Python workers over `vivuko.jobs/1`
Rust declares the job and its result. Python implements the handler. Rust persists the result.
```rust
#[derive(Id)]
pub struct DocId(Uuid);

#[derive(Permission)]
#[permission(name = "docs:embed", on = Docs)]
pub struct WriteEmbeddings;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DocText {
    pub id: DocId,
    pub text: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DocVector {
    pub id: DocId,
    pub embedding: Vec<f32>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Embedded {
    pub vectors: Vec<DocVector>,
}

#[job(worker = "python", queue = "ml", timeout = "10m", result = Embedded)]
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EmbedDocs {
    pub docs: Vec<DocText>,
}

/// Queue re-embedding for the given documents.
#[server]
#[require(can = "docs:write")]
async fn reindex(ids: Vec<DocId>, db: Db, jobs: Jobs) -> Result<JobId> {
    let docs = db.docs().texts(&ids).await?;
    jobs.enqueue(EmbedDocs { docs }).await
}

#[job_done(EmbedDocs, can = [WriteEmbeddings])]
async fn store_vectors(done: Embedded, system: System, db: Db) -> Result<()> {
    let can = system.can::<WriteEmbeddings>(Docs)?;
    db.docs().set_embeddings(can, done.vectors).await
}
```
`ml/worker.py` (`app_contracts` is generated from the same schemars schemas):
```python
from vivuko_py.worker import Worker

from app_contracts import DocVector, Embedded, EmbedDocs
from ml.encoder import encode

worker = Worker.from_env()


@worker.job(EmbedDocs)
def embed_docs(job: EmbedDocs) -> Embedded:
    vectors = encode([doc.text for doc in job.docs])
    return Embedded(
        vectors=[
            DocVector(id=doc.id, embedding=vector)
            for doc, vector in zip(job.docs, vectors, strict=True)
        ],
    )
```
```toml
[workers.python]
dir = "ml"
entry = "ml.worker:worker"
queues = ["ml"]
concurrency = 4
```
A `#[job]` on a struct with `worker = …` declares a job whose handler lives outside Rust; Rust jobs stay `#[job]` fns.

**Protocol `vivuko.jobs/1`** (internal port, same as `/metrics`; header `X-Vivuko-Jobs: 1`; schema `schemas/jobs.v1.json`)
| Call | Body → response | Notes |
|---|---|---|
| `POST /_internal/jobs/lease` | `{queues, max, wait_ms}` → `[{id, kind, payload, attempt, job_key, lease_until}]` | long-poll; only the queues the token allows |
| `POST /_internal/jobs/{id}/heartbeat` | `{}` → `{lease_until}` | the SDK sends it every `lease_ttl / 3` |
| `POST /_internal/jobs/{id}/complete` | `{result}` → `204`, or `422` + `R5110` | the result is checked against the declared schema before commit |
| `POST /_internal/jobs/{id}/fail` | `{diag, retry}` → `204` | `diag` is `vivuko.diag/1`; the Python traceback goes in `evidence` (redacted) → `R5120` |

Rules:
- **Python computes, Rust persists.** Results come back through `complete`, and a `#[job_done]` fn writes them. Workers get no database credentials by default; a worker environment with DB credentials → `G5-WORKER-DB-ACCESS` (human approval).
- Worker tokens are `vivuko-policy` tokens scoped to queues, rotated like agent tokens. The endpoints never exist on the public port.
- Same retry rules as Rust jobs: `job_key` dedupe, attempts + backoff, dead-letter after the last attempt.
- The protocol is language-neutral: Go, Node or any HTTP client can implement it. `vivuko-py` is the official SDK: one runtime dependency (`pydantic` 2), standard-library HTTP, sync and `async def` handlers, threads for concurrency (free-threaded CPython friendly), graceful stop on SIGTERM.
- Contracts: `vivuko build` / `vivuko dev` regenerate `app_contracts` (Pydantic v2) from the schemas; never committed ([§24.4](10-stability-and-evergreen.md#244-generated-over-copied)). A worker in another repo uses `vivuko gen worker --lang python --out <dir>`, which builds a versioned wheel.
- `vivuko check` asks the worker for its handlers (`uv run --locked vivuko-py handlers --json`): a `worker = "python"` job with no handler → `S0702`; a handler for an unknown job → `S0703`.
- Dev + deploy: `vivuko dev` supervises the worker (restart on change). The docker preset emits a second image (uv-managed CPython + `uv sync --locked --no-dev`). The app stays one binary.
- Tests: Rust tests use the fake runner with a stub result (`jobs.complete_with(Embedded { … })`); the Python handler is tested by pytest (T21) and the wire by the contract suite (T22).

### 14.5 L3: Python callers
- `vivuko gen client --lang python` → typed package `app_client` for every `#[server]` fn: Pydantic models from the same schemas, bearer-token auth (non-browser clients use bearer tokens, [§11](04-frontend-and-rendering.md#11-rendering-security-details)), `Idempotency-Key` added automatically, deploy-id + RPC wire version handled, `vivuko.diag/1` errors raised as typed exceptions.
- For notebooks, scripts and FastAPI services:
```python
from uuid import UUID

from app_client import Client

client = Client.from_env()
job_id = client.reindex(ids=[UUID("0190c8e2-7b3a-7c1e-9a51-2f4d6e8b0a13")])
```
- Python agent frameworks call `/mcp` ([§4.4](02-architecture.md#44-flows-step-by-step) E): scopes, `confirm`, audit and untrusted-output marking apply unchanged.

### 14.6 L4: embedded CPython stays in labs
PyO3 0.30 supports free-threaded CPython and treats its modules as thread-safe by default, so embedding is easier than it was. It still means a Python runtime in the production image, Python crashes inside the app process, a second dependency graph in every build, and no single binary. So: `vivuko-labs` only (`pyo3` 0.30), warn-only lane, never in templates. Revisit trigger: [§23](10-stability-and-evergreen.md#23-evolution-without-friction-rules-must-not-freeze-progress), "Decisions with revisit triggers".

### 14.7 Admin for Django users
| Django admin | `vivuko` |
|---|---|
| `list_display`, `search_fields`, `list_filter` | `#[derive(Resource)]` + `#[resource(list = [...], search = [...], filter = [...])]`: metadata only; queries stay `query!`, no ORM (D14) |
| permissions | `vivuko-policy` (`posts:delete`), already core |
| actions | `#[admin_action]` on a `#[server]` fn; it can also be a `#[tool]` with scope + `confirm` |
| history (LogEntry) | the audit log, already core |
| inlines | foreign-key relations read from the schema |
| customizing by subclassing | `vivuko add admin` generates owned code into `src/admin/**`, tracked in `vivuko.lock` ([§24.4](10-stability-and-evergreen.md#244-generated-over-copied)), editable by agents |
| `inspectdb` | `vivuko db pull`: introspects an existing Postgres → structs + `Resource` derives + a baseline migration |

Edge over Django: admin code is the app's own typed code, and every admin action can be run by an **ops agent** under policy and audit. Gap: the admin UI needs DataTable + Pagination (component wave 2, [§12](05-ui-and-components.md#12-components--ui-library-shadcn-style)), so `Resource` + `vivuko db pull` ship in 1.1 and `vivuko-ext-admin` in 1.2 (2 devs: 1.0 and 1.1).

### 14.8 Onboarding Python developers
- **Rust errors in framework terms.** Server-fn arguments, return types and extractors are bound by marker traits carrying `#[diagnostic::on_unimplemented]` + `#[diagnostic::do_not_recommend]` (both stable). Verified with rustc: a `#[server]` argument without `JsonSchema` reports ``S0302: `Cart` cannot be a `#[server]` argument`` with the derive to add. Non-`Send` futures keep rustc's own message (it already names the value held across `.await`); `vivuko check` maps it to `S0310` with the fix playbook.
- **App code needs no lifetimes.** The public API takes owned types and returns `Result<T>`. `G4-ROUTE-LIFETIME` (warn) flags explicit lifetimes and custom generic bounds in `src/routes/**`.
- **Rosetta guides:** "vivuko for Django devs", "for FastAPI devs", "for Next.js devs", "for Yew / Leptos devs", each a concept-to-concept table: models → migrations + `query!` structs, views → routes, forms → `#[derive(Form)]`, Celery → `#[job]`, DRF → `#[server]` + OpenAPI, Pydantic → `JsonSchema` types, admin → [§14.7](#147-admin-for-django-users).
- **`vivuko-from-django` skill** ([§16](07-agent-layer.md#16-agent-knowledge-pack-skills-that-agents-understand-without-sweat)): the agent ports models and views; guards and tests check the port; humans review behavior through tests and `trust.json`.
- **`vivuko learn`:** about 20 exercises inside the tutorial app, graded by `vivuko test`.

**Strangler mode** for adopting step by step (`Vivuko.toml`):
```toml
[proxy.fallback]
upstream = "http://127.0.0.1:8000"
```
Routes `vivuko` doesn't own go to the old Django / FastAPI / Rails app, with timeouts, body limits and tracing applied. Shared Postgres; `vivuko db pull` types the existing tables. Auth lives in one place: `vivuko` owns login and forwards a signed `X-Vivuko-Identity` header, which the small `vivuko-django` middleware (in `py/`) verifies.

### 14.9 Codes, guards and tests
| Item | Where |
|---|---|
| `S0302` argument without schema · `S0303` return type not serializable · `S0310` non-`Send` server-fn future | [§15](07-agent-layer.md#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes) |
| `S0701` Python worker not checked (no uv) · `S0702` job without handler · `S0703` handler without job · `S0710` model shape mismatch | [§15](07-agent-layer.md#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes) |
| `R5110` worker result fails its schema (cause) · `R5111` lease expired (symptom) · `R5120` worker raised (cause, traceback in evidence) | [§15](07-agent-layer.md#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes) |
| `G3-COMMENT-PY`; Python type, format, lint and audit findings inside G0 / G1 / G2 / G7 | [§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code) |
| `G5-WORKER-DB-ACCESS`, `G5-MODEL-CHANGE`, `G4-ROUTE-LIFETIME` (warn) | [§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code) |
| T21 Python unit (pytest), T22 `vivuko.jobs/1` contract (Rust `TestApp` ↔ `vivuko-py`) | [§19](08-testing.md#19-testing-environments) |
| `vivuko.jobs/1` + generated Python contracts as versioned contracts | [§22](10-stability-and-evergreen.md#22-stability-engineering) |

### 14.10 Won't do · stays Python's
- **Won't:** our own dataframe engine, Rust training at PyTorch scale, Django-style admin configured by subclassing, Python in the request path, Polars inside the Rust tree (until its `object_store` major matches ours).
- **Stays Python's:** research, notebooks and training. `vivuko` aims to be the best **host** for Python ML output, not a replacement for Python.
