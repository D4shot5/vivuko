# Build Kit + First Steps

> Ready / done, guards before `vivuko` exists, framework agent kit, spikes, spec freezes, parallel lanes, day-1 checklist, this week's steps.
> Sections: [§25](#25-build-kit-zero-gaps-on-day-1), [§32](#32-immediate-next-steps-this-week). Part of the `vivuko` framework plan; index and § map in [README](README.md).

## 25. Build Kit: Zero Gaps on Day 1

> Everything the dev and the coding agents need to start building on day 1: what a ready task looks like, how guards run before `vivuko` exists, which unknowns get spiked first, which specs freeze before the code that uses them, and who works on what in parallel. A milestone doesn't start until its readiness check passes.

### 25.1 Ready and done (every framework task)
**Ready:** a task file `tasks/<milestone>/<id>.toml` in the `vivuko.task/1` format ([`schemas/task.v1.json`](../../schemas/task.v1.json)), where the milestone folder is `vN.N`:
- what: `id` (the file name), `title`, `goal`, `kind` (`build` or `spike`), `api` (the public API sketch or the command line)
- when: `week` (the week the task starts), `lane` (`dev` or `agents`), `days` (at most 2; a bigger task is split before it starts), `depends_on`
- where: `crates` and `paths` it changes, at least one of them
- links: `codes` it adds, `plan` sections, `adrs`, the specs it `reads` and `freezes` ([§25.5](#255-specs-freeze-before-the-code-that-uses-them))
- `agent_surface`: how an agent reaches the result (`mcp: ` or `cli: `, with the `skill` that teaches it), or `none: ` and why there is nothing to reach (D33)
- a spike also has `spike` (its number in [§25.4](#254-spikes-unknowns-first-with-fallbacks-decided-in-advance)), `pass` and `fallback`, may leave `api` out and has no accept file

A build task also has acceptance tests, written first and approved by the dev, in `tasks/<milestone>/accept/<id>.rs`. The file is one `#[cfg(test)] mod tests`, because Clippy rejects tests and `unwrap` outside one. Each test name is a sentence, so the dev can approve the list that `cargo xtask plan-check --tests` prints. The file isn't compiled at first, because the API it calls doesn't exist yet. The task's first commit adds it to its crate as a `#[path]` module of the one test target `tests/accept.rs`, and it fails; the task is done when it passes unchanged. There is one target per crate and not one per task, because `unused_crate_dependencies` fires in every target that leaves a dev-dependency unused. A change to an accept file needs the owner: CODEOWNERS locks `tasks/**/accept/` until `G9-ACCEPTANCE-EDIT` ships in v0.3.

**Done:**
- acceptance tests green; guards green (`cargo xtask guard` before the switch-over, `vivuko guard` after)
- every new code has a registry entry, an example and a triggering test ([§15](07-agent-layer.md#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes))
- an agent can use it without reading the framework's source: reachable through MCP or a `--json` command, taught by a skill, and its failures have codes with a fix (the agent surface rule, [§1](00-overview.md#1-vision--core-pillars))
- docs example compiles; the matching skill is updated (generated blocks via `vivuko sync`)
- changelog fragment; schema version bumped if a format changed ([§22](10-stability-and-evergreen.md#22-stability-engineering))
- a task that adds a protocol (lease, retry, approval, cache freshness) lands its Q25 model and T26 tests first; a bug-fix task carries its `docs/bugs/BUG-NNNN.toml` ([§17](07-agent-layer.md#17-agent-workflow--skill-lifecycle))

### 25.2 Guards before `vivuko` exists
| Weeks (1 dev) | Guard runner | Switch-over |
|---|---|---|
| 1–2 (v0.0) | `cargo xtask guard --fast\|--full`: rustfmt, clippy, typos, ast-grep (`G3-COMMENT`, `G3-COMMENT-TS`, `G3-WORKAROUND`, `G1-CONFIG-COMMENT`), cargo-deny / vet / shear; same rule files, same `vivuko.diag/1` JSON | — |
| 3–10 (v0.1) | `vivuko guard --fast` self-hosts; the xtask command becomes a thin alias; from week 9 CI also runs `vivuko guard policy` for `G5-SCOPE-UNKNOWN` and `G9-LOOSEN` on `Vivuko.toml#guard` | once `vivuko-guard` passes its own suite |
| 11+ (v0.2) | `vivuko guard --full` on every framework PR (G5–G9) | — |

Pre-commit and agent hooks point at `cargo xtask guard --fast` in v0.0, then at `vivuko guard`.

### 25.3 Agent kit for the framework repo
Separate from the user-facing skills ([§16](07-agent-layer.md#16-agent-knowledge-pack-skills-that-agents-understand-without-sweat)): never shipped, not counted in the 25-skill cap.
- **`AGENTS.md` (framework):** crate map + layer rule ([§4.1](02-architecture.md#41-layer-stack-who-may-call-whom)), where each crate's tests live, fast loops (`cargo xtask guard --fast`, `cargo nextest run -p <crate>`), protected paths, the fix protocol, zero comments.
- **Dev skills** in `.agents/skills/`, linked into `.claude/skills/` for Claude Code:

| Skill | Steps it encodes |
|---|---|
| `fw-dispatch` | direct or delegate → lanes → brief checked against the tree → model and effort → review every diff → cold review for risky work → final checks |
| `fw-before-report` | a writer's self-check: diff against the brief, the lane's checks with real exit codes, workarounds first, bail word |
| `fw-fix-bug` | reproduce → failing test first → cause → sweep the class → fix → `cargo xtask bug new` when the bug reached `main` → a check at the layer that missed it → `Fixes-Bug:` trailer |
| `fw-docs` | one home per fact → plain style, § numbers kept → README kept true → typos and link check |
| `fw-spike` | one question → the number that decides → fallback chosen in advance → prototype in `docs/spikes/` → ADR → plan and README corrected |
| `fw-ship-pr` | branch → `cargo xtask guard --full` → on the owner's word: Conventional Commit → PR → required checks green → squash merge with `--match-head-commit` |
| `fw-add-diag-code` | registry TOML → bad → good example → trybuild / integration test → message snapshot |
| `fw-add-guard-rule` | ast-grep rule or `vivuko check` rule → pass + fail fixtures → `rules.toml` entry in `shadow` |
| `fw-add-battery` | port trait → 2 adapters → contract tests → `vivuko::test` fake → skill → docs |
| `fw-add-protocol` | `stateright` model → bounded check in PR → `proptest-state-machine` test against the code (T26) → code → T24 multi-instance test |
| `fw-add-extension` | `vivuko ext new` → `vivuko-ext.toml` → agent pack (skills, codes, guard pack in shadow, MCP eyes, evals) → `vivuko ext check` (T28) |
| `fw-macro-syntax` | trybuild pass + fail → hygiene fixture → `vivuko expand` snapshot → span test |
| `fw-add-cli-command` | clap → JSON help → `vivuko skills lint` update → T9 test |
| `fw-add-wire-format` | `schemas/*.v1.json` → N−1 reader → fixtures ([§24.5](10-stability-and-evergreen.md#245-every-persisted-format-is-versioned-n1-is-always-readable)) |
| `fw-caveman`, `fw-caveman-commit`, `fw-caveman-review` | on request only: terse chat replies, commit messages and review comments; files stay in normal prose |

- **Subagents** in `.claude/agents/`: `lane-writer` (changes the files its brief names, no git), `verifier` (cold review of risky changes), `scout` (read-only lookups).
- **Workflow docs** in [`docs/workflow/`](../workflow/README.md): roles, the protocol, lanes and the risk card, testing, guards, docs. The docs hold the rules and the why; the skills hold the steps and link back.

### 25.4 Spikes: unknowns first, with fallbacks decided in advance
Time-boxed to ≤ 2 days each. The dev runs them while agents do the scaffolding. Each result is an ADR. Prototypes live in [`docs/spikes/`](../spikes/README.md), outside the workspace, until the real code takes over their tests.

| # | Unknown | Spike | Pass | If it fails |
|---|---|---|---|---|
| S1 | dev dylib split for < 3 s rebuilds | dylib split on a 50-route fixture, bench machine | route edit < 3 s | budget < 6 s; markup HMR carries the loop. Provisional result: passed in part, to be repeated on the bench machine ([ADR-0001](../decisions/0001-dev-rebuilds.md)) |
| S2 | `view!` on rstml 0.13 + syn 3 with good spans | 30 fixture templates (incl. `@if` / `@for` / `@match` from `rstml-control-flow`) and one 2,000-node template that must compile without `#![recursion_limit]`; rust-analyzer hover and completion inside `view!` | spans land on user code | vendor rstml (MIT) into `vivuko-macros` and fix spans there. Result: passed without vendoring, with our own control flow ([ADR-0002](../decisions/0002-view-parser.md)) |
| S3 | runtime-js ≤ 2 KB | form interception + fragment swap + nav → rolldown, min + gz | ≤ 2048 B gz | 3 KB budget, nav in a lazy chunk. Result: passed, 1,737 B for v0.2 with form sending on demand ([ADR-0003](../decisions/0003-browser-runtime.md)) |
| S4 | per-route codegen + incremental compile | build.rs codegen over 200 routes; touch one route; route groups as crates above a shared app crate ([ADR-0001](../decisions/0001-dev-rebuilds.md)) | within the S1 budget; type changes < 3 s with groups as crates | one generated module per route group. Result: passed on Linux (text 1.05 s, type change 1.81 s), missed on Windows (3.33 s, 4.38 s); the fallback is slower still, so route groups become crates, with their own limits on Windows ([ADR-0006](../decisions/0006-route-groups.md)) |
| S5 | rustc diagnostic remap | cargo `--message-format=json` → map expanded-code spans to user lines | 10 fixture errors remapped | keep rustc's message, append the S-code note. Result: passed, 10 of 10 with macro spans on the user's tokens, a source map for the generated router and a small remapper; rustc alone places 6 ([ADR-0005](../decisions/0005-rustc-remap.md), proposed) |
| S6 | per-test Postgres + `vivuko db branch` | template-DB clone per test on Postgres 18 | < 150 ms per test DB | schema-per-test |
| S7 | action IR → JS with oxc | 10 grammar fixtures → JS → run in happy-dom | output matches fixtures | grammar trimmed to what passes; the rest goes through islands |
| S8 | type states that agents use without fighting ([§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile)) | `Can<P>`, typed ids and `#[repo(versioned)]` prototyped on plain axum + sqlx; 6 eval tasks × 2 agents, with and without the types, run as a script in the agent worktrees (the eval harness arrives in week 10) | pass rate not lower, fight rate ≤ 15%, fewer silent bugs with the types than without ([§18.6](07-agent-layer.md#186-friction-is-measured)) | security types (`Can`, `TenantDb`, `Secret`, `TrustedHtml`) stay mandatory; the rest become generator defaults plus guard checks |
| S9 | Rust hot-patching with Subsecond at our integration points | `subsecond::call` around route dispatch, loaders, server fns and component render on the 50-route fixture; 500 patch cycles | no crash; a patch applies in < 1 s on the bench machine; DB pools, caches and dev MCP state survive | the S1 setup stays the inner loop and `subsecond` stays experimental |

Schedule: S1–S3 in v0.0, S4–S6 in the first week of v0.1, S8 in weeks 4–5 (agents build the prototype, the dev writes the ADR), S7 in the last two weeks of v0.2 (before v0.3 needs it), S9 in v0.3 week 24 (nothing waits for it).

### 25.5 Specs freeze before the code that uses them
| Spec | File | Frozen by |
|---|---|---|
| `vivuko.diag/1`, `vivuko.trust/1` | `schemas/diag.v1.json`, `schemas/trust.v1.json` | v0.0 |
| `rules.toml`, `exceptions.toml`, `vivuko.lock` | `schemas/*.v1.json` | v0.0 |
| `tools.toml` | `schemas/tools.v1.json` | v0.2 week 11, once it can describe a checksummed download (`vivuko tools fetch`: squawk, Tailwind, uv) |
| `docs/bugs/*.toml`, `supply-chain/unsafe.json` | `schemas/bug.v1.json`, `schemas/unsafe.v1.json` | v0.0 |
| `.vivuko/fallbacks.toml` | `schemas/fallbacks.v1.json` (draft in v0.0) | v0.2 week 13, with the first fallback in runtime-js |
| `.vivuko/guard/ratchet.toml` | `schemas/ratchet.v1.json` (draft in v0.0) | v0.2 week 17, before it is enforced; the week-8 baseline uses the draft |
| `vivuko.manifest/1` | `schemas/manifest.v1.json` (draft in v0.0) | week 4 |
| `tasks/**/*.toml` | `schemas/task.v1.json` (draft in v0.0) | v0.1 week 10, with the v0.2 task files |
| `Vivuko.toml` v1 | `schemas/vivuko-toml.v1.json` + `Vivuko.toml.example` | week 4 |
| RPC wire (`X-Vivuko-Rpc: 1`) + resumable state (`vivuko/state;v=1`) | `schemas/rpc.v1.json`, `schemas/state.v1.json` | week 6 |
| SPA nav (`text/vnd.vivuko.nav`) | `docs/spec/nav.md` + fixtures | v0.2 week 12 |
| `scenarios.toml` | `schemas/scenarios.v1.json` | v0.2 week 14 (with `vivuko gen resource`) |
| action IR | `schemas/action-ir.v1.json` (from S7) | v0.3 week 19 |
| decision tables (`specs/*.toml`) | `schemas/spec.v1.json` | v0.3 week 19 |
| `vivuko.ext/1` (draft: the hooks in [§33.1](17-extensions-motion-3d.md#331-hooks-reserved-in-the-v1-specs)) | `schemas/ext.v1.json` | v0.3 week 19 (draft); stable in 1.1 with `vivuko-ext-motion` |
| `vivuko.jobs/1` | `schemas/jobs.v1.json` | v0.4 week 29 |

`schemas/frozen.sha256` lists every frozen schema with its hash, and the `js` job fails when one changes.

A frozen spec changes only through an RFC and a version bump with an N−1 reader ([§24.5](10-stability-and-evergreen.md#245-every-persisted-format-is-versioned-n1-is-always-readable)).

### 25.6 Critical path + parallel agent lanes
The dev owns the critical path. Agents work lanes that depend on frozen specs where they can. A task that needs the critical path names it in `depends_on`, and `plan-check` keeps that order.

| Milestone | Critical path (dev) | Agent lanes (parallel worktrees) |
|---|---|---|
| v0.0 | spikes S1–S3, workspace + CI design | CI workflows, lint config (incl. `[bans.build]`, unsafe baseline), `docs/bugs/` format, `cargo xtask guard`, diag registry scaffold, schemas, task files for v0.1 |
| v0.1 | route scanner → manifest → generated Router → RPC → `#[tool]` + stateless `/mcp` → `view!` static → `#[repo]` + `Can<P>` (after S8) | type-state derives (`Id`, `Valid`, `Secret`, `TrustedHtml`, `Permission`); `Untrusted` for tool inputs; the four `G4` tool rules + `G5-SCOPE-UNKNOWN`; MCP tests (T10); idempotency model (Q25); invariants + T25 harness; Miri job; batteries `db` / `config` / `time` / `sync` / `security` behind ports; diag codes + `vivuko explain`; G3 / G4 rules + fixtures; skills v1; eval tasks; `blog-sqlx` + `agent-tools` |
| v0.2 | forms + actions + swaps → runtime-js v1 → SPA nav → `defer()` + streaming | `vivuko fmt`; `versioned`, `StateMachine`, outbox, `Money`, `Timestamp`, `TenantDb`; scenario catalog; session + skew models; T24 `Cluster`; squawk + T27; `ratchet.toml`; `session` / `cache` / `auth`; `vivuko gen resource` + T23; G5–G9 + `trust.json`; static components; Q-checks |
| v0.3 | signals + action grammar compiler → tool approvals (`confirm`) → spike S9 | extension hooks in the action IR + islands ([§33.1](17-extensions-motion-3d.md#331-hooks-reserved-in-the-v1-specs)); `Confirmed`, confirm model; Kani proofs; Q24 oracles; decision tables; behaviors; TS islands; diagnose rules; approval tests (T10); fuzz / loom / turmoil |
| v0.4 | SSG / ISR two-stage build → styling toolkit | jobs / cron / ISR / outbox models (week 28); recorded fixtures; traffic replay; browser profiles; `vivuko doctor --deploy`; storage / mail / jobs + `vivuko.jobs/1`; OpenAPI + `sdk.ts`; presets; chaos + soak |
| v0.5 | `vivuko upgrade` codemods + editions | starter set; PWA; docs + tutorial; compat suite; `py/` + Python client |
| v1.0 | audit fixes, API freeze | freshness sprint, release candidates, benchmarks, launch material |

### 25.7 Day-1 checklist
- **Name:** `vivuko`, locked 2026-12-14 after `ponto` failed its trademark knockout search of 2026-12-13 (Isabel NV's identical PONTO mark: Benelux 1387435 for software, SaaS and PaaS with no field limit; EU 018056023 and UK UK00918056023 limited to banking and finance). Trademark knockout search for `vivuko` done 2026-12-14 in USPTO, BOIP (with its EU and international rows) and the WIPO Global Brand Database: no identical or one-letter-off live mark in classes 9 or 42; the nearest is VIVAKO (Korea only, classes 9 and 35). Preliminary, not legal advice: counsel confirms it, adding direct UKIPO and EUIPO searches, before the reservations below.
- **GitHub:** org `vivuko` (free on 2026-12-14) + repo `vivuko/vivuko`; if the bare org name is taken by then, org `vivuko-rs` + repo `vivuko-rs/vivuko` instead, per D1 (create the org before the other reservations: it's the scarcest name); `main` protected with required checks (guard, test tiers, `js`; `py` from v0.5), merge queue, squash merges that keep trailers (`Fixes-Code:`, `Vivuko-Gen:`), CODEOWNERS on protected paths, signed commits for `strict`, private vulnerability reporting.
- **Registries:** crates.io `vivuko` + `vivuko-*` as placeholder 0.0.0 crates, each with `repository` set to the active repo (crates.io's usage policy may remove crates that only hold a name, with no development activity behind them); PyPI `vivuko-py` / `vivuko-django` (free on 2026-12-14): reserve both by v0.5 as projects in a PyPI organization, and request the organization now, since PyPI admins approve new ones with no fixed timeline ([E2](12-environments.md#e2--accounts-secrets-github-settings-week-1)); domain `vivuko.dev`.
- **Bots + services:** hosted Renovate or Dependabot, release-plz, CodSpeed, trusted publishing for crates.io and PyPI.
- **CI:** T1 / T2 runners (Linux x86_64 + aarch64, macOS, Windows), one fixed bench machine for budgets, Postgres 18 + Redis services, cache for pinned tools.
- **Agents:** seats for 3 agents in v0.1 (Claude Code, Codex CLI); API keys in a secrets vault, never in the repo; one worktree per agent; compute alerts at 80% of the monthly budget.
- **Security:** `.github/SECURITY.md`; audit quotes requested in week 1.

### 25.8 Readiness check before every milestone
`cargo xtask plan-check` reads `tasks/` and fails on two codes.

`G1-TASK-ENTRY` covers the task files and the accept files. `guard --fast` runs it too. It fails when:
- a task breaks the format ([§25.1](#251-ready-and-done-every-framework-task)) or is larger than 2 days
- a build task has no acceptance tests, an accept file has no build task, or `rustfmt` rejects the file
- an accept file isn't one `#[cfg(test)] mod tests`, a test isn't named as a sentence or asserts nothing, or the file holds `#[ignore]`, `todo!`, `unimplemented!` or `assert!(true)`
- a task depends on a missing task, on itself, on a cycle, on a later milestone or on a later week
- a task's week is outside the weeks that the heading of its milestone in [13](13-roadmap.md) gives
- a task reads a spec that isn't frozen yet and that no task it depends on freezes ([§25.5](#255-specs-freeze-before-the-code-that-uses-them))
- two tasks share an id, add the same code or freeze the same spec
- a task names a plan section or an ADR that doesn't exist

`G1-PLAN-READY` covers the start of the milestone. Only `plan-check` runs it, because tasks may be written before their ADRs are accepted. It fails when:
- there is no task
- an ADR that a task names isn't `accepted`: a spike the task builds on hasn't passed or recorded its fallback

After the findings it prints the planned days per week and lane. The table is information and never fails. `--json` prints only the `vivuko.diag/1` report; `--tests` checks nothing and prints every task with its test names as sentences.

The milestone starts only when `plan-check` is green. It checks the tasks against each other, not against the roadmap: that every line of the milestone in [13](13-roadmap.md), [14](14-week-by-week.md) and [15](15-release-matrix.md) has a task is part of the review of the task files, until v0.2 adds that link to the format.

---

## 32. Immediate Next Steps (this week)

1. D1 locked 2026-12-14: `vivuko` (it replaces `ponto`, which failed the trademark check). Next: counsel confirms the `vivuko` trademark knockout search, then reserve the GitHub org `vivuko`, `vivuko.dev` and crates.io `vivuko` + `vivuko-*`, and request a PyPI organization ([§25.7](#257-day-1-checklist)).
2. Decide 1 dev (default, 1.0 at week 52) or 2 devs (week 34). If 2, line up the second dev by week 2, ideally the client/compiler profile.
3. `rustup toolchain install 1.100.0`; scaffold the workspace + `[workspace.dependencies]` + CI guards (v0.0).
4. Route scanner → `manifest.json` first (codegen, dev MCP, context and guards all read it).
5. Set up the force multipliers early: 2 coding agents in separate worktrees, `cargo xtask guard --fast` + G3 rule pack (self-hosted as `vivuko guard` in v0.1), the first eval tasks.
6. dev MCP skeleton reading the manifest; `#[tool]` on `/mcp` as soon as RPC works; `view!` on rstml after it.
7. Get security-audit quotes now; book the slot by week 30 (1 dev) or week 16 (2 devs).
8. Run the day-1 checklist ([§25.7](#257-day-1-checklist)) and spikes S1–S3 ([§25.4](#254-spikes-unknowns-first-with-fallbacks-decided-in-advance)); write the v0.1 task files with acceptance tests until `cargo xtask plan-check` is green ([§25.8](#258-readiness-check-before-every-milestone)).
