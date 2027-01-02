# Vivuko docs

Two kinds of docs live here. [`plan/`](plan/README.md) says what will be built and when. Every other folder says how the repo
works today, or records why, and only claims what exists in the tree. When the two disagree, the code is right and the doc gets fixed.

## Folders

| Folder | Holds | Changes when |
|---|---|---|
| [`plan/`](plan/README.md) | the target design, the roadmap and the week-by-week schedule, with permanent § numbers | a decision or a milestone moves |
| [`workflow/`](workflow/README.md) | how changes are made: roles, the protocol, lanes, tests, guards, docs | the way we work changes |
| [`development/`](development/setup.md) | setting up a machine and running the checks | a tool, a pin or a command changes |
| [`architecture/`](architecture/overview.md) | the code that exists today and how its parts connect | a crate, a check or a format lands |
| [`decisions/`](decisions/README.md) | ADRs: why a decision was made, with a date to review it | a decision is made or replaced |
| [`bugs/`](bugs/README.md) | one record per bug that reached `main` | such a bug is found or fixed |
| [`spikes/`](spikes/README.md) | prototypes behind ADR-0002, ADR-0003, ADR-0005 and ADR-0006, code that is never shipped | a spike runs, or the real code replaces one |

Outside `docs/`:

| Path | Holds |
|---|---|
| [`AGENTS.md`](../AGENTS.md) | the rules that fail the build, protected paths, the fix protocol; read it first |
| [`.agents/skills/`](../.agents/skills) | step-by-step skills (`fw-*`), one source for every agent tool; each links back to the doc that holds its why |
| [`.claude/agents/`](../.claude/agents) | the subagents: `lane-writer`, `verifier`, `scout` |

## Start here, by role

| You are | Read, in this order |
|---|---|
| a new contributor | [setup](development/setup.md), [AGENTS.md](../AGENTS.md), [architecture](architecture/overview.md) |
| the main agent session (manager) | [workflow](workflow/README.md), [protocol](workflow/protocol.md), [lanes](workflow/lanes.md) |
| a writer subagent | your brief, then [testing](workflow/testing.md), [guards](workflow/guards.md) and the skill the brief names |
| a verifier | [the risk card](workflow/lanes.md#risk-card), [testing](workflow/testing.md) |
| reviewing the design | [plan index](plan/README.md), [00 Overview](plan/00-overview.md), [02 Architecture](plan/02-architecture.md) |
| tracking progress | [13 Roadmap](plan/13-roadmap.md), [15 Release Matrix](plan/15-release-matrix.md) |

## Start here, by question

| Question | Answer |
|---|---|
| How do I install the tools at the pinned versions? | [development/setup.md](development/setup.md) |
| What does `cargo xtask guard` run, and how do I read a finding? | [workflow/guards.md](workflow/guards.md) |
| Which checks does my change need? | [workflow/lanes.md](workflow/lanes.md) |
| What must a test prove? How do I fix a bug? | [workflow/testing.md](workflow/testing.md) |
| When do I hand work to a subagent, and what goes in the brief? | [workflow/protocol.md](workflow/protocol.md) |
| Where does a fact go, and how is a doc written? | [workflow/docs.md](workflow/docs.md) |
| Which crates exist and who may depend on whom? | [architecture/overview.md](architecture/overview.md) |
| Why was something decided? | [docs/decisions/](decisions/README.md) |
| What ships in which release? | [plan/15-release-matrix.md](plan/15-release-matrix.md) |
| What does a plan section number mean? | [the § map](plan/README.md#-map) |
