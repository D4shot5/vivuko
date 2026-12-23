# Workflow

How a change gets from a request to `main` in this repo. These pages hold the rules and the reasons. The skills in
[`.agents/skills/`](../../.agents/skills) hold the steps and link back here. [AGENTS.md](../../AGENTS.md) holds the rules that
fail the build; nothing here loosens them.

## Who reads what

| Page | Read it when |
|---|---|
| [protocol.md](protocol.md) | you manage a change: phases, delegation, briefs, reports, git, compaction |
| [lanes.md](lanes.md) | you split work or pick checks: the lanes, their checks, their risk, the risk card |
| [testing.md](testing.md) | you write or review a test, or fix a bug |
| [guards.md](guards.md) | a guard finding blocks you, or you add a rule |
| [docs.md](docs.md) | you write or move a doc, an ADR or a README line |
| [../development/setup.md](../development/setup.md) | you set up a machine |

## Roles

| Role | Who | Does | Never |
|---|---|---|---|
| owner | the human maintainer (CODEOWNERS) | sets the goal, approves protected paths, says when to commit, push, open and merge a PR | is bypassed by a summary or a green check |
| manager | the main agent session | plans, splits work into lanes, writes briefs, reviews every diff, runs the final checks, reports to the owner | implements more than a tiny edit itself |
| writer | [`lane-writer`](../../.claude/agents/lane-writer.md) subagent | changes the files its brief names, runs the brief's checks, reports | touches files outside its brief, or git |
| verifier | [`verifier`](../../.claude/agents/verifier.md) subagent | reviews a risky change cold, from the claim and the paths, and tries to break it | reads the manager's reasoning first, or fixes what it finds |
| scout | [`scout`](../../.claude/agents/scout.md) subagent | finds code, lists uses, answers a narrow lookup | writes files |

Scripts do bulk work: a mechanical edit across many files is a script the manager reviews, not a hundred tool calls.

## The rules in brief

- The manager reviews and decides; subagents implement. Only a tiny edit or a handful of calls stays with the manager.
- Every dispatch names a model and an effort level ([protocol](protocol.md#model-and-effort)).
- Save tokens by cutting waste, never judgement: short outputs, long logs to a file, no file read twice, no polling.
- A brief can be done in the tree as it is. Check it before it goes out.
- A failed or skipped check is reported as failed or skipped. A workaround leads the report. A check is never silenced.
- Subagents make no git change. Commit, push, PR and merge happen only on the owner's word.
- State lives in git and files, not only in the chat, so compaction is safe.
- A risky change gets a cold review by the verifier ([lanes](lanes.md#risk-card)).
- The root README stays true. Unbuilt things are marked as planned.

## The skill for each step

| Step | Skill |
|---|---|
| decide direct or delegate, brief, pick model, review | [`fw-dispatch`](../../.agents/skills/fw-dispatch/SKILL.md) |
| check your own work before you report | [`fw-before-report`](../../.agents/skills/fw-before-report/SKILL.md) |
| fix a bug with a failing test first | [`fw-fix-bug`](../../.agents/skills/fw-fix-bug/SKILL.md) |
| add or change a diagnostic code | [`fw-add-diag-code`](../../.agents/skills/fw-add-diag-code/SKILL.md) |
| add, promote or retire a guard rule | [`fw-add-guard-rule`](../../.agents/skills/fw-add-guard-rule/SKILL.md) |
| add or change a `schemas/*.v1.json` format | [`fw-add-wire-format`](../../.agents/skills/fw-add-wire-format/SKILL.md) |
| run a spike and record it | [`fw-spike`](../../.agents/skills/fw-spike/SKILL.md) |
| write or move a doc | [`fw-docs`](../../.agents/skills/fw-docs/SKILL.md) |
| commit, open the PR, watch CI, merge on the owner's word | [`fw-ship-pr`](../../.agents/skills/fw-ship-pr/SKILL.md) |
| terse replies, commits or reviews, on request | [`fw-caveman`](../../.agents/skills/fw-caveman/SKILL.md), [`fw-caveman-commit`](../../.agents/skills/fw-caveman-commit/SKILL.md), [`fw-caveman-review`](../../.agents/skills/fw-caveman-review/SKILL.md) |

The plan's version of this kit is [§25.3](../plan/11-build-kit.md#253-agent-kit-for-the-framework-repo).
