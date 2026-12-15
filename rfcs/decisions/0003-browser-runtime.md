---
id: ADR-0003
title: Keep the first browser script under 2 KB and load the rest on demand
status: proposed
date: 2026-12-16
owner: "@D4shot5"
review_by: 2027-03-19
revisit_when: runtime-js v1 passes 2,048 bytes, or a browser in T15 fails a navigation or form test
---

# ADR-0003: Keep the first browser script under 2 KB and load the rest on demand

## Context

Spike S3 ([§25.4](../../docs/plan/11-build-kit.md#254-spikes-unknowns-first-with-fallbacks-decided-in-advance)) asks whether form
interception, partial swaps and navigation fit in 2,048 bytes, minified and gzipped. The prototype is about 175 lines of TypeScript, built
with rolldown 1.5.0.

| What the page loads first | Bytes |
|---|---|
| forms, swaps, navigation, prefetch on intent, pending state, version skew with form restore | 1,775 |
| the same plus screen-reader announcements and viewport prefetch (everything v0.2 plans) | 1,997 |
| the same plus view transitions and signals with optimistic calls (v0.3), in one file | 2,520 |
| v0.3 with forms, form restore and signals in their own files | 1,662 |

Loaded on demand: the `history` fallback 592, forms 532, form restore 332, signals 733.

The v0.2 set passed 24 browser tests in Chromium 158, Firefox 159 and WebKit 27.2, each with the Navigation API and with it removed. Links
and forms also worked with JavaScript off. The tests cover scroll and focus, Back and Forward, fast clicks, double submits, a deploy between
page load and click, lost connections and form fields named `action` or `method`.

What these numbers don't show:

- View transitions, signals and the on-demand form file were measured, not tested in a browser.
- The server was a small stand-in, not Vivuko. WebKit is Safari's engine, not Safari itself.

## Decision

1. The first script stays at or under 2,048 bytes, minified and gzipped, in every release. T12 enforces it.
2. Navigation is built on the `navigate` event. The `history` fallback is a separate file that only older browsers load.
3. Only links and GET forms rendered by the framework are intercepted; the `Link` component marks them with `data-nav`. Plain links load normally.
4. A partial response is HTML. Each top-level element replaces the element with the same `id`, or fills the `vivuko-outlet` element with the same
   `name`. `X-Vivuko-Location` asks for a navigation, `X-Vivuko-Reload` for a full load.
5. From v0.3, forms, form restore and signals are files of their own, loaded when a page needs them.

## Alternatives considered

- Intercept every link on the same site: after a link to a plain file, Back changed the address but kept showing the file in Chromium and
  WebKit, because both history entries belonged to the same document.
- Raise the budget to 3 KB and load navigation later (the planned fallback): not needed.
- One file for everything in v0.3: 472 bytes over the budget.

## Consequences

- v0.2 has about 50 bytes to spare, so a new feature in the first script has to remove something or go into its own file.
- Every POST carries an `Idempotency-Key`, and passwords, files and hidden fields are never stored when a form is restored.
- The fallback doesn't intercept GET forms; they load a full page there.
- A browser that has the Navigation API but doesn't report which link was clicked still intercepts plain links, with the Back problem above.
- Still open for v0.2: the signed-off wire format (`docs/spec/nav.md`), and native submission when the form file can't be loaded.
- The prototype and its tests aren't in the repository. They are the starting point for runtime-js v1 and for T14 and T15.

## Fallback

If the first script can't stay under 2,048 bytes, the planned fallback applies: a 3 KB budget, with navigation in a file of its own.
