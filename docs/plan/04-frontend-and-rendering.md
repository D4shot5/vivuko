# Frontend + Rendering

> TanStack-parity features, SSR / SPA navigation / SSG / ISR / PWA, rendering security.
> Sections: [§9](#9-frontend-features-tanstack-start-parity-), [§10](#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa), [§11](#11-rendering-security-details). Part of the `vivuko` framework plan; index and § map in [README](README.md).

## 9. Frontend Features (TanStack Start parity +)

"Ships" shows 1 dev · 2 devs where they differ ([§26](13-roadmap.md#26-roadmap-1-senior-dev-default-or-2)).

| Area | Feature | Ships |
|---|---|---|
| routing | typed routes, typed search params as URL state, nested layouts, `{id}`, `{rest...}` | v0.1 |
| data | parallel loaders, per-layout error boundaries | v0.1 |
| data | `defer()` + `<Suspense>` streaming | v0.2 |
| data | loader cache, invalidation after actions, **prefetch on intent / viewport** | v0.2 |
| data | **optimistic updates** with rollback | v0.3 |
| nav | SPA navigation on the Navigation API via server-rendered segment partials ([§10](#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa)), **scroll restoration**, **View Transitions API** (reduced motion respected by default, `G4-A11Y-REDUCED-MOTION`), pending UI | v0.2 / v0.3 |
| head | `<Title>`, `<Meta>`, canonical, OG, JSON-LD, per-route merge | v0.1 |
| forms | no-JS forms, progressive enhancement, field errors, same validation both sides | v0.2 |
| rendering | SSR (whole pages in v0.1), streaming SSR (in-order and `async` in v0.2, out-of-order in v0.4; per route, [§10](#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa)), **SSG** `#[page(prerender)]`, **ISR** `#[page(revalidate)]`, `<Deferred>` holes, per-route HTTP cache ([§10](#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa)) | v0.1 / v0.2 / v0.4 |
| offline | **PWA**: manifest, generated service worker, offline route ([§10](#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa)) | v0.5 / v1.1 |
| CSS | suggested path: `theme.toml` tokens + Tailwind v4 standalone + `Variants` / `cn!`; scoped `style!` as escape hatch ([§12](05-ui-and-components.md#12-components--ui-library-shadcn-style)) | v0.2 / v0.4 |
| components | `#[component]`, props, children, slots, attrs, stable ids, behaviors ([§12](05-ui-and-components.md#12-components--ui-library-shadcn-style)) | v0.1 / v0.3 |
| UI library | starter set (5 components) bundled with `vivuko new` | 1.0 |
| UI library | registry + `vivuko ui add`, component waves ([§12](05-ui-and-components.md#12-components--ui-library-shadcn-style)) | 1.1 · 1.0 |
| client | resumable signals + action grammar, TS islands | v0.3 |
| TS interop | generated `sdk.ts` (v0.4) + **TanStack Query hooks** (`useLikeMutation()`) | v0.4; hooks 1.1 · v0.4 |
| editor | rust-analyzer-friendly spans (v0.1); `vivuko fmt` for `view!` (v0.2); VS Code/Zed syntax ext | v0.1 / v0.2; ext 1.1 · v0.5 |

---

## 10. Rendering Modes: SSR · SPA Navigation · SSG · ISR · PWA

### The rule underneath every mode
`view!` templates compile to **Rust render functions that run only on the server**. The browser never renders a template. The ~2 KB runtime swaps HTML, resumes actions and updates signals. Every mode follows from that.

| Mode | Who renders | When | Per route | Ships (1 dev) |
|---|---|---|---|---|
| **SSR** (default) | server | every request | `#[page]` | v0.1 |
| **SPA navigation** | server renders segment partials; runtime swaps them in | link click / prefetch | automatic for `<Link>` | v0.2 |
| **SSG** | server, at build | `vivuko build --prerender` | `#[page(prerender)]` + `#[prerender_params]` | v0.4 |
| **ISR** | server, cached, background re-render | first request, then stale-after-N or on demand | `#[page(revalidate = "60s")]` | v0.4 |
| **SSG + ISR** | build seeds the cache, runtime keeps it fresh | both | `#[page(prerender, revalidate = "1h")]` | v0.4 |
| **PWA** | service worker serves cached pages + assets | offline / flaky network | `Vivuko.toml [pwa]` + `#[page(offline)]` | v0.5 basic, v1.1 offline queue + push |
| Pure client SPA | — | — | not supported by design: server-first, no hydration; client code lives in islands ([§8.3](03-api-and-batteries.md#83-ts-islands-complex-client-logic), [§33.6](17-extensions-motion-3d.md#336-island-kinds-beyond-ts-11)) | — |

### SSR
```
GET /posts/42
 → tower layers (hash-based CSP, compression, deploy-id)
 → loaders: __root ∥ _layout ∥ {id}          tokio::try_join!
 → stream HTML: shell first; each defer() part leaves a placeholder (<?start name> fallback <?end>)
   and arrives later in the same stream as <template for="name"> (out-of-order mode)
 → + <script type="vivuko/state;v=1"> (escaped) + runtime.js (~2 KB)
 → interactive immediately, no hydration
```
HTTP caching per route via `#[page(cache = "…")]`.

### Streaming modes (per route)
| `#[page(ssr = …)]` | What the browser gets | Without JS | Use for | Ships |
|---|---|---|---|---|
| `"in-order"` | HTML in document order; the stream pauses at each `defer()` until it resolves | complete page in every browser | pages that must work without JS (docs, checkout, auth) | v0.2 (default until v0.4) |
| `"async"` | waits for every loader, then sends the whole page | complete page | crawler-critical pages with slow data | v0.2 as a choice |
| `"out-of-order"` | shell first; `defer()` parts fill their placeholders as they resolve (Declarative Partial Updates: `<?start>` / `<?end>` + `<template for>`) | Chromium fills them natively; elsewhere the runtime fills them as an external script, so the CSP stays strict; with JS off in other engines the fallback stays | most pages | v0.4 (default from then) |

- v0.1 doesn't stream: every page renders completely before it is sent, with its loaders still in parallel. That is what `"async"` does, so nothing in v0.1 is less correct; one slow loader delays the whole page.
- `<Title>`, `<Meta>`, canonical and JSON-LD may read only data that's in the shell: reading a `defer()` value is `S0420`, so crawlers always get the head.
- A `defer()` fallback is usable content (a skeleton plus a text summary or a link), never an empty box.
- The markup is framework output, not app code, so a change to the still-volatile Declarative Partial Updates spec is a framework patch; the runtime fill is on the fallback sunset list ([§24.2](10-stability-and-evergreen.md#242-platform-first-with-fallbacks-that-expire)).

### SPA navigation protocol (server-rendered partials)
```
click <Link to=routes::posts::id(43)>
 → runtime: GET /_nav/posts/43?l=<hash of current layout chain>
     X-Vivuko-Deploy: <deploy-id>
 → server: re-runs only loaders of segments that changed
           renders only those segments
 → response (Content-Type: text/vnd.vivuko.nav):
     segment HTML per <vivuko-outlet> + state patch + head patch (<Title>, <Meta>)
 → runtime: swap into the matching <vivuko-outlet>
            Navigation API `navigate` event commits /posts/43 · scroll restoration · View Transitions
            (small `history` fallback until the Navigation API is Widely available, §24.2)
```
- `prefetch="intent"` (hover/focus) and `prefetch="viewport"` fetch the partial early into the `vivuko-query` cache.
- Unchanged layouts are never re-rendered, so their DOM and signals survive navigation.
- Deploy-id mismatch → full page load instead of a swap (version skew, [§4.4](02-architecture.md#44-flows-step-by-step) D).
- Only framework links are intercepted: `<Link>` renders `<a data-nav>`. A plain `<a>` loads normally, so a link to a file or another app keeps working, Back included ([ADR-0003](../decisions/0003-browser-runtime.md)).
- JS off → ordinary link, full SSR page.
- Partials have **their own URLs** (`/_nav/…`), so CDNs and browser caches can never mix full pages and partials, and no `Vary` header is needed (many CDNs ignore `Vary`).
- A `/_nav/*` response inherits its page's cache policy: ISR/SSG partials are cacheable, personalized ones are `private`.

### SSG
`#[page(prerender)]` writes two files per page in **stage 2** of `vivuko build` ([§4.6](02-architecture.md#46-build-pipeline-vivuko-build)):
```
dist/static/posts/42/index.html     full page (first visit, CDN)
dist/static/_nav/posts/42.html      segment partial (SPA navigation)
```
- Stage 2 runs the compiled binary in prerender mode; its loaders read the build-time DB or a seed (`vivuko db seed`).
- Dynamic params come from a `#[prerender_params]` fn in the same route file that returns the param list.
- Output is served from `dist/static/` next to the binary (the docker preset copies it into the image), not embedded, so no second compile is needed. A CDN-upload preset comes in v1.1.
- A prerendered page whose loader uses request-only data (`Auth`, `Session`, cookies, headers) → `G4-ISR-PERSONALIZED` (same rule as ISR).

### ISR
```
request ─► render cache lookup
             ├─ fresh  → serve
             ├─ stale  → serve stale + spawn re-render (one task per key: deduplicated per instance,
             │           and across instances by a short lease in the shared store)
             └─ miss   → render, store, serve
key   = route + params + normalized `Search` struct   (unknown query params stripped;
        never user, session, cookies or headers)
        locale on ISR/SSG pages comes only from the `/{lang}/` route param, never Accept-Language
store = moka per instance + redis or object storage (shared); freshness = shared tag versions (§4.7)
cap   = LRU per route (`max_entries`), so random query strings cannot grow the cache
```
- **On-demand revalidation** from actions/fns: `vivuko::cache::revalidate(routes::posts::id(42))` or `vivuko::cache::invalidate_tag("posts")`. Several instances: `revalidate` bumps the tag's version in the shared store, so every instance treats older entries as stale on its next lookup; a Redis pub/sub or Postgres `LISTEN/NOTIFY` broadcast only frees memory early. The writer's own next requests skip stale entries via the `vivuko-rw` cookie ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)).
- **Tags** come from loaders: `#[loader(tags = ["posts"])]`.
- **HTTP layer:** `ETag` + `Cache-Control: public, s-maxage=<revalidate>, stale-while-revalidate=<revalidate>`, so a CDN can sit in front. `revalidate` owns these headers: setting `cache = …` on the same page is `S0412`.
- **Re-render failure:** keep serving the last good version, log + metric, retry with backoff. Never cache an error page.
- **CLI:** `vivuko cache revalidate <route>` and `vivuko cache purge --tag <tag>` (also dev MCP tools).

### Personalized holes in cached pages
Per-user parts of an SSG/ISR page (cart badge, "signed in as") never go into the cached HTML:
- `<Deferred src=routes::me::badge() />`: an uncached fragment fetched after load (no-JS: rendered as a link to the full page), or
- a TS island with its own RPC call.

### PWA (`vivuko::pwa`, feature `pwa`)
```
Vivuko.toml [pwa] ─► /manifest.webmanifest  name, colors, icons resized by `image`
                └─► /sw.js                  generated, built by rolldown, embedded (~3 KB)
```
| Request | Service-worker strategy |
|---|---|
| hashed assets `/_assets/*` | precache, cache-first |
| SSG / ISR pages + their `_nav` partials | stale-while-revalidate |
| SSR pages | network-first, fall back to the `#[page(offline)]` route |
| authenticated HTML, `/_fn/*`, `/mcp`, anything with `Set-Cookie` or `Cache-Control: private` | **never cached** |
| form submits while offline (v1.1, opt-in) | queued in IndexedDB, replayed on reconnect (Origin-checked, same `Idempotency-Key`, so a replay never doubles) |
| push notifications (v1.1) | `vivuko::pwa::push` with VAPID keys from `vivuko::config` |

- SW caches are keyed by deploy-id: a new deploy installs a new SW, deletes old caches and ties into the soft reload of version skew.
- The SW is generated from the manifest (no hand-written SW), so it never caches a route the guards consider personalized.
- `G4-OFFLINE-PERSONALIZED`: a `#[page(offline)]` route or an offline-cached route whose loader reads user data.

### Pure client SPA: two honest options
1. **Built-in:** SPA navigation + TS islands for client-heavy widgets. Covers most apps.
2. **Your own TS SPA** (React, TanStack Router, …): use the `api` template as the backend. The generated `sdk.ts` + TanStack Query hooks give type-safe calls into Rust. `view!` templates are never rendered in the browser; that would bring back Wasm + hydration for whole pages, which D10 removes on purpose. Rust on the client stays inside Wasm islands ([§33.6](17-extensions-motion-3d.md#336-island-kinds-beyond-ts-11)).

### Guards
| Code | Rule |
|---|---|
| `G4-ISR-PERSONALIZED` | a loader on a `prerender` or `revalidate` page uses `Auth`, `Session`, cookies or request headers |
| `G4-OFFLINE-PERSONALIZED` | an offline-capable route loads user data |
| `G4-REVALIDATE-NO-TAG` | an action mutates data that a `revalidate` page's loader reads, but triggers no `revalidate` / `invalidate_tag` (warn) |
| `G4-NAV-CACHE` | a `/_nav/*` response of a personalized page is sent with public cache headers |

### Tests
- T5/T6: SSR vs `/_nav` partial responses, ISR fresh/stale/miss, query-string cap, single re-render per key under load, on-demand + tag revalidation across 2 instances (Redis), error keeps the last good version.
- T14: SPA navigation keeps layout DOM + signals, prefetch, scroll restoration, deploy-id mismatch → full load, `<Deferred>` holes, SW offline fallback, SW cache wipe on new deploy; each streaming mode with JS off and on, with native Declarative Partial Updates and with the runtime fill.
- T3 snapshots: `/_nav` partials, generated `sw.js` routes table, manifest.

### Skill
`vivuko-rendering`: use when choosing or changing a route's rendering mode (SSR, SSG, ISR, offline/PWA) or streaming mode, adding revalidation tags, or moving per-user content into `<Deferred>`. Contains the decision table above + guard fixes.

---

## 11. Rendering Security Details

- **State escaping**: `<script type="vivuko/state;v=1">` JSON escapes `<` `>` `&` U+2028 U+2029 as `\u003c` `\u003e` `\u0026` `\u2028` `\u2029`. Proptest + fuzz: arbitrary strings never break out of the tag.
- **Extension state** lives in namespaced `ext.<name>` sections of the same escaped JSON; the runtime skips sections of extensions a page doesn't load ([§33.1](17-extensions-motion-3d.md#331-hooks-reserved-in-the-v1-specs)).
- **Serialize only what handlers need**: signals referenced by actions go into state; everything else exists only as HTML.
- **CSP (hash-based, cache-safe)**: `script-src 'self' 'sha256-…'`. The framework's only inline script (the theme script, [§12](05-ui-and-components.md#12-components--ui-library-shadcn-style)) is allowlisted by a hash computed at build; `<script type="vivuko/state">` is non-executable data. There are no per-response nonces, so SSG/ISR/CDN-cached pages stay valid and never share a nonce. No inline handlers (the runtime uses delegation, `G4-INLINE-SCRIPT`), no inline `style=""` (`G4-INLINE-STYLE`): dynamic values go through `data-*` + CSS or CSSOM in behaviors.
- **CSP additions** for island kinds and extensions are per route and additive only (`'wasm-unsafe-eval'` for a Wasm island, `worker-src` for a web-worker island); the global policy never loosens ([§33.1](17-extensions-motion-3d.md#331-hooks-reserved-in-the-v1-specs)).
- **CSRF (token-free, cache-safe)**: every mutating browser request (`/_fn/*`, form posts, `/_vivuko/approvals`) must pass an `Origin` check plus `Sec-Fetch-Site: same-origin`; session cookies are `SameSite=Lax`. No tokens in HTML, so pages with forms can be cached. Non-browser clients use bearer tokens (`/mcp` always does; see agent access below).
- **Idempotency**: every mutating `/_fn/*` and `/mcp` call carries an idempotency key: the runtime adds an `Idempotency-Key` header to browser calls, and the generated schema of every mutating MCP tool has an `idempotency_key` argument, because a retried MCP request gets a new request id. Results are kept 24 h in Postgres, so agent and network retries never double an effect on any instance. `#[job]` enqueues carry a `job_key` with the same dedupe (`G4-TOOL-NOT-IDEMPOTENT`).
- **Agent access on `/mcp`, and its limits before v0.3**:
  - Tokens: in v0.1, bearer tokens come from config as `Secret` values and never enter the repo. Each one has a list of scopes, checked by `vivuko-policy`. From v0.2, `vivuko::auth` issues agent tokens and can revoke them.
  - Destructive tools: until `confirm` ships in v0.3, `#[tool]` on an `#[effect(destructive)]` fn doesn't compile (`S0304`), and `#[tool]` doesn't accept `confirm` either. A destructive fn that nobody marked is caught by its name in `vivuko check` (`G4-DESTRUCTIVE-NO-CONFIRM`); one with a harmless name is not, so marking the effect stays part of the skill. From v0.3, `S0304` asks for `confirm`. Before that, `vivuko gen resource --tool` makes no tool for `delete`.
  - Audit: before v0.3, each call is a structured trace event (`otel`). The audit table in Postgres comes with the approval tables in v0.3.
  - Rate limits: per instance in v0.1. Limits shared by all instances and keyed on `Mcp-Name` come with the shared store in v0.2. Until then an app with `/mcp` on doesn't start in production (`S0902`), because several instances would each allow the full limit. In v0.1, `/mcp` is for development and tests.
- **Version skew**: `deploy-id` on HTML, assets and RPC; stable fn ids = hash(path + signature); previous deploy assets kept for a TTL; incompatible → `409` + `X-Vivuko-Reload`, form state saved before reload.
- **RPC**: JSON body limits, serde + `garde` validation before the handler runs.
