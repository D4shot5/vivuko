# UI + Components

> Component model, behaviors, Tailwind styling, registry, agentic UI authoring.
> Sections: [§12](#12-components--ui-library-shadcn-style), [§13](#13-agentic-ui-authoring). Part of the `vivuko` framework plan; index and § map in [README](README.md).

## 12. Components + UI Library (shadcn-style)

> Principle: **primitives in core, components as owned source.** The framework ships the component model, behaviors and styling toolkit. Components are copied into the app from a registry (the shadcn model), so the app owns them, guards check them, and agents can change them like any other code.

### Layers
```
 L4 registry        vivuko ui add button dialog → src/components/ui/*  (owned source, vivuko.lock)
 L3 styling         theme.toml tokens → CSS vars · Tailwind v4 · Variants · cn!
 L2 behaviors       use:dialog · use:popover · use:menu · use:tabs · use:roving_focus · …   (lazy JS chunks)
 L1 component model #[component] (arguments = props) · Children · slots · {..attrs} · @if/@for/@match · use_id() · signals · contexts
 ── core (crates/vivuko-macros, crates/vivuko-ui) ── everything above L1 rests on view! + action grammar
```

### L1 · Component model (core)
`src/components/ui/card.rs`:
```rust
use vivuko::prelude::*;

#[component]
pub fn card(
    title: String,
    #[prop(optional)] description: Option<String>,
    #[prop(default)] variant: CardVariant,
    children: Children,
    footer: Slot,
    attrs: Attrs,
) -> View {
    view! {
        <section class=cn!("rounded-lg border bg-card p-6", variant.class(), attrs.class()) {..attrs}>
            <h3 class="text-lg font-semibold">{title}</h3>
            @if let Some(text) = description {
                <p class="text-muted-foreground">{text}</p>
            }
            {children}
            <footer>{footer}</footer>
        </section>
    }
}
```
Use: `<Card title="Plan" variant=CardVariant::Outline><p>"…"</p><Card:footer><Button>"Save"</Button></Card:footer></Card>`

| Piece | Rule |
|---|---|
| `#[component]` | snake_case fn, used as `<PascalCase>` in `view!`; renders on the server like everything else |
| props | each fn argument is a prop: `#[prop(optional)]`, `#[prop(default)]`, `#[prop(into)]`. The macro generates `<Name>Props` (its schemars schema goes into `manifest.json`), which wrappers reuse as a type; `Children`, `Slot` and `Attrs` arguments are recognized by type |
| control flow | `@if` / `@if let` / `@for` / `@match` inside `view!` (our own rstml custom nodes, with match guards; [ADR-0002](../../rfcs/decisions/0002-view-parser.md)); a 2,000-node template compiles without `#![recursion_limit]` |
| text and values | text is always quoted; unquoted text is an error. An attribute value that contains `>` goes in braces: `hidden={likes > 2}` |
| keyed lists | an `@for` row that holds signals or behaviors needs `key=` (unique in the list, independent of order); missing → `S0230`, duplicate keys in dev → `R1210` |
| `Children`, `Slot` | default content + named slots (`<Card:footer>`) |
| `Attrs` + `{..attrs}` | pass-through for `class`, `id`, `aria-*`, `data-*`; `class` merged by `cn!` |
| `use_id()` | stable id = layout segment + render path (+ the row's `key` inside `@for`), so SSR, SPA partial swaps, reorders and resumption agree |
| per-instance signals | namespaced by `use_id()`; state patches are scoped per `<vivuko-outlet>`, so swapped segments never collide; `signal()`, `derived()` and `use_id()` are called only at a component's top level, never in a branch, loop or closure (`S0231`) |
| contexts | a layout declares what it provides (`#[layout(provides = [CurrentUser, Theme])]`); components read it with `use_context::<T>()`. The manifest lists providers and readers, and a read with no provider in the route chain is `S0232` |
| manifest | every component + props schema → dev MCP `components.list`, so agents see what exists before writing markup |
| file anatomy | variants → component fn → previews (`vivuko fmt` enforces); previews compile only in dev/test builds |

### L2 · Behaviors (core `vivuko::ui`, built on the web platform)
| Behavior | Platform base | Used by |
|---|---|---|
| `use:dialog` | native `<dialog>` (`showModal`, focus, Esc) | Dialog, AlertDialog, Sheet |
| `use:popover` | `popover` attribute + native CSS anchor positioning; ~1 KB fallback chunk loaded only where unsupported, removed when anchor positioning is Widely available ([§24.2](10-stability-and-evergreen.md#242-platform-first-with-fallbacks-that-expire)) | Popover, Tooltip, DropdownMenu, Combobox |
| `use:menu` | roving focus + typeahead + `aria-*` | DropdownMenu, ContextMenu, Menubar |
| `use:tabs` | roving focus + `aria-selected` / panels | Tabs |
| `use:roving_focus`, `use:focus_trap`, `use:dismiss`, `use:typeahead` | building blocks | all of the above |
| `use:toast` | live region + timers | Toast (also driven by flash messages) |
| `use:animate`, `use:reveal`, `use:flip` | WAAPI, scroll-driven animations, View Transitions (from `vivuko-ext-motion`, 1.1; [§34.1](17-extensions-motion-3d.md#341-motion-the-platform-first-vivuko-ext-motion)) | any component |

- ARIA attributes are wired by the behavior, never by hand.
- Each behavior is a lazy chunk counted in the per-route JS budget (T12); the 2 KB initial runtime is unchanged.
- Action grammar gains event modifiers: `on:keydown.escape`, `.enter`, `.space`, `.arrow_up`, `.arrow_down`, `.home`, `.end`, `.prevent`, `.stop`, `.outside`, `.once`.

### L3 · Styling: one suggested path
An app can use plain stylesheets instead: `[use] styling = "css"` in `Vivuko.toml` turns off Tailwind, class validation and `G4-STYLE-OVERUSE`. The UI registry's components need the suggested path (D32).

| Part | Decision |
|---|---|
| tokens | `theme.toml` → CSS custom properties (colors, radius, spacing, fonts, shadows, `[motion]` durations / easings / springs, `[depth]` layers; light + dark), emitted once in the layout CSS |
| utilities | **Tailwind v4** standalone binary (4.3.5, no Node), pinned + checksummed in `.vivuko/guard/tools.toml`, fetched by `vivuko tools fetch` into a cache (CI + docker preset cache it), run by `vivuko dev` / `vivuko build` |
| variants | `#[derive(Variants)]` (cva-style: base + variants + compound variants + defaults) |
| class merge | `cn!` on `tw_merge` 0.1.22 (Tailwind v4 aware); `tailwind_fuse` fails admission rule 1 (last release 2025-01) |
| escape hatch | `style!` scoped CSS (lightningcss), only for what utilities can't express (complex selectors, keyframes); `G4-STYLE-OVERUSE` warns when utilities would do |
| inline styles | banned in `view!` (`G4-INLINE-STYLE`): strict CSP blocks `style=""`; dynamic values go through `data-*` attributes + CSS, or CSSOM inside behaviors |
| dark mode | `prefers-color-scheme` by default; a toggle stores the choice in `localStorage` and one framework-owned head script, allowlisted by its CSP hash, applies it before paint. No cookie, so ISR/SSG pages stay unpersonalized |

`#[derive(Variants)]` example:
```rust
#[derive(Variants, Default)]
#[variants(base = "inline-flex items-center rounded-md text-sm font-medium transition-colors")]
pub enum ButtonVariant {
    #[default]
    #[variant(class = "bg-primary text-primary-foreground hover:bg-primary/90")]
    Primary,
    #[variant(class = "border bg-background hover:bg-accent")]
    Outline,
    #[variant(class = "hover:bg-accent hover:text-accent-foreground")]
    Ghost,
}
```

### L4 · Registry (shadcn model)
```
vivuko ui init                     theme.toml, tokens CSS, Tailwind pin, src/components/ui/
vivuko ui add button dialog        copies source + tests + previews, resolves registry deps
vivuko ui diff [component]         3-way diff: lock base ↔ upstream ↔ local
vivuko ui update [component]       3-way merge; conflicts left as a failing guard, never as markers in code
vivuko ui list                     installed + available + versions
```
- `vivuko.lock` ([§24.4](10-stability-and-evergreen.md#244-generated-over-copied)): registry, version and file hashes per component (the base for 3-way merges); the same lock tracks every other copied file.
- Registry format: JSON index + component folders (source, `#[preview]`s, tests, icon refs, registry deps), served over HTTPS; the official registry is versioned with the framework.
- **Publish gate:** every registry component passes `vivuko guard --full` (zero comments, a11y, axe, keyboard e2e, visual baseline) before it's published.
- **Install gate:** `vivuko ui add` runs `vivuko guard --fast` on the copied files before writing them, so the app never receives guard-failing code.
- Third-party registries use the skills trust tiers (official / verified / community), pinned by checksum; community components never auto-update.
- Registry items can declare `requires = ["vivuko-ext-motion@1"]`; `vivuko ui add` installs the extension first, or fails with the command to run ([§33.1](17-extensions-motion-3d.md#331-hooks-reserved-in-the-v1-specs)).

### L5 · Quality: previews are tests are docs
| Piece | What it does |
|---|---|
| `#[preview]` fns | each component's examples, one fn per state (`button_primary`, `dialog_open`); the macro gates them to dev/test builds, and `/_dev/ui` doesn't exist in release builds |
| `/_dev/ui` | dev gallery rendering every preview, with the token switcher (light/dark, density) |
| snapshots (T3) | every preview's HTML |
| a11y (T14) | G4 lints + **axe-core 4.14** injected into Chrome via `chromiumoxide` on every preview (axe lives in `js/`, framework repo only) |
| keyboard e2e (T14) | per-behavior scripts: Tab order, Esc, arrows, typeahead, focus return |
| visual regression (T14) | preview screenshots diffed with `dssim-core` 3.5; threshold per component |
| docs + skills | the docs site and the `vivuko-ui` skill embed previews, so examples are always compiled and comment-free |

### L6 · Icons
Lucide SVGs (ISC license) vendored into the registry; `icon!("check")` inlines the SVG at compile time, only icons that are used end up in the binary, and `aria-hidden` or a `label` is required (`G4-A11Y-ICON-LABEL`).

### L7 · Server-driven data components
- `DataTable`: sort, filter and pagination as typed search params; no JS needed, enhanced by SPA navigation.
- `Form` + `Field` + `Label` + `FieldError`: bound to `vivuko::form` + garde errors (shadcn Form parity, works without JS).
- `Toast`: flash messages from actions → `use:toast`.

### Guards + agent side
| Code | Rule |
|---|---|
| `G4-INLINE-STYLE` | `style=""` in `view!` |
| `G4-STYLE-OVERUSE` | `style!` used where Tailwind utilities would do (warn) |
| `G4-UI-RAW-ELEMENT` | raw `<button>`, `<input>`, `<dialog>` where an installed `ui::` component exists (warn) |
| `G4-A11Y-ICON-LABEL` | `icon!` without `aria-hidden` or `label` |
| `G4-BEHAVIOR-ARIA` | hand-written `aria-*` on an element that has a `use:` behavior (the behavior owns ARIA) |
| `G9-UI-LOCAL-DRIFT` | a registry component edited locally without `vivuko ui diff` recorded in the PR (warn; local edits are allowed, silent forks are not) |

- Skill `vivuko-ui`: use when building UI from components, adding or updating registry components, theming, or writing a new component; contains the component anatomy, behaviors table, variant patterns, guard fixes.
- `vivuko context <route>` includes the props schemas of the components the route uses.
- Evals: "build a settings page with a dialog and a form", "add a dropdown menu to the nav", "theme the app with brand colors"; fail on a11y, visual or guard regressions.

### Component catalog
| Wave | Components | 1 dev | 2 devs |
|---|---|---|---|
| **0 · starter** | Button, Input, Form + Field, Dialog, Toast: bundled with `vivuko new` (no registry needed), adopted by the registry later via `vivuko.lock` | 1.0 | 1.0 |
| **1** | Button, Input, Textarea, Label, Select (native), Checkbox, Radio, Switch, Form + Field, Card, Badge, Alert, Dialog, Dropdown Menu, Popover, Tooltip, Tabs, Toast, Table, Skeleton | 1.1 | 1.0 |
| **2** | Combobox, Command palette, DataTable, Date picker + Calendar, Sheet, Navigation menu, Pagination, Breadcrumb, Avatar, Accordion, Slider, Progress, Hover card, Context menu | 1.2 | 1.1 |
| **3** | SVG charts (server-rendered, no JS), Carousel, Resizable panels, Menubar, Input OTP | 1.3 | 1.2 |

---

## 13. Agentic UI Authoring

> Agents write UI blind and freehand by default. This section gives them **eyes** (a textual view of the UI, plus screenshots) and **rails** (only design-token values compile, one prop vocabulary, generators, specs). Text-first: the accessibility tree is the primary "view" an agent reads; pixels are the second check.

### 1. Eyes: agents see what they built
| # | Feature | What it gives the agent |
|---|---|---|
| E1 | **Accessibility-tree snapshots**: dev MCP `ui.a11y_tree(route \| preview)`; also snapshotted in T3. Without Chrome (agent sandboxes) a server-side tree is computed from the rendered HTML + ARIA rules; Chrome gives the full tree; `vivuko agent doctor` reports which mode is active | roles, names, states and structure as deterministic text; catches missing labels, wrong roles, broken nesting |
| E2 | `ui.screenshot(target, viewport, theme, at)` → PNG + layout boxes (`chromiumoxide`), canvases included; `at` picks the animation progress ([§34.2](17-extensions-motion-3d.md#342-motion-that-agents-can-verify)) | the visual result for multimodal agents |
| E3 | **Layout lint** on every preview → `G8-UI-LAYOUT` (sub-findings: `overflow`, `overlap`, `truncation`, `target-size` < 24 px per WCAG 2.2, `contrast`, `focus-ring-missing`) | visual bugs that can't be seen in markup |
| E4 | **Preview matrix**: every preview at 360 / 768 / 1280 px × light / dark × reduced motion | mobile and dark mode checked automatically |
| E5 | `ui.compare(reference.png, target)` → dssim score + diff image | a measurable "match the design" loop |
| E6 | `ui.inspect(selector)` → computed styles, box, contrast ratio, the token each value came from | debugging without guessing |
| E7 | `ui.animations(target)`: running animations with keyframes, durations, easings and the tokens they came from; tests run on frozen animation time ([§34.2](17-extensions-motion-3d.md#342-motion-that-agents-can-verify)) | motion that agents check instead of guessing |

Example `ui.a11y_tree` output:
```
main
  heading "Plan" level=3
  form "Billing"
    textbox "Email" required invalid description="Enter a valid email"
    button "Save" disabled
  dialog "Confirm" modal hidden
```

### 2. Rails: the design system as hard constraints
| # | Feature | Effect |
|---|---|---|
| R1 | **Token-only Tailwind theme**: `vivuko` generates the Tailwind v4 `@theme` from `theme.toml` with the default palette, spacing and font scales reset | `bg-blue-500`, `text-[13px]`, `bg-[#123456]` don't exist |
| R2 | **Compile-time class validation**: every class in `view!`, `cn!` and `Variants` is checked against the generated theme | unknown class → `G4-UNKNOWN-CLASS`; arbitrary values (`[…]`) and `!important` → `G4-RAW-STYLE-VALUE` |
| R3 | **Shared prop vocabulary** `vivuko::ui::props`: `Size`, `Tone`, `variant`, `disabled`, `loading`, `on_*`, `as_child` | every component has the same API shape |
| R4 | **Prop-design lints** | `G4-PROPS-BOOL-SPRAWL` (> 3 bool props → variant enum) · `G4-PROP-NOT-SLOT` (`label: String` where a child slot fits) · `G4-PROP-VOCAB` (nonstandard name for a vocabulary concept, e.g. `kind` / `color` instead of `variant` / `tone`) |
| R5 | **Re-implementation detector** `G4-REIMPLEMENTED-BEHAVIOR` (warn) | hand-rolled arrow-key / focus juggling where `use:menu`, `use:dialog`, `use:tabs` exist |

### 3. Generators + specs
**Component spec first:** `vivuko ui spec date-range` writes `src/components/specs/date-range.toml`. A human approves it (protected after approval, like acceptance tests), then the generator builds the stubs.
```toml
name = "date-range"
role = "group"
props = { value = "DateRange", min = "Option<Date>", max = "Option<Date>", disabled = "bool" }
variants = { size = ["sm", "md"] }
states = ["empty", "partial", "complete", "invalid", "disabled"]
slots = ["label", "description"]
behaviors = ["popover", "roving_focus"]
keys = ["arrows", "home", "end", "page_up", "page_down", "escape", "enter"]
uses = ["popover", "calendar", "button"]
```
**Generator:** `vivuko gen component date-range` (or `--variants … --slots … --behavior …` without a spec) writes:
- `Variants` enum, then the component fn: props as arguments with vocabulary types, using the listed behaviors
- one `#[preview]` per state × variant
- a role-based interaction test + keyboard tests generated from `keys`
- the a11y-tree snapshot baseline (pending human approval)

| Check | Rule |
|---|---|
| `G8-PREVIEW-COVERAGE` | every `Variants` case and every state prop (`loading`, `disabled`, `error`, `empty`, spec `states`) has a preview |
| `G9-SPEC-DRIFT` | the component's props, roles, keys or states differ from its approved spec |
| `components.search(intent)` | dev MCP returns matching registry + app components with a usage snippet from their previews; agents call it before creating anything |

### 4. Tests agents write well
Role-based UI test DSL (`vivuko::test::ui`), no CSS selectors:
```rust
#[vivuko::test]
async fn saving_with_invalid_email_shows_error(page: UiPage) -> vivuko::Result<()> {
    page.goto(routes::settings::billing()).await?;
    page.fill(role("textbox", "Email"), "not-an-email").await?;
    page.click(role("button", "Save")).await?;
    page.expect(role("textbox", "Email"))
        .invalid()
        .described_by("Enter a valid email")
        .await?;
    page.expect(role("dialog", "Confirm")).hidden().await?;
    Ok(())
}
```
- **Declared keyboard contract:** `#[component(role = "menu", keys = "arrows home end typeahead escape")]` → keyboard tests are generated from it; changing the contract changes the tests.
- `G3-TEST-CSS-SELECTOR` (warn): `.btn > span`-style selectors in UI tests.

### 5. Anti-workaround for UI
| Code | Rule |
|---|---|
| visual + a11y baselines protected | `tests/ui/baselines/**`, a11y-tree snapshots and approved specs need human approval to change |
| `G9-WORKAROUND-FIX` (extended) | "fixing" a layout, a11y or visual failure by re-baselining, raising a dssim threshold, or adding an exception |
| `G3-NAME-SLOP` | names like `Button2`, `NewCard`, `CustomInput`, `FixedModal`, `TempList`, `FinalForm` |
| `G9-UNUSED-COMPONENT` (warn) | a component no route, component or preview uses |
| extend, don't fork | app variants or wrapper components over editing registry files; `G9-UI-LOCAL-DRIFT` ([§12](#12-components--ui-library-shadcn-style)) stays |

### dev MCP UI tools (one list)
`components.list` · `components.search` · `ui.a11y_tree` · `ui.screenshot` · `ui.inspect` · `ui.compare` · `ui.tokens` · `ui.preview_matrix` · `ui.layout_lint` · `ui.animations`

### UI agent workflow (in the `vivuko-ui` skill)
```
1 search    components.search(intent) → reuse before creating
2 spec      new component → vivuko ui spec → human approves
3 generate  vivuko gen component <name>
4 build     fill the stubs with tokens + behaviors only
5 see       ui.a11y_tree → ui.preview_matrix → ui.layout_lint (→ ui.compare with a mock if one exists)
6 test      role-based tests + generated keyboard tests (red → green)
7 guard     vivuko guard --fast; never re-baseline to pass
```

### UI evals
Tasks with an a11y-tree expectation and, where it applies, a reference image: "settings page with dialog + form", "dropdown in the nav", "theme the app with brand tokens", "make the table responsive at 360 px". Scoring: guards green, a11y-tree match, layout lint clean across the matrix, dssim within threshold, no forbidden fixes.
