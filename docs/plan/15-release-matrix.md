# Release Matrix: What Ships When

> Every feature, battery, tool and guard with the release it ships in, for 1 dev (default) and 2 devs. Use it to answer "is X in 1.0?" without reading the milestone checklists.
> New file (no § number). Sources: [§7](03-api-and-batteries.md#7-batteries-included-one-crate), [§12](05-ui-and-components.md#12-components--ui-library-shadcn-style), [§14](06-python-and-data.md#14-python--data-interop), [§18](07-agent-layer.md#18-ship-first-loop-features-not-fights), [§26](13-roadmap.md#26-roadmap-1-senior-dev-default-or-2). Index in [README](README.md).
> Notation: one value = same for both team sizes; `A · B` = 1 dev · 2 devs.

---

## Releases

| Release | Weeks (1 dev · 2 devs) | Theme | Exit target |
|---|---|---|---|
| — v0.0 | 1–2 · 1–2 | foundations (not published) | CI green on an empty workspace; S1–S3 ADRs; `plan-check` green |
| 0.1.0 | 3–10 · 3–8 | server core + agent tools | `blog-sqlx` with only `vivuko` in `Cargo.toml`; agent adds a route and a `#[tool]` via dev MCP, and an MCP client calls the tool; eval baseline |
| 0.2.0 | 11–18 · 9–14 | server-driven interactivity + app basics | CRUD + login with JS off and on; T14 green; CRUD from `vivuko gen resource` |
| 0.3.0 | 19–28 · 15–22 | resumable client + agent approvals | initial JS ≤ 2 KB; a destructive tool runs only after a person approves it; MCP N and N−1; evals ≥ baseline |
| 0.4.0 | 29–36 · 23–26 | production batteries + deploy | example SaaS deployed; vitals + budgets in CI; soak + chaos green |
| 0.5.0 | 37–44 · 27–30 | polish + parity, feature freeze | every public item documented; compat suite green |
| 1.0.0 | 45–52 · 31–34 | RC + audit + launch | audit closed; eval pass rate ≥ 90% on 2 agents |
| 1.1.0 | ~53–62 · after 34 | trimmed 1.0 scope lands (1 dev) | — |
| 1.2.0 | later | extensions + UI wave 2 | — |

Before 1.0: one release per milestone, plus a nightly `next` channel. After 1.0: a 6-week train aligned with Rust stable ([§22](10-stability-and-evergreen.md#22-stability-engineering)).

---

## Routing, rendering, client

| Feature | Ships |
|---|---|
| file routes → typed `routes`, `Link`, search params, layouts | 0.1 |
| parallel `#[loader]`, SSR of whole pages, error boundaries, head management | 0.1 |
| `defer()` + `<Suspense>`, streaming SSR (in-order, `async` as a choice, `S0420`) | 0.2 |
| own RPC (`#[server]`, stable ids, CSRF, idempotency keys) | 0.1 |
| `view!` static subset with `@if` / `@for` / `@match` | 0.1 |
| `vivuko fmt` | 0.2 |
| no-JS forms, actions, fragment swaps, redirects, flash, typed form binding (`S0320`) | 0.2 |
| loader cache + invalidation, prefetch | 0.2 |
| runtime-js v1 (≤ 2 KB) + SPA navigation (`/_nav`) | 0.2 |
| markup HMR, Tailwind standalone, `style!`, deploy-id + version skew | 0.2 |
| spike S9 (Subsecond hot-patching) | 0.3 |
| signals + `derived()` + action grammar (`.pending` / `.error`) + optimistic + View Transitions; keyed lists (`S0230`), signal rules (`S0231`) | 0.3 |
| TS islands without npm, with server-rendered children and shared signals | 0.3 |
| `Accept: text/markdown`, `/llms.txt` | 0.3 |
| SSG (two-stage build); out-of-order streaming via Declarative Partial Updates | 0.4 |
| ISR + `<Deferred>` holes + `vivuko cache` CLI | 0.4 |
| OpenAPI 3.1 + `sdk.ts` | 0.4 |
| npm islands (`bun install`), TanStack Query hooks | 1.1 · 0.4 |
| PWA basic (manifest, `sw.js`, offline route) | 0.5 |
| PWA offline form queue + push | 1.1 |

## UI

| Feature | Ships |
|---|---|
| static components (`#[component]` with props as arguments, `Slot`, `use_id()`, typed contexts `S0232`) | 0.2 |
| core behaviors (`dialog`, `popover`, `dismiss`, `roving_focus`, `focus_trap`) | 0.3 |
| behaviors `menu`, `tabs`, `typeahead`, `toast` | 0.4 |
| styling toolkit (`theme.toml`, `Variants`, `cn!`, previews, `/_dev/ui`) | 0.4 |
| agentic UI eyes + rails: a11y tree, tokens, class validation, props vocabulary, role-based tests | 0.4 |
| screenshots, inspect, preview matrix, layout lint, keyboard contracts | 0.5 |
| **UI starter set** (Button, Input, Form + Field, Dialog, Toast) | 0.5 (in 1.0) |
| UI registry + component wave 1 (20) + icons | 1.1 · 0.5 |
| UI specs, component generator, `components.search`, `ui.compare`, prop lints | 1.1 · 1.0 |
| component waves 2 / 3 | 1.2 / 1.3 · 1.1 / 1.2 |

## Batteries (`vivuko::*`)

| Module | Ships |
|---|---|
| `db`, `config`, `security`, `time`, `rand`, `types`, `sync`, `test` (`TestApp`), `otel` basic | 0.1 |
| `form`, `session`, `cache`, `auth` (password, magic link, OAuth, issued agent tokens), `vivuko add auth` | 0.2 |
| choice (D32): public ports + contract suites, `[use]`, `vivuko::raw`, `#[repo(external)]`, `uncovered`, integration bar | 0.1 for `db`; then with each battery |
| resource policies, tenant scoping (`TenantDb`, `S0611`), batch loader | 0.2 |
| `storage`, `assets` (`S0520`), `mail`, `jobs` + `#[cron]`, full `otel` | 0.4 |
| ISR render cache in `cache` | 0.4 |
| `ui` | 0.3 / 0.4 |
| `pwa` | 0.5 / 1.1 |
| `ai`, `realtime` | 1.1 · 0.3 |
| `i18n`, passkeys + TOTP | 1.1 · 0.5 |

## Agent layer

| Feature | Ships |
|---|---|
| `#[tool]` → stateless `/mcp` with scopes, `idempotency_key`, untrusted output marking, trace events, limits per instance (no production start with them, `S0902`), no destructive tools (`S0304`); four `G4` tool rules; `G5-SCOPE-UNKNOWN` + `G9-LOOSEN` for `Vivuko.toml#guard`; `agent-tools` example | 0.1 |
| `manifest.json`, dev MCP, `vivuko check / context / expand`, `vivuko gen route / fn`, generated `AGENTS.md` | 0.1 |
| `vivuko.diag/1`, rustc remap, `vivuko explain` | 0.1 |
| `vivuko guard --fast` (G0–G4), ratchet baseline, exception registry, profiles | 0.1 |
| skills v1 (8, with `vivuko-server-fns-tools`), `vivuko skills sync / lint / test` | 0.1 |
| eval harness, 10 tasks on 2 agents, including adding a tool and calling it | 0.1 |
| shared `/mcp` rate limits keyed on `Mcp-Name`; MCP JSON-RPC fuzzing (Q9) | 0.2 |
| `vivuko guard --full` (G5–G9), `trust.json`, daily `needs_human` queue | 0.2 |
| diag overlay, runtime `R` codes, error chains, `vivuko logs` | 0.2 |
| tool adapters, `vivuko guard tools try`, rule shadow mode; evals → 20 tasks | 0.2 |
| destructive tools: `confirm` (MRTR + `/_vivuko/approvals`), audit table; MCP N / N−1 negotiation | 0.3 |
| `vivuko diagnose` rules + replay, anti-workaround guards, `vivuko agent escalate` | 0.3 |
| `vivuko guard propose`, acceptance-first tasks, `vivuko-review` skill, skills A/B evals | 0.3 |
| evals → 30 tasks incl. upgrades | 0.5 |
| third-party skill registry, app-defined codes, fix history, `vivuko agent report` | 1.1 · 0.5 |
| 3rd eval agent | 1.1 · 1.0 |

## Ship-first loop (§18)

| Feature | Ships |
|---|---|
| `vivuko fix`, `vivuko sync`, `vivuko status`, latency-sized hooks, app layout + `#[repo]` | 0.1 |
| `vivuko gen resource`, T23 paved road, diff budget on hand-written lines, `vivuko guard dispute` | 0.2 |
| fight-rate release gate | 0.3 |

## Correctness + statelessness (§4.7, §8.6, §19–§21)

| Feature | Ships |
|---|---|
| lint set v2 + `overflow-checks`, `[bans.build]`, unsafe baseline (Q27), `docs/bugs/` format | v0.0 |
| typed ids, `Valid<T>`, `Secret<T>`, `TrustedHtml`, `Can<P>` + the `#[repo]` mutation rule, required read policy (`S0614`), bounded lists (`S0615`), `Untrusted<T>` for tool inputs (`S0311`), `Clock` / `Rng`, pure `domain` layer, stateless lints | 0.1 |
| invariants after every test, T25 cancellation, T26 for db + cache, idempotency model (Q25), Miri (Q23), escape analysis | 0.1 |
| bug corpus (`G9-CLASS-UNTESTED`), silent bug rate as a release gate | 0.1 |
| `#[repo(versioned)]`, `#[derive(StateMachine)]`, `tx.after_commit`, `Money`, `Timestamp`, `TenantDb` | 0.2 |
| scenario catalog + generated scenario tests, realistic test data, randomized `TZ`, protected seeds, `ratchet.toml` | 0.2 |
| framework-owned migrations as a release step (`S0903`), idempotency table first | 0.1 |
| shared rate-limit store, tag versions, `S0902`, session + skew models, T24 multi-instance lane, squawk + T27 rehearsal | 0.2 |
| `Confirmed<Op>`, confirm model, Q12 Kani security proofs, Q24 oracles, decision tables | 0.3 |
| `tx.enqueue` outbox, job / cron / ISR / outbox models, T24 for jobs + ISR, recorded fixtures, traffic replay, browser profiles, startup + drain budgets, `vivuko doctor --deploy` | 0.4 |
| escape-rate report in release notes | 0.5 |

## Python + data (§14)

| Feature | Ships |
|---|---|
| server-fn diagnostics (`S0302`, `S0303`, `S0310`) | 0.3 |
| `vivuko.jobs/1` protocol + Rust contract tests | 0.4 |
| `py/` workspace, Python client generator | 0.5 |
| Rosetta guides (Django, FastAPI, Next.js, Yew, Leptos) | 1.0 |
| `vivuko-py` worker SDK, `Vector` + embeddings, `vivuko db pull`, strangler proxy, `#[derive(Resource)]`, `vivuko learn`, 2 skills | 1.1 · 0.5 |
| `vivuko-ext-ml`, `vivuko-ext-data`, `vivuko-ext-admin` | 1.2 · 1.1 |
| embedded CPython (PyO3) | labs only |

## Stability, evergreen, release engineering

| Feature | Ships |
|---|---|
| versioned schemas, `rules.toml` / `tools.toml` as data, upgrade bots (Rust + crates), `future.yml` skeleton | v0.0 |
| release gates: semver-checks, API diff, changelog, skills version | 0.1 |
| codemods tested, versioned docs (gates) | 0.3 |
| `future.yml` full lane, guard-tool + Bun / TS bots, `vivuko doctor --staleness` | 0.4 |
| `vivuko upgrade` codemods, editions, freshness gate, compat suite, upgrade-cost numbers | 0.5 |
| API freeze, first named edition, LTS branch, freshness sprint | 1.0 |
| ecosystem run, upgrade-under-load test, Q12 full proof set | 1.1 · 0.5 / 1.0 |

## Templates, deploy, extensions

| Item | Ships |
|---|---|
| `vivuko new --template minimal`, `api` | 0.1 |
| `saas` template (with the starter set) | 0.5 |
| `agent` template | 1.1 · 0.3 |
| deploy presets native + docker, `/metrics` internal port | 0.4 |
| CDN-upload deploy preset | 1.1 |
| editor syntax extension | 1.1 · 0.5 |
| `vivuko-ext-billing`, `vivuko-ext-content`; `saas` with billing + admin | later (not yet scheduled) |

## Extension platform, motion, 3D (§33, §34)

| Feature | Ships |
|---|---|
| extension hooks in the v1 specs: `EXT-*` codes, `pack`, manifest `extensions[]`, `[ext.*]` tables, state sections | 0.0–0.1 |
| extension ops in the action IR + `S0220`, `vivuko.ext/1` draft, island kinds + fallbacks, per-route CSP, `G4-A11Y-REDUCED-MOTION` | 0.3 |
| `[motion]` + `[depth]` tokens, `ui.animations`, frozen animation time, budget categories, frame time | 0.4 |
| `ui.screenshot` with canvases + animation progress | 0.5 |
| `vivuko.ext/1` stable, `vivuko ext new` / `check` (T28), `vivuko-ext-motion`, island kinds beyond TS (web components + web workers in the core, `vivuko-ext-wasm` with Yew / Leptos adapters) | 1.1 |
| `vivuko-ext-3d` | 1.2 |
| wgpu / Bevy renderer adapter, WebXR | labs |

## Never (decided)
Node / npm in the toolchain · Wasm required on the client · hydration · Rust closures compiled to JS · Python in the request path · a custom ORM · Polars in the Rust tree (until its `object_store` major matches) · WASI before 1.0 ([§3](00-overview.md#3-decisions), [§23](10-stability-and-evergreen.md#23-evolution-without-friction-rules-must-not-freeze-progress)).
