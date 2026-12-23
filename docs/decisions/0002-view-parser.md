---
id: ADR-0002
title: Parse view! with rstml and our own control flow
status: accepted
date: 2026-12-16
owner: "@D4shot5"
review_by: 2027-02-05
revisit_when: rstml blocks a syn major, goes unmaintained, or a template error can't be placed on the user's code from our side
---

# ADR-0002: Parse view! with rstml and our own control flow

## Context

Spike S2 ([§25.4](../plan/11-build-kit.md#254-spikes-unknowns-first-with-fallbacks-decided-in-advance)) asks whether `view!` can sit
on `rstml` with errors that point at the user's code. A prototype macro (about 220 lines, rstml 0.13.1, syn 3.0.10, Rust 1.100.0,
Windows) was run against four sets of checks:

| Check | Result |
|---|---|
| 30 templates: text, attributes, `@if` / `@for` / `@match`, components, slots | all render the expected HTML |
| 41 broken templates, each with a marked position | 40 report an error exactly there, 1 on the right line |
| 400 randomly damaged templates | no macro panic |
| 2,030 nested elements with loops; 2,000 flat; 500 levels deep | compile without `#![recursion_limit]`, `cargo check` under 1 s |
| rust-analyzer inside `view!` | hover 6 of 6, go to definition works, completion 13 of 14 |

The plan's setup did not work as written:

- `rstml-control-flow` has no match guards. `n if n > 2 =>` makes the macro panic, and the error covers the whole template.
- `on:click=call(…) => likes` doesn't parse. rstml ends a tag at the first `>`, and `=>` contains one.
- `..attrs` without braces doesn't parse.
- rstml accepts unquoted text, so a typo such as `@while` became page text without an error.
- rstml reports one unclosed tag as four errors, the first of them in the wrong place.

None of this needed a change inside rstml.

## Decision

1. `view!` uses `rstml` unchanged. We don't vendor it.
2. `@if`, `@for` and `@match` are our own rstml custom nodes, with match guards. `rstml-control-flow` is dropped.
3. `vivuko-macros` checks open and close tags itself and reports one error at the tag that is wrong.
4. Text must be quoted. Unquoted text is an error.
5. The syntax follows what the parser can read: `{..attrs}`, and `.result(signal)` in place of `=> signal`. An attribute value that contains
   `>` goes in braces: `hidden={likes > 2}`.
6. Errors come after the template code in the expansion, and half-typed expressions are passed on only to rust-analyzer. Completion depends
   on both.

## Alternatives considered

- Vendor rstml (the planned fallback): not needed, and we would maintain about 4,500 more lines.
- Keep `rstml-control-flow`: it panics on valid Rust patterns, and our replacement is about 60 lines.
- Rewrite `=>` and `..attrs` before parsing: it keeps the old syntax, but has to guess where a tag ends, which is how wrong positions start.

## Consequences

- One dependency less in every user's build.
- The plan's template examples change to the new syntax.
- The 30 good and 41 broken templates become T2 tests, and rust-analyzer gets a test of its own, because completion breaks without any
  compile error when the expansion changes shape.
- Completion doesn't work in an attribute value without braces while it is incomplete (`id=post.`). It works in `id={post.}`.
- Still open: optional props, `S02xx` codes for these errors, `vivuko fmt`, and editors other than rust-analyzer. The prototype is in
  [`docs/spikes/view-macro`](../spikes/README.md#view-macro); the real macro is written new, under our lints, in v0.1.

## Fallback

If a position can't be fixed from our side, vendor rstml (MIT) into `vivuko-macros`, as planned.
