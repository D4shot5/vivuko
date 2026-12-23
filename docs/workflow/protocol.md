# Protocol

How the manager takes a request to `main`. Steps for each phase are in [`fw-dispatch`](../../.agents/skills/fw-dispatch/SKILL.md)
and [`fw-ship-pr`](../../.agents/skills/fw-ship-pr/SKILL.md); this page holds the rules and why they exist.

## Phases

| # | Phase | Who | Ends with |
|---|---|---|---|
| 1 | read the request and the tree | manager, scouts | the goal in one sentence and the paths it touches |
| 2 | plan | manager | lanes ([lanes.md](lanes.md)), a risk level per lane, the checks to run |
| 3 | brief | manager | one brief per lane, checked against the tree |
| 4 | implement | writers | a report per lane |
| 5 | review | manager, verifier for risky lanes | every diff read; findings fixed or reported |
| 6 | final checks | manager | `cargo xtask guard --full` once on the combined tree, the `js/` checks if `js/` changed, with real exit codes |
| 7 | report | manager | the owner knows what changed, what passed, what did not |
| 8 | land | manager, on the owner's word | a squash-merged PR |

## When to delegate

The manager keeps a tiny edit or a lookup of a handful of calls. Anything larger goes to a subagent, because a manager that
implements stops reviewing. A subagent knows only its brief: if you cannot write it clearly, read more first.

## Model and effort

| Work | Agent | Model and effort |
|---|---|---|
| find code, list uses, read a log | `scout` | Haiku, high |
| mechanical or scripted edits that change no behavior and need little reasoning | `lane-writer` | Haiku, high |
| a normal change in one lane | `lane-writer` | Opus, medium; higher when the work needs it |
| hard or risky work | `lane-writer` | Fable, xhigh |
| a cold review | `verifier` | Fable, xhigh |

Fable is kept for the harder tasks. Hard means an open design question, a macro, concurrency, or a bug whose cause is unknown; risky
is a yes on the [risk card](lanes.md#risk-card). When Fable is at its usage limit, Opus at xhigh takes over and the report says so.
Haiku always runs at high, Opus never under medium, and Sonnet is not used. Max effort only when the owner asks.

The presets hold the defaults (`lane-writer`: Opus, medium). The dispatch names another model and effort when the table says so.

## Brief contents

1. **Goal:** one sentence.
2. **Paths:** the exact files or folders the agent may change.
3. **Facts:** what is known, as `path:line`, so the agent does not rediscover it.
4. **Limits:** no git writes, what not to touch, whether builds are allowed.
5. **Acceptance:** one command and the result that means done.
6. **Stop rule:** two failed attempts at the same error, then report.
7. **Report shape:** see [below](#report-shape); usually at most 250 words.

Before sending, check that every path exists or is meant to be new, every fact is current and the acceptance command runs here.

## Parallel work on a shared machine

- Readers run in parallel freely.
- Writers run in parallel only on disjoint files. Two writers on one file is a merge you do by hand.
- One heavy build at a time (`cargo xtask guard --full`, a workspace build, the rebuild benchmark): two share `target/` and the
  CPU, and both get slow.
- Never stop a process you did not start.

## Subagent limits

- No git writes: no add, commit, stash, checkout, reset or push.
- No edits outside the brief's paths, and no edits to protected paths ([AGENTS.md](../../AGENTS.md#protected-paths-human-review-codeowners)) unless the brief says so.
- No loosening of a lint, rule, threshold or test to make a change pass.
- Long logs go to a file in the scratch folder; the report quotes the lines that matter.
- Near 150k tokens of context, an agent stops and hands over in a report.

## Bail words

A writer that cannot finish stops early and says why in one word, so the manager can route the report without rereading it:

| Word | Means |
|---|---|
| `ambiguous` | the brief has no goal, no paths or no acceptance test |
| `too-big` | the change needs a file outside the brief's paths |
| `blocked (<reason>)` | the stop rule fired, a tool or hook refused, or the brief cannot be done in this tree |

A question only the owner can answer goes in `notes`; the manager asks it. Nothing is guessed.

## Report shape

The writer's report, after the [`fw-before-report`](../../.agents/skills/fw-before-report/SKILL.md) checklist:

```text
status: done | partial | blocked (<reason>)
workarounds: <each one, or none>
changed: <every path git status shows for this lane>
checks: <command> -> exit <n> | not run (<reason>)
items: <brief item>: done | not done (<reason>)
notes: <wrong facts in the brief, anything the manager must decide>
```

Workarounds come first because they are the part most likely to hide a problem. The scout and the verifier have their own output
shapes in their agent files. A summary is not proof: the manager reads `git status` and `git diff` against the brief.

## Loop rule

If a round fails, find the shared cause before the next round. Sending the same brief again buys the same failure. Usually the
cause is in the brief (a wrong fact, a missing limit) or in the tree (a tool missing, a stale lock), not in the agent.

## Git

- Work on a branch, never on `main`. Build on the owner's uncommitted work; never undo it.
- Commit messages follow Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`). A bug fix carries `Fixes-Bug: BUG-NNNN`.
- Commit, push, PR and merge happen only on the owner's word, given for that action.
- `main` takes squash merges only, needs the six required CI checks green and an up-to-date branch. A PR overtaken by another
  merges `main` in and reruns CI. `gh pr checks` shows the state.
- Merge with `gh pr merge --squash --match-head-commit <sha>`, so a push after review cannot slip in. Never bypass protection.
- The deny rules in `.claude/settings.json` catch the usual spellings of a force push and a skipped hook. They are a tripwire, not a
  guarantee: branch protection and CI are what enforce it.

## Safe compaction

A long session gets compacted, and the summary can be wrong. So:

- State lives in git, in files and in the task's record, not only in the chat.
- After compaction, compare the summary with `git status`, the branch and `gh pr list`. Where they disagree, git wins.
- A question still waiting for the owner is still waiting. Compaction is never a yes.
