---
name: fw-ship-pr
description: Use when a change in this repo is done and reviewed and the owner wants it committed, pushed, opened as a pull request, watched through CI or merged. Each outward step waits for the owner's word. Not for writing the change (fw-dispatch), the commit message wording alone (fw-caveman-commit), or subagents, which make no git changes.
metadata:
  vivuko-version: "0.0"
  skill-version: "1"
---

# Ship a pull request

Commit, push, PR and merge happen only on the owner's word, one step at a time. A yes for one step is not a yes for the next. The checks and what they cover: [`docs/workflow/guards.md`](../../../docs/workflow/guards.md).

## Steps
1. **Branch.** On `main`, make a branch first: `git switch -c <type>/<slug>`. Build on what the tree holds; never undo someone else's uncommitted work.
2. **Full guard.** `cargo xtask guard --full` exits 0. A tool pin mismatch (G0-TOOL-PIN) is fixed by installing the pinned version, not by editing the pin.
3. **js checks when `js/` changed.** From `js/`: `bunx bun@1.4.5 install --frozen-lockfile`, `bunx bun@1.4.5 run lint`, `bunx bun@1.4.5 run typecheck`, `bunx bun@1.4.5 test`. The pin keeps `js/bun.lock` from being rewritten.
4. **Review the staged diff.** `git diff --cached`: only the files of this change, no secrets, no local settings file.
5. **Commit** (owner's word). Conventional Commits; the why in the body. Keep trailers such as `Fixes-Bug: BUG-NNNN`.
6. **Push and open the PR** (owner's word). `gh pr create` with what changed, why, and the checks you ran with their exits.
7. **Watch CI.** `gh pr checks <number>`; wait for it to finish, don't poll in a loop. A red check: read its log, fix the cause on the branch, push again.
8. **Overtaken by `main`?** Merge `main` into the branch, rerun the checks, push.
9. **Merge** (owner's word), only with every required check green:
   ```sh
   gh pr merge <number> --squash --match-head-commit <sha>
   ```
   `<sha>` is the head you saw green, so a later push cannot slip in.

## Never
- push, open, merge or force push without the owner's word
- bypass branch protection or skip hooks with `--no-verify`
- merge with a check red, pending or skipped
- take a compacted summary as the owner's yes: a question still open is still open
