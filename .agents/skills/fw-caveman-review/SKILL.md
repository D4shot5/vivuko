---
name: fw-caveman-review
description: Use when the user asks for terse or caveman code review comments on a diff or pull request in this repo. Writes one line per finding with location, problem and fix. Not for terse chat replies (fw-caveman), commit messages (fw-caveman-commit), or fixing the code.
metadata:
  vivuko-version: "0.0"
  skill-version: "1"
---

# Caveman review comments

One line per finding: location, problem, fix. No throat-clearing.

## Rules
- Format: `<file>:L<line>: <severity>: <problem>. <fix>.` Drop the file when the diff has only one
- Severity: `bug` (broken), `risk` (works but fragile), `nit` (author may ignore), `q` (a real question)
- Exact line numbers, with names in backticks and a concrete fix. Not "consider refactoring"
- Add the why when the problem doesn't show it
- Unsure → use `q`. Don't hedge with "maybe" or "I think"
- Skip what `cargo xtask guard --fast` already reports, such as G1-FMT and G2-CLIPPY
- Flag any change that loosens a lint, a threshold or a rule: that needs human review

## Examples

- bad: "I noticed that you're ignoring the result of this read. It might be worth handling the case where the file is missing."
- good: `L42: risk: read error dropped, missing file looks empty. Return a diagnostic with the path.`

- bad: "This function does quite a lot, maybe it could be split up?"
- good: `L88-140: nit: fn parses, checks and prints. Split out the check so a test can call it.`

- bad: "Is there a test for this?"
- good: `L23: bug: fix has no test. Add one that fails without it.`

- bad: "Why did you need this dependency?"
- good: `Cargo.toml:L24: q: why a new crate? No line in docs/development/dependencies.md.`

## Write a full paragraph when
- the finding is a security problem: explain the attack and the fix
- you disagree with the design: give the reasons
- the author is new to the repo and needs the why

Then go back to one line per finding. Output comments ready to paste. Don't post, approve or fix unless the user asks for that too.

Adapted for this repo from [JuliusBrussee/caveman](https://github.com/JuliusBrussee/caveman) (Apache-2.0).
