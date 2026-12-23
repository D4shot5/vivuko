---
id: ADR-0003
title: Keep the first browser script under 2 KB and load the rest on demand
status: accepted
date: 2026-12-16
owner: "@D4shot5"
review_by: 2027-03-19
revisit_when: runtime-js v1 passes 2,048 bytes, or a browser in T15 fails a navigation or form test
---

# ADR-0003: Keep the first browser script under 2 KB and load the rest on demand

## Context

Spike S3 ([§25.4](../plan/11-build-kit.md#254-spikes-unknowns-first-with-fallbacks-decided-in-advance)) asks whether form
interception, partial swaps and navigation fit in 2,048 bytes, minified and gzipped. The prototype is in
[`docs/spikes/browser-runtime`](../spikes/README.md#browser-runtime) and is built with rolldown 1.5.0.

| What the page loads first | Bytes |
|---|---|
| everything v0.2 plans, in one file | 2,155 |
| the same with form sending and form restore on demand | 1,737 |
| v0.3 with view transitions and signals, in one file | 2,677 |
| v0.3 with form sending, form restore and signals on demand | 1,894 |

Everything v0.2 plans: form interception, partial swaps, navigation, scroll and focus, pending state, prefetch on intent and in the viewport,
screen-reader announcements, and version skew with form restore. Loaded on demand: the `history` fallback 606, form sending 437, form restore
401, signals 720.

A first, tersely written prototype fitted v0.2 into one file of 1,997 bytes. Written the way we write real code, it doesn't fit.

The v0.2 and v0.3 versions with files on demand passed 24 browser tests in Chromium 158, Firefox 159 and WebKit 27.2, each with the
Navigation API and with it removed. Links and forms also worked with JavaScript off. The tests cover scroll and focus, Back and Forward, fast
clicks, double submits, a deploy between page load and click, lost connections, a form file that can't be loaded, and form fields named
`action` or `method`.

What these numbers don't show:

- View transitions and signals were measured, not tested in a browser.
- The server is a small stand-in, not Vivuko. WebKit is Safari's engine, not Safari itself.

## Decision

1. The first script stays at or under 2,048 bytes, minified and gzipped, in every release. T12 enforces it.
2. Navigation is built on the `navigate` event. The `history` fallback is a separate file that only older browsers load.
3. Only links and GET forms rendered by the framework are intercepted; the `Link` component marks them with `data-nav`. Plain links load normally.
4. A partial response is HTML. Each top-level element replaces the element with the same `id`, or fills the `vivuko-outlet` element with the same
   `name`. `X-Vivuko-Location` asks for a navigation, `X-Vivuko-Reload` for a full load.
5. Sending a form, restoring a form and, from v0.3, signals are files of their own, loaded when a page needs them. If the form file can't be
   loaded, the browser submits the form itself.

## Alternatives considered

- Intercept every link on the same site: after a link to a plain file, Back changed the address but kept showing the file in Chromium and
  WebKit, because both history entries belonged to the same document.
- Raise the budget to 3 KB and load navigation later (the planned fallback): not needed.
- One file for everything: 107 bytes over the budget in v0.2, and 629 in v0.3.

## Consequences

- v0.2 has about 300 bytes to spare and v0.3 about 150. A new feature in the first script has to fit or go into its own file.
- The first form a visitor sends waits for one more small file. Fetching it early, when the page is idle, is left to v0.2.
- Every POST carries an `Idempotency-Key`, and passwords, files and hidden fields are never stored when a form is restored.
- The fallback doesn't intercept GET forms; they load a full page there.
- A browser that has the Navigation API but doesn't report which link was clicked still intercepts plain links, with the Back problem above.
- Still open for v0.2: the signed-off wire format (`docs/spec/nav.md`).
- The prototype and its tests are the starting point for runtime-js v1 and for T14 and T15.

## Fallback

If the first script can't stay under 2,048 bytes, the planned fallback applies: a 3 KB budget, with navigation in a file of its own.
