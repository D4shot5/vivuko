# AGENTS.md: working in the vivuko framework repo

This file is for coding agents and humans building the framework itself. It is never shipped to users.
The full plan lives in [docs/plan/](docs/plan/README.md); read the task file first, then the plan file for its area.
For any other doc, start at [docs/README.md](docs/README.md).

## Milestone

v0.1 (server core and agent tools, weeks 3–10); its tasks are in [tasks/v0.1](tasks/v0.1). The guard runner is `cargo xtask guard` until `vivuko guard` self-hosts in v0.1
([docs/plan/11-build-kit.md §25.2](docs/plan/11-build-kit.md#252-guards-before-vivuko-exists)).

## Crate map

| Path | What it is | Tests |
|---|---|---|
| `crates/vivuko` | facade; re-exports the public API (today: `vivuko::diag`, `Error`, `Result`, `Status`, `not_found()`, `forbidden()`, `redirect()`, and the crates `axum`, `http`, `tokio`, `tower`) | unit tests, doctests, `tests/accept.rs` (runs `tasks/v0.1/accept/web-deps.rs`) |
| `crates/vivuko-diag` | `vivuko.diag/1` diagnostics in the §15 shape (`Diagnostic`, `Location`, `Fix`, `Link`, `Report`; `kind` and `title` filled from the registry by `Entry::describe`), `Error` + `Status`, the code registry format (`Entry`, `Family`) and its wording lint, the registry built into the crate (`registry()`, `entry()`) and `emit()`, which completes a diagnostic from its entry | unit tests next to each module, doctests, the locked acceptance tests through `tests/accept.rs` |
| `crates/vivuko-cli` | the `vivuko` program: `Cli` and `Answer`, one output format (`--json`) and the exit codes for every command | unit tests, doctests, `tests/accept.rs` |
| `crates/vivuko-testing` | test helpers: `compile` and `run` probe source against our crates, `FixtureApp` copies an app from `fixtures/` or `examples/` and runs the real `vivuko` program on it | unit tests, doctests, `tests/accept.rs` |
| `crates/vivuko-diag/codes/` | the code registry: one `<code>.toml` per code; every code the repo emits needs one (`G1-DIAG-ENTRY`, `G1-DIAG-MESSAGE`). `crates/vivuko-diag/registry.json` is the copy the crate embeds (`G1-DIAG-DRIFT`): after a change, run `cargo xtask diag-registry > crates/vivuko-diag/registry.json` in a POSIX shell, `cmd /c "cargo xtask diag-registry > crates\vivuko-diag\registry.json"` in PowerShell | `xtask` `diag_registry` tests |
| `xtask` | `cargo xtask guard --fast \| --full [--json]`, `cargo xtask unsafe [--update]`, `cargo xtask tools`, `cargo xtask plan-check [--json \| --tests]`, `cargo xtask diag-registry`, `cargo xtask bug new` | unit tests next to each module |
| `docs/bugs/` | escape analysis: one `BUG-NNNN.toml` per bug that reached `main` (`vivuko.bug/1`, `G1-BUG-ENTRY`) | `xtask` `bugs` tests |
| `docs/decisions/` | ADRs, `NNNN-<slug>.md` from `TEMPLATE.md`, each with `review_by` and `revisit_when` (`G1-ADR-ENTRY`) | `xtask` `adr` tests |
| `tasks/` | the plan as data: one `vN.N/<id>.toml` per task (`vivuko.task/1`), its acceptance tests in `vN.N/accept/<id>.rs` (`G1-TASK-ENTRY`, [§25.1](docs/plan/11-build-kit.md#251-ready-and-done-every-framework-task)) | `xtask` `tasks` tests |
| `js/` | the only framework JS: a Bun 1.4.5 workspace (`runtime-js/`, `tests/`, and `rebuild-bench/`, the S1 rebuild benchmark); TypeScript 7, biome, happy-dom | `bun test` (90% lines and functions), CI job `js` |
| `docs/spikes/` | prototypes behind ADR-0002, ADR-0003, ADR-0005 and ADR-0006; not in the workspace, not built by CI, never depended on | their own checks, see [`docs/spikes/README.md`](docs/spikes/README.md) |
| `.agents/skills/` | the `fw-*` skills, the one source for every agent tool | `xtask` `skills` tests (`G1-SKILL-LINT`) |
| `.claude/` | Claude Code files: `CLAUDE.md` (imports this file), `skills/` (one link per skill into `.agents/skills/`), `agents/` (the subagents), `settings.json` (deny rules, a git-state hook after compaction) | `skills/` links: `G1-SKILL-LINT` |

Layer rule: `vivuko-diag` depends on nothing in the workspace; every other crate may depend on it
([§4.1](docs/plan/02-architecture.md#41-layer-stack-who-may-call-whom)).

## Skills

Read the skill before a task it covers. They live in `.agents/skills/`, follow the Agent Skills format and are linted by `G1-SKILL-LINT`.
Which tool reads which folder, and symlinks on Windows: [docs/development/setup.md](docs/development/setup.md#agent-tools).

| Skill | Use when |
|---|---|
| [`.agents/skills/fw-dispatch`](.agents/skills/fw-dispatch/SKILL.md) | you manage a change: direct or delegate, brief, model and effort, review |
| [`.agents/skills/fw-before-report`](.agents/skills/fw-before-report/SKILL.md) | you are about to hand back a report on finished work |
| [`.agents/skills/fw-fix-bug`](.agents/skills/fw-fix-bug/SKILL.md) | fixing a bug: failing test, cause, class sweep, bug record |
| [`.agents/skills/fw-docs`](.agents/skills/fw-docs/SKILL.md) | editing `docs/`, `AGENTS.md` or `README.md`, or a change makes them untrue |
| [`.agents/skills/fw-spike`](.agents/skills/fw-spike/SKILL.md) | an unknown needs a spike, up to its ADR and `docs/spikes/` |
| [`.agents/skills/fw-ship-pr`](.agents/skills/fw-ship-pr/SKILL.md) | the owner wants a change committed, pushed, opened as a PR or merged |
| [`.agents/skills/fw-add-diag-code`](.agents/skills/fw-add-diag-code/SKILL.md) | the framework emits a new diagnostic code or changes what one says |
| [`.agents/skills/fw-add-guard-rule`](.agents/skills/fw-add-guard-rule/SKILL.md) | adding, refining, promoting or retiring a guard rule |
| [`.agents/skills/fw-add-wire-format`](.agents/skills/fw-add-wire-format/SKILL.md) | adding or changing a `schemas/*.v1.json` format or a file it describes |
| [`.agents/skills/fw-caveman`](.agents/skills/fw-caveman/SKILL.md) | the user asks for caveman mode, terse replies or fewer tokens |
| [`.agents/skills/fw-caveman-commit`](.agents/skills/fw-caveman-commit/SKILL.md) | the user asks for a terse commit message |
| [`.agents/skills/fw-caveman-review`](.agents/skills/fw-caveman-review/SKILL.md) | the user asks for terse review comments |

The other `fw-*` skills of [§25.3](docs/plan/11-build-kit.md#253-agent-kit-for-the-framework-repo) land with the code they teach.

## Working method

The main session plans, briefs, reviews every diff and runs the final checks; subagents implement
([docs/workflow/README.md](docs/workflow/README.md)). Subagents in `.claude/agents/`: `lane-writer` (one writer per lane),
`verifier` (cold read-only review of risky changes), `scout` (read-only `path:line` lookups).
Subagents make no git changes; commit, push, PR and merge happen only on the owner's word.

## Fast loop

```sh
cargo xtask guard --fast          # fmt, typos, config comments, diag registry, rules.toml, skills, clippy strict, ast-grep rules
cargo nextest run -p <crate>      # tests for one crate
cargo xtask guard --full          # what CI runs: adds rule fixtures, rustdoc, cargo deny, cargo vet, cargo shear, unsafe ratchet, all tests, doctests
cargo xtask unsafe [--update]     # unsafe uses per dependency vs supply-chain/unsafe.json
cargo xtask tools                 # installed guard tools vs .vivuko/guard/tools.toml
cargo xtask plan-check            # tasks/ against the plan, specs and ADRs; --tests lists the acceptance tests
cd js && bun install --frozen-lockfile && bun run lint && bun run typecheck && bun test
```

Add `--json` to get one `vivuko.diag/1` report on stdout ([schemas/diag.v1.json](schemas/diag.v1.json)).

## Rules that fail the build

- **Zero comments.** No `//` or `/* */` in Rust, no comments in TS, no `#` comments in TOML or YAML, no comments in JSON.
  `///` and `//!` docs on public items are the exception, and every public fn carries a runnable doctest.
  Say it with a name, a type or a test; put the why in an ADR (`docs/decisions/`) or the commit message.
- **No `#[allow]`.** An exception is an entry in `.vivuko/guard/exceptions.toml` plus `#[expect(lint, reason = "EXC-NNNN")]`.
- **No panics in library code:** no `unwrap`, `expect`, `panic!`, indexing or slicing that can panic, lossy `as` casts.
- **No wall clock, unseeded randomness, bare `tokio::spawn`, unbounded channels or local-disk writes** (`.config/clippy.toml`).
- **Every dependency** goes in `[workspace.dependencies]`, passes `cargo deny`, and gets a line in `docs/development/dependencies.md`.
  A new build script needs an `allow-build-scripts` entry in `.config/deny.toml`.
- **Every new dependency or version bump passes `cargo vet`**: an audit (`cargo vet certify`) or an imported one. Exemptions only cover the v0.0 tree
  and the web crates the owner admitted (task `web-deps`), each at one version. The list only gets shorter (`tasks/v0.1/accept/web-deps.rs`).
- **Unsafe in dependencies only shrinks** (`supply-chain/unsafe.json`, Q27). A count may grow only in a PR that admits or bumps that crate
  with a `cargo vet certify <crate> <version> --criteria unsafe-reviewed` audit, or for a crate and version that an exemption names exactly;
  then run `cargo xtask unsafe --update` and name every growth it warns about in the PR.
- **Tool versions are data** in `.vivuko/guard/tools.toml` (`schemas/tools.v1.json`): CI installs exactly those versions, and
  `guard --full` fails (`G0-TOOL-PIN`) when yours differ. Bump a tool by editing its pin in a PR. The CI-only nightly
  (`ci-nightly`, for Miri now; cargo-public-api, cargo-fuzz later) is pinned there too and bumped monthly.
- **Every guard rule is data** in `.vivuko/guard/rules.toml` (`schemas/rules.v1.json`, [§23](docs/plan/10-stability-and-evergreen.md#1-rule-lifecycle)):
  each ast-grep rule needs an entry whose state matches its severity (`enforced` = `error`, `shadow` / `proposed` = `warning`),
  and an enforced rule names its evidence. A new rule starts in `shadow`; findings of shadow rules never block (`G1-RULE-ENTRY`).
- **Frozen schemas don't change.** `schemas/frozen.sha256` lists them, and the `js` tests fail when one differs. A change needs an RFC and a
  new version ([§25.5](docs/plan/11-build-kit.md#255-specs-freeze-before-the-code-that-uses-them)).
- **Exceptions** live in `.vivuko/guard/exceptions.toml` (EXC-0001: `xtask` writes the unsafe baseline; EXC-0002: `cargo xtask bug new` writes a bug record;
  EXC-0003: `vivuko-testing` writes the files of a copied app into a temp folder).

## Protected paths (human review, CODEOWNERS)

`.vivuko/guard/`, `Cargo.toml`, `rust-toolchain.toml`, `.config/`, `.cargo/`, `.github/`, `xtask/`, `schemas/`,
`tasks/**/accept/`, `supply-chain/`, `.agents/`, `.claude/`, `AGENTS.md`.
Don't loosen a lint, a threshold or a rule to make a change pass.

## Fix protocol

1. Read the diagnostic code and its `fix`.
2. Fix the cause in the code. Never silence the check.
3. A bug fix lands with a test that fails before the fix and passes after it. A bug that reached `main` also gets
   `cargo xtask bug new "<title>" --found-by … --class … --layer …` (see `docs/bugs/README.md`); the fix fills `fixed_by`
   with the check it adds at that layer, and the commit carries `Fixes-Bug: BUG-NNNN`.
4. Rerun `cargo xtask guard --fast`, then open the PR. Commit messages follow Conventional Commits (`feat:`, `fix:`, `chore:` …).
