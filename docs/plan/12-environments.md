# Environments: What to Set Up, and When

> Every environment the build needs: the dev workstation, agent worktrees, local services, JS / Python / browser setups, CI, the bench machine, release and deploy targets. Each one lists the week it's first needed, so nothing is set up too early or found missing mid-milestone.
> New file (no § number). Sources: [§2](01-toolchain-and-dependencies.md#2-toolchain), [§6](01-toolchain-and-dependencies.md#6-dependencies-workspacedependencies), [§19](08-testing.md#19-testing-environments), [§22](10-stability-and-evergreen.md#22-stability-engineering), [§25.7](11-build-kit.md#257-day-1-checklist). Index in [README](README.md).

---

## When each environment is needed (1 dev)

| # | Environment | First needed | Milestone | Why then |
|---|---|---|---|---|
| E1 | Dev workstation | week 1 | v0.0 | spikes S1–S3, workspace scaffold |
| E2 | Accounts, secrets, GitHub settings | week 1 | v0.0 | day-1 checklist ([§25.7](11-build-kit.md#257-day-1-checklist)) |
| E3 | Agent worktrees (3 agents in v0.1) | week 1 | v0.0 | agents scaffold while the dev spikes |
| E4 | Bench machine (fixed hardware) | week 1 | v0.0 | spike S1 measures rebuild time; budgets in v0.1 |
| E5 | CI, phase 1 (guard, test tiers, Windows, js, beta) | week 1 | v0.0 | "CI green on an empty workspace" is the v0.0 exit |
| E6 | Local services: Docker + Postgres 18 | week 2 | v0.0 | compose file in v0.0; `vivuko::db` in week 4; spike S6 in week 3 |
| E7 | JS env: Bun 1.4.5 in `js/` | week 2 | v0.0 | Bun scaffold in v0.0; real runtime tests from week 13 |
| E8 | Eval env: 2 agents headless | week 10 | v0.1 | eval baseline at the v0.1 exit |
| E9 | Release env: crates.io trusted publishing + release-plz | week 10 | v0.1 | first published release at the end of v0.1 |
| E10 | Redis (local + CI) | week 11 | v0.2 | redis session / cache stores; cross-instance ISR in v0.4 |
| E11 | CI, phase 2 (guard full, db, e2e Chrome) | week 13 | v0.2 | G5–G9 + `trust.json`; T14 green is the v0.2 exit |
| E12 | Deploy target: container host | week 31 | v0.4 | example SaaS deployed at the v0.4 exit |
| E13 | CI, phase 3 (`future.yml` full lane, nightly chaos, weekly soak) | week 34 | v0.4 | soak + chaos green at the v0.4 exit |
| E14 | Python env: uv in `py/` + `py` CI job | week 37 | v0.5 | Python client generator ([§14.5](06-python-and-data.md#145-l3-python-callers)) |
| E15 | Cross-browser: Firefox + geckodriver, Safari + safaridriver | week 37 | v0.5 | T15 nightly |
| E16 | Dogfood production (your marketing site) | week 41 | v0.5 | RC soak from v0.5 |
| E17 | PyPI trusted publishing | week 53+ | 1.1 | `vivuko-py` worker SDK on PyPI |
| E18 | ONNX Runtime library (pinned, via `vivuko tools fetch`) | 1.2 | 1.2 | `vivuko-ext-ml` only |

With 2 devs, the same order applies; use the milestone weeks from [§26](13-roadmap.md#26-roadmap-1-senior-dev-default-or-2).

---

## E1 · Dev workstation

**OS:** Linux x86_64 / aarch64 or macOS aarch64 (tier T1, [§22](10-stability-and-evergreen.md#22-stability-engineering)). Windows is tier T2: CI builds and tests it, but don't develop on it.

**Hardware:** each agent worktree has its own `target/` (a shared one serializes builds behind Cargo's lock), so plan for tens of GB of disk per worktree, fast NVMe, and enough RAM for 3 parallel Rust builds (the dev + 2 agents).

**Rust:**
```sh
rustup toolchain install 1.100.0 --profile minimal --component rustfmt,clippy,rust-analyzer,rust-src
```
`rust-toolchain.toml` pins it ([§2](01-toolchain-and-dependencies.md#2-toolchain)). The CI-only nightly (pinned in `.vivuko/guard/tools.toml`) is needed locally only to run `cargo-public-api`, `cargo-fuzz` or Miri by hand. Apps never need nightly.

**Cargo tools** (versions pinned in `.vivuko/guard/tools.toml`; the upgrade bot bumps them):
```sh
cargo install cargo-nextest cargo-deny cargo-vet cargo-semver-checks cargo-mutants \
              cargo-llvm-cov cargo-shear cargo-geiger cargo-expand release-plz \
              typos-cli ast-grep prek oha mdbook \
              cargo-hack cargo-minimal-versions cargo-msrv cargo-public-api \
              cargo-unmaintained cargo-sort cargo-bloat cargo-fuzz kani-verifier \
              similarity-rs dprint rumdl lychee zizmor ripsecrets committed
```
Install each tool when its check turns on ([§21](09-guards-and-quality.md#21-quality-checks-q1q28-beyond-g0g9), [§28](09-guards-and-quality.md#28-quality-gates-every-pr)):

| From | Tools |
|---|---|
| v0.0 (week 1) | `cargo-nextest`, `cargo-deny`, `cargo-vet`, `cargo-shear`, `cargo-geiger`, `typos-cli`, `ast-grep`, `prek`, `release-plz`, `dprint`, `cargo-sort`, `rumdl`, `lychee`, `ripsecrets`, `zizmor`, `committed`, `cargo-msrv` |
| v0.1 | `cargo-expand`, `cargo-semver-checks`, `mdbook`, Miri (component of the pinned nightly) |
| v0.2 | `cargo-hack`, `cargo-public-api`, `similarity-rs`, `cargo-llvm-cov`, `squawk` (`vivuko tools fetch`; Linux + macOS builds only, so Windows devs get it from CI) |
| v0.3 | `cargo-mutants`, `cargo-fuzz`, `kani-verifier` (+ `cargo kani setup`) |
| v0.4 | `oha`, `cargo-bloat`, `cargo-unmaintained` |
| v0.5 | `cargo-minimal-versions` |

**Containers:** Docker or Podman (testcontainers + compose). Needed from week 2.

**Not installed, ever:** Node, npm, pnpm, yarn, system Python, pip, Poetry, conda ([§1](00-overview.md#1-vision--core-pillars) rules, [§2.1](01-toolchain-and-dependencies.md#21-js-policy-rust-first-bun-as-the-minimal-fallback), [§2.2](01-toolchain-and-dependencies.md#22-python-policy-uv-as-the-single-entry-point-only-when-python-is-used)).

---

## E2 · Accounts, secrets, GitHub settings (week 1)

| Item | Setting |
|---|---|
| Name | `vivuko` (D1, 2026-12-14; it replaces `ponto`, which failed the trademark check); counsel confirms the trademark knockout search before the reservations below |
| GitHub org + repo | `vivuko` / `vivuko/vivuko` (`vivuko-rs` / `vivuko-rs/vivuko` if the bare org name is taken by then, per D1); `main` protected; required checks: guard, test tiers, `js` (`py` from v0.5); merge queue on |
| Merges | squash only, trailers kept (`Fixes-Code:`, `Vivuko-Gen:`, `Agent:`) |
| CODEOWNERS | every protected path ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code) G5 / G9 config) |
| Signed commits | required for the `strict` profile |
| Security | `.github/SECURITY.md`, private vulnerability reporting on |
| crates.io | `vivuko` + `vivuko-*` reserved with placeholder 0.0.0 crates, each with `repository` set to the active repo (crates.io's usage policy may remove name-only crates); trusted publishing configured by week 10 |
| PyPI | `vivuko-py`, `vivuko-django` (free on 2026-12-14) reserved by v0.5: a pending trusted publisher doesn't hold a name, but a project created in a PyPI organization does, with no upload (web UI; PyPI admins approve new organizations with no fixed timeline, so request one in week 1); failing that, the first upload holds each name. Trusted publishing by 1.1 |
| Domain | `vivuko.dev` (unregistered when D1 was locked on 2026-12-14; register it in week 1) |
| Bots | hosted Renovate or Dependabot, release-plz, CodSpeed |
| Secrets | agent API keys, CodSpeed token, deploy credentials: in a secrets vault and CI secrets, **never** in the repo or a committed `.env` |
| Audit | quotes requested in week 1; slot booked by week 30 (2 devs: week 16) |

---

## E3 · Agent worktrees (week 1)

| Item | Setting |
|---|---|
| Seats | 2 coding agents: Claude Code + Codex CLI (a 3rd in 1.1, or with 2 devs) |
| Isolation | one git worktree + one `target/` per agent |
| Ports | v0.0: fixed per-worktree port ranges; from v0.1: `vivuko dev --port auto` |
| Databases | v0.0: one compose DB per worktree name; from v0.1: `vivuko db branch` (ephemeral DB per worktree) |
| Guard runner | v0.0: `cargo xtask guard --fast`; from v0.1: `vivuko guard --fast` ([§25.2](11-build-kit.md#252-guards-before-vivuko-exists)) |
| Hooks (framework repo) | pre-commit via `prek` → the guard runner above |
| Hooks (apps, from v0.1) | PostToolUse → `vivuko fix --changed --hook`, `vivuko check --changed --hook`; Stop → `vivuko guard --fast --changed --hook` ([§18.1](07-agent-layer.md#181-the-feature-loop-one-command-per-step)) |
| Knowledge | framework repo: `AGENTS.md` + `.agents/skills/` `fw-*` + `.claude/agents/` + [`docs/workflow/`](../workflow/README.md) ([§25.3](11-build-kit.md#253-agent-kit-for-the-framework-repo)); apps: `AGENTS.md` + synced skills ([§16](07-agent-layer.md#16-agent-knowledge-pack-skills-that-agents-understand-without-sweat)) |
| Setup check | from v0.1: `vivuko agent doctor` |
| Compute budget | alerts at 80% of the monthly agent budget |
| Work intake | only tasks from `tasks/<milestone>/` that `cargo xtask plan-check` accepts ([§25.8](11-build-kit.md#258-readiness-check-before-every-milestone)) |

---

## E4 · Bench machine (week 1)

- One fixed machine (or a dedicated CI runner with fixed hardware) used only for budgets: spike S1, compile-time baseline (v0.1), T17 perf, Q19 comparisons.
- Never run budgets on shared, autoscaled runners: the numbers drift and budgets become noise.
- Record the hardware in `docs/bench-machine.md`; changing it means re-measuring every budget.

---

## E5 · E11 · E13 · E14 · CI, in phases

| Phase | Week | Jobs turned on |
|---|---|---|
| 1 | 1 (v0.0) | `guard` (G0–G2 + G7 via `cargo xtask guard`), `test` (tier T1: ubuntu x86_64 + arm64, macOS arm64), `test-windows` (T2), `js`, `beta` (Rust beta, allowed to fail), `future.yml` skeleton (Rust beta / nightly); `cargo deny` includes `[bans.build]` and the Q27 unsafe baseline |
| 1b | 9 (v0.1) | `guard` switches to `vivuko guard --fast` + G3 / G4, plus the first part of `vivuko guard policy` (`G5-SCOPE-UNKNOWN`, and `G9-LOOSEN` for `Vivuko.toml#guard`); `nightly.yml` starts with Q23 Miri; `weekly.yml` T20 evals from week 10 |
| 2 | 13 (v0.2) | `guard` runs `vivuko guard --full` (G5–G9, `trust.json`, PR comment); `db` (postgres:18 + redis services); `e2e` (Chrome, T14 + T16); `db` takes over T7 / T25 / T26 (testcontainers in `test` until then) and adds T24 from week 15; `quality` (Q-checks as they land, squawk from week 16); T27 rehearsal in nightly; T23 paved road in `test` |
| 3 | 34 (v0.4) | `nightly.yml` (chaos, T17, T18, fuzz, loom, turmoil, Q25 deep model runs, traffic replay), `weekly.yml` soak 6 h, `future.yml` full lane, `bench` (CodSpeed) |
| 4 | 37 (v0.5) | `py` (CPython 3.13, 3.15, 3.15t: T21, ruff, ty, `uv audit`; T22 joins in 1.1 with the worker SDK), T15 cross-browser in nightly, compat suite (the ecosystem run joins in 1.1) |

Full job table: [§19](08-testing.md#19-testing-environments) "CI matrix". Every pinned tool is cached by version (Tailwind binary, uv, guard tools), so CI runs offline after the first fetch.

---

## E6 · E10 · Local services

`docker-compose.test.yml` (week 2 has Postgres only; Redis joins in week 11):
```yaml
services:
  postgres:
    image: postgres:18-alpine
    environment: { POSTGRES_USER: vivuko, POSTGRES_PASSWORD: vivuko, POSTGRES_DB: vivuko_test }
    ports: ["5432:5432"]
    tmpfs: [/var/lib/postgresql]
  redis:
    image: redis:8-alpine
    ports: ["6379:6379"]
```
- Postgres 18 keeps its data under `/var/lib/postgresql/18/docker`; the tmpfs mount covers it ([§19](08-testing.md#19-testing-environments)).
- Pin image digests in the real file.
- Tests that need a DB use testcontainers or the compose service; never a developer's personal database.

---

## E7 · JS env (week 2)

```sh
curl -fsSL https://bun.sh/install | bash -s "bun-v1.4.5"
cd js && bun install --frozen-lockfile
```
- Only `js/` uses Bun: runtime unit tests (T11), SDK / Query hook tests (T13), `tsc` type-checks, biome, and the S1 rebuild benchmark ([`js/rebuild-bench`](../../js/rebuild-bench/README.md)).
- Pinned by `"packageManager": "bun@1.4.5"` and `bun-version: 1.4.5` in CI; `js/bun.lock` committed.
- `runtime.js` itself builds with rolldown (Rust) via `cargo xtask build-runtime`; Bun never builds shipped code.

---

## E8 · Eval env (week 10)

- Headless Claude Code + Codex CLI runs against the fixture app in fresh worktrees; tasks in `evals/tasks/*.toml`.
- Records pass rate, turns, tokens, "asked a human" rate and fight rate ([§16](07-agent-layer.md#16-agent-knowledge-pack-skills-that-agents-understand-without-sweat), [§18.6](07-agent-layer.md#186-friction-is-measured)).
- Runs weekly (`weekly.yml`) and on every model or agent release; results stored as the baseline that release gates compare against.

---

## E9 · E17 · Release env

| Item | From |
|---|---|
| `release-plz` + crates.io trusted publishing for `crates/*` (lockstep) | week 10 (end of v0.1) |
| `cargo xtask release` gates (semver-checks, API diff, changelog, skills version) | v0.1; more gates per [§22](10-stability-and-evergreen.md#22-stability-engineering) "Release engineering" |
| `next` channel (nightly pre-release) | v0.2 |
| PyPI trusted publishing (`vivuko-py`, `vivuko-django`) | client package in v0.5 (publish optional), worker SDK in 1.1 |
| Extensions (`vivuko-ext-*`) publish with their own versions | 1.2 |

---

## E12 · E16 · Deploy targets

| Target | When | Purpose |
|---|---|---|
| Container host (any OCI runtime) for the example SaaS | week 31 setup, deployed by week 36 | v0.4 exit: presets `native` + `docker` proven |
| Dogfood production app (e.g. your marketing site) | week 41 | real traffic; RCs soak ≥ 1 week here from v0.5 |
| Postgres + Redis for both | same weeks | managed or self-hosted; backups on |
| Metrics / traces | with the deploy | `/metrics` on the internal port, OTLP export, Sentry ([§7](03-api-and-batteries.md#7-batteries-included-one-crate) `vivuko::otel`) |

---

## E14 · Python env (week 37)

```sh
curl -LsSf https://astral.sh/uv/0.13.14/install.sh | sh
cd py && uv python install && uv sync --locked
```
- Only `py/` uses Python (uv workspace: `vivuko-py`, `vivuko-django`, tests). App developers get uv through `vivuko tools fetch uv`, never a global install.
- uv installs the pinned CPython from `.python-version`; no system Python.
- Tools (ruff, ty, pytest) are pinned in `uv.lock` and run with `uv run --locked` ([§2.2](01-toolchain-and-dependencies.md#22-python-policy-uv-as-the-single-entry-point-only-when-python-is-used)).

---

## Environment variables

| Variable | Used by | Value / rule |
|---|---|---|
| `VIVUKO_ENV` | every app + test | `dev` (default) · `test` (selects `[env.test]`) · `prod` |
| `DATABASE_URL` | dev, tests, `vivuko db …` | from compose / testcontainers / `vivuko db branch`; never a shared personal DB |
| `SQLX_OFFLINE` | builds, CI, `vivuko new` | `true`: compile against committed `.sqlx/` (no DB needed) |
| `TEST_LOG` | tests | `1` → log through the test writer |
| `VIVUKO_JOBS_URL`, `VIVUKO_WORKER_TOKEN` | Python workers ([§14.4](06-python-and-data.md#144-l2-python-workers-over-vivukojobs1)) | internal-port jobs URL + queue-scoped worker token (names fixed here) |
| `VIVUKO_URL`, `VIVUKO_TOKEN` | generated Python client ([§14.5](06-python-and-data.md#145-l3-python-callers)) | app URL + bearer token (names fixed here) |
| `ORT_LIB_LOCATION` | `vivuko-ext-ml` builds | path of the ONNX Runtime library fetched by `vivuko tools fetch` |

Test config in `Vivuko.toml`:
```toml
[env.test]
log = "warn"
database_url = "${DATABASE_URL}"
hmr = false
agent.signing_key = "test-only-not-secret"
agent.confirm = "auto-approve"
```
`agent.confirm = "auto-approve"` anywhere outside `[env.test]` is a hard error (`S0901`). Tests bind `127.0.0.1:0`, never fixed ports, and reach no network except localhost and wiremock ([§19](08-testing.md#19-testing-environments)).

---

## Test layers → environment they need

| Layers | Needs |
|---|---|
| T1–T5, T8, T9, T12, T19, T23 | E1 only |
| T6 (real socket) | E1; cross-instance ISR also Redis (E10) |
| T7 (DB) | Docker + Postgres 18 (E6) |
| T10 (MCP) | E1 |
| T11, T13 (JS) | Bun (E7) |
| T14, T16 (e2e, vitals) | Chrome (E11) |
| T15 (cross-browser) | Firefox + geckodriver, Safari + safaridriver (E15) |
| T17, Q19 (perf) | bench machine (E4) |
| T20 (evals) | eval env (E8) |
| T21, T22 (Python; T22 from 1.1) | uv env (E14) |
| T24 (multi-instance) | Docker + Postgres 18 + Redis (E6, E10); `vivuko::test::Cluster` starts the 3 instances and the proxy |
| T25, T26 | E1; db-backed cases need Postgres (E6) |
| T27 (migration rehearsal) | Postgres 18 with a production-sized data set (E6 locally, CI nightly) |
| T28 (extension conformance) | E1, plus what the extension needs: Bun (E7) for island packages, the bench machine (E4) for real-GPU runs |

---

## Don'ts
- No Node / npm / pnpm / yarn, no system Python, no global tool installs outside the pinned list.
- No fixed ports, no shared personal databases, no network in tests beyond localhost + wiremock.
- No secrets in the repo, in committed `.env` files, or in agent transcripts; `.env` is dev-only and gitignored.
- No nightly toolchain for app builds; nightly is CI-only and pinned.
- No budgets measured on autoscaled runners.
