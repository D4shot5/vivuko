# Stability, Evolution, Evergreen

> Stability tiers, versioned contracts, releases, rule lifecycle, ratchets, upgrade automation, evergreen design.
> Sections: [§22](#22-stability-engineering), [§23](#23-evolution-without-friction-rules-must-not-freeze-progress), [§24](#24-evergreen-by-design-10-must-not-ship-as-legacy). Part of the `vivuko` framework plan; index and § map in [README](README.md).

## 22. Stability Engineering

### Stability tiers (every public item carries one, shown as a docs badge)
| Tier | How it's gated | Promise |
|---|---|---|
| **Stable** | default | from 1.0: semver within 1.x; breaking changes only through opt-in editions ([§24.3](#243-editions-instead-of-a-20)); deprecations last ≥ 2 minors |
| **Unstable** | `unstable-*` feature + `--cfg vivuko_unstable` | may change in any minor; changelog entry required |
| **Labs** | separate `vivuko-labs` crate | no promise; graduates to unstable via RFC |

**Before 1.0:** every 0.x minor may break (that's Cargo semver for 0.x). Each break ships a `vivuko upgrade` codemod and a changelog entry, and the compat suite proves zero manual edits.

### Public API rules (checked by G9 + `cargo-public-api`)
- `#[non_exhaustive]` on every public enum and every config/options struct
- sealed traits for extension points that users shouldn't implement
- ports ([§24.1](#241-ports-and-adapters-for-everything-fast-moving)) are never sealed: apps implement them (D32). A method added to a port after 1.0 has a default body
- builders instead of public fields; `#[must_use]` on builders and results
- no foreign types in signatures (Q8)
- `#[deprecated(since = "0.x", note = "use Y; `vivuko upgrade` fixes this")]` + a codemod for **every** deprecation

### Versioned contracts (wire + file formats)
| Contract | Version marker | Compat rule |
|---|---|---|
| `manifest.json` | `"schema": "vivuko.manifest/1"` | readers accept current + previous major |
| diagnostics JSON | `"schema": "vivuko.diag/1"` | codes never reused; meanings never change |
| `trust.json` | `"schema": "vivuko.trust/1"` | additive changes only within a major |
| RPC wire | header `X-Vivuko-Rpc: 1` | server accepts N−1 during skew window |
| resumable state | `type="vivuko/state;v=1"` | runtime reads N−1 |
| MCP tools | tool name + scope + input schema | renaming or narrowing = breaking change |
| `Vivuko.toml` | published JSON Schema (IDE completion) + `edition` | `vivuko upgrade` migrates old config |
| framework-owned tables (sessions, jobs, cache, approvals, audit, idempotency) | framework migrations | expand/contract, `G5-MIGRATION-COMPAT` ([§24.5](#245-every-persisted-format-is-versioned-n1-is-always-readable)) |
| G/S codes | registry in `vivuko-diag` | deprecated, never deleted |
| jobs worker wire (`vivuko.jobs/1`) | header `X-Vivuko-Jobs: 1` + `schemas/jobs.v1.json` | server accepts N−1; `vivuko-py` N speaks wire N and N−1 |
| generated Python contracts + client | same schemars schemas as RPC / MCP | regenerated on build; renaming or narrowing a field = breaking, as for RPC |
| extension contract | `api = "vivuko.ext/1"` in `vivuko-ext.toml` | N−1 readable; its hooks are reserved in the v1 specs ([§33.1](17-extensions-motion-3d.md#331-hooks-reserved-in-the-v1-specs)) |

All schemas live in `schemas/` and are published. Fixture tests: the current reader loads every previous version's fixtures.

### Compatibility suite + ecosystem run
- `tests/compat/v0.N/`: example apps frozen at each released minor. A new release must build them and pass their tests after `vivuko upgrade`, **with zero manual edits**.
- `ecosystem.toml`: opt-in public repos that use `vivuko` (crater-style). Nightly builds and tests them against `main`; a regression blocks the release or needs a codemod.

### Release engineering
- **Before 1.0:** a release at the end of each milestone (every 6–10 weeks with 1 dev, 4–8 with 2). **After 1.0:** a fixed 6-week train, aligned with Rust stable releases. `next` pre-release channel published nightly.
- From v0.5 (once the dogfood app exists): RCs soak ≥ 1 week in it before final.
- `cargo xtask release` refuses to publish unless its gates pass, including the freshness gate ([§24.7](#247-freshness-gate-on-every-release-10-above-all)). Gates phase in:
  - from v0.1: semver-checks, public API diff reviewed, changelog (from `committed` commits), skills version bumped ([§16](07-agent-layer.md#16-agent-knowledge-pack-skills-that-agents-understand-without-sweat))
  - from v0.1: bug corpus green (`G9-CLASS-UNTESTED`, [§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)), no open `docs/bugs/` entry that is a security or data-loss bug, and no silent bug in a mapped class ([§18.6](07-agent-layer.md#186-friction-is-measured))
  - from v0.1, per battery: the integration bar ([§7](03-api-and-batteries.md#7-batteries-included-one-crate)); a battery below it ships as `preview`, off by default
  - from v0.3: codemods tested, docs versioned
  - from v0.5: compat suite; the ecosystem run joins when it ships (1.1 with 1 dev, v0.5 with 2)
- After 1.0: every edition stays supported through 1.x ([§24.3](#243-editions-instead-of-a-20)). If a 2.0 is ever needed, the 1.x LTS branch gets security + critical fixes for ≥ 18 months after it. Yanked only for security or data loss.

### Runtime stability tests
| Test | Pass condition | When |
|---|---|---|
| **Soak** (`oha`, 6 h steady load on the `saas` example) | RSS, file descriptors, DB connections plateau; p99 stable | weekly |
| **Chaos** (`vivuko::test::chaos`: DB latency/errors, Redis down, SMTP timeout, LLM 429) | app degrades gracefully: errors rendered, retries within budget, no cascade | nightly |
| **Graceful shutdown** | in-flight requests finish within the 25 s drain budget; tracked tasks cancelled; jobs re-queued; no lost writes ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)) | PR |
| **Multi-instance** (T24: 3 instances, kills + restarts mid-suite) | no lost sessions, no doubled effects, no stale reads after a write, each cron slot runs once | PR from v0.2 |
| **Backpressure** | default body limits, concurrency limits, timeouts all enforced | PR |
| **Upgrade under load** | rolling deploy N → N+1 with old tabs open: zero failed actions (version skew path) | per release |

### Dependency admission policy (`docs/development/dependencies.md`, enforced by G7)
A new dependency needs all of these, recorded with a one-line rationale:
1. a release in the last 12 months, or vetted as "done/stable"
2. a license on the `.config/deny.toml` allowlist
3. a `cargo vet` audit or a trusted-publisher import (`cargo vet init` exempts the existing tree; audits are imported from public sets such as Mozilla, Google and Bytecode Alliance; the rule covers new deps and version bumps). An exemption after v0.0 is the owner's decision, for one crate at one version, and the list only gets shorter: the web crates got theirs on 2026-12-23 ([`dependencies.md`](../development/dependencies.md))
4. an `unsafe` + native-code review (Q27): a `cargo vet` `unsafe-reviewed` audit if it runs `unsafe` code in the request path, an entry in the `cargo-deny` `[bans.build]` allowlist if it runs a build script, and its `cargo geiger` count added to `supply-chain/unsafe.json`. An exemption under rule 3 stands in for the `unsafe-reviewed` audit of exactly that crate and version, so the exempted web crates run `unsafe` code that nobody here has read
5. its MSRV ≤ ours; no second major of a **direct** dependency. Transitive duplicates go on a budgeted `cargo deny` skip list (budget ≤ 5; the full tree needs 5: `syn`, `tower-http`, `toml`, `thiserror`, `rand`, so the next one needs an upstream fix or a swap first; on the list today: 1, `windows-link` 0.2 + 0.101 through `windows-sys` and `tokio`, which is not one of those five, so one of the six has to go before the rest of the tree comes in; [§6](01-toolchain-and-dependencies.md#6-dependencies-workspacedependencies))
6. not reachable through the public API unless it's on the [§1](00-overview.md#1-vision--core-pillars) allowlist

Python dependencies follow the same rules, checked by `uv audit` and the 7-day `exclude-newer` cooldown ([§2.2](01-toolchain-and-dependencies.md#22-python-policy-uv-as-the-single-entry-point-only-when-python-is-used)); `vivuko-py` keeps exactly one runtime dependency (`pydantic` 2). `polars` (Rust) fails rule 5: it pulls `object_store` 0.13 next to our 0.14.

`tower_governor` and `tower-sessions-redis-store` (via `fred`) fail rule 1; `server_fn` / `utoipa` / `specta` fail rule 6. `mime_guess` (last release 2024-06) is admitted as "done/stable" with a recorded vet.

### Platform + browser tiers
| Tier | Targets | CI |
|---|---|---|
| T1 | Linux x86_64 + aarch64, macOS aarch64 | full |
| T2 | Windows x86_64 | build + unit (T1) + CLI (T9) |
| Browsers | Chrome/Edge, Firefox, Safari: last 2 versions | Chrome per PR, others nightly |

### Security process
`.github/SECURITY.md` · GitHub private advisories · RustSec advisory for every fix · 90-day embargo · patched releases for current + LTS.

---

## 23. Evolution Without Friction: Rules Must Not Freeze Progress

> Guards protect **quality**, not the **status quo**. Every rule, pin, decision and skill has an owner, a reason and a review trigger. Upgrades are automated, shadow-tested and cheap. Old code never blocks new rules, and new tools never need a rewrite.

### 1. Rule lifecycle
```
 proposed ──► shadow (warn-only, ≥ 2 weeks, metrics) ──► enforced ──► review every 6 months
                                                                         │
                                                       ┌─────────────────┼─────────────────┐
                                                       ▼                 ▼                 ▼
                                                     keep              refine            retire
```
Every rule is data, in `.vivuko/guard/rules.toml`:
```toml
[[rule]]
id         = "G3-SWALLOWED-ERROR"
state      = "enforced"            # proposed | shadow | enforced | retired
owner      = "@lead"
since      = "0.1.0"
review_by  = "2027-06-01"
rationale  = "agents discard Results, hiding failures"
fp_budget  = 0.05                  # max false-positive rate (shadow reports + allows)
evidence   = "evals/reports/2026-12-g3-swallowed.md"
```
- **Promote** shadow → enforced only with FP rate < budget **and** ≥ 1 real catch (evals or PRs).
- **Retire candidates:** 0 hits in 6 months, or an allow rate > 20% (the rule is wrong; refine it).
- `vivuko guard stats`: hits, fixes, allows and FP reports per rule (local + CI aggregate; user telemetry only if opted in).
- **Rule budget:** ≤ 70 enforced custom rules in G3–G8 (G1 hygiene and G9 guard-integrity codes aren't counted; today 69). Each extension pack has its own budget of ≤ 15 ([§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking)). Adding one over budget means merging or retiring another.
- **Fight cost:** `vivuko guard stats` also reports agent turns spent per rule (evals + session reports). High fight cost with no real catch → back to shadow or refined ([§18.6](07-agent-layer.md#186-friction-is-measured)).

### 2. Ratchet everything: quality only moves one way
- `.vivuko/guard/baseline.json` fingerprints existing violations (rule + file + normalized snippet hash). New and changed code must be clean; the baseline can only shrink.
- On a toolchain / clippy / tool bump, new findings go into the baseline **in the bump PR** (one human approval). Upgrades never stall on legacy code.
- Baseline growth outside an upgrade PR → `G9-LOOSEN`. Shrinking it is always allowed, so fixing old code never needs permission.
- `vivuko guard burn-down`: per-rule trend. "Reduce the baseline by 20 findings" is a good standing agent task.
- **Every quality number has a ratchet**, not just findings. `.vivuko/guard/ratchet.toml` stores each metric's direction and best value so far:
```toml
[metric.guard_findings]
direction = "down"
best = 412

[metric.expect_attributes]
direction = "down"
best = 3

[metric.mutation_score.vivuko-router]
direction = "up"
best = 0.91
floor = 0.88

[metric.branch_coverage.vivuko-router]
direction = "up"
best = 0.87

[metric.unsafe_in_deps]
direction = "down"
best = 18240

[metric.compile_incremental_ms]
direction = "down"
best = 2410
tolerance = 0.05
```
- Tracked metrics: guard findings, `#[expect]` + exception count, branch coverage and mutation score per crate, unsafe in dependencies (Q27), duplicate dependencies, flaky tests, `G4-PANIC-PATH` findings, compile time, binary size, JS size, test-suite time, eval pass rate, fight rate, bugs that slipped past each layer ([§17](07-agent-layer.md#17-agent-workflow--skill-lifecycle)).
- `vivuko guard ratchet` fails when a metric is worse than its best (timing and size metrics get the stated `tolerance`). When a metric improves, a bot opens a tighten-only PR; loosening is `G9-LOOSEN`. One metric has a sanctioned way up: `unsafe_in_deps` may rise in a PR that admits or bumps a dependency with an `unsafe-reviewed` audit (Q27).
- **Mutation floors rise:** 0.85 is the lowest floor, not the target. Each crate's floor is its best result minus 0.03, never below 0.85; the tighten PR raises `floor` with `best`.
- **Lint promotion:** every `warn`-level lint keeps a counter that can only go down. At 0, a bot PR promotes it to `deny`.

### 3. Expiring exceptions
Every exception lives in `.vivuko/guard/exceptions.toml` with `until` + `issue` (format in [§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)), referenced from code by `#[expect(…, reason = "EXC-…")]` or `#[vivuko::exception("EXC-…")]`. After `until` it fails again (`G9-ALLOW-EXPIRED`). No permanent exceptions without an RFC.

### 4. Proposals, not edits: agents can move rules forward safely
- Agents can't edit guards (`G9-LOOSEN`), but they **can propose**:
  `vivuko guard propose G4-RAW-HREF --change "allow external https links" --evidence <trace>`
  → writes `docs/rfcs/guard/NNNN.md` + a shadow variant of the rule on a branch → evals run old vs new → a human decides.
- Same for skills: `vivuko skills propose <skill>` → patch + A/B eval report.
- Result: there's a fast, visible channel for progress, and loosening is never silent.

### 5. Lanes: experiments aren't blocked
| Profile | For | Blocking | Always blocking, every lane |
|---|---|---|---|
| `labs` | spikes, new tools/versions, prototypes on branches | warn-only | secrets, auth/CSRF, tool scopes, RustSec advisories, protected paths |
| `agent` | agent PRs to main | strict + smaller diffs | ↑ |
| `strict` | verified-human PRs to main | everything in `agent` + human-review rules | ↑ |

`labs` can never be the profile on `main` (`G9-PROFILE`).

### 6. Tool adapters: swap tools and versions without touching guards
`vivuko guard` calls every tool through an adapter (`run(files) → Vec<Diag>`). Tools are pinned as data:
```toml
# .vivuko/guard/tools.toml
[tools]
clippy        = { source = "toolchain" }
ast-grep      = { version = "0.51.3", adapter = "sg-json" }
typos         = { version = "1.53.0", adapter = "typos-json" }
cargo-deny    = { version = "0.22.3", adapter = "deny-json" }
similarity-rs = { version = "0.5.0",  adapter = "similarity", state = "shadow" }
tailwindcss   = { version = "4.3.5",  source = "github-release", sha256 = "<pinned>" }
uv            = { version = "0.13.14", source = "github-release", sha256 = "<pinned>" }
squawk        = { version = "2.75.0", source = "github-release", sha256 = "<pinned>", adapter = "squawk-json" }
onnxruntime   = { version = "1.31",   source = "github-release", sha256 = "<pinned>" }   # vivuko-ext-ml only

[toolchains]
ci-nightly    = "nightly-YYYY-MM-DD"   # pinned, bumped monthly (§2)
```
- `vivuko guard tools try ast-grep@0.52.0` runs old and new side by side on `main` + the last 50 PR diffs → report (new findings, lost findings, runtime) → auto-PR if nothing is lost and new findings stay within the FP budget.
- Replacing a whole tool: the new adapter runs in shadow next to the old one, then they're compared and switched.
- **G-codes stay stable while the tools behind them change**, so agent knowledge (skills, fix playbooks) survives tool swaps.

### 7. Upgrade automation
| What | Cadence | How |
|---|---|---|
| Rust stable | every release + 7-day cooldown | bot PR bumps `rust-toolchain.toml` + `rust-version`; full CI + compat suite. Auto-merge only if green **and** the baseline is unchanged; new lints → baseline update → one human approval |
| crates | weekly, Cargo dependency cooldowns | hosted Dependabot/Renovate (no local JS), grouped PRs; majors get their own PR + semver-checks + compat suite. Auto-merge only if `cargo vet` passes via imported audits / trusted publishers; otherwise a human audits |
| guard tools | weekly | `vivuko guard tools try` auto-PRs |
| Bun / TypeScript / biome | monthly | bot PR → `js` job (T11, T13) |
| uv / ruff / ty / pytest | monthly, after the 7-day cooldown | bot PR → `py` job (T21, T22); new ruff/ty findings → baseline in the bump PR |
| CPython | every October release | the `py` matrix moves to the three newest minors + the newest free-threaded build |
| MCP spec / `rmcp` | per release | protocol version negotiation; dev MCP + `/mcp` advertise supported versions; T10 runs on N and N−1 (from v0.3) |
| Agent Skills spec | per release | conformance fixtures in `vivuko skills lint`; per-agent install paths in `skills-targets.toml` (data, not code) |
| agents + models | weekly | eval matrix ([§16](07-agent-layer.md#16-agent-knowledge-pack-skills-that-agents-understand-without-sweat)) flags regressions and improvements |

- An upgrade PR that can't auto-merge gets a human review within 7 days.
- `vivuko doctor --staleness` shows how far behind each pin is; > 2 versions behind → a warning in `trust.json`.

### 8. Decisions with revisit triggers (ADRs don't become dogma)
| Decision | Revisit when |
|---|---|
| D8 own RPC | a framework-agnostic RPC crate passes admission + supports schemars + stable ids |
| D9 schemars only | OpenAPI/TS output needs something JSON Schema can't express |
| D10 no Rust→JS closures | a mature Rust→JS/Wasm component path makes it cheap |
| D12 rstml | it goes unmaintained or blocks a syn major; then vendor it (MIT) into `vivuko-macros` |
| D11c Tailwind | a Rust-native utility-CSS engine reaches Tailwind v4 parity, or the standalone binary stops shipping |
| D16 no WASI before 1.0 | tokio + axum run on wasip2/edge with full networking |
| `subsecond` experimental | spike S9 passes, then it stays stable across 3 toolchain releases with our build |
| Bun for JS tests | a Rust test runner with DOM + JS engine reaches parity |
| `tower-http` 0.6/0.7 duplicate | `reqwest` moves to tower-http 0.7 |
| axum 0.8 re-export | axum 0.9 / 1.0 released → dual support or a codemod, tied to an edition if it breaks the escape hatch |
| CDP + classic WebDriver for e2e | a Rust WebDriver BiDi client passes the `vivuko::test::ui` contract tests |
| `history` / positioning fallbacks | the feature reaches Baseline Widely available (automated by the fallback registry, [§24.2](#242-platform-first-with-fallbacks-that-expire)) |
| `genai`, `tw_merge`, `rmcp` | a release breaks the port contract tests, or the crate fails admission rule 1 |
| D23 no Polars in Rust | `polars` stops pulling a second `object_store` major |
| `ort` release candidate | `ort` 2.0 final ships → `vivuko-ext-ml` can promise stability |
| D21 PyO3 labs-only | a measured need a worker can't meet (latency budget, data size) |
| ty as the Python type checker | it breaks the adapter contract or falls behind the typing spec; mypy is the second adapter |

Every ADR in `docs/decisions/` carries `revisit_when` + `review_by`; `vivuko doctor` lists the due reviews.

---

## 24. Evergreen by Design: 1.0 Must Not Ship as Legacy

> Goal: on 1.0 day nothing in the stack is already behind, and staying current afterwards costs minutes per release, not a rewrite. Legacy comes from five places: **pinned externals, frozen formats, copied code, platform workarounds and big-bang majors.** Each one gets a mechanism below.

### 24.1 Ports and adapters for everything fast-moving
User code talks to `vivuko`-owned traits (ports). Each external crate or service is one adapter behind a port, and every adapter passes the port's **contract test suite**. Swapping an adapter = a new adapter passes the contract tests, runs in shadow, then replaces the old one. User code doesn't change. Ports and their contract suites (`vivuko::test::contract`) are public, so an app's own adapter is held to the same tests as ours ([§7](03-api-and-batteries.md#7-batteries-included-one-crate)).

| Port | Adapter today | Why it will change | Fallback / second adapter |
|---|---|---|---|
| HTTP server | axum 0.8 (foundation, re-exported) | axum is pre-1.0; 0.9 / 1.0 will come | the axum escape hatch is edition-bound ([§24.3](#243-editions-instead-of-a-20)); a codemod ships with each axum major |
| database | sqlx 0.9 | sqlx majors, new databases | contract tests on Postgres + SQLite |
| jobs · sessions · cache · storage · mail | apalis · tower-sessions · moka/redis · object_store · lettre | ecosystem churn | in-memory adapters used by `vivuko::test` double as the second implementation |
| LLM | genai 0.7 (pre-1.0) | fast churn | a thin raw-HTTP adapter for the main providers |
| agent protocol | MCP via rmcp | spec revisions; new protocols | `#[tool]` is ours; MCP is one adapter, and another protocol can be added without touching apps |
| skills format | Agent Skills spec | spec revisions | skills are generated from source; the generator is the adapter |
| utility CSS | Tailwind v4 standalone | Tailwind majors | tokens, `Variants` and class validation are ours; the validator knows every class in use, so a Tailwind major is a codemod |
| class merge | `tw_merge` 0.1 (young) | maintenance risk | own ~300-line implementation kept behind the same contract tests |
| browser automation | chromiumoxide (CDP), fantoccini (WebDriver) | WebDriver BiDi is the cross-browser direction | `vivuko::test::ui` is ours; a BiDi adapter slots in |
| JS build | rolldown · oxc | fast-moving | pinned via `tools.toml`, shadow-compared on upgrade ([§23](#23-evolution-without-friction-rules-must-not-freeze-progress)) |
| ML inference | `ort` 2.0.0-rc.15 (ONNX Runtime 1.31) | pre-1.0, fast-moving | `ort-candle` backend (pure Rust) behind the same `Ml` port and contract tests |
| Python bridge | `vivuko.jobs/1` + `vivuko-py` | Python packaging and tooling churn | the protocol is ours; every language's SDK is an adapter |
| Python tooling | uv · ruff · ty | fast-moving | tool pins in `uv.lock`, adapters in `vivuko guard`; mypy as a second type-checker adapter |
| client motion | the platform: CSS transitions, View Transitions, scroll-driven animations, WAAPI | new CSS features keep landing | `vivuko-ext-motion` island adapters (Motion, dotLottie, Rive) behind the same `motion.*` ops ([§34.1](17-extensions-motion-3d.md#341-motion-the-platform-first-vivuko-ext-motion)) |
| 3D renderer | three.js `WebGPURenderer` (in `vivuko-ext-3d`) | engines and WebGPU keep moving | a wgpu / Bevy Wasm adapter (labs); the scene types are ours ([§34.3](17-extensions-motion-3d.md#343-3d-typed-scenes-loaded-on-demand-vivuko-ext-3d)) |
| Wasm islands | `wasm-bindgen` 0.2 + Yew 0.23 / Leptos 0.8 adapters (in `vivuko-ext-wasm`) | pre-1.0 crates with breaking minors | the adapters are thin and pinned per `vivuko-ext-wasm` release; `kind = "wasm"` and the island rules are ours ([§33.6](17-extensions-motion-3d.md#336-island-kinds-beyond-ts-11)) |

### 24.2 Platform-first, with fallbacks that expire
The runtime targets **Baseline Newly available** at release time: modern APIs used natively, thin fallbacks only for the gap to "Widely available", and every fallback carries its own removal date.

| Feature | Status | Plan |
|---|---|---|
| Navigation API | Baseline Newly available since 2026-01-13; expected Widely available 2028-07-13 | SPA navigation is built on the `navigate` event; a small `history` fallback chunk until 2028-07 |
| CSS anchor positioning | Baseline Newly available since Firefox 147 (Jan 2026) | `use:popover` positions with CSS only; the ~1 KB JS fallback loads only where unsupported and is removed at Widely available |
| Popover API, `<dialog>`, View Transitions | shipped in all engines | used natively, no fallback |
| Declarative Partial Updates (`<?start>` / `<template for>`) | volatile, shipped in one engine (Chromium) | out-of-order streaming emits this markup natively; the runtime fills placeholders where the browser can't, removed at Widely available ([§10](04-frontend-and-rendering.md#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa)) |

- **Fallback registry** `.vivuko/fallbacks.toml`: each fallback lists its web-features id and `remove_when = "widely_available"`. A weekly job reads the web-features data and opens the removal PR when it's due, so **the runtime gets smaller over time** instead of collecting workarounds.
- New platform features enter through the same pipe (e.g. Speculation Rules for prefetch where supported), always as progressive enhancement.

### 24.3 Editions instead of a 2.0
- After 1.0, breaking changes ship as opt-in **editions**, like Rust's: `Vivuko.toml` → `edition = "2028"` (the first one is named for the year 1.0 ships). The framework supports every edition at once inside 1.x, so apps upgrade the crate without changing behavior, and move editions when they choose: `vivuko upgrade --edition 2029` runs the codemods.
- At most one edition a year. Each comes with codemods, a migration guide and updated skills.
- A 2.0 happens only if an edition can't express a change (e.g. a foundation-crate jump the escape hatch can't bridge). The 1.x LTS policy ([§22](#22-stability-engineering)) covers that case.
- Rust editions too: macros emit edition-independent code, and CI compiles the fixtures under the next Rust edition preview ahead of time.

### 24.4 Generated over copied
- **Regenerated on every build** (never committed, so never stale): `routes.rs`, `manifest.json`, OpenAPI, `sdk.ts`, Query hooks, `sw.js`, tokens CSS, the Tailwind theme, the generated blocks of skills.
- **Copied code** (`vivuko add` scaffolds, the UI starter set and registry components, skill copies) is the only code that can go stale, so all of it is tracked in **`vivuko.lock`** (generator, version and file hashes per copied file, UI components included). `vivuko upgrade` 3-way-merges every tracked file.
- Rule: if a scaffold could be a library call, it's a library call. Only UI, config and migrations that users are expected to edit get copied.

### 24.5 Every persisted format is versioned, N−1 is always readable
- The versioned contracts in [§22](#22-stability-engineering) (manifest, diag, trust, RPC wire, state, MCP tools, `Vivuko.toml`, codes).
- **Framework-owned data:** sessions, jobs, cache, approvals, audit log and idempotency records live in tables whose schema ships as framework migrations in `vivuko db migrate`. They follow expand/contract, and `G5-MIGRATION-COMPAT` applies to them too, so an upgrade never strands stored data.

### 24.6 A future lane in CI: see breakage months before it ships
Weekly `future.yml`, never blocking PRs; failures open `future-break` issues with the diag JSON:
- Rust beta + nightly, plus a next-edition preview compile of the fixtures
- foundation deps from their pre-releases / main branches: axum, tokio, hyper, tower-http, sqlx, syn, rmcp
- Tailwind next pre-release, TypeScript next, Bun canary
- MCP draft-spec conformance, Agent Skills spec main
- browser Beta / Dev / Technology Preview channels for the e2e suite
- CPython next pre-release (+ its free-threaded build) on the `py` job

### 24.7 Freshness gate on every release, 1.0 above all
`cargo xtask release` refuses to publish unless:
- `vivuko doctor --staleness` reports no pin behind a released major, unless an ADR records why
- no released major of a direct dependency has gone un-adopted for more than 90 days (or an ADR)
- latest Rust stable, current MCP spec (N and N−1), current Agent Skills spec, current Baseline target, latest CPython minor in the `py` matrix
- the evals ran on the newest model of each eval agent within the last 14 days
- the fallback sunset list was reviewed

Before 1.0 there's a **freshness sprint** in weeks 49–50, between rc.1 and rc.2.

### 24.8 Upgrade cost is a published number
Every release note includes:
- manual edits needed by the compat suite and the ecosystem run (target: 0)
- codemods applied, deprecations added and removed
- time for `vivuko upgrade` on the `saas` example, including the build (target: under 10 minutes)

Promise for 1.x: consecutive minors need **zero manual edits**; edition moves are ≥ 95% codemod-covered, and the rest is flagged with diag codes and skill guidance, so an agent can finish it. The `vivuko-upgrade` skill has its own eval tasks ("upgrade v1.N → v1.N+1") with a pass-rate gate.

### 24.9 Deletability
Every battery and feature has an owner, a usage signal (ecosystem run, eval usage, opt-in telemetry) and a review date. Unused → deprecated in the next edition → removed. Batteries sit behind features, so removing one never touches apps that don't use it.

### Legacy risks removed from this plan
| Was | Now |
|---|---|
| `testcontainers` pinned to 0.27 because `testcontainers-modules` lagged | `testcontainers` 0.28 with `GenericImage` for Postgres and Redis; no modules crate |
| SPA navigation on `history.pushState` | Navigation API, with a dated `history` fallback |
| JS positioning as the default for popovers | native anchor positioning, with a dated fallback |
| `ui.lock` only for UI | `vivuko.lock` for every copied file |
| "2.0 + LTS" as the evolution path | editions inside 1.x |
