---
name: fw-caveman-commit
description: Use when the user asks for a terse or caveman commit message in this repo. Writes a short Conventional Commits subject, plus a body only when the why is not obvious. Not for terse chat replies (fw-caveman), review comments (fw-caveman-review), or running git.
metadata:
  vivuko-version: "0.0"
  skill-version: "1"
---

# Caveman commit message

Terse and exact. Why over what: the diff already says what.

## Rules
- Subject: `<type>(<scope>): <summary>`, scope optional. Types: feat, fix, refactor, perf, docs, test, chore, build, ci, revert
- Imperative: "add", not "added" or "adds". Aim for 50 chars, never over 72. No final period
- Body only for a why that isn't obvious. Wrap at 72 chars, `-` for bullets
- The body is the home of the why, since code here carries no comments → G3-COMMENT
- Always write a body for a breaking change, a security fix, a schema change, a revert, or a new dependency
- Keep required trailers, such as `Fixes-Bug: BUG-NNNN` and `Co-Authored-By`
- Drop "This commit", "I", "we", "now", emoji, and file names the scope already gives

## Examples

Small change, the subject says it all:
- bad: `docs: updated the README file to add some new information about the features.`
- good: `docs: add feature list and FAQ to README`

The why isn't obvious:
```
chore(deps): hold biome at 2.6.10

2.6.11 is 2 days old; the cooldown in js/bunfig.toml is 7 days.
```

Breaking a wire format:
```
feat(diag)!: replace span with location

BREAKING CHANGE: vivuko.diag/1 documents with `span` are rejected.
Emit `location` with file, line and col.
```

## Steps
1. Read the staged diff with `git diff --cached`.
2. Output the message in a code block, ready to paste. Don't stage, commit or amend unless the user asks for that too.

Adapted for this repo from [JuliusBrussee/caveman](https://github.com/JuliusBrussee/caveman) (Apache-2.0).
