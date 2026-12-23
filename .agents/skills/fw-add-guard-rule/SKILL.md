---
name: fw-add-guard-rule
description: Use when adding, refining, promoting or retiring a guard rule, an ast-grep rule in .vivuko/guard/rules/ or an xtask check that judges code. Not for wrapping an outside tool (pin it in .vivuko/guard/tools.toml) or for adding a code that is not a guard rule (fw-add-diag-code).
metadata:
  vivuko-version: "0.0"
  skill-version: "1"
---

# Add or change a guard rule

Every rule is data in `.vivuko/guard/rules.toml` (§23 lifecycle: proposed → shadow → enforced → retired).
Findings of shadow and proposed rules are warnings and never block.

## Rules (guards enforce these)
- Each `.vivuko/guard/rules/*.yml` has a `rules.toml` entry; `severity: error` for `enforced`, `severity: warning` for `shadow` and `proposed`; a retired rule's file is deleted → G1-RULE-ENTRY
- An enforced entry names `evidence` that exists: a report, a test or a `https://` link to the PR that shows a real catch → G1-RULE-ENTRY
- At most 70 enforced core rules in G3 to G8, 15 per extension `pack` → G1-RULE-ENTRY
- Every rule fixture flags all its `invalid` cases and none of its `valid` ones → G3-RULE-TEST
- The rule id has a registry entry → G1-DIAG-ENTRY

## Steps
1. Write the rule in `.vivuko/guard/rules/<name>.yml`: `id`, `language`, `severity: warning`, `message` (what was found and what to do), `rule`. Copy `.vivuko/guard/rules/workaround.yml`.
2. Write `.vivuko/guard/rule-tests/<name>-test.yml` with `id`, at least two `valid` and two `invalid` snippets; include the near misses the rule must not flag.
3. Add the registry entry `crates/vivuko-diag/codes/<id>.toml` (see fw-add-diag-code), with a `[[forbidden_fix]]` for the usual way around the rule.
4. Add a `[[rule]]` to `.vivuko/guard/rules.toml`: `id`, `state = "shadow"`, `owner`, `since`, `review_by` six months out, `rationale`, `fp_budget`.
5. Run `cargo xtask guard --full`: the rule runs, its fixtures pass, and its findings show as warnings.
6. Promote later, in its own PR: `state = "enforced"`, `severity: error`, `evidence` pointing at the real catch, FP rate under `fp_budget`.

## Never
- start a new rule as `enforced`, or set a rule to `shadow` or `retired` so a change passes: a state change is a guard change and needs human review
- loosen a pattern, a threshold or a severity to make code pass; fix the code
- point `evidence` at any file that happens to exist
