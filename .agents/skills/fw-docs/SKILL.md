---
name: fw-docs
description: Use when you edit the plan in docs/plan/, the docs under docs/ (except docs/spikes/), AGENTS.md or the root README.md, or when a change makes any of them untrue. Keeps one home per fact, permanent section numbers and links that resolve. Not for diagnostic wording (fw-add-diag-code), schemas (fw-add-wire-format), spikes (fw-spike), or doc comments in code.
metadata:
  vivuko-version: "0.0"
  skill-version: "1"
---

# Edit the docs

Docs say what is true in the tree today, and mark the rest as planned. The rules and the why: [`docs/workflow/docs.md`](../../../docs/workflow/docs.md). Where to start: [`docs/README.md`](../../../docs/README.md).

## Rules
- **In line with reality.** Every claim about the repo is one you checked in the tree. Unbuilt things say planned, with the milestone.
- **One home per fact.** A rule, a number or a command lives in one file; the others link to it. Docs hold rules and the why; skills hold steps and link back.
- **Permanent § numbers.** A section number in `docs/plan/` never moves or gets reused. A new section takes the next free number; a dropped one stays as a stub that says where its content went.
- **Links resolve.** Relative links only, to files and anchors that exist.
- **`AGENTS.md` stays lean.** It loads in every session: link, don't explain.
- **The root `README.md` stays true** when much changes or the approach shifts.
- Short sentences, plain words, no marketing, no em dashes. Tables where they help.

## Steps
1. Find the fact's home before you write. If it already has one, edit there and link to it.
2. Make the edit. Check each claim against the tree with Grep or Read.
3. Fix what points at it: grep the old section title, path or number across `docs/`, `AGENTS.md`, `README.md`, `.agents/` and `.claude/`.
4. Check every link you touched: the file exists and the anchor matches its heading.
5. A path or code you name in a skill is checked by G1-SKILL-LINT; run `cargo xtask guard --fast`.
6. A decision with a why belongs in an ADR in `docs/decisions/`, not in a doc.

## Never
- renumber sections to tidy them
- copy a rule into a second file instead of linking
- describe a planned feature as if it were built
