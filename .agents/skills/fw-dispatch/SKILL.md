---
name: fw-dispatch
description: Use when you manage a change in this repo and decide whether to do it yourself or hand it to a subagent, write the brief, pick model and effort, then review what comes back. Not for the writer's own self-check (fw-before-report), shipping the result (fw-ship-pr), or a lookup you can do in a few calls.
metadata:
  vivuko-version: "0.0"
  skill-version: "1"
---

# Dispatch a change

You plan, brief, review every diff and run the final checks. Subagents implement; scripts do bulk work.
The why and the full rules: [`docs/workflow/protocol.md`](../../../docs/workflow/protocol.md) and [`docs/workflow/lanes.md`](../../../docs/workflow/lanes.md).

## Steps
1. **Direct or delegate.** A tiny edit or a handful of tool calls: do it yourself. Else delegate.
2. **Split into lanes.** Readers run in parallel freely. Writers only on disjoint files. One heavy build at a time on a shared machine.
3. **Check the brief against the tree.** Paths exist or are meant to be new, `path:line` facts are current, the acceptance test can run here.
4. **Pick agent, model and effort** from the table in [`docs/workflow/protocol.md`](../../../docs/workflow/protocol.md#model-and-effort). A yes on the [risk card](../../../docs/workflow/lanes.md#risk-card) makes the change risky.
5. **Send.** Parallel agents go in one message.
6. **Review the diff yourself.** `git status` and `git diff` against the brief, item by item. A workaround or a skipped check is an open problem, not a pass.
7. **Cold review** by `verifier` for every risky change. Give it the claim and the paths, not your reasons.
8. **Final check** once, on the combined final tree: `cargo xtask guard --full`, and the `js/` checks when `js/` changed. Report real exit codes.
9. **A failed round:** find the shared cause before the next one.

## Brief template
```
goal: <one sentence>
paths: <exact files or folders the agent may change>
facts: <path:line> <what is true there>
limits: no git writes; <what not to touch>; <builds allowed or not>
accept: <one command and the exit or output that means done>
stop: two failed attempts at the same error, then report
report: files changed, checks with exit codes, items not done, workarounds first
```

## Never
- let a subagent commit, push, stash, reset or check out
- take an agent's summary as proof: read the diff
- let an agent run on past about 150k tokens of context: it hands over in a report
