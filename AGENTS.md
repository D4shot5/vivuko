# AGENTS.md: working in the vivuko framework repo

This file is for coding agents and humans building the framework itself. It is never shipped to users.
The full plan lives in [docs/plan/](docs/plan/README.md); read the task file first, then the plan file for its area.

## Milestone

v0.0 (foundations, weeks 1–2). The guard runner is `cargo xtask guard` until `vivuko guard` self-hosts in v0.1
([docs/plan/11-build-kit.md §25.2](docs/plan/11-build-kit.md#252-guards-before-vivuko-exists)).

## Crate map

| Path | What it is | Tests |
|---|---|---|
| `crates/vivuko` | facade; re-exports the public API (today: `vivuko::diag`) | doctests |
| `crates/vivuko-diag` | `vivuko.diag/1` diagnostics: `Diagnostic`, `Span`, `Report` | unit tests in `src/lib.rs`, doctests |
| `xtask` | `cargo xtask guard --fast \| --full [--json]` | unit tests next to each module |

Layer rule: `vivuko-diag` depends on nothing in the workspace; every other crate may depend on it
([§4.1](docs/plan/02-architecture.md#41-layer-stack-who-may-call-whom)).

## Fast loop

```sh
cargo xtask guard --fast          # fmt, typos, config comments, clippy strict, ast-grep rules
cargo nextest run -p <crate>      # tests for one crate
cargo xtask guard --full          # what CI runs: adds rule fixtures, rustdoc, cargo deny, cargo shear, all tests, doctests
```

Add `--json` to get one `vivuko.diag/1` report on stdout ([schemas/diag.v1.json](schemas/diag.v1.json)).

## Rules that fail the build

- **Zero comments.** No `//` or `/* */` in Rust, no comments in TS, no `#` comments in TOML or YAML, no comments in JSON.
  `///` and `//!` docs on public items are the exception, and every public fn carries a runnable doctest.
  Say it with a name, a type or a test; put the why in an ADR (`rfcs/decisions/`) or the commit message.
- **No `#[allow]`.** An exception is an entry in `.vivuko/guard/exceptions.toml` plus `#[expect(lint, reason = "EXC-NNNN")]`.
- **No panics in library code:** no `unwrap`, `expect`, `panic!`, indexing or slicing that can panic, lossy `as` casts.
- **No wall clock, unseeded randomness, bare `tokio::spawn`, unbounded channels or local-disk writes** (`clippy.toml`).
- **Every dependency** goes in `[workspace.dependencies]`, passes `cargo deny`, and gets a line in `DEPENDENCIES.md`.
  A new build script needs an `allow-build-scripts` entry in `deny.toml`.

## Protected paths (human review, CODEOWNERS)

`.vivuko/guard/`, `sgconfig.yml`, `Cargo.toml`, `rust-toolchain.toml`, `clippy.toml`, `deny.toml`, `.config/`, `.cargo/`,
`.github/`, `xtask/`, `schemas/`, `tasks/**/accept/`, `supply-chain/`, `CODEOWNERS`, `AGENTS.md`.
Don't loosen a lint, a threshold or a rule to make a change pass.

## Fix protocol

1. Read the diagnostic code and its `fix`.
2. Fix the cause in the code. Never silence the check.
3. A bug fix lands with a test that fails before the fix and passes after it.
4. Rerun `cargo xtask guard --fast`, then open the PR. Commit messages follow Conventional Commits (`feat:`, `fix:`, `chore:` …).
