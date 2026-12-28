# Spikes

Prototypes that answered a question in [§25.4](../plan/11-build-kit.md#254-spikes-unknowns-first-with-fallbacks-decided-in-advance).
They are not part of Vivuko: no crate depends on them, CI doesn't build them, and they don't meet every rule in `AGENTS.md`. The real code is
written new, and a spike is deleted when its tests have moved.

| Spike | Question | Result | Replaced by |
|---|---|---|---|
| [`view-macro`](view-macro) (S2) | Can `view!` point errors at the user's code? | [ADR-0002](../decisions/0002-view-parser.md) | `vivuko-macros`, v0.1 |
| [`browser-runtime`](browser-runtime) (S3) | Does the browser runtime fit in 2 KB? | [ADR-0003](../decisions/0003-browser-runtime.md) | `js/runtime-js`, v0.2 |
| [`rustc-remap`](rustc-remap) (S5) | Can rustc's errors from expanded code be moved to the line the user wrote? | [ADR-0005](../decisions/0005-rustc-remap.md) | `vivuko check`, v0.1 |

Spike S1 is a benchmark that stays: [`js/rebuild-bench`](../../js/rebuild-bench/README.md).

## `view-macro`

```sh
cd docs/spikes/view-macro
cargo test                 # 30 templates render the expected HTML
bun checks/broken.ts       # 41 broken templates: is each error at the marked spot?
bun checks/damaged.ts      # 400 randomly damaged templates: does the macro panic?
bun checks/big.ts          # 2,000 elements, 500 levels
bun checks/editor.ts       # hover and completion through rust-analyzer; one case fails, see ADR-0002
```

The broken templates are data: `checks/broken.json`, with `§` at the spot the error has to point at.

## `browser-runtime`

The tests need Chromium, Firefox and WebKit, so they run in the Playwright image. From the repository root:

```sh
docker run --rm --ipc=host -v "$PWD:/repo" -w /repo/docs/spikes/browser-runtime mcr.microsoft.com/playwright:v1.65.0-noble \
  bash -c "npm ci && npm run size && npm run browsers"
```

`entries/` holds the versions that are compared: what v0.2 and v0.3 load first, and the same features in one file.

## `rustc-remap`

```sh
cd docs/spikes/rustc-remap
cargo run                  # 10 mistakes and 2 controls: expected place, where rustc points, where the remapper points, totals
cargo run -- --spans       # the same, with every span rustc gave and every related place after the remapper
cargo test                 # path forms of Windows and Unix, the source map lookup, the marks
```

The mistakes are data: `cases/cases.json` lists them with the expected rustc code, and the files under `cases/<name>/` replace files of
the app in `fixture/`, with `§` at the line and column the error has to point at. Each case is copied to `target/cases/<name>` and checked
twice, with careless and with good spans in the macros.
