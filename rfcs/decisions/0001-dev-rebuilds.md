---
id: ADR-0001
title: Split the app for fast rebuilds, use the dev dylib on Windows only
status: proposed
date: 2026-12-15
owner: "@D4shot5"
review_by: 2027-02-19
revisit_when: the bench machine (E4) has measured S1 again, or spike S4 shows that route groups can't be separate crates
---

# ADR-0001: Split the app for fast rebuilds, use the dev dylib on Windows only

## Context

Spike S1 ([§25.4](../../docs/plan/11-build-kit.md#254-spikes-unknowns-first-with-fallbacks-decided-in-advance)) asks whether a dev dylib
gets a route edit rebuilt in under 3 s. The plan assumed it would.

The fixture has 50 routes on axum, sqlx and serde, 473 packages in all. "Split" moves the routes into 5 crates of 10. Times are seconds
from saving the file to the first response: the median of 10 edits, Rust 1.100.0, `debug = "line-tables-only"`. All variants took turns on
the same edit, so a slow moment on the machine hit all of them.

| Windows | Text | Logic | Struct field |
|---|---|---|---|
| static | 4.3 | 4.0 | 6.8 |
| dylib | 3.2 | 3.1 | 5.9 |
| dylib, `rust-lld` | 3.1 | 2.9 | 5.7 |
| split, static | 4.4 | 3.6 | 4.6 |
| split, dylib | 3.3 | 2.8 | 3.7 |
| split, dylib, `rust-lld` | 2.9 | 2.8 | 3.7 |

| Linux | Text | Logic | Struct field |
|---|---|---|---|
| static | 1.6 | 1.6 | 4.4 |
| dylib | 1.5 | 1.4 | 3.7 |
| split, static | 1.0 | 1.0 | 1.6 |
| split, dylib | 0.8 | 0.8 | 1.6 |

A Windows DLL can export at most 65,535 symbols. The dylib exports 32,331 with the core features and 62,374 with most batteries, before
jobs, MCP, passkeys and Sentry are added.

What these numbers don't show:

- They come from one workstation (i7-11700, 32 GB; Linux in Docker on the same machine), not the bench machine. On Windows some single runs
  took 10 to 20 s, and 9 times the test stopped waiting for an idle CPU.
- The fixture has no `view!`, no `query!` and no code shared between routes. Editing a shared module rebuilds every group that uses it.
- macOS wasn't measured.

## Decision

1. On Windows, `vivuko dev` links the framework as a dylib and uses `rust-lld`.
2. On Linux, `vivuko dev` builds statically. macOS does the same until it is measured.
3. The dylib contains only the features the app turns on. If it would pass the export limit, `vivuko dev` builds statically and says so.
4. Spike S4 also tests route groups as separate crates, with the app's shared code in a crate below them. Until it passes, an app stays one
   crate.
5. The budget for text and logic edits stays under 3 s. For edits that change a type it is the fallback, under 6 s, until S4 passes.

Release builds stay static everywhere.

## Alternatives considered

- Dylib on every platform: on Linux it saves 0.1 to 0.2 s on text and logic edits. Type changes gain 0.7 s in a single crate, which still
  misses 3 s, and nothing once the app is split. If S4 fails, this is worth another look.
- Split without a dylib on Windows: text edits stay at 4.4 s, because linking takes most of the time.
- No debug info: saves at most 0.3 s with the split dylib on Windows and costs line numbers in panics.
- Splitting every app now: the fixture has no shared code, so the gain in a real app is unproven.

## Consequences

- S1 passes only in part. With one crate, Linux meets 3 s for text and logic edits. Windows meets it for logic and misses text by 0.1 s.
  Type changes miss it on both.
- `vivuko dev` has two ways to link, and CI has to test both.
- S4 decides more than codegen: whether `vivuko new` can create apps that split without extra work for the user.
- The fixture and the benchmark are in [`js/rebuild-bench`](../../js/rebuild-bench/README.md), so the bench machine can repeat S1.

## Fallback

The plan's fallback applies to type changes: a budget under 6 s, with markup HMR carrying the loop. If S4 fails, it stays, and so does the
single app crate.
