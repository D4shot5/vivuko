---
name: fw-fix-bug
description: Use when you fix a bug in the framework, xtask, the guards or js/: a wrong result, a crash, a check that let a bad change through. Covers the failing test, the class sweep and the bug record. Not for new features, adding a guard rule on its own (fw-add-guard-rule), or a failing check on your own unmerged change.
metadata:
  vivuko-version: "0.0"
  skill-version: "1"
---

# Fix a bug

A fix is a test that failed, a cause, and a check that stops the whole class. The why: [`docs/workflow/testing.md`](../../../docs/workflow/testing.md).

## Steps
1. **Reproduce.** Find the smallest input that shows the bug. Write down what you saw and what was expected.
2. **Failing test first.** Write the test at the lowest layer that can show it (unit next to the module, doctest, `js/tests/`). Run it and see it fail for the bug's reason, not a typo.
3. **Find the cause.** Read the code path until you can say why it breaks. A fix without a cause is a guess.
4. **Sweep the class.** Grep for the same pattern elsewhere: the same call, the same unchecked case, the same copied rule. Fix each hit or list it in the report.
5. **Fix the cause.** Never silence the check, narrow the assertion or skip the case.
6. **See the test pass**, then run `cargo xtask guard --fast` and the touched crate's tests.
7. **Reached `main`?** Then it gets a record, see `docs/bugs/README.md`:
   ```sh
   cargo xtask bug new "<title>" --found-by <dogfood|user|audit|eval> --class <kebab-case> --layer <layer>
   ```
   `--layer` is the cheapest layer that should have caught it. G1-BUG-ENTRY checks the file.
8. **Close the gap at that layer.** Add the check that would have caught it there: a test, a clippy lint, an ast-grep rule in shadow (fw-add-guard-rule), a schema rule. Fill `fixed_by` with the files of that check.
9. **Commit** with a `fix:` subject and a `Fixes-Bug: BUG-NNNN` trailer when there is a record (fw-ship-pr).

## Never
- write the test after the fix and assume it would have failed
- fix one site and leave the class
- file a bug record for a fault on a branch that never reached `main`
