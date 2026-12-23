---
name: fw-spike
description: Use when an unknown blocks the plan and you run a spike to answer it, from the question through the ADR and the prototype in docs/spikes/. Not for building the real code after the decision, benchmarks that stay in the product, or editing an ADR's wording alone (fw-docs).
metadata:
  vivuko-version: "0.0"
  skill-version: "1"
---

# Run a spike

A spike answers one question with a number, then the result becomes an ADR. The table of spikes and their budgets is §25.4 of [`docs/plan/11-build-kit.md`](../../../docs/plan/11-build-kit.md#254-spikes-unknowns-first-with-fallbacks-decided-in-advance).

## Before you start
- **One question.** Write it as one sentence with a yes or no answer.
- **A number that decides.** The pass mark is a measured value (bytes, milliseconds, a count), fixed before the first run.
- **A fallback chosen in advance.** Write what the plan does if it fails, so a fail is not a crisis.
- **A time box.** At most two days.

## Steps
1. Build the prototype in `docs/spikes/<name>/`. It stays outside the workspace and CI and nothing depends on it.
2. Test the real thing: clean, readable code as the product would have it, not a terse sketch that wins by cutting corners.
3. Measure fairly. Benchmarks interleave the variants run by run, on the same machine, and report the spread, not one best run.
4. Keep the inputs as data (fixtures, a JSON list of cases) so the run can be repeated.
5. Write the ADR in `docs/decisions/` from `docs/decisions/TEMPLATE.md`: question, pass mark, what was measured, the decision, `review_by` and `revisit_when`. G1-ADR-ENTRY checks it.
6. Add the spike to the table in `docs/spikes/README.md` with how to rerun it.
7. Correct the plan and the root `README.md` where the result changes them (fw-docs): the §25.4 row gets its result and ADR link.

## After
The real code is written new. Delete the spike once its tests have moved into the product.

## Never
- move the pass mark after seeing the number
- report a pass from a single run of a benchmark
- let a crate depend on anything in `docs/spikes/`
