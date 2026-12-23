# `vivuko` Framework Plan

> **The full-stack framework where agents come first: they build your app and call it, through MCP, tools and skills.**
> Rust 1.100.0 · edition 2024 · tokio · axum 0.8 · tower · hyper. 1.0 in 52 weeks with 1 senior dev + coding agents (34 weeks with 2 devs).
> Status: complete plan for review, 2026-12-13. Name locked: `vivuko` ([D1](00-overview.md#3-decisions), 2026-12-14; it replaces `ponto`, which failed the trademark check). These files replace the single `rust-framework-plan.md`.

---

## Start here, by role

| You are… | Read, in this order |
|---|---|
| working in the repo today | [docs/README](../README.md) → [workflow](../workflow/README.md) → [setup](../development/setup.md); the plan says what will be built, those docs say how the repo works now |
| **starting the build this week** | [11 Build Kit](11-build-kit.md) → [12 Environments](12-environments.md) → [14 Week by Week](14-week-by-week.md) (weeks 1–2) |
| an agent or dev picking up a task | the task file in `tasks/<milestone>/` → the reference file for its area (below) → [07 Agent Layer](07-agent-layer.md) [§18](07-agent-layer.md#18-ship-first-loop-features-not-fights) |
| planning or tracking progress | [15 Release Matrix](15-release-matrix.md) → [14 Week by Week](14-week-by-week.md) → [13 Roadmap](13-roadmap.md) |
| reviewing the design | [00 Overview](00-overview.md) → [02 Architecture](02-architecture.md) → the reference files |
| deciding on money and risk | [16 Risks, Adoption, Investment](16-risks-adoption-investment.md) → [13 Roadmap](13-roadmap.md) |

---

## Files

### What to build (reference, by type)
| File | Sections | Inside |
|---|---|---|
| [00-overview.md](00-overview.md) | [§1](00-overview.md#1-vision--core-pillars), [§3](00-overview.md#3-decisions) | pitch, the main goal, 10 pillars, the rules, decisions D1–D33 |
| [01-toolchain-and-dependencies.md](01-toolchain-and-dependencies.md) | [§2](01-toolchain-and-dependencies.md#2-toolchain), [§6](01-toolchain-and-dependencies.md#6-dependencies-workspacedependencies) | Rust toolchain, compile budgets, JS + Python policies, every pinned crate and tool |
| [02-architecture.md](02-architecture.md) | [§4](02-architecture.md#4-architecture--topology), [§5](02-architecture.md#5-workspace-layout) | layer stack, crates, production process, flows, dev loop, build pipeline, stateless instances, repo layout |
| [03-api-and-batteries.md](03-api-and-batteries.md) | [§7](03-api-and-batteries.md#7-batteries-included-one-crate), [§8](03-api-and-batteries.md#8-public-api-surface) | batteries with ship dates, extensions, generators, route file, action grammar, islands, CLI, type states |
| [04-frontend-and-rendering.md](04-frontend-and-rendering.md) | [§9](04-frontend-and-rendering.md#9-frontend-features-tanstack-start-parity-), [§10](04-frontend-and-rendering.md#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa), [§11](04-frontend-and-rendering.md#11-rendering-security-details) | TanStack-parity features, SSR / SPA nav / SSG / ISR / PWA, rendering security |
| [05-ui-and-components.md](05-ui-and-components.md) | [§12](05-ui-and-components.md#12-components--ui-library-shadcn-style), [§13](05-ui-and-components.md#13-agentic-ui-authoring) | component model, behaviors, styling, registry, agentic UI authoring |
| [06-python-and-data.md](06-python-and-data.md) | [§14](06-python-and-data.md#14-python--data-interop) | vectors, ONNX, exports, Python workers + clients, admin, onboarding |
| [07-agent-layer.md](07-agent-layer.md) | [§15](07-agent-layer.md#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes)–[§18](07-agent-layer.md#18-ship-first-loop-features-not-fights) | diagnostics, skills, agent workflow, escape analysis, decision tables, ship-first loop, app layout |
| [08-testing.md](08-testing.md) | [§19](08-testing.md#19-testing-environments) | T1–T28, scenarios + invariants + realistic data, test configs, topology, CI matrix |
| [09-guards-and-quality.md](09-guards-and-quality.md) | [§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code), [§21](09-guards-and-quality.md#21-quality-checks-q1q28-beyond-g0g9), [§28](09-guards-and-quality.md#28-quality-gates-every-pr) | G0–G9, bug-class map, zero-comment policy, Q1–Q28, per-PR gate commands |
| [10-stability-and-evergreen.md](10-stability-and-evergreen.md) | [§22](10-stability-and-evergreen.md#22-stability-engineering)–[§24](10-stability-and-evergreen.md#24-evergreen-by-design-10-must-not-ship-as-legacy) | stability, contracts, releases, rule lifecycle, ratchets, upgrades, evergreen design |
| [17-extensions-motion-3d.md](17-extensions-motion-3d.md) | [§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking), [§34](17-extensions-motion-3d.md#34-motion--3d) | extension contract `vivuko.ext/1`, reserved hooks, agent pack, island kinds beyond TS, motion, 3D |

### How and when to build
| File | Sections | Inside |
|---|---|---|
| [11-build-kit.md](11-build-kit.md) | [§25](11-build-kit.md#25-build-kit-zero-gaps-on-day-1), [§32](11-build-kit.md#32-immediate-next-steps-this-week) | ready / done, guards before `vivuko` exists, agent kit, spikes, spec freezes, lanes, day-1 checklist, this week |
| [12-environments.md](12-environments.md) | new | every environment, what goes in it, the week it's needed, env vars, don'ts |
| [13-roadmap.md](13-roadmap.md) | [§26](13-roadmap.md#26-roadmap-1-senior-dev-default-or-2) | team options, 1.0 scope, timelines, milestone checklists, 1.1, later |
| [14-week-by-week.md](14-week-by-week.md) | new | weeks 1–52: dev critical path, agent lanes, freezes, spikes, gates |
| [15-release-matrix.md](15-release-matrix.md) | new | every feature → the release it ships in (1 dev · 2 devs) |

### Why it's worth it
| File | Sections | Inside |
|---|---|---|
| [16-risks-adoption-investment.md](16-risks-adoption-investment.md) | [§27](16-risks-adoption-investment.md#27-hard-problems), [§29](16-risks-adoption-investment.md#29-community--launch)–[§31](16-risks-adoption-investment.md#31-investment-plan-1-dev-default--2-devs-option) | hard problems, community, adoption drivers, budget, honest risks |

---

## § map
Section numbers are permanent: every `§` reference in these files is a link, and numbers never change when files are reorganized.

| § | Title | File |
|---|---|---|
| 1 | Vision + Core Pillars | 00 |
| 2 | Toolchain | 01 |
| 3 | Decisions | 00 |
| 4 | Architecture + Topology | 02 |
| 5 | Workspace Layout | 02 |
| 6 | Dependencies | 01 |
| 7 | Batteries Included: One Crate | 03 |
| 8 | Public API Surface | 03 |
| 9 | Frontend Features | 04 |
| 10 | Rendering Modes | 04 |
| 11 | Rendering Security Details | 04 |
| 12 | Components + UI Library | 05 |
| 13 | Agentic UI Authoring | 05 |
| 14 | Python & Data Interop | 06 |
| 15 | Diagnostics for Agents | 07 |
| 16 | Agent Knowledge Pack: Skills | 07 |
| 17 | Agent Workflow + Skill Lifecycle | 07 |
| 18 | Ship-First Loop | 07 |
| 19 | Testing Environments | 08 |
| 20 | Guards | 09 |
| 21 | Quality Checks Q1–Q28 | 09 |
| 22 | Stability Engineering | 10 |
| 23 | Evolution Without Friction | 10 |
| 24 | Evergreen by Design | 10 |
| 25 | Build Kit | 11 |
| 26 | Roadmap | 13 |
| 27 | Hard Problems | 16 |
| 28 | Quality Gates (every PR) | 09 |
| 29 | Community / Launch | 16 |
| 30 | Adoption | 16 |
| 31 | Investment Plan | 16 |
| 32 | Immediate Next Steps | 11 |
| 33 | Extension Contract | 17 |
| 34 | Motion + 3D | 17 |

---

## Codes and terms
| Term | Meaning | Where |
|---|---|---|
| G0–G9 | guard layers that prove agent-built code is safe to merge | [§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code) |
| T1–T28 | test layers | [§19](08-testing.md#19-testing-environments) |
| Q1–Q28 | extra quality checks beyond the guards | [§21](09-guards-and-quality.md#21-quality-checks-q1q28-beyond-g0g9) |
| S / R / D / G / APP / EXT codes | diagnostic codes: static, runtime, dev tooling, guard, app-defined, extension | [§15](07-agent-layer.md#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes), [§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking) |
| `vivuko.diag/1` | the JSON every check and error emits | [§15](07-agent-layer.md#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes) |
| `labs` / `agent` / `strict` | guard profiles (lanes) | [§23](10-stability-and-evergreen.md#23-evolution-without-friction-rules-must-not-freeze-progress) |
| agent surface | a feature is done only when an agent can reach it through MCP or `--json`, a skill teaches it, and its failures have codes with a fix | [§1](00-overview.md#1-vision--core-pillars) |
| silent bug rate | eval runs with green guards but a failing hidden test ÷ runs with green guards | [§18](07-agent-layer.md#18-ship-first-loop-features-not-fights) |
| integration bar | what a battery must show before `vivuko new` turns it on: features, cost, agent results, swapping | [§7](03-api-and-batteries.md#7-batteries-included-one-crate) |
| `uncovered` | a bug-class map row that an app's own choices switched off; listed in `vivuko status` and `trust.json` | [§7](03-api-and-batteries.md#7-batteries-included-one-crate) |
| bug corpus | one buggy program and its corrected twin per bug class; proves the bug-class map | [§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code) |
| paved road | everything `vivuko` generates passes every guard as generated | [§18](07-agent-layer.md#18-ship-first-loop-features-not-fights) |
| fight rate | agent turns spent on guard + compile failures ÷ all turns | [§18](07-agent-layer.md#18-ship-first-loop-features-not-fights) |
| `needs_human` | the daily review queue: approvals, not failures | [§18](07-agent-layer.md#18-ship-first-loop-features-not-fights), [§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code) |
| S1–S9 | spikes with fallbacks decided in advance | [§25](11-build-kit.md#25-build-kit-zero-gaps-on-day-1) |
| type states | types that make a bug class a compile error: typed ids, `Valid<T>`, `Secret<T>`, `TrustedHtml`, `Can<P>`, `TenantDb`, … | [§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile) |
| `Can<P>` | permission token from `user.can::<P>(target)`; mutating repo fns require one | [§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile) |
| stateless instance | any request on any instance; durable state only in shared stores | [§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance) |
| bug-class map | each bug class → the cheapest layer that kills it | [§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code) |
| scenario catalog | `scenarios.toml`: real-world scenarios each resource and battery must pass | [§19](08-testing.md#19-testing-environments) |
| protocol model | a `stateright` model checked before the protocol code is written | [§21](09-guards-and-quality.md#21-quality-checks-q1q28-beyond-g0g9) (Q25) |
| escape analysis | `bugs/*.toml`: every bug that reached main adds a check at the layer that missed it | [§17](07-agent-layer.md#17-agent-workflow--skill-lifecycle) |
| `ratchet.toml` | best-so-far quality metrics that may only improve | [§23](10-stability-and-evergreen.md#23-evolution-without-friction-rules-must-not-freeze-progress) |
| `vivuko.ext/1` | the extension contract: what an extension declares and registers | [§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking) |
| agent pack | skills, codes, guard pack, MCP eyes, generators and evals: what every extension ships | [§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking) |
| island fallback | the static HTML or poster an island shows without JS; required | [§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking) |
| island kinds | `ts` (1.0); `web-component` and `web-worker` (core, 1.1); `wasm` (`vivuko-ext-wasm`, 1.1) | [§33.6](17-extensions-motion-3d.md#336-island-kinds-beyond-ts-11) |
| streaming modes | per-route `ssr = "in-order" \| "async"` from v0.2, `"out-of-order"` from v0.4 | [§10](04-frontend-and-rendering.md#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa) |
| typed assets | the `assets::` module generated from `assets/`; a missing file is a compile error | [§7](03-api-and-batteries.md#7-batteries-included-one-crate) |
| `plan-check` | `cargo xtask plan-check`: checks the task files before a milestone starts | [§25](11-build-kit.md#25-build-kit-zero-gaps-on-day-1) |

---

## Keeping these files right
- **One source:** edit these files; the old single plan is retired.
- **New sections** take the next free number (now `§35`) and go in the file for their topic; existing numbers never change.
- **New files** that derive from numbered sections (12, 14, 15) have no § number and name their sources at the top; a new reference topic gets its own file with the next § numbers (17: [§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking), [§34](17-extensions-motion-3d.md#34-motion--3d)).
- When a milestone item moves, update three places in the same commit: [13 Roadmap](13-roadmap.md), [14 Week by Week](14-week-by-week.md), [15 Release Matrix](15-release-matrix.md).
