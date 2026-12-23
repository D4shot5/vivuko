# Testing

What a test in this repo has to prove, which tests to run when, and how a bug gets fixed. The plan's full test strategy (T1 to
T28) is in [§19](../plan/08-testing.md#19-testing-environments); most of it is not built yet. This page covers what runs today.

## What a test must prove

- **It fails without the change.** A test that passes before and after proves nothing about the change. Run it once on the old
  code, or reason it through in the report.
- **It checks behavior, not structure.** Assert on what a caller sees: the value, the diagnostic code and message, the exit code,
  the JSON. Not on private helpers that may be renamed.
- **One reason to fail.** A test name says the rule it checks, such as `tail_keeps_only_the_last_thirty_lines`.
- **No weakening.** A failing test is fixed in the code, not in the assertion (the `G8-TEST` fix says the same). Changing an
  assertion is a change of behavior and goes in the report.
- **Every public fn carries a runnable doctest** ([AGENTS.md](../../AGENTS.md#rules-that-fail-the-build)). The doctest is the
  example users and agents copy, so it must compile and pass.

## Where tests live

| Code | Tests | Run with |
|---|---|---|
| Rust crates and `xtask` | `#[cfg(test)] mod tests` next to each module, plus doctests | `cargo nextest run -p <crate>`, `cargo test --doc -p <crate>` |
| the code registry | `xtask/src/diag_registry.rs` tests read every `crates/vivuko-diag/codes/*.toml` | `cargo nextest run -p xtask` |
| ast-grep rules | `.vivuko/guard/rule-tests/*.yml`, valid and invalid cases | `ast-grep test -c .vivuko/guard/sgconfig.yml --skip-snapshot-tests`, or `cargo xtask guard --full` |
| schemas | `js/tests/schemas.test.ts`: frozen hashes, every fixture, and the repo files each schema describes | `bun test` in `js/` |
| browser runtime | `js/runtime-js/src/*.test.ts`, with happy-dom preloaded by `js/tests/happydom.ts` | `bun test` in `js/` |

Clippy's test exemptions in `.config/clippy.toml` allow `unwrap`, `expect`, indexing and `panic!` inside tests only. Library code
still may not panic.

## Targeted and full runs

Run the narrowest check that proves the change while you work, and the full set once before you report.

| When | Command |
|---|---|
| one test while you iterate | `cargo nextest run -p <crate> <test-name-filter>` |
| the crate you touched | `cargo nextest run -p <crate>` and `cargo test --doc -p <crate>` |
| before every report | `cargo xtask guard --fast` |
| before a PR, or when the lane says so | `cargo xtask guard --full`, which adds every test and doctest in the workspace |
| `js/` changed | `bun run lint && bun run typecheck && bun test` in `js/` |

`guard --full` is the heavy build: one at a time on a shared machine ([protocol](protocol.md#parallel-work-on-a-shared-machine)).

The default nextest profile in `.config/nextest.toml` stops at the first failure and flags a test as slow after 30 s. CI uses
the `ci` profile, which runs everything. CI runs the tests on Linux x86_64 and arm64, macOS and Windows, on Rust beta (allowed to
fail), and Miri on `vivuko-diag` every night with the pinned nightly.

## JS coverage

`js/bunfig.toml` turns coverage on for every `bun test` and fails the run under 90% of lines or functions. New runtime code comes
with its tests in the same change. The bar is not lowered to make a change pass.

## Fixing a bug

The steps are in [`fw-fix-bug`](../../.agents/skills/fw-fix-bug/SKILL.md). The rules:

1. Write the test that shows the bug, and watch it fail for the reason the bug describes.
2. Find the cause, not the symptom, and look for the same mistake elsewhere: one bug often marks a class.
3. Fix the cause. Never silence the check that found it, narrow the assertion or skip the case.
4. Watch the test pass, then run the lane's checks.
5. If the bug reached `main`, record it ([below](#the-bug-record)) and add a check at the layer that missed it.

## The bug record

Every bug that reached `main` gets a file in `docs/bugs/` in the `vivuko.bug/1` format, so each escape adds a check at the layer that
missed it ([docs/bugs/README.md](../bugs/README.md), plan [§17](../plan/07-agent-layer.md#17-agent-workflow--skill-lifecycle)).

```sh
cargo xtask bug new "<title>" --found-by <dogfood|user|audit|eval> --class <kebab-case> \
  --layer <types|lint|unit|property|scenario|e2e|review>
```

- `--layer` is the cheapest layer that should have caught it; `--found-in` defaults to the workspace version.
- The fix fills `fixed_by` with the files whose checks now catch the bug.
- The commit carries the trailer `Fixes-Bug: BUG-NNNN`.
- `cargo xtask guard --fast` checks every record (`G1-BUG-ENTRY`); the `js` tests validate them against the schema.

A bug found before it reached `main` needs the failing test, not a record.
