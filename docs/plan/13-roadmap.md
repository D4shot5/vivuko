# Roadmap

> Team options, 1.0 scope by team size, timelines, milestone checklists, 1.1 and later.
> Sections: [§26](#26-roadmap-1-senior-dev-default-or-2). Part of the `vivuko` framework plan; index and § map in [README](README.md).

## 26. Roadmap: 1 Senior Dev (default) or 2

### Team assumptions
| | **Default: 1 dev** | Option: 2 devs |
|---|---|---|
| Engineers | 1 senior Rust + TS dev, full-time (can be you) | + 1 senior Rust dev |
| Agents | 2–4 coding agents in parallel worktrees, always `--profile agent` | same |
| Human review | the dev: one batched `needs_human` queue per day | split by area |
| Docs + design | part-time writer from v0.3; designer in 2 short blocks | same |
| **1.0 lands** | **week 52 (~12 months)** | **week 34 (~8 months)** |
| 1.0 scope | trimmed (table below); the rest ships in 1.1 | full |

### How one dev keeps pace
- **Agents do the volume:** batteries, tests, fixtures, docs, skills, codemods. The dev does design, the `view!` parser, action grammar compiler, RPC, security-critical code and reviews.
- **The force multipliers come first:** parallel-agent tooling (`vivuko dev --port auto`, `vivuko db branch`), the eval harness and `vivuko guard --fast` all ship in v0.1, before the bulk of the work.
- **The human review budget is small:** guards verify everything else, so the dev only reviews the daily `needs_human` queue (exceptions, protected paths, new deps, new tool scopes, destructive migrations).
- **One big subsystem at a time** along the critical path: router → RPC → `/mcp` → `view!` → forms → action grammar → tool approvals. No context switching between large pieces.
- **Fixed date, variable scope:** misses roll into the next milestone or into 1.1.
- **No gaps:** every milestone starts with a green `cargo xtask plan-check` ([§25.8](11-build-kit.md#258-readiness-check-before-every-milestone)); spikes run ahead of the code that depends on them ([§25.4](11-build-kit.md#254-spikes-unknowns-first-with-fallbacks-decided-in-advance)); agents work lanes that only read frozen specs ([§25.6](11-build-kit.md#256-critical-path--parallel-agent-lanes)).

### 1.0 scope by team size
| Item | 1 dev | 2 devs |
|---|---|---|
| routing, SSR, streaming, SPA navigation, own RPC, no-JS forms, resumable action grammar, TS islands (no npm), SSG, ISR | 1.0 | 1.0 |
| PWA basic (manifest, generated SW, offline route) | 1.0 | 1.0 |
| PWA offline form queue + push | 1.1 | 1.1 |
| component model + behaviors + styling toolkit ([§12](05-ui-and-components.md#12-components--ui-library-shadcn-style) L1–L3, L5 previews) | 1.0 | 1.0 |
| agentic UI eyes + rails: a11y tree, screenshots, token-only classes, class validation, prop vocabulary, role-based tests, layout lint, preview matrix ([§13](05-ui-and-components.md#13-agentic-ui-authoring)) | 1.0 | 1.0 |
| UI specs, component generator, `components.search`, `ui.compare`, prop-design lints, UI evals ([§13](05-ui-and-components.md#13-agentic-ui-authoring)) | 1.1 | 1.0 |
| UI starter set: Button, Input, Form + Field, Dialog, Toast ([§12](05-ui-and-components.md#12-components--ui-library-shadcn-style), bundled with `vivuko new`) | 1.0 | 1.0 |
| UI registry + component wave 1 ([§12](05-ui-and-components.md#12-components--ui-library-shadcn-style) L4) | 1.1 | 1.0 |
| third-party skill registry, app-defined diag codes, fix history | 1.1 | 1.0 |
| component waves 2 / 3 | 1.2 / 1.3 | 1.1 / 1.2 |
| agent layer: manifest, dev MCP, context, guards G0–G9, skills, `/mcp` tools, evals | 1.0 | 1.0 |
| ship-first loop: `vivuko fix` / `sync` / `status`, latency-sized hooks, `vivuko gen resource`, T23 paved road, diff budget on hand-written lines, `vivuko guard dispute`, fight rate ([§18](07-agent-layer.md#18-ship-first-loop-features-not-fights)) | 1.0 | 1.0 |
| correct by construction ([§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile), [§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)): type states, pure `domain` layer, scenario catalog + invariants, protocol models (Q25, T26), Miri, oracles, migration safety, unsafe ratchet (Q23–Q27), escape analysis, decision tables, ratchets | 1.0 | 1.0 |
| stateless instances ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)): shared stores, tag versions, cron slots, stateless `/mcp`, T24 multi-instance lane, `vivuko doctor --deploy` | 1.0 | 1.0 |
| extension hooks reserved in the v1 specs, island fallbacks, `G4-A11Y-REDUCED-MOTION`, frozen animation time + `ui.animations` ([§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking), [§34](17-extensions-motion-3d.md#34-motion--3d)) | 1.0 | 1.0 |
| `vivuko.ext/1` stable, `vivuko ext new` / `check` (T28), `vivuko-ext-motion` | 1.1 | 1.1 |
| `vivuko-ext-3d` | 1.2 | 1.2 |
| lessons from Yew, Leptos and Dioxus: `@if` / `@for` / `@match`, keyed lists, signal rules, props as arguments, typed contexts, typed forms and assets, streaming modes, `.pending` / `.error` / `derived`, island children ([§10](04-frontend-and-rendering.md#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa), [§12](05-ui-and-components.md#12-components--ui-library-shadcn-style), [§8.2](03-api-and-batteries.md#82-action-grammar-what-on-accepts-v03)) | 1.0 | 1.0 |
| island kinds beyond TS: web components + web workers (core), Wasm + Yew / Leptos adapters (`vivuko-ext-wasm`) ([§33.6](17-extensions-motion-3d.md#336-island-kinds-beyond-ts-11)) | 1.1 | 1.1 |
| db, config, security, otel, time, sync, test, form, session, cache, auth (password, magic link, OAuth), storage, mail, jobs | 1.0 | 1.0 |
| `vivuko::realtime`, `vivuko::ai`, `agent` template | 1.1 | 1.0 |
| `vivuko::i18n`, passkeys + TOTP | 1.1 | 1.0 |
| npm islands (`bun install`), TanStack Query hooks | 1.1 | 1.0 |
| editor syntax extension (VS Code/Zed) | 1.1 | 1.0 |
| Q12 Kani: 6 security proofs ([§21](09-guards-and-quality.md#21-quality-checks-q1q28-beyond-g0g9)) | 1.0 | 1.0 |
| Q12 full proof set, ecosystem run, upgrade-under-load test | 1.1 | 1.0 |
| Python bridge part 1: `vivuko.jobs/1` protocol + Rust contract tests, Python client generator, server-fn diagnostics ([§14](06-python-and-data.md#14-python--data-interop)) | 1.0 | 1.0 |
| Python bridge part 2: `vivuko-py` worker SDK, `Vector` + embeddings, `vivuko db pull`, `[proxy.fallback]`, `#[derive(Resource)]`, `vivuko-python` + `vivuko-from-django` skills, `vivuko learn` | 1.1 | 1.0 |
| `vivuko-ext-ml`, `vivuko-ext-data`, `vivuko-ext-admin` UI (needs DataTable, wave 2) | 1.2 | 1.1 |
| skill evals | 2 agents | 3 agents |

Python bridge part 1 is about 2.5 weeks of work inside the fixed dates (v0.3–v0.5). If a milestone overflows, the Python client generator rolls to 1.1 first.

The correctness and statelessness work ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance), [§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile), Q23–Q28, T24–T27) costs about 3 dev-weeks inside the fixed dates (type-state macros, model reviews, the `Cluster` harness); agents do the rest in lanes. Type states and the stateless rules never roll to 1.1: they're API and architecture, and adding them later would break apps. If a milestone overflows, these roll first, in this order: decision tables → traffic replay → recorded fixtures → Q24 oracles.

The extension hooks ([§33.1](17-extensions-motion-3d.md#331-hooks-reserved-in-the-v1-specs)) cost about 1 dev-week inside the 1.0 dates and never roll: they're spec fields, and adding them after the freezes would break apps.

The lessons from Yew, Leptos and Dioxus add about 1 dev-week, mostly inside items that already exist (`view!`, signals, forms, streaming); agents take the rest. Typed assets roll to 1.1 first if v0.4 overflows; template syntax, keys and props-as-arguments never roll, because they change the authoring model.

Tools first (D33, [ADR-0004](../decisions/0004-agent-first-surface.md)) moves `#[tool]` and `/mcp` into v0.1 and streaming into v0.2. The dates don't change; this is what it costs. v0.1 loses its week-8 review buffer: the `view!` subset and the hardening review now share that week, so a slip in weeks 3 to 8 has only weeks 9 and 10 to land in. Streaming comes one milestone later. If v0.1 overflows, `vivuko db branch` rolls to v0.2 first, then `vivuko::raw` with `#[repo(external)]`; nothing in v0.1's exit needs them. By the estimates in `tasks/v0.1`, two agent lanes finish about 5 working days late and three finish about on time, so v0.1 runs with three. The scope checks, `Untrusted<T>` and the tool rules never roll without `/mcp` itself (D31).

### Timeline: 1 dev (default)
```
wk      2  4  6  8 10 12 14 16 18 20 22 24 26 28 30 32 34 36 38 40 42 44 46 48 50 52
v0.0  ███
v0.1     ████████████
v0.2                 ████████████
v0.3                             ███████████████
v0.4                                            ████████████
v0.5                                                        ████████████
v1.0                                                                    ████████████
audit                                                                   ░░░░░░    (booked wk 30)
```

### Timeline: 2 devs
```
wk      2  4  6  8 10 12 14 16 18 20 22 24 26 28 30 32 34
v0.0  ███
v0.1     █████████
v0.2              █████████
v0.3                       ████████████
v0.4                                   ██████
v0.5                                         ██████
v1.0                                               ██████
audit                                           ░░░░░░    (booked wk 16)
```
2 devs: Dev A = server core + batteries (router, server, render, RPC, db, security, auth, mail, storage, jobs). Dev B = client + agent/DX (`#[tool]` + `/mcp`, manifest, dev MCP, skills, guards, CLI, `view!`, `vivuko fmt`, runtime, compiler, islands). Agents work on both tracks.

| Milestone | 1 dev | 2 devs | Pulled into 1.0 with 2 devs |
|---|---|---|---|
| v0.0 Foundations | wk 1–2 | wk 1–2 | — |
| v0.1 Server core + agent tools | wk 3–10 | wk 3–8 | — |
| v0.2 Server-driven + app basics | wk 11–18 | wk 9–14 | — |
| v0.3 Resumable client + agent approvals | wk 19–28 | wk 15–22 | `vivuko::ai`, `vivuko::realtime`, `agent` template |
| v0.4 Production batteries + deploy | wk 29–36 | wk 23–26 | npm islands, TanStack Query hooks |
| v0.5 extra with 2 devs | — | wk 27–30 | UI registry + component wave 1 |
| v0.5 Polish + parity | wk 37–44 | wk 27–30 | i18n, passkeys + TOTP, editor extension, full Kani set, ecosystem run, third-party skill registry, app-defined codes + fix history, Python bridge part 2 |
| v1.0 RC + audit + launch | wk 45–52 | wk 31–34 | upgrade-under-load, 3rd eval agent |

The checklists below are the **1-dev default**. With 2 devs, add the "pulled into 1.0" items to the matching milestone.

### v0.0: Foundations (weeks 1–2)
- [x] lock D1: `vivuko` (2026-12-14; it replaces `ponto`, which failed the trademark check)
- [x] toolchain, workspace, lockstep version, dev profile
- [x] CI: guard (G0–G2, G7), test (T1 tiers + Windows T2), js, beta; pinned CI nightly
- [x] `vivuko::Error` + `not_found()` / `forbidden()` as error values, `redirect()` as a `Redirect` value
- [x] `vivuko-diag` registry: code families (S/R/D/G/APP), one TOML per code, `kind` cause/symptom, `G1-DIAG-MESSAGE` lint
- [x] lint set, `.config/clippy.toml`, `.config/deny.toml`, `cargo vet init`, `typos`, CODEOWNERS
- [x] nextest config, `js/` Bun scaffold, xtask skeleton
- [ ] compose, `[env.test]`
- [x] `docs/development/dependencies.md`
- [ ] Q14–Q17 hygiene (dprint, cargo-sort, rumdl, lychee, ripsecrets, zizmor, committed), Q6 MSRV
- [x] `schemas/` with v1 of manifest, diag, trust
- [ ] stability tier attributes
- [x] `rules.toml` + `tools.toml` as data from day 1; ADR template with `revisit_when`
- [ ] Rust + crates upgrade bots
- [x] `future.yml` lane skeleton (Rust beta/nightly first), `.vivuko/fallbacks.toml` format, `vivuko.lock` format
- [x] zero-comment policy from commit 1: `G3-COMMENT`, `G3-COMMENT-TS`, `G3-WORKAROUND`, `G1-CONFIG-COMMENT`, `exceptions.toml`
- [ ] `#[vivuko::exception]`
- [x] lint set v2 ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code) G2): casts, indexing, `expect`; disallowed wall clock, unseeded randomness, bare `tokio::spawn`, unbounded channels, local-disk writes, `thread_local!`; `overflow-checks = true` in release; `cargo-deny` `[bans.build]`, `cargo geiger` baseline in `supply-chain/unsafe.json`, `cargo vet` `unsafe-reviewed` criterion (Q27); `docs/bugs/` format (`cargo xtask bug new` until `vivuko` exists)
- [x] optional `uncovered[]` in `trust.v1.json` before the freeze (D32, [§7](03-api-and-batteries.md#7-batteries-included-one-crate))
- [x] extension hooks in the v0.0 specs: `EXT-<NAME>-NNN` in `vivuko.diag/1`, `pack` in `rules.toml` ([§33.1](17-extensions-motion-3d.md#331-hooks-reserved-in-the-v1-specs))
- [x] `cargo xtask guard --fast|--full` as the pre-`vivuko` guard runner ([§25.2](11-build-kit.md#252-guards-before-vivuko-exists))
- [x] spike S1: passed in part, provisional until the bench machine repeats it ([ADR-0001](../decisions/0001-dev-rebuilds.md))
- [x] spike S2: passed ([ADR-0002](../decisions/0002-view-parser.md))
- [x] spike S3 by the dev while agents scaffold: passed ([ADR-0003](../decisions/0003-browser-runtime.md)) ([§25.4](11-build-kit.md#254-spikes-unknowns-first-with-fallbacks-decided-in-advance)); results as ADRs
- [x] framework `AGENTS.md` + the first `.agents/skills/` (`fw-*`), the subagents in `.claude/agents/` and the workflow in [`docs/workflow/`](../workflow/README.md); the other skills land with the code they teach
- [x] task files with acceptance tests for v0.1, `cargo xtask plan-check` ([§25.1](11-build-kit.md#251-ready-and-done-every-framework-task), [§25.3](11-build-kit.md#253-agent-kit-for-the-framework-repo), [§25.8](11-build-kit.md#258-readiness-check-before-every-milestone))
- [x] from the day-1 checklist: protected `main` with required checks, squash merges, private vulnerability reporting, `.github/SECURITY.md`, CI runners
- [ ] rest of the day-1 checklist ([§25.7](11-build-kit.md#257-day-1-checklist)): org, registries, domain, bots, bench machine, services
- [x] v0.0 specs frozen; `tools.toml`, `fallbacks.toml` and `ratchet.toml` freeze in v0.2, when they are first used for real ([§25.5](11-build-kit.md#255-specs-freeze-before-the-code-that-uses-them))
- **Exit:** CI green on an empty workspace; S1–S3 ADRs written; `plan-check` green for v0.1

### v0.1: Server Core + Agent Tools (weeks 3–10)
- [ ] `{id}.rs` scan → per-route codegen → typed `routes`, `Link`, search params, layouts; generated module names without `__`
- [ ] generated `axum::Router`, tower-http defaults, extractors as args
- [ ] the foundation crates come in steps ([§22](10-stability-and-evergreen.md#22-stability-engineering) admission rules): the web crates first (`tokio`, `axum`, `tower`, `http`, `tracing`, `syn`, `quote`, `proc-macro2`; task `web-deps`), the rest with `foundation-deps`; the database crates (`sqlx` and what it pulls in) are a decision of their own
- [ ] `#[loader]` parallel, pages rendered completely before they are sent, error boundaries, head mgmt
- [ ] own RPC (`#[server]`, stable ids, Origin/Sec-Fetch-Site CSRF, idempotency keys, serde + garde validation)
- [ ] framework-owned migrations with expand/contract, applied once per deploy under an advisory lock (`S0903`); the idempotency table is the first, because `#[server]` and `#[tool]` calls store their results there
- [ ] `#[tool]` on `#[server]` fns → stateless `/mcp` (MCP 2026-07-28, behind the agent-protocol port from the start; only when tools exist + `agent.enabled`): scopes checked by `vivuko-policy`, bearer tokens from config, idempotency via the tools' `idempotency_key` argument, untrusted output marking, a trace event per call, rate limits per instance (`S0902` stops a production start with them); no destructive tools yet: `#[tool]` refuses them (`S0304`, [§11](04-frontend-and-rendering.md#11-rendering-security-details))
- [ ] tool guards `G4-TOOL-NO-DOC`, `G4-TOOL-NO-SCOPE`, `G4-TOOL-NOT-IDEMPOTENT`, `G4-DESTRUCTIVE-NO-CONFIRM`; first part of `vivuko guard policy` in CI: `G5-SCOPE-UNKNOWN`, and `G9-LOOSEN` for `Vivuko.toml#guard`; T10 tests for the tools/list snapshot, scopes, redaction and untrusted marking
- [ ] `vivuko-policy` (core) + `Auth` extractor trait + `#[public]` (needed by `G4-FN-NO-AUTH`); login providers come in v0.2
- [ ] `vivuko::db` (pg + sqlite, offline `.sqlx/` + `vivuko db prepare`), `config`, `time`, `sync`, `security` defaults (hash CSP, token-free CSRF), `otel` basic
- [ ] `view!` (rstml) static subset, state escaping; `vivuko-macros` limited to syn + quote + rstml
- [ ] `manifest.json`, `AGENTS.md`, dev MCP (routes, fns, errors, render, logs, trace, redaction; dev builds only)
- [ ] `vivuko check --json`, `vivuko context`, `vivuko expand`, `vivuko new minimal|api`, `vivuko gen route`, `vivuko gen fn`, `vivuko dev` (watch + reload)
- [ ] `vivuko.diag/1` JSON with evidence / fix / `forbidden_fixes` / verify, rustc remap from macro expansions, `vivuko explain`
- [ ] `vivuko guard --fast` with G3 rule pack + G4 core (`FN-NO-AUTH`, `RAW-HREF`, `INLINE-SCRIPT`, `SECRET-LITERAL`, `LOADER-WRITES`) + Claude Code hook + prek; `vivuko new` generates comment-free files
- [ ] **force multipliers:** `vivuko dev --port auto`, `vivuko db branch` (parallel agents), eval harness + first 10 tasks on 2 agents (baseline), including adding a tool and calling it
- [ ] `vivuko::test::TestApp`, `vivuko test`
- [ ] type states, part 1 ([§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile)): `#[derive(Id)]`, `Valid<T>`, `Secret<T>`, `TrustedHtml`, `Untrusted<T>` for tool inputs (`S0311`), `Can<P>` + `#[derive(Permission)]` with the `#[repo]` mutation rule (`S0612`), required read policy (`S0614`) and bounded lists (`S0615`), injected `Clock` / `Rng`, `vivuko::types`; spike S8 in weeks 4–5
- [ ] pure `domain` layer in the app layout + its G6 rule; stateless lints (`G4-GLOBAL-MUTABLE-STATE`, `G4-WILDCARD-OWN-ENUM`)
- [ ] `view!` control flow `@if` / `@for` / `@match` (own rstml custom nodes)
- [ ] extension hooks in the v0.1 specs: `extensions[]` in the manifest and `[ext.<name>]` in `Vivuko.toml` (week 4), `ext.<name>` state sections (week 6)
- [ ] correctness harness: invariants after every test, T25 `cancel_each_await`, T26 for the db + cache ports, the idempotency model (Q25) before the idempotency code, Miri nightly (Q23); `docs/bugs/` files from here on (`G8-BUG-LAYER` turns on with G8 in v0.2)
- [ ] spikes S4–S6 in week 3 (S4 done: passed on Linux, missed on Windows, [ADR-0006](../decisions/0006-route-groups.md)); manifest + `Vivuko.toml` v1 frozen by week 4, RPC wire + state v1 by week 6 ([§25.5](11-build-kit.md#255-specs-freeze-before-the-code-that-uses-them))
- [ ] ship-first basics ([§18](07-agent-layer.md#18-ship-first-loop-features-not-fights)): `vivuko fix`, `vivuko sync`, `vivuko status --json`; hooks split (PostToolUse `vivuko fix` + `vivuko check --changed`, Stop `vivuko guard --fast`); app layout + `#[repo]` / `db.<table>()`
- [ ] self-hosting switch: `vivuko guard --fast` replaces `cargo xtask guard --fast` ([§25.2](11-build-kit.md#252-guards-before-vivuko-exists))
- [ ] bug corpus for every map row whose check ships in v0.1, `G9-CLASS-UNTESTED` ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)); later milestones add entries with their checks
- [ ] eval harness records fight rate and silent bug rate ([§18.6](07-agent-layer.md#186-friction-is-measured)); eval pass = `guard --fast` + hidden tests until v0.2
- [ ] port traits + contract test harness for db and cache (in-memory adapters double as second implementations)
- [ ] choice, part 1 (D32, [§7](03-api-and-batteries.md#7-batteries-included-one-crate)): public ports + `vivuko::test::contract`, `[use]` in `Vivuko.toml` (reserved before its week-4 freeze), `vivuko::raw`, `#[repo(external)]`, `uncovered` in `vivuko status`; integration bar for `db`
- [ ] skills v1 (8): `vivuko-server-fns-tools`, `vivuko-routes`, `vivuko-data`, `vivuko-view`, `vivuko-db`, `vivuko-testing`, `vivuko-guard-fix`, `vivuko-debug`; `vivuko skills sync|lint|test`; `AGENTS.md` + `CLAUDE.md`
- [ ] ratchet baseline + exception registry (`until`, `G9-EXCEPTION-ORPHAN`), `labs` / `agent` / `strict` profiles, `vivuko agent doctor`
- [ ] **compile-time baseline measured** (cold `minimal`, cold and incremental 50-route app); [§2](01-toolchain-and-dependencies.md#2-toolchain) budgets set from it
- [ ] `agent-tools` example next to `blog-sqlx`
- **Exit:** `blog-sqlx` runs with only `vivuko` in its `Cargo.toml`; an agent adds a route via dev MCP and passes `guard --fast`; an agent adds a `#[tool]` via dev MCP and an MCP client calls it on `/mcp`; eval baseline recorded

### v0.2: Server-Driven Interactivity + App Basics (weeks 11–18)
- [ ] no-JS forms + actions + fragment swaps, redirects, flash messages
- [ ] loader cache + invalidation, prefetch on intent/viewport
- [ ] `defer()` + `<Suspense>`, in-order streaming, `ssr = "async"` as a choice, `S0420` (head reads deferred data)
- [ ] `vivuko fmt` (template formatting)
- [ ] runtime-js v1 (form interception, swaps, client nav on the Navigation API + dated `history` fallback, scroll restoration, pending UI) ≤ 2 KB, with form sending and form restore on demand ([ADR-0003](../decisions/0003-browser-runtime.md))
- [ ] SPA navigation protocol: `/_nav/…?l=<layout hash>` partial URLs (`text/vnd.vivuko.nav`), `<vivuko-outlet>`, head patches, `G4-NAV-CACHE`
- [ ] markup HMR, Tailwind v4 standalone pinned in `tools.toml` + `vivuko tools fetch` (checksummed cache, CI + docker caching), scoped `style!` escape hatch, deploy-id + version skew
- [ ] `vivuko::form`, `session`, `cache`, `auth` (password, magic link, OAuth; issued, revocable agent tokens), `vivuko add auth` (tracked in `vivuko.lock`, 3-way merge on upgrade)
- [ ] framework migration for sessions
- [ ] `vivuko-policy` resource policies (`#[require(can = …)]`), tenant scoping (`Tenant` extractor → `TenantDb`, `#[repo(tenant)]`, `S0611`), `vivuko::db` batch loader
- [ ] choice, part 2 (D32): public ports for `session`, `cache` and the auth provider; `uncovered` in `trust.json`; integration bar for each
- [ ] static components: `#[component]` with props as arguments (generated `<Name>Props`), typed contexts (`S0232`), `Children`, `Slot`, `Attrs`, `use_id()`, components + props schemas in `manifest.json` → dev MCP `components.list`
- [ ] Q1 hygiene + Q2 expanded-code lint fixtures, Q3 docs lints, Q7 public API diff comment; `G4-TEST-BRANCH`, `G4-DOCTEST-IGNORE`, `G4-DOC-NO-EXAMPLE`, `G3-TEST-NAME`
- [ ] diag dev overlay with "copy for agent", `G9-CODE-UNTESTED`, generated code index (`docs/codes.md`, `vivuko explain --list`)
- [ ] `vivuko guard --full` G5–G9, `trust.json`, PR comment, daily `needs_human` queue
- [ ] runtime `R` codes with error chains + request/trace ids, production error pages (code + request id only), `vivuko logs --request`
- [ ] `G8-FIX-NO-TEST` red-green proof for `fix:` PRs
- [ ] type states, part 2: `#[repo(versioned)]` (`S0613` → `R2110`), `#[derive(StateMachine)]`, `tx.after_commit`, `Money`, `Timestamp` (`S0620`, `S0621`), `TenantDb` + `S0611`
- [ ] reality tests ([§19](08-testing.md#19-testing-environments)): `scenarios.toml` + `#[scenario]` (`G8-SCENARIO-MISSING`), scenario tests from `vivuko gen resource`, `vivuko::test::data`, randomized `TZ`, protected seeds; `ratchet.toml` enforced (`vivuko guard ratchet`, tighten bot, lint promotion)
- [ ] stateless ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)): shared rate-limit store (with `/mcp` limits keyed on `Mcp-Name`), tag versions + the `vivuko-rw` cookie in `vivuko::cache`, `S0902`; session + version-skew models (Q25) before their code; T24 `Cluster` lane; squawk + T27 rehearsal (Q26, `G5-MIGRATION-LOCK`)
- [ ] typed form binding (`S0320`); event-delegation test cases in T14
- [ ] Q4 feature powerset, Q8 no-foreign-types, Q9 fuzz targets (route, search, RPC, MCP JSON-RPC, state escaper; `tests/fuzz` replay on stable, `fuzz/` nightly), Q13 duplicates
- [ ] skills: `vivuko-forms-actions`, `vivuko-auth`; evals → 20 tasks
- [ ] tool adapters + `vivuko guard tools try` (shadow compare), `vivuko guard stats`, rule shadow mode
- [ ] generated/curated skill blocks, `allowed-tools`, spec conformance fixtures
- [ ] `vivuko gen resource` + T23 paved-road matrix; `Vivuko-Gen:` trailers + `G9-DIFF-SIZE` replay; `vivuko guard dispute` + the 2-attempt rule in `vivuko-guard-fix` ([§18](07-agent-layer.md#18-ship-first-loop-features-not-fights))
- [ ] nav spec frozen by week 12; spike S7 (action IR → oxc) in the last two weeks ([§25.4](11-build-kit.md#254-spikes-unknowns-first-with-fallbacks-decided-in-advance))
- **Exit:** a full CRUD app with login works with JS off and enhanced with JS on; e2e T14 green; its CRUD parts come from `vivuko gen resource` with zero guard findings

### v0.3: Resumable Client + Agent Approvals (weeks 19–28)
- [ ] signals as a chunk of their own, so the first script stays ≤ 2 KB ([ADR-0003](../decisions/0003-browser-runtime.md))
- [ ] signals, action grammar + event modifiers, action IR → `vivuko-compiler` (oxc) in `vivuko build`, optimistic + rollback, View Transitions, handler-chunk prefetch on idle/visible (`modulepreload`)
- [ ] per-instance signals namespaced by `use_id()`, state patches scoped per `<vivuko-outlet>`
- [ ] core behaviors: `use:dialog`, `use:popover` (+ fallback positioning), `use:dismiss`, `use:roving_focus`, `use:focus_trap`; `G4-BEHAVIOR-ARIA`
- [ ] TS islands without npm (rolldown, typed props `.d.ts`, `load=` strategies)
- [ ] validators lowered into the grammar (same rules client + server)
- [ ] destructive tools: `#[tool(confirm)]` (MRTR `input_required` → the agent retries with the approval, or the approval page `/_vivuko/approvals`; approvals in Postgres, 15-min expiry checked in SQL → `R4010`); audit table; framework migrations for approvals + audit
- [ ] `Accept: text/markdown` for every route, `/llms.txt`
- [ ] guard `G4-STATE-LEAK`, mutation testing in CI
- [ ] spike S9 (Subsecond hot-patching) in week 24
- [ ] Q9 fuzz `view!`/action grammar, Q10 loom (cache, rate limiter, sessions), Q11 turmoil (RPC)
- [ ] type states, part 3: `Confirmed<Op>`; the confirm / MRTR model (Q25) before the confirm code
- [ ] Q12 Kani: 6 security proofs (weekly); Q24 differential oracles; decision tables (`specs/*.toml` → generated tests)
- [ ] v0.4's protocol models (job leases, cron slots, ISR revalidation, outbox) written in week 28, before their code
- [ ] extension hooks in v0.3: namespaced action-IR ops + `S0220` and the `vivuko.ext/1` draft (week 19); island `kind` + required `fallback` + `G4-ISLAND-NO-FALLBACK`, per-route CSP additions (week 21); `G4-A11Y-REDUCED-MOTION` with View Transitions (week 22)
- [ ] action grammar `.pending()` / `.error()` + `derived()`; keyed `@for` rows with key-aware `use_id()` (`S0230`, `R1210`) and signal rules (`S0231`); island `children` rendered on the server + shared signals between islands
- [ ] skill `vivuko-server-fns-tools` gains `confirm`; evals on 2 agents with skills on/off A/B
- [ ] `vivuko guard propose` + `vivuko skills propose`, `vivuko-review` skill, acceptance-first tasks (`G9-ACCEPTANCE-EDIT`)
- [ ] MCP N / N−1 negotiation (N = 2026-07-28; on N−1 the `Mcp-Session-Id` holds no server state)
- [ ] action IR v1 frozen by week 19 ([§25.5](11-build-kit.md#255-specs-freeze-before-the-code-that-uses-them)); fight-rate release gate on ([§18.6](07-agent-layer.md#186-friction-is-measured))
- [ ] server-fn marker traits with `#[diagnostic::on_unimplemented]` + `#[diagnostic::do_not_recommend]` (`S0302`, `S0303`); `S0310` remap for non-`Send` futures ([§14.8](06-python-and-data.md#148-onboarding-python-developers))
- [ ] `vivuko diagnose` rules (n_plus_one, tx_spans_external_call, lock_contention, slow_external, blocking_in_async, cache_stampede, oversized_state, version_skew), root-cause grouping, replay
- [ ] `G9-WORKAROUND-FIX`, `G9-SYMPTOM-FIX`, fix protocol in skills, 3-attempt budget + `vivuko agent escalate`; eval tasks "symptom → cause" that fail on forbidden fixes
- **Exit:** TodoMVC example; initial JS ≤ 2 KB; a destructive tool in `agent-tools` runs only after a person approves it; MCP clients on N and N−1 can call the app's tools; eval pass rate ≥ baseline on both agents

### v0.4: Production Batteries + Deploy (weeks 29–36)
- [ ] two-stage build: SSG via `app --prerender` → `dist/static/**` incl. `/_nav` partials, `#[prerender_params]`, per-route cache headers (`S0412` with `revalidate`)
- [ ] styling toolkit: `theme.toml` tokens, `#[derive(Variants)]`, `cn!` (`tw_merge`), dark-mode head script, `#[preview]` + `/_dev/ui`, `G4-INLINE-STYLE`, `G4-STYLE-OVERUSE`
- [ ] behaviors `use:menu`, `use:tabs`, `use:typeahead`, `use:toast`
- [ ] agentic UI eyes + rails ([§13](05-ui-and-components.md#13-agentic-ui-authoring)): `ui.a11y_tree` + a11y-tree snapshots (with the no-Chrome fallback), `ui.tokens`; token-only Tailwind theme + compile-time class validation (`G4-UNKNOWN-CLASS`, `G4-RAW-STYLE-VALUE`); `vivuko::ui::props` vocabulary; role-based test DSL `vivuko::test::ui`
- [ ] ISR: `#[page(revalidate)]`, render cache (moka / redis / object storage), normalized `Search` keys + LRU cap, dedup re-render, `revalidate` / `invalidate_tag`, freshness from the shared tag versions (broadcast only frees memory early), `<Deferred>` holes, `vivuko cache …` CLI
- [ ] guards `G4-ISR-PERSONALIZED`, `G4-REVALIDATE-NO-TAG`; skill `vivuko-rendering`
- [ ] OpenAPI 3.1 + `sdk.ts` from `vivuko-schema`
- [ ] `vivuko::storage` (+ image resize), `mail` (+ catcher), `jobs` + `#[cron]` (one enqueue per slot) + `job_key` dedupe, `tx.enqueue` outbox (`R5130`), full `otel`; each behind its public port with contract tests and the integration bar (D32); framework migrations for jobs
- [ ] `vivuko.jobs/1` reserved ([§14.4](06-python-and-data.md#144-l2-python-workers-over-vivukojobs1)): `#[job(worker = …)]` declarations, `#[job_done]`, lease endpoints on the internal port, `schemas/jobs.v1.json`, Rust contract tests with an in-test client, `R5110` / `R5111` / `R5120`
- [ ] `future.yml` full lane (foundation deps' pre-releases, Tailwind/TS/Bun next, MCP draft, browser beta channels); fallback-sunset job
- [ ] presets native + docker, `vivuko doctor`, web vitals T16 + JS budgets in G9; split debug info + upload; expand/contract migrations + `G5-MIGRATION-COMPAT`; `/metrics` internal port
- [ ] OTel attributes `vivuko.error.code` / `vivuko.error.root`, production root-cause groups
- [ ] chaos layer `vivuko::test::chaos`, soak 6 h, graceful shutdown + backpressure tests, Q19 CodSpeed, Q20, Q21, Q22
- [ ] T24 covers jobs + ISR; recorded provider fixtures (`vivuko test record`, `G8-FIXTURE-EXPIRED`); traffic replay for the soak (`vivuko test record-traffic`); T14 browser profiles; startup < 2 s + drain budget in T17; `vivuko doctor --deploy`
- [ ] `[motion]` + `[depth]` tokens in `theme.toml` (week 32); `ui.animations`, frozen animation time in `vivuko::test::ui`, T12 `js` / `wasm` / `assets` budget categories, T16 frame time (week 33)
- [ ] out-of-order streaming through Declarative Partial Updates (the runtime fills placeholders where the browser can't; default mode from here); typed `assets::` (`S0520`) with build-time image variants
- [ ] skills: `vivuko-jobs`, `vivuko-mail`, `vivuko-storage`, `vivuko-deploy`, `vivuko-perf`
- [ ] guard tool + Bun/TS upgrade bots, `vivuko doctor --staleness`, first 6-month rule review dry run
- [ ] **book the security audit (week 30)**
- **Exit:** example SaaS (without billing) deployed to a container host; vitals + budgets enforced in CI; soak + chaos green

### v0.5: Polish + Parity (weeks 37–44)
- [ ] `vivuko upgrade` codemods, cross-browser nightly (T15), a11y guards
- [ ] `ui.screenshot`, `ui.inspect`, preview matrix (`ui.preview_matrix`), layout lint (`G8-UI-LAYOUT`), `G8-PREVIEW-COVERAGE`, protected UI baselines, declared keyboard contracts → generated keyboard tests
- [ ] **UI starter set** (Button, Input, Form + Field, Dialog, Toast) bundled with `vivuko new`; `saas` template uses it
- [ ] PWA basic: `vivuko::pwa` manifest + icons, generated `sw.js` (strategies by rendering mode, deploy-id caches), `#[page(offline)]`, `G4-OFFLINE-PERSONALIZED`
- [ ] docs: tutorial (build a real app), every module guide, cookbook, `mdbook test` green
- [ ] dogfood: one of your own apps (e.g. the marketing site) in production
- [ ] compat suite (`tests/compat/`), Q5 minimal versions, `cargo xtask release` gates
- [ ] skills: `vivuko-upgrade`, `vivuko-maintain`; evals → 30 tasks incl. upgrade tasks
- [ ] `py/` uv workspace + `py` CI job (T21), `vivuko-py` client transport, `vivuko gen client --lang python`, `G3-COMMENT-PY` + Python tool adapters in `vivuko guard`, `S0701` ([§2.2](01-toolchain-and-dependencies.md#22-python-policy-uv-as-the-single-entry-point-only-when-python-is-used), [§14.5](06-python-and-data.md#145-l3-python-callers))
- [ ] RC soak in the dogfood app starts here
- [ ] escape-rate report in the release notes: bugs per class and the layer they slipped through (`vivuko guard report --bugs`)
- [ ] `ui.screenshot` captures canvases and animation progress (`at`)
- [ ] editions: `edition` in `Vivuko.toml`, `vivuko upgrade --edition`, edition test fixtures; freshness gate in `cargo xtask release`; upgrade-cost numbers in release notes; `vivuko-upgrade` eval tasks
- **Exit:** feature freeze; every public item documented with an example; compat suite green with zero manual edits

### v1.0: RC + Audit + Launch (weeks 45–52)
- [ ] API freeze, `cargo-semver-checks` gating, first edition named for the 1.0 year, LTS policy for a possible 2.0
- [ ] **freshness sprint, weeks 49–50** (between rc.1 and rc.2): every dep at its latest major or an ADR, latest Rust stable, MCP + skills specs current, Baseline target updated, evals re-run on the newest models
- [ ] external audit (weeks 45–48) + fixes: auth, sessions, CSRF, RPC, MCP/scopes, renderer XSS, state escaping, version skew
- [ ] release candidates: rc.1 week 45, rc.2 week 50 (after the freshness sprint), final week 52 (rc.2 soaks ≥ 1 week in the dogfood app)
- [ ] launch: post + demo video (an agent ships a feature end-to-end, guards green), r/rust, This Week in Rust, HN
- [ ] stability tiers documented on every item; LTS branch created
- [ ] public benchmarks (methodology published)
- [ ] Rosetta guides: Django, FastAPI, Next.js, Yew, Leptos ([§14.8](06-python-and-data.md#148-onboarding-python-developers))
- **Exit:** 1.0 released; audit findings closed; eval pass rate ≥ 90% on 2 agents

### v1.1 (1-dev default, ~weeks 53–62)
- `vivuko::realtime`, `vivuko::ai`, `agent` template
- `vivuko::i18n`, passkeys + TOTP
- npm islands (`bun install`), TanStack Query hooks
- PWA offline form queue + push notifications
- agentic UI authoring, rest of [§13](05-ui-and-components.md#13-agentic-ui-authoring): `vivuko ui spec` + `vivuko gen component`, `components.search`, `ui.compare`, `G9-SPEC-DRIFT`, `G4-PROPS-BOOL-SPRAWL` / `G4-PROP-NOT-SLOT` / `G4-PROP-VOCAB` / `G4-REIMPLEMENTED-BEHAVIOR`, `G3-NAME-SLOP`, `G3-TEST-CSS-SELECTOR`, `G9-UNUSED-COMPONENT`, UI evals
- **UI registry** + `vivuko ui init|add|diff|update|list` + `vivuko.lock` + publish/install gates, **component wave 1** (20 components), axe + keyboard + visual regression, icons (`icon!`), `vivuko-ui` skill, `G4-UI-RAW-ELEMENT`, `G4-A11Y-ICON-LABEL`, `G9-UI-LOCAL-DRIFT`, UI evals
- CDN-upload deploy preset
- third-party skill registry tiers + `skills.lock`, `vivuko skills new` for app-local skills, `vivuko agent report`
- app-defined codes (`#[derive(vivuko::Diagnostic)]`, `diag/APP-*.toml`), fix history (`errors.history`)
- the UI registry adopts the starter set (`vivuko.lock` base), so `vivuko ui update` works on it
- editor syntax extension, Q12 full proof set, ecosystem run, upgrade-under-load test, 3rd eval agent
- Python bridge part 2 ([§14](06-python-and-data.md#14-python--data-interop)): `vivuko-py` worker SDK on PyPI + `[workers.python]` in `vivuko dev` and the docker preset, T22, `S0702` / `S0703`, `Vector` + `ai.embed`, `vivuko db pull`, `[proxy.fallback]` + `vivuko-django`, `#[derive(Resource)]`, `G4-ROUTE-LIFETIME`, skills `vivuko-python` + `vivuko-from-django`, `vivuko learn`
- extensions ([§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking), [§34.1](17-extensions-motion-3d.md#341-motion-the-platform-first-vivuko-ext-motion)): `vivuko.ext/1` stable, `vivuko ext new` / `check` (T28), `vivuko-ext-motion`
- island kinds beyond TS ([§33.6](17-extensions-motion-3d.md#336-island-kinds-beyond-ts-11)): `"web-component"` with `prop:` and `"web-worker"` (`web_worker.run`) in the core; `vivuko-ext-wasm` with `wasm-bindgen`, Yew and Leptos adapters (one lazy module per island, per-route `'wasm-unsafe-eval'`), `#[web_worker]` fns compiled to Wasm, `EXT-WASM-0101`

### Later
- 1.2: `vivuko-ext-admin` (after DataTable in wave 2), `vivuko-ext-ml`, `vivuko-ext-data` ([§14](06-python-and-data.md#14-python--data-interop)), `vivuko-ext-3d` ([§34.3](17-extensions-motion-3d.md#343-3d-typed-scenes-loaded-on-demand-vivuko-ext-3d))
- labs: wgpu / Bevy renderer adapter, WebXR ([§34.3](17-extensions-motion-3d.md#343-3d-typed-scenes-loaded-on-demand-vivuko-ext-3d))
- extensions: `vivuko-ext-billing`, `vivuko-ext-content`; `saas` template with billing + admin
- UI component waves 2–3 ([§12](05-ui-and-components.md#12-components--ui-library-shadcn-style))
- type-aware lints via dylint · edge/WASI exploration · `subsecond` out of experimental, if spike S9 passes and it stays stable for 3 toolchain releases
