---
name: fw-add-wire-format
description: Use when adding a versioned file or wire format under schemas/ (vivuko.<name>/1), changing a schema, or adding a repository file that a schema describes. Not for new diagnostic codes (fw-add-diag-code) or guard rule entries (fw-add-guard-rule).
metadata:
  vivuko-version: "0.0"
  skill-version: "1"
---

# Add or change a wire format

Every persisted or exchanged format is a JSON Schema in `schemas/<name>.v1.json` with fixtures, and N−1 stays readable (§24.5).

## Rules (guards enforce these)
- Draft 2020-12; `$id` is `https://github.com/D4shot5/vivuko/schemas/<name>.v1.json` and `title` is `vivuko.<name>/1`
- The schema compiles in ajv strict mode: give every `required` inside `if` / `then` its `properties` entry, and a `type` next to `unevaluatedProperties`
- `schemas/fixtures/<name>.v1/valid/` and `invalid/` each hold at least one file; every invalid fixture fails for the reason in its name
- Objects set `additionalProperties: false` (or `unevaluatedProperties: false` with `$ref`); new fields are optional and additive
- A frozen schema (§25.5) never changes meaning: a breaking change is a new `v2` file plus an N−1 reader for `v1`. `schemas/frozen.sha256` lists the frozen ones, and a test fails when one changes

## Steps
1. Write `schemas/<name>.v1.json`; copy the shape of `schemas/rules.v1.json`.
2. Add fixtures: the plan's example verbatim as a valid case, one invalid case per rule worth keeping (wrong enum, missing required field, unknown field, bad pattern).
3. When the repo holds a real file of the format, add it to the `repoFiles` map in `js/tests/schemas.test.ts`.
4. When Rust writes the format, add a test that serializes a sample and compares it with a valid fixture, as `described_guard_report_matches_the_schema_fixture` in `xtask/src/diag_registry.rs` does; Rust readers use `#[serde(deny_unknown_fields)]`.
5. In `js/`: `bunx bun@1.4.5 test`, `bunx bun@1.4.5 run lint`, `bunx bun@1.4.5 run typecheck`. Run Bun through the 1.4.5 pin: an older Bun rewrites `js/bun.lock`.
6. Run `cargo xtask guard --full`.

## Never
- weaken a schema (drop a `required`, widen a pattern, allow extra fields) to make a fixture or a real file pass; fix the file
- edit a frozen schema's meaning in place
- add comments to schemas or fixtures: they fail G1-CONFIG-COMMENT
