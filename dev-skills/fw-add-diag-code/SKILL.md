---
name: fw-add-diag-code
description: Use when the framework starts emitting a new diagnostic code (S, R, D, G, APP or EXT family) or changes what an existing code says. Not for new ast-grep or xtask guard rules (fw-add-guard-rule) or for changing the vivuko.diag/1 format itself (fw-add-wire-format).
metadata:
  vivuko-version: "0.0"
  skill-version: "1"
---

# Add a diagnostic code

The registry in `crates/vivuko-diag/codes/` is the single source of a code's `kind`, `title`, fix and verify command.
xtask fills them into every diagnostic from it (`Entry::describe`), so the emitting code only sets code, message and location.

## Rules (guards enforce these)
- Every code the repo emits has `crates/vivuko-diag/codes/<code>.toml`, named exactly like the code → G1-DIAG-ENTRY
- The code fits a family: `S0<nnn>`, `R<nnnn>`, `D0<nnn>`, `G<layer>-<NAME>`, `APP-<NAME>`, `EXT-<NAME>-<nnn>`
- Title, summary, mechanism, fix and forbidden-fix reasons name the item and the observed value, never a stock phrase → G1-DIAG-MESSAGE
- A code is never reused and its meaning never changes; retire it instead
- Messages say what was found and where: `` `{id}` is `Uuid` in the layout but `String` in `load` ``, not "type mismatch"

## Steps
1. Pick the code. Guard codes follow the layer table in `docs/plan/09-guards-and-quality.md`; runtime codes use the ranges in `docs/plan/07-agent-layer.md` §15.
2. Write `crates/vivuko-diag/codes/<code>.toml`. Required: `code`, `title`, `kind` (`cause` or `symptom`), `severity`, `since`, `summary`. Add `fix` for a code with one obvious fix, or one `[[cause]]` per candidate cause (`id`, `title`, `confirm`, `fix`, optional `example` path to a bad → good example). Add `verify`, `related` and `[[forbidden_fix]]` entries for the fixes that only hide the problem. Copy `crates/vivuko-diag/codes/G1-RULE-ENTRY.toml` as a template.
3. Emit it: `Diagnostic::error(code, message)` or `Diagnostic::warn`, then `.at(Location::new(file, line, col))` and `.with_fix(Fix::command(..))` or `Fix::manual(..)` when the fix depends on the finding. Inside `vivuko-diag`, add a constant to `pub mod codes` in `crates/vivuko-diag/src/lib.rs`.
4. Test that it fires: a unit test next to the emitting code asserts the code and the exact message for one bad input, and no diagnostic for the good one.
5. Run `cargo nextest run -p xtask`: `every_emitted_code_has_a_registry_entry` scans `xtask/src`, `crates/vivuko-diag/src`, `crates/vivuko/src` and the ast-grep rule ids.
6. Run `cargo xtask guard --fast`, fix every error, re-run until clean.

## Never
- emit a code from a doc comment or a test only to satisfy the scan; the scan skips both on purpose
- hand-write `kind` or `title` on a diagnostic: the registry owns them
- reword a registry entry to dodge G1-DIAG-MESSAGE with a synonym of the stock phrase; name the item instead
