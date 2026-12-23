# Overview: Vision, Rules, Decisions

> Pitch, pillars, the non-negotiable rules, and every decision (D1–D33).
> Sections: [§1](#1-vision--core-pillars), [§3](#3-decisions). Part of the `vivuko` framework plan; index and § map in [README](README.md).

> Name: **`vivuko`**, locked 2026-12-14 (D1). It replaces `ponto` (locked 2026-12-13 in place of the placeholder `start`), which failed the trademark knockout search; reservations in [§25.7](11-build-kit.md#257-day-1-checklist) once counsel confirms the new search.
> Pitch: **The full-stack framework where agents come first: they build your app and call it, through MCP, tools and skills.**
> Base stack: **Rust 1.100.0 stable · edition 2024 · tokio · axum 0.8 · tower · hyper**
> Versions checked against crates.io on 2026-12-11 (later additions on 2026-12-13). The full dependency set (core + batteries + compiler + tests) resolves cleanly: `cargo generate-lockfile`, 991 packages, 704 of them in release builds (1,102 with the extension and labs crates).
> Timeline: **52 weeks to 1.0 with 1 senior dev + coding agents (default)**, or 34 weeks with 2 devs ([§26](13-roadmap.md#26-roadmap-1-senior-dev-default-or-2)).
> Notation: `#` comments inside this plan's TOML/YAML/shell snippets are annotations for the reader. Committed and generated files carry **no comments** ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code) zero-comment policy); their rationale lives in `docs/development/dependencies.md`, `rules.toml`, `exceptions.toml`, ADRs and commit messages.
> Status: complete plan for review, 2026-12-13. Split into topic files; the README holds the index and the § map.

## 1. Vision + Core Pillars

**The goal: agent-first, and hard to write bugs in (D31).** Agents write most of the code, so the framework, not the reviewer, has to stop their mistakes. When a design trades convenience against stopping a bug class, stopping the bug class wins. The pillars below serve this goal.

**Who it is for (D33).** The primary user is the agent, in two roles. As a builder, it works through dev MCP, `--json` commands, skills, and diagnostics that carry a fix. As a caller, it uses the app's `#[tool]` functions on `/mcp`. People set the goals, approve what must not be automatic (scopes, destructive actions, protected files, exceptions) and use the apps through the web UI. Human approval, accessibility and the pages get no weaker. Why, and what was rejected: [ADR-0004](../decisions/0004-agent-first-surface.md).

No framework can promise zero bugs: a wrong business rule can still be perfectly typed. The promise is narrower and testable: every class in the bug-class map ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)) is stopped before merge and proved by the bug corpus, and the bugs that still slip through are counted (the silent bug rate, [§18.6](07-agent-layer.md#186-friction-is-measured)) and published.

1. **Agents first, through MCP, tools and skills**: agents build through dev MCP, context slicing, the auto manifest, skills ([§16](07-agent-layer.md#16-agent-knowledge-pack-skills-that-agents-understand-without-sweat)), guards, and diagnostics that lead to root causes ([§15](07-agent-layer.md#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes)); they call the app through `#[tool]` functions on `/mcp`.
2. **Server-first, then resumable**: the web UI is the second surface of the same functions, for people. SSR + forms that work without JS + partial swaps → then signals + an action grammar compiled to tiny JS. No hydration. Wasm never required.
3. **TanStack-grade type safety**: file routes → typed route tree, typed links, typed search params, loaders, prefetch, optimistic updates.
4. **One schema, many outputs**: `schemars` → OpenAPI 3.1 + MCP tool schemas + TS types + TanStack Query hooks. Validation is serde (shape) + `garde` (rules); schemars only *describes*, it never validates.
5. **One crate, batteries included, every battery optional**: db, auth, sessions, forms, cache, jobs, mail, storage, realtime, AI, i18n, observability, testing. Ours are the suggestion; an app can re-point, replace or leave out each one (D32, [§7](03-api-and-batteries.md#7-batteries-included-one-crate)).
6. **Trust by default**: G0–G9 guard layers prove that agent-built code is safe to merge.
7. **Evergreen**: ports and adapters for everything fast-moving, platform-first with expiring fallbacks, editions instead of a 2.0, generated over copied, and a freshness gate on every release ([§24](10-stability-and-evergreen.md#24-evergreen-by-design-10-must-not-ship-as-legacy)).
8. **Ship features, not fights**: generators whose output passes every guard as generated, machines that fix mechanical problems, hooks sized to their latency, and friction measured and fixed in the framework ([§18](07-agent-layer.md#18-ship-first-loop-features-not-fights)).
9. **Correct by construction, stateless by default**: type states turn whole bug classes into compile errors ([§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile)), every bug class has a cheapest layer that kills it ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)), protocols are model-checked before they're coded (Q25), and every instance can serve every request and be killed at any time ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)).
10. **Extensible without breaking**: one extension contract (`vivuko.ext/1`) with its hooks reserved in every v1 spec; UI motion, 3D and later add-ons arrive as extensions that bring their own agent pack, fallbacks and budgets ([§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking), [§34](17-extensions-motion-3d.md#34-motion--3d)).

### Rules
- Building block (HTTP, serde, parser) → **reuse a crate**. Opinion (rendering, routing, RPC, reactivity, agent layer) → **own it**.
- **tokio + axum are the foundation, not hidden.** Drop down to a raw `axum::Router` / `tower::Layer` at any point.
- **Re-export only foundation crates.** The one allowlist, used everywhere ([§7](03-api-and-batteries.md#7-batteries-included-one-crate), Q8, admission rule 6): `tokio`, `axum`, `tower`, `tower-http`, `http`, `serde`, each pinned to a major. Batteries expose `vivuko`-owned types, never upstream types. The one exception is the opt-in `vivuko::raw` (D32). Upstream majors must not force `vivuko` majors.
- **Lockstep versioning**: every crate in `crates/*` shares one version (`release-plz`). Extensions (`vivuko-ext-*`) and `vivuko-labs` version independently.
- **Rust first. JS only when no Rust tool exists, and then only Bun.** No Node, npm, pnpm or yarn.
- **Python only at the edges, and then only uv.** Python runs as a job worker or an API client, never in the request path. End users need zero Python unless they add a Python worker or client ([§2.2](01-toolchain-and-dependencies.md#22-python-policy-uv-as-the-single-entry-point-only-when-python-is-used), [§14](06-python-and-data.md#14-python--data-interop)).
- **End users need zero JS toolchain** unless they use TS islands: islands without npm packages *build* with rolldown alone, but *type-checking* them needs `tsc` via Bun. Without Bun, `vivuko check` warns `S0510 islands not type-checked`.
- **Shell-safe file names**: no `$`, `[`, `]`, `*` or spaces in any convention, because agents run shell commands all day. CLI route arguments also accept dotted names (`posts.id`), because fish expands `{id}`.
- **Fixed time, variable scope**: milestones ship on their date; unfinished items move to the next milestone. Exit criteria are **targets**: misses are reported in the release notes and carried over, they don't block the date. **One exception:** a feature never ships ahead of the protection for its bug classes. If the check isn't ready, the feature moves to the next milestone with it (D31).
- **Agent surface:** a feature is done only when an agent can use it without reading the framework's source: it is reachable through MCP or a `--json` command, a skill teaches it, and its failures have codes with a fix (D33). This is part of every task's Done list ([§25.1](11-build-kit.md#251-ready-and-done-every-framework-task)).
- No hidden magic: every macro is inspectable via `vivuko expand`.
- **Paved road:** everything `vivuko` generates passes every guard as generated. A guard finding in generated code is a framework bug, not agent work ([§18.2](07-agent-layer.md#182-the-paved-road-invariant)).
- **Bugs die at the cheapest layer:** types first, then lints, checks, tests, review ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code) bug-class map). A bug that reaches main adds a check at the layer that should have caught it ([§17](07-agent-layer.md#17-agent-workflow--skill-lifecycle)).
- **No instance-local state:** durable state lives in shared stores; process memory holds only caches that can be dropped ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)).
- **Zero comments in code.** Names, types and tests carry the meaning; the *why* goes in ADRs, commit messages and the exception registry. Only `///` / `//!` API docs (with doctests) are allowed. No suppression directives, no workaround attributes ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)).

---

## 3. Decisions

| # | Decision | Locked |
|---|---|---|
| D1 | Name | **`vivuko`** (2026-12-14): Swahili for "crossings" or "ferries", the plural of *kivuko* (crossing, ferry), so it keeps the "bridge" idea of the name it replaces. Free on 2026-12-14: crates.io `vivuko` and every `vivuko-*` crate name the plan uses, including the 39 in [§5](02-architecture.md#5-workspace-layout) (`-` and `_` forms), GitHub org `vivuko` (no account found; `vivuko-rs` if the bare name is taken by reservation time), `vivuko.dev`, PyPI `vivuko-py` / `vivuko-django`. The plan publishes nothing to npm. Trademark knockout search 2026-12-14 (preliminary, not legal advice; counsel confirms): USPTO, BOIP (Benelux, with its EU and international rows) and the WIPO Global Brand Database show no identical or one-letter-off live mark in classes 9 or 42; the nearest is VIVAKO, a Korean registration in classes 9 and 35. UKIPO and EUIPO were not searched directly; counsel confirms before the reservations in [§25.7](11-build-kit.md#257-day-1-checklist). Known caveat: in Tanzania it is the everyday word for the state ferries, which appear in news about breakdowns and the 2018 MV Nyerere capsizing. History: `start` was the placeholder; `ponto` (locked 2026-12-13: "bridge" in Esperanto, "point" in Portuguese) failed its trademark knockout search of 2026-12-13 because Isabel NV (Isabel Group, whose open-banking API is also called Ponto) owns PONTO in the Benelux for software, SaaS and PaaS with no field limit (1387435), and in the EU and UK limited to banking and finance (018056023, UK00918056023) |
| D2 | License | dual **MIT OR Apache-2.0** |
| D3 | Toolchain | **Rust 1.100.0**, edition 2024, resolver 3 |
| D4 | Runtime | **tokio only** |
| D5 | HTTP | **axum 0.8**: framework generates an `axum::Router` |
| D6 | Middleware | **tower 0.5 + tower-http 0.7** layers only |
| D7 | Route files | **`{id}.rs`** = axum's `/{id}`; catch-all `{rest...}.rs`; `_layout.rs`, `__root.rs`, `index.rs`. Codegen emits `#[path = "…/{id}.rs"] mod posts_by_id;` (generated module names never contain `__`, which rustc's `non_snake_case` rejects) |
| D8 | RPC | **own** (`vivuko-rpc`): axum handler + serde JSON + `garde` validation; schemars describes the schema. No `server_fn` |
| D9 | Schemas | **`schemars` only** → OpenAPI 3.1, MCP, TS types. No `utoipa`, no `specta` |
| D10 | Interactivity | **v0.2 server-driven** (forms + actions + partial swaps); **v0.3 signals + action grammar** ([§8.2](03-api-and-batteries.md#82-action-grammar-what-on-accepts-v03) action grammar). Rust closures are never compiled to JS |
| D11 | Complex client logic | **TS islands** with props typed from Rust; web-component and web-worker islands join in 1.1, Rust/Wasm islands through `vivuko-ext-wasm` ([§33.6](17-extensions-motion-3d.md#336-island-kinds-beyond-ts-11)) |
| D11b | Components | `#[component]` in core, with props as fn arguments (the props struct is generated); UI components as owned source from a registry ([§12](05-ui-and-components.md#12-components--ui-library-shadcn-style)) |
| D11c | Styling | **one suggested path**: `theme.toml` tokens + Tailwind v4 standalone + `Variants` + `cn!`, with `style!` as escape hatch; an app can choose plain CSS instead ([§12](05-ui-and-components.md#12-components--ui-library-shadcn-style)) |
| D12 | `view!` parser | `rstml` 0.13 (on syn 3) + our own control flow and attribute/action grammar ([ADR-0002](../decisions/0002-view-parser.md)) |
| D13 | Resumable state | JSON in `<script type="vivuko/state">`, escaped ([§11](04-frontend-and-rendering.md#11-rendering-security-details)) |
| D14 | DB | built-in `vivuko::db` on `sqlx` 0.9 (Postgres default, SQLite). No custom ORM: `#[repo]` groups compile-checked `query!` fns per table and adds `db.<table>()` ([§18.8](07-agent-layer.md#188-app-layout-vivuko-new)) |
| D15 | Auth | built-in `vivuko::auth` on the core policy engine `vivuko-policy`, shared by humans *and* agents ([§7](03-api-and-batteries.md#7-batteries-included-one-crate)) |
| D16 | Deploy targets pre-1.0 | native binary, Docker, container hosts (Fly, Railway, k8s). **No WASI/edge before 1.0** |
| D17 | Config | `Vivuko.toml` + env |
| D18 | Errors | `vivuko::Error` (`thiserror` 2) + `Result<T>` |
| D19 | Docs | mdBook (examples run by `mdbook test`) + `llms.txt` in crate |
| D20 | Governance | BDFL until 1.0; RFCs in `docs/rfcs/`, decisions in [`docs/decisions/`](../decisions/README.md) |
| D21 | Python | **host, don't embed**: Python workers over `vivuko.jobs/1` + generated Python clients; Python never in the request path; PyO3 only in labs ([§14](06-python-and-data.md#14-python--data-interop)) |
| D22 | ML inference | **train in Python, serve ONNX in Rust**: `ort` behind the `Ml` port, `ort-candle` as the pure-Rust second adapter ([§14.3](06-python-and-data.md#143-l1-in-process-no-python)) |
| D23 | Data exports | `arrow` + `parquet` + `rust_xlsxwriter` in Rust; Polars stays on the Python side ([§14.3](06-python-and-data.md#143-l1-in-process-no-python)) |
| D24 | Correctness | **type states over runtime checks** for ids, validation, secrets, HTML, permissions, tenancy, versions, state machines, money and time ([§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile)); runtime checks and tests back them up |
| D25 | Scaling model | **stateless instances**: any request on any instance, no sticky sessions, migrations as a release step, MCP on the stateless 2026-07-28 transport ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)) |
| D26 | Distributed protocols | **model before code**: idempotency, sessions + skew, approvals, job leases, cron slots, ISR and the outbox get a `stateright` model and model-based tests before their implementation (Q25, T26) |
| D27 | Extensions | **one contract, `vivuko.ext/1`**, with its hooks reserved in the v1 specs before they freeze; heavy client tech (animation libraries, 3D, Wasm) only as extensions, with required fallbacks, per-route budgets and CSP, and an agent pack ([§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking)) |
| D28 | Motion + 3D | **the platform first**: CSS, View Transitions, scroll-driven animations, WAAPI; JS libraries only as islands and only under allowlisted licenses (so no GSAP); 3D as typed scene data behind a renderer port, three.js first ([§34](17-extensions-motion-3d.md#34-motion--3d)) |
| D29 | Templates | **HTML-like `view!`** with `@if` / `@for` / `@match` and keyed lists, not RSX: agents and docs already know HTML, so examples paste in unchanged (Yew-style control flow, [§12](05-ui-and-components.md#12-components--ui-library-shadcn-style)) |
| D30 | Streaming | **per-route modes**: whole pages in v0.1, in-order and `async` as a choice from v0.2, out-of-order through Declarative Partial Updates from v0.4; head data is never deferred (`S0420`, [§10](04-frontend-and-rendering.md#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa)) |
| D31 | Main goal | **agent-first, and hard to write bugs in**: stopping a bug class wins over convenience; every class in the map has a proof in the bug corpus ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)); the silent bug rate gates releases ([§18.6](07-agent-layer.md#186-friction-is-measured)); a feature waits for the protection of its bug classes |
| D32 | Choice | **suggested, never forced**: every battery can be used, re-pointed, replaced or left out; ports are public; a protection lost by replacing a part is listed, never silent; our own integrations must meet the integration bar ([§7](03-api-and-batteries.md#7-batteries-included-one-crate)). Fixed: tokio, axum, tower, the router, RPC, `view!`, the policy core and the type states |
| D33 | Primary user | **the agent; one function, many surfaces**: a server function is written once, and the MCP tool, the RPC endpoint and the page are views of it. The tool comes first. When a design trades the two, the agent's path wins, except where it would weaken a protection (D31 stays above this) or a human approval ([ADR-0004](../decisions/0004-agent-first-surface.md)) |
