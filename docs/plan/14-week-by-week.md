# Week-by-Week Build Schedule (1 dev + agents)

> The roadmap ([§26](13-roadmap.md#26-roadmap-1-senior-dev-default-or-2)) turned into a weekly plan: what the dev does on the critical path, what the agents do in parallel lanes, and which specs freeze, spikes run and gates close each week. Every milestone checklist item has a week.
> New file (no § number). Sources: [§25](11-build-kit.md#25-build-kit-zero-gaps-on-day-1), [§26](13-roadmap.md#26-roadmap-1-senior-dev-default-or-2). Index in [README](README.md).

---

## How to use this schedule
- **Dev column = critical path** ([§25.6](11-build-kit.md#256-critical-path--parallel-agent-lanes)). The dev also reviews the daily `needs_human` queue (≤ 30 min; if it grows past that, cut scope, don't skip review).
- **Agents column = parallel lanes**: 3 agents in separate worktrees in v0.1, only on tasks that `cargo xtask plan-check` accepts ([§25.8](11-build-kit.md#258-readiness-check-before-every-milestone)) and that read frozen specs only ([§25.5](11-build-kit.md#255-specs-freeze-before-the-code-that-uses-them)).
- **Fixed date, variable scope:** if a week slips, its unfinished items move to the milestone's last week, then to the next milestone or 1.1. Dates don't move ([§1](00-overview.md#1-vision--core-pillars) rules).
- **Every milestone starts** with a green `plan-check` for its tasks and **ends** with a release, a release post and the exit review.
- 2 devs: same order, compressed into the 2-dev milestone weeks (table at the end).

## Standing rhythm
| Cadence | What |
|---|---|
| daily | dev: `needs_human` queue; agents: tasks → `vivuko guard --fast` → PR |
| weekly | T20 evals on 2 agents (from week 10); crate bump PRs; soak 6 h (from week 34); progress check against this file |
| monthly | Bun / TS / biome / uv / ruff / ty bumps (after the cooldown); pinned CI nightly bump |
| every Rust release | toolchain bump PR (7-day cooldown) |
| per milestone | readiness check at the start; release + post + exit review at the end; next milestone's task files written in its last week |
| every 6 months | rule review (first dry run in v0.4) |

---

## v0.0 · Foundations (weeks 1–2)

| Week | Dev (critical path) | Agents (parallel) | Freeze · spike · gate |
|---|---|---|---|
| 1 | D1 locked: `vivuko`; day-1 checklist ([§25.7](11-build-kit.md#257-day-1-checklist)): GitHub settings, registries, agent seats, secrets vault, audit quotes; workspace + CI design; **spike S1** (dylib split) | workspace scaffold: `rust-toolchain.toml`, root `Cargo.toml` + dev profile, lockstep version; lint set v2 + `overflow-checks`, `.config/clippy.toml` (disallowed clock / rng / spawn / local disk / `thread_local!`), `.config/deny.toml` with `[bans.build]`, `cargo vet init` + `unsafe-reviewed` criterion, `cargo geiger` baseline, `typos`, CODEOWNERS; `cargo xtask guard --fast\|--full` with `G3-COMMENT`, `G3-COMMENT-TS`, `G3-WORKAROUND`, `G1-CONFIG-COMMENT`; CI phase 1 (guard G0–G2 + G7, test tiers + Windows, `js`, `beta`), pinned CI nightly | S1 |
| 2 | **spikes S2** (`view!` spans) + **S3** (runtime ≤ 2 KB); ADRs for S1–S3; review the v0.1 task files | `vivuko::Error` + `not_found()` / `forbidden()` / `redirect()` values; `vivuko-diag` registry (families, one TOML per code, `G1-DIAG-MESSAGE`); `schemas/` v1 (diag, trust, rules, tools, exceptions, `vivuko.lock`, fallbacks, bug, ratchet, unsafe) + manifest draft; `docs/bugs/` + `cargo xtask bug new`; `EXT-<NAME>-NNN` family + `pack` field reserved ([§33.1](17-extensions-motion-3d.md#331-hooks-reserved-in-the-v1-specs)); stability tier attributes; `exceptions.toml` + `#[vivuko::exception]`; nextest config, compose (Postgres), `[env.test]`, `js/` Bun scaffold, xtask skeleton; Q14–Q17 hygiene, Q6 MSRV, `docs/development/dependencies.md`; `rules.toml` + `tools.toml`; ADR template; Rust + crates upgrade bots; `future.yml` skeleton; framework `AGENTS.md` + `.agents/skills/` `fw-*`; `tasks/v0.1/*.toml` + acceptance tests; `cargo xtask plan-check` | **v0.0 specs frozen**; S2, S3; **exit:** CI green on the empty workspace, S1–S3 ADRs, `plan-check` green for v0.1 |

---

## v0.1 · Server Core + Agent Tools (weeks 3–10)

| Week | Dev (critical path) | Agents (parallel) | Freeze · spike · gate |
|---|---|---|---|
| 3 | **spikes S4** (codegen), **S5** (rustc remap), **S6** (per-test Postgres); start the `{id}.rs` route scanner | `vivuko::config` (`Secret<T>`), `time` (`Clock`, `Timestamp`), `rand` (`Rng`), `sync` (`spawn`); public port traits + `vivuko::test::contract` for db and cache (in-memory adapters as second implementations); foundation crates admitted (`cargo vet`, `cargo deny`), `vivuko` binary with `--json`, compile probes for tests, test Postgres | S4–S6 |
| 4 | per-route codegen → typed `routes`, `Link`, search params, layouts (no `__` in generated names); `manifest.json` v1 (with `extensions[]`; `[ext.<name>]`, `[use]` and the agent tokens with their scopes reserved in `Vivuko.toml`) | `vivuko::db` (pg + sqlite, offline `.sqlx/`, `vivuko db prepare`); `security` defaults (hash CSP, token-free CSRF); `otel` basic; `vivuko check --json` reading the manifest; **spike S8** prototype (type states on plain axum + sqlx) | **manifest + `Vivuko.toml` v1 frozen**; S8 |
| 5 | generated `axum::Router`, tower-http defaults, extractors as args; `#[loader]` parallel, pages rendered completely before they are sent, error boundaries, head; **S8 ADR** | `vivuko-policy` core + `Auth` extractor trait + `#[public]`; G4 core rules for server code (`FN-NO-AUTH`, `SECRET-LITERAL`, `LOADER-WRITES`); app entry point (`#[vivuko::main]`, prelude, features); dev MCP skeleton (routes, fns); S8 evals (6 tasks × 2 agents); idempotency model (Q25) + T26 tests | — |
| 6 | own RPC: `#[server]`, stable ids, Origin / Sec-Fetch-Site CSRF, idempotency keys (checked against the Q25 model), serde + garde validation → `Valid<T>` | `vivuko::test::TestApp`; `vivuko.diag/1` emitter (evidence, fix, `forbidden_fixes`, verify), rustc remap from S5, `vivuko explain`; G4 rules for markup (`RAW-HREF`, `INLINE-SCRIPT`) and stateless lints (`G4-GLOBAL-MUTABLE-STATE`, `G4-WILDCARD-OWN-ENUM`); framework-owned migrations with expand/contract, applied as a release step under an advisory lock (`S0903`), with the idempotency table as the first one, so a retried call replays its result from day one | **RPC wire + state v1 frozen** (with `ext.<name>` sections) |
| 7 | `#[tool]` on `#[server]` fns → stateless `/mcp` (MCP 2026-07-28, behind the agent-protocol port; only with tools + `agent.enabled`): scopes checked by `vivuko-policy`, bearer tokens from config, idempotency via the `idempotency_key` argument (checked against the week-5 model), a trace event per call, limits per instance (`S0902` stops a production start with them); `#[tool]` refuses a destructive fn (`S0304`) | `G4-TOOL-NO-DOC`, `G4-TOOL-NO-SCOPE`, `G4-TOOL-NOT-IDEMPOTENT`, `G4-DESTRUCTIVE-NO-CONFIRM`; `Untrusted<T>` for tool inputs (`S0311`), untrusted output marking; T10 tests for the tools/list snapshot, scopes, redaction and untrusted marking; dev MCP full (errors, render, logs, trace, redaction; dev builds only); `vivuko context`, `vivuko expand`; generated `AGENTS.md`; T26 for the db + cache ports | — |
| 8 | `view!` static subset on rstml with `@if` / `@for` / `@match` (own rstml custom nodes, the S2 templates as T2 tests), state escaping, `TrustedHtml`; `vivuko-macros` stays syn + quote + rstml; then review: RPC + `/mcp` + `view!` hardening | `vivuko new minimal\|api` (writes CODEOWNERS for the protected paths), `vivuko gen route`, `vivuko gen fn`, `vivuko dev` (watch + reload), `vivuko test`, `vivuko skills sync\|lint\|test`; `vivuko guard --fast` with the G3 rule pack + G4 core, Claude Code hook, prek; comment-free `vivuko new` output; ratchet baseline, exception registry (`until`, `G9-EXCEPTION-ORPHAN`), `labs` / `agent` / `strict` profiles, `vivuko agent doctor`; invariants after every test, T25 `cancel_each_await`; Miri job for `nightly.yml` (Q23, on from week 9) | — |
| 9 | **self-hosting switch** to `vivuko guard --fast`; app layout (with `src/domain/`) + `#[repo]` / `db.<table>()` + `Can<P>` / `#[derive(Permission)]` (`S0612`), read policy (`S0614`), bounded lists (`S0615`), `#[derive(Id)]` | `vivuko fix`, `vivuko sync`, `vivuko status --json`; hooks split (PostToolUse `vivuko fix` + `vivuko check --changed`, Stop `vivuko guard --fast`); `vivuko dev --port auto`, `vivuko db branch`; skills v1, eight of them (`vivuko-server-fns-tools`, `vivuko-routes`, `vivuko-data`, `vivuko-view`, `vivuko-db`, `vivuko-testing`, `vivuko-guard-fix`, `vivuko-debug`), `AGENTS.md` + `CLAUDE.md`; dev MCP `guard.run` + skills as prompts; your own adapter through `[use]`; `vivuko::raw`, `#[repo(external)]`, `uncovered` in `vivuko status` (D32); bug corpus for the v0.1 map rows (`G9-CLASS-UNTESTED`); first part of `vivuko guard policy` in CI: `G5-SCOPE-UNKNOWN`, and `G9-LOOSEN` for `Vivuko.toml#guard`, so an agent cannot approve its own scope | CI phase 1b |
| 10 | **compile-time baseline** on the bench machine → [§2](01-toolchain-and-dependencies.md#2-toolchain) budgets; exit review; release 0.1.0 | eval harness + first 10 tasks on 2 agents, fight rate and silent bug rate recorded (pass = `guard --fast` + hidden tests), the tasks including adding a tool and calling it; `blog-sqlx` + `agent-tools` examples; session + version-skew models (Q25) for v0.2; `tasks/v0.2/*.toml` | **exit:** `blog-sqlx` with only `vivuko` in `Cargo.toml`; an agent adds a route via dev MCP and passes `guard --fast`; an agent adds a `#[tool]` via dev MCP and an MCP client calls it on `/mcp`; eval baseline recorded |

---

## v0.2 · Server-Driven Interactivity + App Basics (weeks 11–18)

| Week | Dev (critical path) | Agents (parallel) | Freeze · spike · gate |
|---|---|---|---|
| 11 | no-JS forms + actions + fragment swaps, redirects, flash messages | `vivuko::form` (garde) with typed form binding (`S0320`), `vivuko::session` (moka / postgres / redis stores; moka is dev-only, `S0902`); the framework migration for sessions; Redis added to compose + CI | — |
| 12 | loader cache + invalidation, prefetch on intent / viewport; nav spec | `vivuko::cache` with shared tag versions + the `vivuko-rw` cookie; `vivuko::auth` (password, magic link, OAuth; issued, revocable agent tokens) behind a public provider port + `vivuko add auth` (tracked in `vivuko.lock`); resource policies (`#[require(can = …)]`), tenant scoping (`TenantDb`, `#[repo(tenant)]`, `S0611`), batch loader; shared rate-limit store, with `/mcp` limits keyed on `Mcp-Name` | **nav spec frozen** |
| 13 | runtime-js v1: form interception, swaps, client nav (Navigation API + dated `history` fallback), scroll restoration, pending UI, ≤ 2 KB | static components (`#[component]` with props as arguments + generated `<Name>Props`, typed contexts (`S0232`), `Children`, `Slot`, `Attrs`, `use_id()`, schemas in the manifest, `components.list`); `vivuko guard --full` G5–G9, `trust.json`, PR comment, daily `needs_human` queue; `#[repo(versioned)]` (`S0613` → `R2110`), `#[derive(StateMachine)]`; event-delegation test cases (T14) | CI phase 2 (guard full, `db`, `e2e` Chrome) |
| 14 | SPA nav protocol: `/_nav/…?l=<layout hash>`, `<vivuko-outlet>`, head patches, `G4-NAV-CACHE` | `vivuko fmt` (template formatting); `vivuko gen resource` + T23 paved-road matrix; `Vivuko-Gen:` trailers + `G9-DIFF-SIZE` replay; `vivuko guard dispute` + the 2-attempt rule in `vivuko-guard-fix`; `scenarios.toml` + `#[scenario]` (`G8-SCENARIO-MISSING`), scenario tests from `vivuko gen resource`, `vivuko::test::data`, randomized `TZ` | **`scenarios.toml` v1 frozen** |
| 15 | markup HMR; deploy-id + version skew; `defer()` + `<Suspense>`, in-order streaming, `ssr = "async"` as a choice, `S0420` | Tailwind v4 standalone in `tools.toml` + `vivuko tools fetch` (checksummed cache, CI + docker caching), scoped `style!`; diag overlay with "copy for agent", `G9-CODE-UNTESTED`, `docs/codes.md` + `vivuko explain --list`; runtime `R` codes with error chains, production error pages, `vivuko logs --request`; `Money`, `Timestamp` (`S0620`, `S0621`), `tx.after_commit`; T24 `vivuko::test::Cluster` lane in the `db` job, `S0902` | — |
| 16 | review: forms, nav, skew, streaming; start **spike S7** prep (grammar fixtures) | Q1 + Q2 expanded-code fixtures, Q3 docs lints, Q7 API diff comment, Q4 powerset, Q8 no-foreign-types, Q9 fuzz targets, MCP JSON-RPC included (`tests/fuzz` replay on stable, `fuzz/` nightly), Q13 duplicates; squawk + T27 rehearsal (`G5-MIGRATION-LOCK`); `G4-TEST-BRANCH`, `G4-DOCTEST-IGNORE`, `G4-DOC-NO-EXAMPLE`, `G3-TEST-NAME`; `G8-FIX-NO-TEST` | — |
| 17 | **spike S7** (action IR → oxc) | tool adapters + `vivuko guard tools try`, `vivuko guard stats`, rule shadow mode; generated / curated skill blocks, `allowed-tools`, spec conformance fixtures; skills `vivuko-forms-actions`, `vivuko-auth`; evals → 20 tasks; `ratchet.toml` enforced (`vivuko guard ratchet`, tighten bot, lint promotion), protected seeds | S7 |
| 18 | S7 ADR; exit review; release 0.2.0 | CRUD example built with `vivuko gen resource`; e2e T14 green; `tasks/v0.3/*.toml` | **exit:** CRUD app with login works with JS off and on; T14 green; CRUD parts from `vivuko gen resource` with zero guard findings |

---

## v0.3 · Resumable Client + Agent Approvals (weeks 19–28)

| Week | Dev (critical path) | Agents (parallel) | Freeze · spike · gate |
|---|---|---|---|
| 19 | signals + `derived()`; action grammar + event modifiers, `.pending()` / `.error()` | core behaviors `use:dialog`, `use:popover` (+ fallback positioning), `use:dismiss`, `use:roving_focus`, `use:focus_trap`; `G4-BEHAVIOR-ARIA` | **action IR v1 (with namespaced extension ops, `S0220`) + decision-table spec + `vivuko.ext/1` draft frozen** |
| 20 | action IR → `vivuko-compiler` (oxc) in `vivuko build` | `Accept: text/markdown` for every route, `/llms.txt`; behaviors continued | — |
| 21 | optimistic updates + rollback | TS islands without npm (rolldown, typed props `.d.ts`, `load=` strategies), island `kind` + required `fallback` (`G4-ISLAND-NO-FALLBACK`), server-rendered island `children`, shared signals between islands, per-route CSP additions; server-fn marker traits (`S0302`, `S0303`), `S0310` remap | — |
| 22 | View Transitions + `G4-A11Y-REDUCED-MOTION`; handler-chunk prefetch (`modulepreload`); per-instance signals (`use_id()` with list keys: `S0230`, `R1210`; signal rules: `S0231`), state patches per `<vivuko-outlet>` | validators lowered into the grammar (same rules client + server); confirm / MRTR model (Q25) + T26 tests before the confirm code | — |
| 23 | `confirm` for `#[tool]` (MRTR or `/_vivuko/approvals`; approvals in Postgres, 15-min expiry checked in SQL → `R4010`), `Confirmed<Op>`, audit table; `S0304` now asks for `confirm` | T10 tests for confirm and audit; framework migrations for approvals + audit | — |
| 24 | **spike S9** (Subsecond hot-patching) | guard `G4-STATE-LEAK`; mutation testing in CI | S9 |
| 25 | MCP N / N−1 negotiation (N−1 session ids hold no server state) | `vivuko diagnose` rules (n_plus_one, tx_spans_external_call, lock_contention, slow_external, blocking_in_async, cache_stampede, oversized_state, version_skew), root-cause grouping, replay | — |
| 26 | review: compiler output, MCP security with approvals | Q9 fuzz (`view!`, grammar), Q10 loom, Q11 turmoil, Q12 Kani security proofs (weekly), Q24 differential oracles; `G9-WORKAROUND-FIX`, `G9-SYMPTOM-FIX`, fix protocol in skills, 3-attempt budget + `vivuko agent escalate`, "symptom → cause" eval tasks | — |
| 27 | fight-rate release gate on | `vivuko guard propose`, `vivuko skills propose`, `vivuko-review` skill, acceptance-first tasks (`G9-ACCEPTANCE-EDIT`); skill `vivuko-server-fns-tools` gains `confirm`; evals with skills on / off A/B; decision tables (`specs/*.toml` → `tests/specs/`) | — |
| 28 | exit review; release 0.3.0 | TodoMVC example, a destructive tool in `agent-tools`; job-lease, cron-slot, ISR and outbox models (Q25) for v0.4; `tasks/v0.4/*.toml` | **exit:** initial JS ≤ 2 KB; a destructive tool runs only after a person approves it; MCP clients on N and N−1 call the app's tools; eval pass rate ≥ baseline on both agents |

---

## v0.4 · Production Batteries + Deploy (weeks 29–36)

| Week | Dev (critical path) | Agents (parallel) | Freeze · spike · gate |
|---|---|---|---|
| 29 | two-stage build: `app --prerender` → `dist/static/**` incl. `/_nav` partials, `#[prerender_params]`, per-route cache headers (`S0412`), out-of-order streaming via Declarative Partial Updates (the runtime fills placeholders where the browser can't) | `vivuko::storage` (+ image resize), `vivuko::mail` (+ catcher), `vivuko::jobs` + `#[cron]` + `job_key`; each behind its port with contract tests; framework migrations for jobs; `tx.enqueue` outbox (`R5130`), one enqueue per cron slot | **`vivuko.jobs/1` frozen** |
| 30 | ISR: `#[page(revalidate)]`, render cache (moka / redis / object storage), normalized `Search` keys + LRU cap, dedup re-render; **book the security audit** | `vivuko.jobs/1` reserved: `#[job(worker = …)]`, `#[job_done]`, lease endpoints, Rust contract tests, `R5110` / `R5111` / `R5120`; OpenAPI 3.1 + `sdk.ts`; typed `assets::` (`S0520`) with build-time image variants | audit booked |
| 31 | ISR: `revalidate` / `invalidate_tag` on the shared tag versions (broadcast only frees memory), `<Deferred>` holes, `vivuko cache …` CLI | `G4-ISR-PERSONALIZED`, `G4-REVALIDATE-NO-TAG`, skill `vivuko-rendering`; full `otel` + `vivuko.error.code` / `vivuko.error.root` attributes, production root-cause groups; presets native + docker, `vivuko doctor` + `vivuko doctor --deploy`, `/metrics` internal port; container host set up | — |
| 32 | styling toolkit: `theme.toml` (with `[motion]` + `[depth]` tokens), `#[derive(Variants)]`, `cn!`, dark-mode head script, `#[preview]` + `/_dev/ui`, `G4-INLINE-STYLE`, `G4-STYLE-OVERUSE` | behaviors `use:menu`, `use:tabs`, `use:typeahead`, `use:toast`; split debug info + upload | — |
| 33 | agentic UI eyes + rails: `ui.a11y_tree` + snapshots (no-Chrome fallback), `ui.tokens`, `ui.animations` + frozen animation time, token-only theme + class validation (`G4-UNKNOWN-CLASS`, `G4-RAW-STYLE-VALUE`), `vivuko::ui::props`, `vivuko::test::ui` | web vitals T16 (+ frame time) + JS budgets in G9 (`js` / `wasm` / `assets` categories); expand/contract migrations + `G5-MIGRATION-COMPAT`; recorded provider fixtures (`vivuko test record`, `G8-FIXTURE-EXPIRED`) | — |
| 34 | review: ISR + build pipeline | chaos layer, soak 6 h on replayed traffic (`vivuko test record-traffic`), graceful shutdown + backpressure tests, startup < 2 s + drain budget, T24 for jobs + ISR, T14 browser profiles, Q19 CodSpeed, Q20, Q21, Q22; `future.yml` full lane + fallback-sunset job | CI phase 3 |
| 35 | deploy the example SaaS | skills `vivuko-jobs`, `vivuko-mail`, `vivuko-storage`, `vivuko-deploy`, `vivuko-perf`; guard-tool + Bun / TS upgrade bots, `vivuko doctor --staleness`, first rule review dry run | — |
| 36 | exit review; release 0.4.0 | soak + chaos green; `tasks/v0.5/*.toml` | **exit:** example SaaS (no billing) deployed; vitals + budgets enforced in CI; soak + chaos green |

---

## v0.5 · Polish + Parity (weeks 37–44)

| Week | Dev (critical path) | Agents (parallel) | Freeze · spike · gate |
|---|---|---|---|
| 37 | `vivuko upgrade` codemods | cross-browser nightly T15; `py/` uv workspace + `py` CI job (T21) | CI phase 4 |
| 38 | codemods continued | a11y guards; `ui.screenshot` (canvases + animation progress), `ui.inspect`, `ui.preview_matrix`, `G8-UI-LAYOUT`, `G8-PREVIEW-COVERAGE`, protected UI baselines, keyboard contracts → generated tests; `vivuko-py` client transport, `vivuko gen client --lang python`, `G3-COMMENT-PY` + Python adapters in `vivuko guard`, `S0701` | — |
| 39 | **UI starter set** (Button, Input, Form + Field, Dialog, Toast) in `vivuko new`; `saas` template uses it | PWA basic: manifest + icons, generated `sw.js`, `#[page(offline)]`, `G4-OFFLINE-PERSONALIZED` | — |
| 40 | editions: `edition` in `Vivuko.toml`, `vivuko upgrade --edition`, fixtures; freshness gate in `cargo xtask release`; upgrade-cost numbers | compat suite (`tests/compat/`), Q5 minimal versions, `cargo xtask release` gates | — |
| 41 | dogfood app (e.g. your marketing site) to production | docs: tutorial, every module guide, cookbook, `mdbook test` green | — |
| 42 | **RC soak in the dogfood app starts** | skills `vivuko-upgrade`, `vivuko-maintain`; evals → 30 tasks incl. upgrade tasks + `vivuko-upgrade` eval tasks | — |
| 43 | carry-overs from v0.5 | every public item documented with an example | — |
| 44 | exit review; release 0.5.0 | `tasks/v1.0/*.toml`; escape-rate report for the release notes (`vivuko guard report --bugs`) | **exit:** feature freeze; every public item documented; compat suite green with zero manual edits |

---

## v1.0 · RC + Audit + Launch (weeks 45–52)

| Week | Dev (critical path) | Agents (parallel) | Freeze · spike · gate |
|---|---|---|---|
| 45 | API freeze, `cargo-semver-checks` gating, first edition named for the 1.0 year, LTS policy; **rc.1** | stability tiers documented on every item | **external audit starts (45–48)** |
| 46 | audit fixes as findings arrive (auth, sessions, CSRF, RPC, MCP / scopes, renderer XSS, state escaping, version skew) | public benchmarks (methodology published) | — |
| 47 | audit fixes | Rosetta guides: Django, FastAPI, Next.js, Yew, Leptos | — |
| 48 | audit fixes; audit closes | launch material drafts (post, demo script) | — |
| 49 | **freshness sprint**: every dep at its latest major or an ADR, latest Rust stable | MCP + skills specs current, Baseline target updated, evals re-run on the newest models | — |
| 50 | freshness sprint ends; **rc.2** (soaks ≥ 1 week in the dogfood app) | LTS branch prepared | rc.2 |
| 51 | audit findings closed; demo video: an agent ships a feature end-to-end, guards green | release notes, upgrade-cost numbers | — |
| 52 | **1.0 final**; launch on r/rust, This Week in Rust, HN | LTS branch created | **exit:** 1.0 released; audit findings closed; eval pass rate ≥ 90% on 2 agents |

---

## v1.1 · weeks 53–62 (order by dependency)
1. `vivuko::realtime`, `vivuko::ai`, then the `agent` template (it needs `vivuko::ai`).
2. UI registry + `vivuko ui init|add|diff|update|list` + component wave 1 + icons + `vivuko-ui` skill; the registry adopts the starter set; then the rest of agentic UI authoring (`vivuko ui spec`, `vivuko gen component`, `components.search`, `ui.compare`, the prop and naming lints, UI evals).
3. Python bridge part 2 (needs `vivuko::ai` for `Vector` + `ai.embed`): `vivuko-py` worker SDK on PyPI, `[workers.python]`, T22, `S0702` / `S0703`, `vivuko db pull`, `[proxy.fallback]` + `vivuko-django`, `#[derive(Resource)]`, `G4-ROUTE-LIFETIME`, skills `vivuko-python` + `vivuko-from-django`, `vivuko learn`.
4. In any order: `vivuko::i18n`, passkeys + TOTP, npm islands + TanStack Query hooks, PWA offline queue + push, CDN deploy preset, third-party skill registry + `vivuko skills new` + `vivuko agent report`, app-defined codes + fix history, editor syntax extension, Q12 full proof set, ecosystem run, upgrade-under-load test, 3rd eval agent.
5. Extensions ([§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking)): `vivuko.ext/1` stable + `vivuko ext new` / `check` (T28), then `vivuko-ext-motion`.
6. Island kinds beyond TS ([§33.6](17-extensions-motion-3d.md#336-island-kinds-beyond-ts-11)): web components and web workers in the core, then `vivuko-ext-wasm` (Wasm islands + Yew / Leptos adapters).

Then 1.2: `vivuko-ext-admin` (after DataTable in wave 2), `vivuko-ext-ml`, `vivuko-ext-data`, `vivuko-ext-3d`.

---

## 2 devs: milestone weeks
| Milestone | 1 dev | 2 devs | Pulled into 1.0 with 2 devs |
|---|---|---|---|
| v0.0 | 1–2 | 1–2 | — |
| v0.1 | 3–10 | 3–8 | — |
| v0.2 | 11–18 | 9–14 | — |
| v0.3 | 19–28 | 15–22 | `vivuko::ai`, `vivuko::realtime`, `agent` template |
| v0.4 | 29–36 | 23–26 | npm islands, TanStack Query hooks |
| v0.5 | 37–44 | 27–30 | UI registry + wave 1, i18n, passkeys + TOTP, editor extension, full Kani set, ecosystem run, third-party skill registry, app-defined codes + fix history, Python bridge part 2 |
| v1.0 | 45–52 | 31–34 | upgrade-under-load, 3rd eval agent |

Dev A: server core + batteries. Dev B: client + agent / DX ([§26](13-roadmap.md#26-roadmap-1-senior-dev-default-or-2)). The audit is booked by week 16 and runs inside v1.0.
