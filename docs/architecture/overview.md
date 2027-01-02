# Architecture today

What exists in the code at v0.0 and how the parts connect. The target design is in
[plan 02](../plan/02-architecture.md); of it, only the frame of the CLI is built: the `vivuko` program has no commands yet.

## Crates

The Cargo workspace (`Cargo.toml`) has `crates/*` and `xtask` as members. A plain `cargo build` builds only `crates/*`;
`--workspace` adds `xtask`.

| Crate | Depends on | Is |
|---|---|---|
| `vivuko-diag` | `serde`, `serde_json` | the `vivuko.diag/1` types (`Diagnostic`, `Location`, `Fix`, `Link`, `Report`), the code registry format (`Entry`, `Family`, `Cause`) with its wording lint, the registry itself (`registry()`, `entry()`), `emit()`, and the framework `Error`, `Result` and `Status` |
| `vivuko` | `vivuko-diag` | the facade apps will depend on; re-exports `vivuko_diag` as `vivuko::diag`, plus `Error`, `Result`, `Status`, `not_found()`, `forbidden()` and its own `redirect()` |
| `vivuko-cli` | `vivuko-diag`, `serde_json` | the `vivuko` program: `Cli` runs a command and prints its `Answer` as text or, with `--json`, as one JSON document, with exit codes 0 to 3 |
| `vivuko-testing` | `vivuko-diag`, `serde`, `serde_json` | test helpers: `compile`, `run` and `FixtureApp` ([below](#probes-and-fixture-apps)) |
| `xtask` | `vivuko-diag`, `serde`, `serde_json`, `ignore`, `toml` | the repo tooling behind `cargo xtask`; never published |

Dependencies point one way: `vivuko-diag` depends on nothing in the workspace, and every other crate may depend on it
([§4.1](../plan/02-architecture.md#41-layer-stack-who-may-call-whom)). Every crate inherits the workspace lints, which forbid
`unsafe` code and deny panicking calls; why each outside crate is here is in [the dependency log](../development/dependencies.md).

## A diagnostic, from registry to report

1. **Registry.** Each code has one file, `crates/vivuko-diag/codes/<code>.toml`: title, kind, severity, summary, fix,
   `verify`, causes and forbidden fixes. `Family::of` sorts a code into a family by its shape (`S`, `R`, `D`, `G`, `APP`, `EXT`).
   `crates/vivuko-diag/registry.json` holds the same entries as one JSON list, sorted by code. The crate embeds that file, so
   `registry()` and `entry(code)` work in an app that ships without the repo.
2. **Emit.** A check builds a `Diagnostic` with a code, a message, and optionally a `Location` and a `Fix`. In library code,
   `vivuko::not_found()` builds an `Error` with code `R1401` and status 404; `Error::to_diagnostic` records the status as
   the evidence `status`.
3. **Rule state.** The guard looks up each code in `.vivuko/guard/rules.toml`: `proposed` and `shadow` findings become warnings,
   and findings of a `retired` rule become an error ([guards](../workflow/guards.md#rule-states)).
4. **Describe.** `Entry::describe` fills `kind` and `title` from the registry, and `verify`, `skill`, forbidden fixes and a
   fix where the diagnostic has none. A code with no entry yields a `G1-DIAG-ENTRY` error. Outside the guard, `emit` does
   this for one diagnostic: it refuses a code with no entry (`G1-DIAG-ENTRY`) and a diagnostic with a blank message or no
   evidence (`G1-DIAG-MESSAGE`), and a code that lists causes instead of one fix gets a fix that names them and points at
   `vivuko explain <code>`, a command planned for v0.1. Nothing calls `emit` yet; the CLI and the app will, in v0.1.
5. **Report.** All diagnostics go into one `Report` (`schema: "vivuko.diag/1"`), printed as text or, with `--json`, as JSON that
   matches [schemas/diag.v1.json](../../schemas/diag.v1.json).

The registry is checked twice: by `G1-DIAG-ENTRY` in the guard, and by the `diag_registry` tests in `xtask`. Both fail when
`registry.json` differs from the TOML files; the guard reports that as `G1-DIAG-DRIFT`.

## The guard pipeline

`cargo xtask` is an alias in `.cargo/config.toml` for running the `xtask` binary. `xtask/src/main.rs` parses the command;
`guard.rs` builds the list of checks for `--fast` or `--full`; each check returns diagnostics; `output.rs` applies the rule states,
describes every finding from the registry and writes the report. Outside tools (cargo, typos, ast-grep, cargo-deny and the rest)
run through `tool.rs`, which turns a failure or a missing tool into a diagnostic. The list of checks is in
[guards](../workflow/guards.md).

Other `xtask` commands:

| Command | Does |
|---|---|
| `cargo xtask unsafe [--update]` | counts unsafe uses per dependency with `cargo geiger` and compares them with `supply-chain/unsafe.json` |
| `cargo xtask tools [--json \| --install-spec \| --nightly]` | compares installed tools with `.vivuko/guard/tools.toml`, or prints pins for CI |
| `cargo xtask plan-check [--json \| --tests]` | checks `tasks/` before a milestone starts and prints the planned days per week; `--tests` lists every acceptance test as a sentence |
| `cargo xtask diag-registry` | prints the registry as the JSON that `crates/vivuko-diag/registry.json` must hold; it writes no file |
| `cargo xtask bug new …` | writes the next `docs/bugs/BUG-NNNN.toml` |

Writing files is denied by Clippy in this repo, so the two commands that write (`unsafe --update`, `bug new`) do it through
registered exceptions `EXC-0001` and `EXC-0002`. `EXC-0003` covers `vivuko-testing`, which writes fixture apps into temp folders.

## Probes and fixture apps

`vivuko-testing` runs Cargo itself, at most once per test process for each of the two: `cargo build --lib` before the first probe
and `cargo build --package vivuko-cli --bin vivuko` before the first `FixtureApp::run`. Cargo decides whether anything is stale and
names the files it built, so a test never sees an old or missing one, also when only `vivuko-testing` is tested.

A probe is then one `rustc` call that reads the source from stdin and gets our crates as `--extern`; its output goes to a temp
folder of its own. The fixture apps in `crates/vivuko-testing/fixtures/` are source text: no Cargo target compiles them.

## The JS workspace

`js/` is the only place with framework JavaScript: a Bun workspace with TypeScript, Biome and happy-dom.

| Package | Holds |
|---|---|
| `runtime-js` | the start of the browser runtime: one small module and its tests; the real runtime lands in v0.2 ([ADR-0003](../decisions/0003-browser-runtime.md)) |
| `tests` | the happy-dom preload, a DOM smoke test and the schema tests |
| `rebuild-bench` | the S1 rebuild benchmark, with its 50-route Rust fixture ([README](../../js/rebuild-bench/README.md)) |

## Schemas

`schemas/` holds eleven JSON Schemas, `vivuko.<name>/1`, each with valid and invalid fixtures under `schemas/fixtures/`.
Seven are frozen and listed with their hashes in `schemas/frozen.sha256`: bug, diag, exceptions, lock, rules, trust and unsafe.
Fallbacks, manifest, ratchet and tools are still drafts.

The repo files that already exist are checked against their schema by `js/tests/schemas.test.ts`: `docs/bugs/*.toml`,
`.vivuko/guard/exceptions.toml`, `rules.toml`, `tools.toml` and `supply-chain/unsafe.json`. The Rust code writes and reads
`vivuko.diag/1` itself.

## Outside the build

- `docs/spikes/`: prototypes for the `view!` macro and the browser runtime; no crate depends on them and CI does not build them.
- `docs/`: these docs, the plan, the ADRs in `decisions/` and the bug records in `bugs/`. The guard checks the last two.
