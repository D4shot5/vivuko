---
id: ADR-0004
title: Build the agent surface first and the web UI second
status: accepted
date: 2026-12-23
owner: "@D4shot5"
review_by: 2027-06-23
revisit_when: v0.1 misses its exit by more than two weeks, or in the first two releases with evals fewer than half of the agents given the add-a-tool task end up calling the tool on /mcp
---

# ADR-0004: Build the agent surface first and the web UI second

## Context

The plan was agent-first in its goal ([D31](../plan/00-overview.md#3-decisions)), but not in its schedule. Agents could build an app
through the dev MCP from v0.1. An app could offer its own functions to agents, with `#[tool]` on `/mcp`, only from v0.3 in week 23, after
pages, forms and login. The README described the framework as made for humans and AI agents alike.

On 2026-12-23 the owner decided that the framework is agent-first: MCP, tools and skills. This record says what that means for the design
and the schedule. Nothing in v0.1 is built yet, so moving work between milestones costs no rework.

## Decision

1. The primary user is the agent, as builder and as caller. People set goals, approve what must not be automatic, and use the apps through
   the web UI. This is [D33](../plan/00-overview.md#3-decisions).
2. One function, many surfaces. A server function is written once; the MCP tool, the RPC endpoint and the page are views of it, and the tool
   comes first. When a design trades the two, the agent's path wins, except where it would weaken a protection or a human approval.
3. A feature is done only when an agent can use it without reading the framework's source: reachable through MCP or a `--json` command,
   taught by a skill, and with codes and fixes for its failures.
4. `#[tool]`, `/mcp`, their guard rules and the skill `vivuko-server-fns-tools` move from v0.3 to v0.1. v0.1 is done only when an agent has
   added a tool through the dev MCP and an MCP client has called it. The idempotency table and the framework migrations it needs come along
   from v0.2, because a retried tool call must not run twice.
5. A tool on a function marked destructive does not compile until `confirm` ships in v0.3 (`S0304`). From the week CI checks tool scopes, it also
   checks changes to the list of approved scopes, so an agent cannot approve its own scope. The other limits of `/mcp` before v0.3 are
   in [§11](../plan/04-frontend-and-rendering.md#11-rendering-security-details).
6. To make room, streaming and `vivuko fmt` move from v0.1 to v0.2, and spike S9 from v0.2 to v0.3. Pages, `view!` and forms stay in 1.0.
   The release dates do not change.

## Alternatives considered

- Change the message only: say agent-first and keep the schedule. It costs nothing and keeps the review buffer in v0.1. But the claim would
  be untrue until v0.3, and the tool path would get its first real use after RPC, auth and forms had settled without it.
- Agents only, with no web UI: the smallest framework and the clearest focus, with no `view!`, browser runtime or action grammar to build.
  But people still use the apps, and they need a page to approve what an agent may do. Apps would need a second framework for their pages,
  and the function behind both would be written and guarded twice.

## Consequences

- Good: agents call apps 16 weeks earlier, in development and tests, so evals can measure tools from the first baseline. Scopes, idempotency and untrusted input are
  designed together with RPC, not added to it later.
- Good: a function marked destructive cannot become a tool before its approval flow exists, which is D31 applied. One that nobody marked is
  caught only by its name.
- Bad: v0.1 carries more. It loses its review buffer in week 8, so a slip has less room. What rolls first is in
  [the roadmap](../plan/13-roadmap.md#26-roadmap-1-senior-dev-default-or-2).
- Bad: streaming comes one milestone later. In v0.1 a slow loader delays the whole page, though the page is still correct.
- Bad: until v0.2, agent tokens come from config and `/mcp` rate limits count per instance, so an app with `/mcp` on
  does not start in production. Until v0.3 the audit trail is trace events, not a table.
- Template formatting is not automatic in v0.1.
- One new diagnostic code, `S0304`. No new crates or tools. The skills in v0.1 grow from seven to eight.
