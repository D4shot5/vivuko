---
name: fw-before-report
description: Use when you finish a change in this repo and are about to hand back your report, as a subagent or as the main session. A checklist a cold reviewer would run on your work. Not for planning or dispatching (fw-dispatch) or for shipping the PR (fw-ship-pr).
metadata:
  vivuko-version: "0.0"
  skill-version: "1"
---

# Before you report

Run this list on your own work before you hand it back. The report shape lives in [`docs/workflow/protocol.md`](../../../docs/workflow/protocol.md).

## Checklist
1. **Scope.** `git status` lists only the paths your brief named. A file outside them is undone by hand or named in the report. Never undo someone else's change.
2. **Every item answered.** Go through the brief item by item: done, or not done with the reason.
3. **Tests that can fail.** Each new test reaches the new code and asserts its outcome (value, message, code), not only that it ran. A bug fix has a test you saw fail before the fix. See [`docs/workflow/testing.md`](../../../docs/workflow/testing.md).
4. **Checks with real exits.** Run the brief's checks last, on the final tree. Write the exit code you saw. A check you could not run is reported as not run, with the reason. Never write "passes" for a check you skipped.
5. **Workarounds first.** A narrowed assertion, a skipped case, a lint quieted, a config unlike CI: it opens the report as an open problem.
6. **Other surfaces.** Ask what else the change touches:

| You changed | Also check |
|---|---|
| a diagnostic code or its wording | `crates/vivuko-diag/codes/` entry (fw-add-diag-code) |
| a format or a file a schema describes | `schemas/` and its fixtures (fw-add-wire-format) |
| a guard rule | `.vivuko/guard/rules.toml` (fw-add-guard-rule) |
| a path, a command or a skill | `AGENTS.md`, the docs under `docs/`, the root `README.md` (fw-docs) |
| a dependency | `docs/development/dependencies.md`, `cargo deny`, `cargo vet` |

7. **The repo's rules.** No comments, no `#[allow]`, no panics in library code, LF line endings. `cargo xtask guard --fast` is the quick proof.
8. **Context.** Near 150k tokens, stop and hand over what is done and what is left.

## Report
Stopped early? Say why with a [bail word](../../../docs/workflow/protocol.md#bail-words): `ambiguous`, `too-big` or `blocked`.
Files changed, checks with exit codes, items not done, then at most a few lines of notes. Short. Long logs go to a file and the report names it.

## Never
- claim a result you did not see in the tree or in a command's output
- silence a check to make it pass
