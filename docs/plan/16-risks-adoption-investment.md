# Risks, Adoption, Investment

> Hard problems, community, adoption drivers, investment stages, honest risks.
> Sections: [§27](#27-hard-problems), [§29](#29-community--launch), [§30](#30-making-it-worth-it-adoption), [§31](#31-investment-plan-1-dev-default--2-devs-option). Part of the `vivuko` framework plan; index and § map in [README](README.md).

## 27. Hard Problems

| Problem | Mitigation |
|---|---|
| Client interactivity without a Rust→JS compiler gap | action grammar (small, typed, compiled) + TS islands; server-driven first in v0.2 |
| Compile times | light proc macros, dev dylib on Windows, route groups as crates ([ADR-0006](../decisions/0006-route-groups.md), proposed), `opt-level = 1` deps, HMR; budgets set from the measured baseline ([§2](01-toolchain-and-dependencies.md#2-toolchain)) |
| Cached pages vs per-user security | hash-based CSP, token-free CSRF, `/_nav` partial URLs, normalized ISR keys, `<Deferred>` holes ([§10](04-frontend-and-rendering.md#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa), [§11](04-frontend-and-rendering.md#11-rendering-security-details)) |
| Shipping legacy at 1.0 / costly upgrades | ports + contract tests, expiring fallbacks, editions, `vivuko.lock`, future lane, freshness gate, published upgrade cost ([§24](10-stability-and-evergreen.md#24-evergreen-by-design-10-must-not-ship-as-legacy)) |
| Retries doubling effects | idempotency keys on `/_fn` and the `idempotency_key` tool argument on `/mcp` (results in Postgres, so any instance replays them), `job_key` dedupe, transactional outbox ([§11](04-frontend-and-rendering.md#11-rendering-security-details), [§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile)) |
| rust-analyzer in big macros | small expansions, correct spans, expansion budget tracked |
| Version skew | deploy-id, stable fn ids, asset retention, soft reload |
| State XSS | escaped JSON + proptest + `G4-STATE-LEAK` |
| Context slicing accuracy | dep graph from macro metadata + `syn::visit` |
| MCP security / prompt injection | default-deny scopes, `Untrusted<T>` inputs, `confirm` for destructive tools (none before it ships), audit, rate limits, redaction, untrusted output marking |
| Semver under batteries | foundation-only re-exports, owned types, lockstep versions |
| Upstream churn | pinned deps, weekly bump PRs, wrappers absorb breaks |
| Scope creep | fixed date / variable scope; extensions after 1.0 |
| Agents fighting the framework: guard loops, drift, oversized diffs | paved-road invariant (T23), `vivuko fix` / `vivuko sync`, hooks sized to their latency, dispute after 2 attempts, diff budget on hand-written lines, fight rate gated per release ([§18](07-agent-layer.md#18-ship-first-loop-features-not-fights)) |
| Unknowns found mid-milestone | spikes with fallbacks decided in advance, specs frozen before use, `plan-check` before every milestone ([§25](11-build-kit.md#25-build-kit-zero-gaps-on-day-1)) |
| Python's gravity: ML, data, Django admin, far more Python devs than Rust devs | host Python instead of competing: ONNX in-process, Python workers over `vivuko.jobs/1`, generated Python clients, admin from `Resource`, Rosetta guides, strangler mode ([§14](06-python-and-data.md#14-python--data-interop)) |
| Bugs that tests never imagined: authorization holes, cross-tenant reads, lost updates, races | type states ([§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile)), the bug-class map + escape analysis ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code), [§17](07-agent-layer.md#17-agent-workflow--skill-lifecycle)), scenario catalog + invariants after every test ([§19](08-testing.md#19-testing-environments)), protocol models before protocol code (Q25) |
| Scaling past one instance | stateless instances: shared stores, tag versions, cron slots, stateless MCP, the T24 multi-instance lane ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)) |
| Type states that agents fight | spike S8 before the API freezes; security types stay mandatory, the rest fall back to generator defaults + guard checks ([§25.4](11-build-kit.md#254-spikes-unknowns-first-with-fallbacks-decided-in-advance)) |
| Heavy client tech (animation libraries, 3D engines, Wasm) bloating or breaking the core | extensions only, on one contract with its hooks reserved in the v1 specs; required fallbacks, per-route budgets and CSP, an agent pack per extension ([§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking)) |
| Solo capacity (bus factor 1) | agents do the volume under `--profile agent`; parallel worktrees from v0.1; daily `needs_human` queue; trimmed 1.0 scope + 1.1; ADRs, skills and docs double as onboarding for a second dev; a security contractor on call for critical reviews |

---

## 29. Community / Launch

- [ ] GitHub org + repo, Discussions, Discord
- [ ] mdBook site + `llms.txt`; examples `hello`, `blog-sqlx`, `agent-tools`, `saas`
- [ ] release post + demo for every milestone
- [ ] RFC template, good-first-issue labels, contributor ladder, monthly office hours

---

## 30. Making It Worth It: Adoption

| # | Driver | Target |
|---|---|---|
| 1 | 15-minute wow | `vivuko new --template saas` → login, DB, starter UI (5 components), agent tools running in < 15 min |
| 2 | One crate | `vivuko` in `[dependencies]` + `[dev-dependencies]` (test kit); no hand-added serde/tokio/axum/sqlx for normal apps |
| 3 | Works without JS, great with JS | progressive enhancement by default |
| 4 | Error messages | S/G code + span + fix + docs link for everything |
| 5 | Compile-time budgets | public and enforced ([§2](01-toolchain-and-dependencies.md#2-toolchain)) |
| 6 | Agent-first proof | demo: an agent ships a feature end-to-end, guards green, no human edits; then another agent calls its tool on `/mcp` |
| 7 | Trust | `trust.json`, guards, audit before 1.0, `.github/SECURITY.md` |
| 8 | Docs | tutorial, guides, reference, cookbook, tested examples |
| 9 | Stability | semver + editions, lockstep, `vivuko upgrade`, upgrade cost published per release ([§24.8](10-stability-and-evergreen.md#248-upgrade-cost-is-a-published-number)) |
| 10 | Proof in production | dogfood app + case study |
| 11 | Editor DX | `vivuko fmt`, syntax ext, rust-analyzer spans |
| 12 | TS ecosystem bridge | SDK + TanStack Query hooks + TS islands |
| 13 | Python bridge | Python workers, typed Python client, ONNX serving, admin from schema, strangler mode ([§14](06-python-and-data.md#14-python--data-interop)) |
| 14 | Ship, don't fight | `vivuko gen resource` → green guards with 0 edits; machine fixes; fight rate ≤ 15% ([§18](07-agent-layer.md#18-ship-first-loop-features-not-fights)) |
| 15 | Correct by construction | the bug classes in the [§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code) map fail to compile or fail a guard; the escape rate is published per release ([§17](07-agent-layer.md#17-agent-workflow--skill-lifecycle)) |
| 16 | Scales out of the box | any request on any instance, no sticky sessions, MCP included ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)) |
| 17 | Grows with the app | motion and 3D as extensions that agents can drive and verify, at zero cost for apps that don't use them ([§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking), [§34](17-extensions-motion-3d.md#34-motion--3d)) |

Positioning:
- vs **Leptos / Dioxus / Yew**: no hydration, no Wasm required, batteries, agent-first, guards. We took their best ideas: `@if` / `@for` templates, keyed lists and compile-time signal rules (Yew); streaming modes, typed forms and island children (Leptos); typed assets and, behind spike S9, hot-patching (Dioxus). Their components can run inside Wasm islands (`vivuko-ext-wasm`) from 1.1
- vs **Loco**: typed routing + resumable UI + agent layer + one crate
- vs **Topcoat**: TanStack-grade routing/data, MCP + guards, TS bridge, batteries
- vs **TanStack Start / Next**: Rust performance + safety, single binary, batteries, agents first, as builders and callers through MCP, tools and skills
- vs **Django / FastAPI**: typed + compiled, one binary, modern frontend built in, agent layer in core; Python kept for ML through workers and clients ([§14](06-python-and-data.md#14-python--data-interop))

---

## 31. Investment Plan (1 dev default · 2 devs option)

| Stage | 1 dev | 2 devs | Spend on | Gate to continue |
|---|---|---|---|---|
| **A: Proof** | wk 1–10 | wk 1–8 | dev(s), agent compute, designer (brand + site, first 3 weeks) | `blog-sqlx` + agent demo working (an agent adds a tool, an MCP client calls it); launch-post traction |
| **B: Core** | wk 11–28 | wk 9–22 | + part-time writer from v0.3 | ≥ 80% of v0.2 + v0.3 exit targets met; outside contributors merging PRs |
| **C: Production** | wk 29–44 | wk 23–30 | **book the audit** (wk 30 / wk 16), designer again (v0.5) | first production users outside the team; dogfood app live |
| **D: 1.0** | wk 45–52 | wk 31–34 | audit + fixes, launch, devrel | audit closed; 1.0 out |

| Bucket | 1 dev | 2 devs |
|---|---|---|
| Engineering (senior devs) | 50–60% | 60–70% |
| **Agent compute** (2–4 coding agents daily + weekly evals on 2–3 agents) | 8–12% | 6–10% |
| Security audit (get quotes early; firms book weeks ahead) | 8–12% | 6–10% |
| Docs + design | 10–15% | 8–12% |
| Infra (CI on T1/T2 tiers + e2e, fixed bench machine, hosting, domain) | ~5% | ~5% |
| Community + devrel | ~5% | ~5% |

Sustainability: MIT/Apache with every feature open · Sponsors / Open Collective · paid support + consulting · hosted agent gateway (managed deploy + MCP auth/audit/observability).

Honest risks:
- 52 weeks assumes **one senior dev full-time** who's comfortable with both Rust macros/compilers and TS. Part-time stretches every date.
- Bus factor 1: keep ADRs, skills and `AGENTS.md` current (they onboard a human as well as an agent), and keep a security contractor on call.
- Agents multiply output but not review capacity. If the daily `needs_human` queue grows past ~30 minutes, cut scope, don't skip review.
- Adoption takes longer than building. Judge traction at ~12 months after 1.0, not at launch.
- If the action grammar slips, v0.2's server-driven model is still a complete, shippable product.
