---
id: ADR-0006
title: Build each route group as its own crate in development
status: accepted
date: 2026-12-24
owner: "@D4shot5"
review_by: 2027-03-24
revisit_when: the bench machine repeats the run, the dev binary no longer has to be rebuilt on every route edit, or a real app with groups misses a limit below
---

# ADR-0006: Build each route group as its own crate in development

## Context

Spike S4 ([§25.4](../plan/11-build-kit.md#254-spikes-unknowns-first-with-fallbacks-decided-in-advance)) asks how fast one route edit is in an
app with 200 routes. The pass line was fixed in `tasks/v0.1/spike-route-codegen.toml` before the run: a route edit within the budget of
[ADR-0001](0001-dev-rebuilds.md) (text and logic under 3 s), and a type change under 3 s with route groups as crates.

The test app has 200 route files in 10 folders. All of them use a shared database handle, domain types, a layout and typed links. The same
files were built in three layouts:

- `single`: one crate. Its build script writes one module per route.
- `groups`: the shared code and the typed links in a library, one crate per top-level route folder above it, and a small binary on top. A
  tool that stands in for `vivuko dev` writes the crates and touches a generated file only when its text changes.
- `groups-scan`: the same split, with a build script in every crate in place of the tool.

Seconds from saving the file to the first response, median of 10 edits, Rust 1.100.0. Windows links the framework as a dylib with
`rust-lld`, Linux links statically, as ADR-0001 decided.

| Windows | Text | Logic | Struct field | Param type | New route | Shared type |
|---|---|---|---|---|---|---|
| `single` | 5.39 | 5.29 | 13.80 | 8.29 | 29.40 | 11.11 |
| `groups` | 3.33 | 3.33 | 4.38 | 5.66 | 7.73 | 9.89 |
| `groups-scan` | 4.13 | 4.18 | 5.38 | 4.98 | 7.09 | 7.69 |

| Linux | Text | Logic | Struct field | Param type | New route | Shared type |
|---|---|---|---|---|---|---|
| `single` | 3.88 | 3.78 | 10.81 | 5.82 | 25.09 | 10.47 |
| `groups` | 1.05 | 1.01 | 1.81 | 1.84 | 4.34 | 6.96 |
| `groups-scan` | 2.86 | 1.45 | 2.27 | 2.05 | 4.27 | 3.72 |

**Linux passes with `groups`. Windows fails:** text and logic edits miss 3 s by 0.33 s, a type change by 1.38 s. The fastest of the 10
runs misses it too, on all three edits (3.19, 3.29 and 4.25 s).

What these numbers don't show:

- They come from one workstation (i7-11700; Linux in Docker on the same machine) that other programs used at the same time, not from the
  bench machine.
- On Linux 53 of the 180 samples took more than 1.5 times the fastest run of their row, up to 57 s. They came in short bursts that often hit
  several layouts in the same round, so outside load is the likely cause; it wasn't proven. For `groups`, 10 text, 9 logic, 8 struct and
  7 param runs of 10 lie within 0.2 s of the fastest. The two medians 6.96 (`groups`, shared type) and 2.86 (`groups-scan`, text) are inflated by
  such bursts: half of the runs behind them took about 3.6 s and 1.4 s.
- Four of the 60 Windows samples of `single` come from a trial run without the other layouts.
- macOS, release builds, `view!` and `query!` weren't measured.

Where a text edit goes on Windows with `groups`, from cargo's own timing of 5 edits: half into compiling and linking the small binary, a
third into the route group, the rest into cargo's checks.

## Decision

1. In development every top-level folder of `src/routes` is built as its own crate, above one library with the app's shared code and the typed
   links. `vivuko dev` does the split. The user keeps one app with one `src/routes`.
2. `vivuko dev` writes the generated files itself, and only when their text changes. Build scripts per group cost 0.8 s more on the most
   frequent edits on Windows.
3. The goal stays under 3 s for text, logic and type edits. Linux meets it, and there it is the limit.
4. On Windows the goal is not met. Until it is, the limits there are under 4 s for text and logic edits and under 6 s for type changes, the
   type limit ADR-0001 already has.
5. The next thing to try on Windows is the binary, the largest part: keep it from being rebuilt when only a route group changed.

This replaces points 4 and 5 of ADR-0001. Its points 1 to 3 still hold.

## Alternatives considered

- The fallback fixed in advance, one generated module per route group in one crate. The closest layout measured is `single`. It takes 13.80 s
  for a type change on Windows and 10.81 s on Linux. ADR-0001 allows 6 s, so the fallback doesn't hold the budget it was meant to protect.
- `groups-scan`: faster on Windows when a param, the route tree or a shared type changes, slower on the edits people make most.
- Leave the limit at 3 s on Windows and call it missed: a check that is always red tells nobody when it gets worse.

## Consequences

- Typed links live in the shared library, so groups can link to each other without a cycle. A type used as a route param has to live in the
  shared code too, not in the route file. `vivuko check` has to say so.
- `route-codegen` has to give its output per group, and the source map of the generated router (ADR-0005, proposed) covers every generated
  crate.
- A change to a shared type still rebuilds every group that uses it: 7.6 to 12.0 s on Windows.
- Markup hot reload (v0.2) matters more on Windows, because text edits then need no rebuild.
- The prototype and the benchmark are in [`docs/spikes/route-codegen`](../spikes/README.md#route-codegen).

## Fallback

If the split causes trouble in real apps, an app goes back to one crate, with the rebuild times of `single` above. The route files are the
same in both, so nothing in the app changes.
