# Extensions: Contract, Motion, 3D

> The contract every extension uses, the hooks reserved in the v1 specs so extensions never force a breaking change, and the first two large extensions: motion and 3D.
> Sections: [§33](#33-extension-contract-grow-without-breaking), [§34](#34-motion--3d). Part of the `vivuko` framework plan; index and § map in [README](README.md).

## 33. Extension Contract: Grow Without Breaking

> The core stays small and agent-first: a 2 KB runtime, no Wasm required, server-first rendering. Heavy client technology (animation libraries, 3D engines, Wasm renderers) arrives only as extensions. Every extension point is reserved in the v1 specs before they freeze, because adding one after 1.0 would be a breaking change.

### 33.1 Hooks reserved in the v1 specs
| Spec | Freezes | Reserved | Rule |
|---|---|---|---|
| `vivuko.diag/1` | v0.0, week 2 | `EXT-<NAME>-NNN` code family | an extension's codes live in its own registry, with the same entry format and `kind` as core codes ([§15](07-agent-layer.md#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes)) |
| `rules.toml` | v0.0, week 2 | `pack = "<extension>"` field | an extension's rules count against its own budget (≤ 15), never the core's 70; its skills (≤ 3) ship in its crate and never count toward the core's 25 ([§16](07-agent-layer.md#16-agent-knowledge-pack-skills-that-agents-understand-without-sweat)) |
| `vivuko.manifest/1` + `Vivuko.toml` v1 | week 4 | `extensions[]` (name, version, capabilities); `[ext.<name>]` tables | each extension publishes the JSON Schema for its table; unknown keys fail `vivuko check` |
| resumable state `vivuko/state;v=1` | week 6 | namespaced `ext.<name>` sections | the runtime skips sections of extensions a page doesn't load |
| action IR v1 | v0.3, week 19 | namespaced ops (`motion.play`, `x3d.orbit`) + `requires = ["vivuko-ext-motion@1"]` | an op from an extension that isn't installed is `S0220`; its fix is the `vivuko add` command |
| islands | v0.3, week 21 | `kind = "ts" \| "wasm" \| "web-component" \| "web-worker"` and a required `fallback` | an island without a fallback is `G4-ISLAND-NO-FALLBACK`; only `ts` ships in 1.0 |
| CSP builder | v0.3, week 21 | per-route, additive sources (`'wasm-unsafe-eval'`, `worker-src`, asset hosts) | an island kind or extension adds sources only to routes that render it; nothing loosens the global policy |
| `theme.toml` | v0.4, week 32 | `[motion]` (durations, easings, springs) and `[depth]` (layers, shadows) | same token rules as colors: no raw values in app code |
| budgets (T12, T16) | v0.4, week 33 | per-route `js`, `wasm` and `assets` categories; a frame-time budget | an extension declares its budget; a route pays only when it renders the extension's component |
| dev MCP + `vivuko::test::ui` | v0.4, week 33 | `ext.<name>.*` tool namespace; `ui.animations`; frozen animation time | extension tools follow the dev MCP redaction rules ([§15](07-agent-layer.md#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes)) |
| UI registry | 1.1 | `requires = ["vivuko-ext-motion@1"]` on registry items | `vivuko ui add` installs the extension first, or fails with the command to run |

### 33.2 `vivuko.ext/1`: what an extension declares
An extension is a normal crate (`vivuko-ext-<name>`) with a `vivuko-ext.toml` next to its `Cargo.toml`:
```toml
[extension]
name = "vivuko-ext-3d"
api = "vivuko.ext/1"

[provides]
components = ["Scene3d"]
action_ops = ["x3d.orbit", "x3d.focus"]
build_steps = ["gltf-optimize"]
mcp_tools = ["ext.3d.scene.inspect", "ext.3d.render"]
diag_prefix = "EXT-3D"
rule_pack = "vivuko-ext-3d"
skills = ["vivuko-3d"]

[budgets]
js_gz_kb = 200
first_frame_ms = 800

[csp]
worker_src = ["'self'"]

[fallback]
no_js = "poster"
reduced_motion = "static-camera"
```
- Each `provides` key maps to one registration point in the core. A capability the crate declares but doesn't register, or registers but doesn't declare, fails `vivuko ext check`, so `vivuko-ext.toml`, the manifest and `vivuko api --json` always agree.
- `vivuko add <ext>` adds the crate, writes its `[ext.<name>]` table with defaults, syncs its skills, and updates the `AGENTS.md` capability block and the manifest. Agents find extensions by asking (`vivuko api --json`, dev MCP `capabilities`); an app that doesn't use one spends no tokens or bytes on it.
- `vivuko.ext/1` follows the same N−1 rule as every other contract ([§22](10-stability-and-evergreen.md#22-stability-engineering)). Extensions version independently of the lockstep core ([§1](00-overview.md#1-vision--core-pillars)).
- Build steps are pure functions of their inputs (content-hashed and cached), so `vivuko build` stays reproducible and incremental.
- Every extension depends on `vivuko` only through `vivuko::ext`; it never reaches into core internals, so a core minor release can't break it.

### 33.3 Agent pack: done criteria for every extension
An extension isn't done until agents can use it without sweat:

| Part | Requirement |
|---|---|
| skills | ≤ 3, same lint and eval rules as official skills ([§16](07-agent-layer.md#16-agent-knowledge-pack-skills-that-agents-understand-without-sweat)), installed by `vivuko add` |
| codes | every `EXT-*` code has a registry entry: message, `kind`, fix, `forbidden_fixes` and a triggering test ([§15](07-agent-layer.md#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes)) |
| guard pack | rules start in shadow mode ([§23](10-stability-and-evergreen.md#23-evolution-without-friction-rules-must-not-freeze-progress)); their codes carry the pack name (`G4-MOTION-…`, `G4-3D-…`) |
| eyes | MCP tools that show agents what the extension produced: timelines, scene graphs, frames rendered at a fixed time |
| generators | `vivuko gen` output passes every guard with zero edits (the T23 rule, checked by T28) |
| evals | 10 tasks on 2 agents; pass rate at or above the core baseline, fight rate ≤ 15% ([§18.6](07-agent-layer.md#186-friction-is-measured)) |
| budgets + fallbacks | declared in `vivuko-ext.toml`, enforced by T12 / T16 and `G4-ISLAND-NO-FALLBACK` |

### 33.4 Conformance and tiers
- `vivuko ext new <name>` scaffolds the crate, `vivuko-ext.toml`, an empty agent pack and its tests.
- `vivuko ext check` (T28): capabilities match registrations, contract tests pass, generators are green as generated, budgets hold, evals meet the bar.
- Tiers follow the skills registry ([§17](07-agent-layer.md#17-agent-workflow--skill-lifecycle)): **official** (in the framework repo, versioned with it), **verified** (reviewed, signed, passes T28), **community** (pinned by checksum, never auto-updated).
- Dependency admission ([§22](10-stability-and-evergreen.md#22-stability-engineering)) covers every extension dependency, Rust and JS alike. Official extensions accept only licenses on the `.config/deny.toml` allowlist. Example: GSAP is free to use but proprietary, under a revocable license that bars competing no-code animation tools, so no official extension depends on it; an app can still add it through an npm island.
- JS packages of an extension are pinned in its own Bun package, under the same cooldown and update rules as `js/` ([§2.1](01-toolchain-and-dependencies.md#21-js-policy-rust-first-bun-as-the-minimal-fallback)).

### 33.5 Extension map
| Extension | Covers | Ships |
|---|---|---|
| `vivuko-ext-motion` | springs, enter / exit, reveal on scroll, layout (FLIP) animations, Lottie + Rive + Motion adapters ([§34.1](#341-motion-the-platform-first-vivuko-ext-motion)) | 1.1 |
| `vivuko-ext-wasm` | Wasm islands: `wasm-bindgen`, Yew / Leptos adapters, `#[web_worker]` fns compiled to Wasm ([§33.6](#336-island-kinds-beyond-ts-11)) | 1.1 |
| `vivuko-ext-3d` | typed scenes, a renderer port, the glTF pipeline, posters, rendering in a web-worker island ([§34.3](#343-3d-typed-scenes-loaded-on-demand-vivuko-ext-3d)) | 1.2 |
| later | 2D canvas + charts, maps, rich text, audio / video, XR (labs), desktop / mobile shells (webview first; Blitz as a labs renderer) | not yet scheduled |

Each is a separate crate with its own version on `vivuko.ext/1`. None adds a byte to apps that don't install it.

### 33.6 Island kinds beyond TS (1.1)
The `kind` values reserved in [§33.1](#331-hooks-reserved-in-the-v1-specs) ship in 1.1: `"web-component"` and `"web-worker"` in the core (no new dependency), `"wasm"` in `vivuko-ext-wasm`, which registers it through `[provides] island_kinds` ([§33.2](#332-vivukoext1-what-an-extension-declares)). Every kind keeps the island rules: a required fallback that the island mounts over (nothing hydrates), server-rendered children that the island never re-renders, per-route budgets, lazy loading.

| `kind` | Ships in | What runs | Notes |
|---|---|---|---|
| `"web-component"` | core | a custom element | `prop:name=expr` in `view!` sets a DOM property instead of an attribute; the element's module loads like a TS island |
| `"web-worker"` | core | the island's module in a Web Worker: a TS module, or a `#[web_worker]` Rust fn compiled to Wasm (with `vivuko-ext-wasm`) | called from the action grammar: `web_worker.run(task, args).result(signal)`; it can draw on its element's `OffscreenCanvas`, which is how `vivuko-ext-3d` renders ([§34.3](#343-3d-typed-scenes-loaded-on-demand-vivuko-ext-3d)); every message is serialized, so it suits heavy compute and rendering only (search indexes, image work, 3D) |
| `"wasm"` | `vivuko-ext-wasm` | a Rust component compiled to Wasm: plain `wasm-bindgen` (0.2.130), or a Yew 0.23 / Leptos 0.8 component through an adapter (features `yew`, `leptos`) | shares Rust types with the server (no codegen) and calls the app's `#[server]` fns through a generated Rust client; each island is its own lazily loaded module; the route gets `'wasm-unsafe-eval'` only where one renders; Yew and Leptos apps can move over one island at a time |

- **Names:** always "web worker" in code and docs. "Worker" alone means a Python job worker ([§14.4](06-python-and-data.md#144-l2-python-workers-over-vivukojobs1)), and "agent" means the AI agent everywhere in this plan.
- **One server-fn layer:** the Leptos adapter brings `leptos`, and with it `server_fn`, only into the Wasm build of apps that enable the feature. Leptos `#[server]` fns are never mounted on the server: one in an island crate fails `vivuko check` (`EXT-WASM-0101`), and the fix is to call the app's own `#[server]` fn (D8).
- **Foreign types:** `wasm-bindgen`, `yew` and `leptos` types appear only in `vivuko-ext-wasm`'s public API, on that extension's own Q8 allowlist; the core allowlist ([§1](00-overview.md#1-vision--core-pillars)) doesn't change.
- **Toolchain:** `vivuko add vivuko-ext-wasm` adds the `wasm32-unknown-unknown` target to `rust-toolchain.toml` and pins `wasm-bindgen-cli` in `tools.toml` to exactly the `wasm-bindgen` version in `Cargo.lock`, because the two must match; `vivuko doctor` checks both. Apps without the extension install neither.

---

## 34. Motion + 3D

### 34.1 Motion: the platform first (`vivuko-ext-motion`)
| Need | Tool | Client JS |
|---|---|---|
| state changes, hover, enter | CSS transitions + `@starting-style` | 0 |
| page and layout transitions | View Transitions: same-document is Baseline (since Firefox 144); cross-document works in Chrome and Safari, partly in Firefox | 0; the core runtime already drives same-document transitions in SPA navigation ([§9](04-frontend-and-rendering.md#9-frontend-features-tanstack-start-parity-)) |
| scroll-linked effects | scroll-driven animations (`animation-timeline: scroll()` / `view()`), Baseline since Firefox 159 (27 Oct 2026) | 0 |
| imperative sequences | WAAPI, compiled from action-grammar ops (`motion.play`, `motion.sequence`) | inside the behavior chunk |
| springs | spring tokens in `theme.toml`, compiled to CSS `linear()` easings at build time | 0 |
| designer assets | Lottie (`@lottiefiles/dotlottie-web`) and Rive (`@rive-app/canvas`) island adapters | lazy island |
| complex timelines | Motion (`motion`, MIT) island adapter | lazy island |

```rust
#[component]
pub fn add_to_cart(product_id: ProductId) -> View {
    view! {
        <button
            use:animate="press"
            on:click=seq(call(add_item, product_id), motion.play("#cart-icon", "pop"))
        >
            "Add to cart"
        </button>
    }
}
```
- **Core 1.0, no extension needed:** same-document View Transitions in SPA navigation (v0.3), `[motion]` tokens (v0.4), `G4-A11Y-REDUCED-MOTION`, frozen animation time in tests, `ui.animations` ([§34.2](#342-motion-that-agents-can-verify)).
- **Extension (1.1):** `use:animate`, `use:reveal` (view timeline), `use:flip` (layout animations through View Transitions), the `motion.*` ops, spring tokens, the Lottie / Rive / Motion adapters.
- **Reduced motion is part of the contract:** every motion behavior ships a reduced-motion variant (usually a cross-fade, or none), and the preview matrix already renders reduced motion ([§13](05-ui-and-components.md#13-agentic-ui-authoring)).
- **Guards:** core `G4-A11Y-REDUCED-MOTION` (an animation or transition with no reduced-motion path). Pack `vivuko-ext-motion`: `G4-MOTION-LAYOUT-PROP` (animating `width`, `height`, `top` or `left` instead of `transform` / `opacity`), `G4-MOTION-DURATION` (a duration over the `[motion]` cap).

### 34.2 Motion that agents can verify
- `ui.animations(target)` lists running animations: target, properties, keyframes, duration, easing, and the token each value came from.
- `ui.screenshot(target, at = [0, 0.5, 1])` captures exact frames. `vivuko::test::ui` pauses every animation and seeks it through WAAPI (`document.getAnimations()`, every browser); in Chrome the DevTools `Animation` domain can also pause and seek, but it's experimental, so it's an adapter, not the base.
- UI tests run on frozen animation time by default, so animations never make them flaky. The preview matrix includes a reduced-motion snapshot of every preview.
- T16 tracks frame time while a route animates; the CLS and INP budgets apply as before.

### 34.3 3D: typed scenes, loaded on demand (`vivuko-ext-3d`)
- **Scene as data, not code.** A scene is a typed Rust value (`Scene`, `Node`, `Model`, `Light`, `Camera`) with a schemars schema. Agents edit validated, diffable data; `vivuko check` catches missing assets and impossible camera limits (`EXT-3D-*` codes); dev MCP `ext.3d.scene.inspect` returns the scene graph.
```rust
pub fn chair_scene(product: &Product) -> Scene {
    Scene::new()
        .camera(OrbitCamera::new().distance(2.5).min_polar(0.2))
        .add(Model::gltf(product.model.clone()))
        .add(Light::environment(assets::hdr::studio()))
}

#[page]
fn page(product: Product) -> View {
    view! {
        <h1>{&product.name}</h1>
        <Scene3d
            scene=chair_scene(&product)
            poster=product.poster.clone()
            alt=format!("{} in 3D, drag to rotate", product.name)
            load="visible"
        />
    }
}
```
- **Renderer behind a port** ([§24.1](10-stability-and-evergreen.md#241-ports-and-adapters-for-everything-fast-moving)): the first adapter is three.js `WebGPURenderer`, which switches to WebGL 2 on its own where WebGPU is missing; its TSL shaders compile to both WGSL and GLSL. A Rust → Wasm adapter on wgpu / Bevy lives in labs. Apps never import the renderer, so swapping it never touches them.
- **Loaded on demand:** the server renders the poster (`<img>` + alt text) and the scene data; the renderer chunk loads on `load="visible"` or `"interaction"`. Without JS, users get the poster. Rendering runs in a `"web-worker"` island on an `OffscreenCanvas` ([§33.6](#336-island-kinds-beyond-ts-11)), so the main thread stays free for input.
- **Posters are required assets:** `vivuko gen poster <scene>` renders one with headless Chrome (the T14 driver), or a designer supplies it. `vivuko build` checks it exists and fits the budget; it never needs a GPU or a browser.
- **Asset pipeline** (`build_steps`): validate glTF (`gltf` 1.4), compress meshes (`meshopt` 0.7, which compiles the C++ meshoptimizer at build time only and sits on the extension's `[bans.build]` allowlist, Q27), enforce texture and file budgets. Content-hashed and cached.
- **Guards** (pack `vivuko-ext-3d`): `G4-3D-EAGER` (a scene that loads eagerly), `G4-3D-NO-ALT` (no text alternative). The poster is the island fallback, so `G4-ISLAND-NO-FALLBACK` covers no-JS.
- **Budgets:** the renderer chunk and assets count in the route's `js` and `assets` categories (T12); first frame and p95 frame time are measured on the bench machine (T16, E4).
- **Agent eyes:** `ext.3d.render(scene, camera, size)` renders one frame at a fixed time and seed, compared with dssim through `ui.compare` ([§13](05-ui-and-components.md#13-agentic-ui-authoring)). CI runs the WebGL 2 path on SwiftShader, because hosted runners have no GPU; real-GPU and WebGPU runs happen on the bench machine (E4).
- **Security:** the three.js adapter is plain JS from the app's own origin, so its web worker adds only `worker-src 'self'`, on the routes that render a scene. A Wasm renderer adds `'wasm-unsafe-eval'` only on the routes that render it ([§33.1](#331-hooks-reserved-in-the-v1-specs)), since a page with a `script-src` policy can't compile Wasm without it.

### 34.4 Versions checked (2026-12-13)
| Piece | Version | License | Used by |
|---|---|---|---|
| `three` | 0.187.0 | MIT | 3D renderer adapter |
| `motion` | 15.0.2 | MIT | motion island adapter |
| `@lottiefiles/dotlottie-web` | 0.83.2 | MIT | Lottie adapter |
| `@rive-app/canvas` | 2.59.0 | MIT | Rive adapter |
| `gltf` (crate) | 1.4.1 | MIT OR Apache-2.0 | asset validation |
| `meshopt` (crate) | 0.7.0 | MIT OR Apache-2.0 | mesh compression, build time only |
| `wgpu` / `bevy` (crates) | 31.0.1 / 0.20.1 | MIT OR Apache-2.0 | labs renderer adapter |
| `wasm-bindgen` (crate) | 0.2.130 | MIT OR Apache-2.0 | Wasm islands ([§33.6](#336-island-kinds-beyond-ts-11)) |
| `yew` / `leptos` (crates) | 0.23.0 / 0.8.23 | MIT OR Apache-2.0 / MIT | Wasm island adapters ([§33.6](#336-island-kinds-beyond-ts-11)) |
| `gsap` | 3.15.1 | proprietary "no charge" | not used ([§33.4](#334-conformance-and-tiers)) |

With `gltf` and `meshopt` added, the extensions resolve to 1,102 packages; `base64` 0.13 (via `gltf`) joins the extensions' skip list ([§6](01-toolchain-and-dependencies.md#6-dependencies-workspacedependencies)).
