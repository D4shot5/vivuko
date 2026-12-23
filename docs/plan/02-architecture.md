# Architecture + Workspace

> Layer stack, crates, production process, request / dev / build flows, stateless instances, repo layout.
> Sections: [§4](#4-architecture--topology), [§5](#5-workspace-layout). Part of the `vivuko` framework plan; index and § map in [README](README.md).

## 4. Architecture + Topology

> Plain-text diagrams. One idea per diagram.

### 4.1 Layer stack (who may call whom)
```
┌───────────────────────────────────────────────────────────────────────┐
│ USER APP     src/routes/** · Vivuko.toml · Cargo.toml = [ vivuko ]    │
├───────────────────────────────────────────────────────────────────────┤
│ EXTENSIONS   vivuko-ext-billing · -admin · -content · -ml · -data     │
│ (post-1.0)   + UI registry; `vivuko add …`; own versions              │
├───────────────────────────────────────────────────────────────────────┤
│ FACADE       vivuko  →  prelude · re-exports · feature flags          │
├───────────────────────────────────────────────────────────────────────┤
│ BATTERIES    db · auth · session · form · cache · jobs · mail         │
│ (vivuko::*)  storage · realtime · ai · i18n · pwa · ui · otel · test  │
├───────────────────────────────────────────────────────────────────────┤
│ AGENT        manifest · context slicer · /mcp · scopes · audit        │
│              dev MCP (dev builds only)                                │
├───────────────────────────────────────────────────────────────────────┤
│ CORE         macros · router · server · render · rpc · schema · query │
│              policy · compiler · diag                                 │
├───────────────────────────────────────────────────────────────────────┤
│ FOUNDATION   axum · tower · tower-http · hyper · tokio · serde · sqlx │
└───────────────────────────────────────────────────────────────────────┘
 TOOLING (side, never linked into app binaries): cli · dev · guard · islands · testing
RULE: a runtime layer calls only layers below it; tooling may call any layer. Enforced by `vivuko guard` (G6).
```

### 4.2 Crates
| Layer | Crate | Uses (internal) | Uses (external) |
|---|---|---|---|
| facade | `vivuko` | everything below | — |
| batteries | `vivuko-db`, `vivuko-auth`, … | `vivuko-server`, `vivuko-policy`, `vivuko-diag` | sqlx, argon2, apalis, … |
| agent | `vivuko-agent` | `vivuko-router`, `vivuko-server`, `vivuko-schema`, `vivuko-policy`, `vivuko-diag` | rmcp, jsonwebtoken |
| core | `vivuko-macros` | `vivuko-diag` | syn, quote, rstml (nothing heavier: proc macros compile first in every user build) |
| core | `vivuko-policy` | `vivuko-diag` | — (roles, resource policies, agent scopes, tenant rules) |
| core | `vivuko-router` | `vivuko-diag` | ignore, serde_qs |
| core | `vivuko-server` | `vivuko-router`, `vivuko-render`, `vivuko-rpc`, `vivuko-query` | axum, tower-http, tokio |
| core | `vivuko-render` | — | bytes, futures |
| core | `vivuko-rpc` | `vivuko-schema` | axum, serde_json |
| core | `vivuko-schema` | — | schemars (→ OpenAPI 3.1, MCP, TS) |
| core | `vivuko-query` | — | tokio |
| core | `vivuko-compiler` | — | oxc (action grammar → JS) |
| core | `vivuko-diag` | — | serde_json, thiserror |
| tooling | `vivuko-guard` | `vivuko-agent`, `vivuko-diag` | cargo_metadata |
| tooling | `vivuko-cli` | `vivuko-dev`, `vivuko-agent`, `vivuko-guard`, `vivuko-compiler` | clap |
| tooling | `vivuko-dev` | `vivuko-server`, `vivuko-router`, `vivuko-agent` | notify |
| tooling | `vivuko-islands` | — | rolldown, lightningcss |
| tooling | `vivuko-testing` | `vivuko-server` | axum-test, insta |

The action grammar is emitted by `vivuko-macros` as IR (into `OUT_DIR` and the manifest) and compiled to JS by `vivuko-compiler` inside `vivuko build` / `vivuko dev`, never inside a proc macro, so oxc never lands in a user's macro build.

### 4.3 Production process
```
                    ┌──────────────────────── app binary (tokio) ────────────────────────┐
  Browser ──HTTP──► │  tower layers (tower-http + vivuko::security)                      │
  Agent ───/mcp───► │    trace · request-id · compression · timeout · CSRF · CSP · idem  │
                    │    deploy-id check (version skew)                                  │
                    │                          │                                         │
                    │                          ▼                                         │
                    │                 axum::Router (generated)                           │
                    │                          │                                         │
                    │   ┌──────────┬───────────┼────────────┬──────────────┐             │
                    │   ▼          ▼           ▼            ▼              ▼             │
                    │  pages     /_fn/{id}   /mcp       /_assets/*    /llms.txt, md      │
                    │   │          │           │                                         │
                    │   ▼          ▼           ▼                                         │
                    │  loaders   action/fn   scopes → confirm → fn → audit               │
                    │   │          │                                                     │
                    └───┼──────────┼─────────────────────────────────────────────────────┘
                        ▼          ▼
                  Postgres · Redis · object storage · SMTP · LLM providers · external APIs
```

### 4.4 Flows, step by step

**A. Page request** `GET /posts/42`
```
1 tower layers    trace, request-id, compression, timeout, hash-based CSP, cache headers
2 axum Router     match /posts/{id} → typed params { id: PostId }
3 loaders         __root ∥ _layout ∥ {id}     (tokio::try_join!); defer() parts stream later (v0.2)
4 vivuko-query    cache hit → return | miss → DB
5 render          HTML in the route's mode (whole page in v0.1; in-order · async v0.2, out-of-order v0.4) + escaped state + runtime.js (~2 KB) + deploy-id
6 browser         interactive at once, no hydration
```

**B. v0.2 server-driven action** (works without JS)
```
1 no JS           <form method=post action=/_fn/{id}> → POST → 303 redirect → full page
2 with runtime    same form intercepted → POST → server returns HTML fragment → replaces the element with the same `id`
3 validation      form errors render server-side into the same fragment
```

**C. v0.3 resumable interaction** click `♥`
```
1 runtime.js      global listener → action id a-7f3e
2 browser         a-7f3e.js already prefetched on idle/visible (modulepreload, low priority);
                  fetched on demand only if the click beats the prefetch
3 action          optimistic: likes + 1 → DOM patched at once
4 RPC             POST /_fn/{stable-id} { id: 42 } + deploy-id + Idempotency-Key headers
5 server fn       deploy-id ✓ → Origin/Sec-Fetch-Site ✓ → auth ✓ → idempotency ✓ → like() → 43
6 runtime.js      reconcile signal = 43 (rollback on error)
```

**D. Version skew** (old tab after deploy)
```
1 request         deploy-id header = old
2 server          fn ids = hash(path + signature): unchanged fns keep the same id across deploys;
                  RPC wire N−1 accepted during the skew window
3 changed fn      id unknown → 409 + X-Vivuko-Reload → runtime saves form state → soft reload
4 assets          previous deploy's /_assets/* kept until TTL
5 schema          migrations are expand/contract, so N−1 code keeps working during a rolling deploy
```

**E. Agent tool call** `tools/call posts.like` (from v0.1; `confirm` and the audit table from v0.3; what v0.1 and v0.2 lack: [§11](04-frontend-and-rendering.md#11-rendering-security-details))
```
1 /mcp            stateless MCP 2026-07-28: no session, any instance answers; rmcp handles JSON-RPC
2 auth            agent bearer token · scope posts:write · shared rate limit keyed on Mcp-Name (v0.2, §4.7)
3 confirm? (v0.3) yes → the call returns input_required with the approval request (MRTR);
                  the agent retries the same call with the answer; clients without it get an
                  approval URL (/_vivuko/approvals); approvals live in Postgres, expiry 15 min → R4010
4 server fn       like() runs, same code as the browser path; idempotency key = the tool's
                  idempotency_key argument (a retried MCP request gets a new request id)
5 output          user-data fields marked untrusted (prompt-injection surface)
6 audit           agent, tool, args, result, approval → trace event (v0.1), stored in Postgres (v0.3)
```

### 4.5 Dev loop (`vivuko dev`)
```
 save file
    │
    ▼
 notify watcher ──► what changed?
                      │
      ┌───────────────┼──────────────────────┬──────────────────────────┐
      ▼               ▼                      ▼                          ▼
 markup in view!   fn body              route / signature / type      Cargo.toml
      │               │                      │                          │
      ▼               ▼                      ▼                          ▼
 HMR patch (ws)    rebuild 1 route      codegen → manifest.json      full rebuild
 < 300 ms          < 3 s                → rebuild → restart
                   (subsecond: S9)       │
                                         ▼
                        AGENTS.md + dev MCP refreshed
                        diagnostics → errors.latest (JSON)

 Coding agent ◄──── dev MCP (routes · fns · errors · render · logs · trace · guard) ────► app
                    (secrets + env values redacted in every response)
```

### 4.6 Build pipeline (`vivuko build`)
```
STAGE 1  compile
 src/routes/**    → build.rs codegen → routes.rs (per-route modules) + manifest.json
 manifest.json    → openapi.json · sdk.ts · query-hooks.ts
 view! { … }      → vivuko-macros (syn · quote · rstml only) → SSR fns (Rust) + action IR (OUT_DIR)
 action IR        → vivuko-compiler (oxc, run by `vivuko build`, never in a macro) → a-*.js
 runtime-js       → cargo xtask build-runtime (rolldown) → runtime.js
 islands/*.ts     → rolldown (+ bun install if npm deps) → i-*.js
 *.css, style!    → lightningcss (scoped) + Tailwind (pinned, `vivuko tools fetch`) → CSS
 assets           → dist/assets/* → rust-embed → rustc 1.100 → app binary

STAGE 2  prerender (only when a route has #[page(prerender)])
 app binary --prerender   loaders run against the build DB or a seed
                          → dist/static/**/index.html + dist/static/_nav/**

OUTPUT
 native preset   → app binary + dist/static/ + split debug file
 docker preset   → image: app binary + dist/static/ (pinned tools cached in the build stage)
```

### 4.7 Stateless instances: any request, any instance
> Every instance can serve every request and can be killed at any moment. Durable state lives only in shared stores behind ports; process memory holds only caches that can be dropped, immutable config and connection pools. No sticky sessions, ever.

| State | Lives in | In process memory | Multi-instance rule |
|---|---|---|---|
| sessions | Postgres or Redis store | dev / test only (moka) | memory store with a production preset → `S0902` |
| CSRF | nothing: `Origin` + `Sec-Fetch-Site` checks | — | nothing to share |
| idempotency results (24 h) | Postgres (`vivuko_idempotency`) | no | a retry on another instance replays the stored result |
| approvals + confirm requests | Postgres; expiry checked in SQL (`now()`) | no | instance clocks never decide expiry |
| rate limits | security limits (login, magic links, password reset, `/mcp`) on a shared `RateLimitStore` (Redis GCRA); the rest per instance (`governor`) | local shield only | security limits on the memory store in production → `S0902`; `/mcp` limits key on the `Mcp-Name` header. The shared store lands in v0.2; in v0.1 the `/mcp` limits are per instance and `S0902` stops a production start with them ([§11](04-frontend-and-rendering.md#11-rendering-security-details)) |
| cache + ISR render cache | moka per instance, plus Redis or object storage | yes (droppable) | freshness comes from **tag versions** in the shared store, never from broadcast timing (below) |
| jobs + cron | Postgres or Redis (apalis) | no | each cron slot enqueues once: `job_key = <cron>@<slot>` |
| realtime fan-out | Redis pub/sub or Postgres `LISTEN/NOTIFY` | in-proc only in dev | SSE resumes on any instance via `Last-Event-ID` + a bounded per-channel log |
| uploads + files | `vivuko::storage` (object storage) | bounded streaming buffers | local-disk writes are disallowed ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code) G2); large uploads go straight to storage with presigned URLs |
| background work | `#[job]` (durable) | `vivuko::sync::spawn` for best-effort tasks, drained on shutdown | anything that must finish after a restart is a job |
| MCP | nothing: `/mcp` speaks the stateless 2026-07-28 transport | no | `confirm` uses multi round-trip requests: the retried call carries the approval, and any instance checks it in Postgres; N−1 clients (from v0.3) get a random `Mcp-Session-Id` that holds no server state |
| UI state | the page (resumable state in the HTML) | no per-connection component state | nothing to replicate (unlike LiveView or Blazor Server) |
| migrations | run once per deploy as a release step, under a Postgres advisory lock | — | instances never migrate on boot (`S0903`) |

**Read-your-writes without sticky sessions**
- Every cache tag has a version in the shared store (Redis `INCR`, or a Postgres table without Redis). `revalidate` / `invalidate_tag` bump it.
- Each cache entry records the tag versions it was rendered with; a hit counts only while they're current (one batched lookup per request that hits the cache). Broadcast eviction stays as memory hygiene; correctness never depends on it.
- A mutating response sets a short-lived signed `vivuko-rw` cookie with the bumped versions, so that client's next requests treat older entries as misses on every instance. CDN presets bypass the CDN while the cookie is set.

**Disposable processes**
- Ready in < 2 s after start (migrations excluded; T17). `/readyz` = pools connected + schema at an expected version; `/healthz` = event loop responsive.
- SIGTERM: `/readyz` turns false, new connections stop, in-flight requests and tracked tasks get the drain budget to finish (25 s default, inside common 30 s grace periods) and are cancelled after it, and jobs give their leases back.
- "Now", ordering and expiry for shared state come from the database (`now()`), so clock skew between instances can't reorder or expire anything early.

**Verified by:** the T24 multi-instance lane ([§19](08-testing.md#19-testing-environments)), Q28 ([§21](09-guards-and-quality.md#21-quality-checks-q1q28-beyond-g0g9)), `G4-GLOBAL-MUTABLE-STATE` plus the `thread_local!` and local-disk bans ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)), and `S0902` / `S0903` from `vivuko check` with a production preset. `vivuko doctor --deploy` prints this table for the configured stores.

---

## 5. Workspace Layout

```
vivuko/
├─ rust-toolchain.toml        # 1.100.0
├─ Cargo.toml                 # [workspace] + [workspace.dependencies] + profiles
├─ Vivuko.toml.example
├─ crates/
│  ├─ vivuko/                 # facade; skills/ = Agent Skills shipped in the crate (§16)
│  ├─ vivuko-macros/          # #[page] #[loader] #[action] #[server] #[tool] view! style!
│  ├─ vivuko-router/          # scan src/routes/**, per-route codegen, typed Link, search params
│  ├─ vivuko-server/          # axum::Router gen, ctx, extractors, loaders, version skew
│  ├─ vivuko-render/          # streaming HTML, head mgmt, markdown, state escaping
│  ├─ vivuko-rpc/             # own RPC: stable fn ids, validation, CSRF
│  ├─ vivuko-schema/          # schemars → OpenAPI 3.1 · MCP schemas · TS types · Query hooks
│  ├─ vivuko-query/           # loader cache, prefetch, invalidation, optimistic
│  ├─ vivuko-policy/          # roles, resource policies, agent scopes, tenant rules, Can<P> tokens
│  ├─ vivuko-compiler/        # action-grammar IR → JS (oxc), run by vivuko build/dev
│  ├─ vivuko-diag/            # S/G codes, spans, JSON diagnostics
│  ├─ vivuko-agent/           # manifest, context slicer, dev MCP, /mcp, scopes, audit
│  ├─ vivuko-guard/           # G0–G9 orchestration, policy, diff scope, trust.json
│  ├─ vivuko-dev/             # watcher, HMR ws
│  ├─ vivuko-cli/             # `vivuko` binary
│  ├─ vivuko-testing/         # TestApp, browser driver, fakes, scenarios, Cluster
│  ├─ vivuko-islands/         # TS/npm islands; web components + web workers from 1.1 (rolldown, lightningcss)
│  └─ vivuko-{db,auth,session,form,cache,jobs,mail,storage,realtime,ai,i18n,pwa,ui,otel}/
├─ extensions/                # post-1.0, own versions (not lockstep)
│  └─ vivuko-ext-billing/  vivuko-ext-admin/  vivuko-ext-content/  vivuko-ext-ml/  vivuko-ext-data/  vivuko-ext-motion/  vivuko-ext-wasm/  vivuko-ext-3d/
├─ registry/ui/               # official UI registry: components, previews, tests, icons (§12)
├─ labs/vivuko-labs/          # experimental tier, own version, no promise (§22)
├─ xtask/                     # build-runtime, size, bench, release
├─ tests/
│  ├─ e2e/                    # chromiumoxide (PR) + fantoccini (nightly, Firefox/Safari)
│  ├─ hygiene/                # Q1 macro hygiene fixtures
│  ├─ compat/v0.N/            # frozen apps per released minor (§22)
│  ├─ sim/                    # turmoil + loom (Q10, Q11)
│  ├─ models/                 # stateright protocol models + model-based tests (Q25, T26)
│  ├─ fuzz/                   # fuzz targets as a lib; corpus replay on stable (Q9)
│  └─ fixtures/
├─ fuzz/                      # cargo-fuzz harness: own workspace, nightly only (Q9)
├─ evals/tasks/*.toml         # agent skill evals (§16)
├─ tasks/<milestone>/*.toml   # framework task files + accept/ tests (§25.1)
├─ .agents/skills/            # framework-repo agent skills, one source for every agent tool, never shipped (§25.3)
├─ .claude/                   # CLAUDE.md = "@../AGENTS.md", skills/ = one link per skill, agents/ = subagents
├─ schemas/                   # versioned contracts: manifest, diag, trust, state, jobs, Vivuko.toml
├─ crates/vivuko-diag/{codes,examples}/ # one TOML per code + bad → good examples (§15); not workspace members
├─ ecosystem.toml             # crater-style opt-in repos
├─ js/                        # ONLY place with framework JS (Bun workspace)
│  ├─ package.json  bun.lock  bunfig.toml  tsconfig.json  biome.json
│  ├─ runtime-js/             # resumable runtime (TS) + *.test.ts
│  └─ tests/                  # happydom preload, SDK + Query hooks tests
├─ py/                        # ONLY place with framework Python (uv workspace, §2.2)
│  ├─ pyproject.toml  uv.lock  .python-version
│  ├─ vivuko-py/              # worker SDK + client transport (PyPI): stdlib HTTP + pydantic
│  ├─ vivuko-django/          # X-Vivuko-Identity middleware for strangler mode (§14.8)
│  └─ tests/                  # pytest: unit (T21); vivuko.jobs/1 contract (T22)
├─ examples/{hello,blog-sqlx,agent-tools,saas}/
├─ docs/  (mdBook + llms.txt)
│  ├─ plan/                    # this plan
│  ├─ workflow/  architecture/ # how changes are made, the code as it is today
│  ├─ development/             # setup.md, dependencies.md = admission log (§22)
│  ├─ decisions/               # ADRs with revisit_when
│  ├─ rfcs/guard/              # rule proposals
│  ├─ bugs/                    # escape analysis, one TOML per bug (§17)
│  └─ spikes/                  # prototypes behind the ADRs, outside the workspace (§25.4)
├─ .vivuko/guard/rules/*.yml  # G3 ast-grep rules
├─ .vivuko/guard/sgconfig.yml # ast-grep config: rules/, rule-tests/
├─ .vivuko/guard/rules.toml   # rule lifecycle metadata (§23)
├─ .vivuko/guard/tools.toml   # pinned tools + adapters
├─ .vivuko/guard/baseline.json # ratchet baseline (only shrinks)
├─ .vivuko/guard/ratchet.toml # best-so-far quality metrics (§23)
├─ .vivuko/guard/exceptions.toml # exception registry (protected; §20)
├─ skills.lock  skills-targets.toml   # third-party skill pins, per-agent install paths
├─ .vivuko/fallbacks.toml     # platform fallbacks with removal conditions (§24.2)
├─ supply-chain/  dprint.json  committed.toml
├─ AGENTS.md                  # rules for every agent tool; .claude/CLAUDE.md imports it
├─ .sqlx/                     # sqlx offline query data (examples), drift-checked
├─ .pre-commit-config.yaml    # prek → vivuko guard --fast
├─ .config/{nextest,clippy,deny}.toml  # Clippy finds its file through CLIPPY_CONF_DIR in .cargo/config.toml
├─ docker-compose.test.yml
└─ .github/{CODEOWNERS,SECURITY.md,workflows/{ci.yml,e2e.yml,nightly.yml,weekly.yml,future.yml}}
```
