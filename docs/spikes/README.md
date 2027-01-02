# Spikes

Prototypes that answered a question in [§25.4](../plan/11-build-kit.md#254-spikes-unknowns-first-with-fallbacks-decided-in-advance).
They are not part of Vivuko: no crate depends on them, CI doesn't build them, and they don't meet every rule in `AGENTS.md`. The real code is
written new, and a spike is deleted when its tests have moved.

| Spike | Question | Result | Replaced by |
|---|---|---|---|
| [`view-macro`](view-macro) (S2) | Can `view!` point errors at the user's code? | [ADR-0002](../decisions/0002-view-parser.md) | `vivuko-macros`, v0.1 |
| [`browser-runtime`](browser-runtime) (S3) | Does the browser runtime fit in 2 KB? | [ADR-0003](../decisions/0003-browser-runtime.md) | `js/runtime-js`, v0.2 |
| [`route-codegen`](route-codegen) (S4) | How fast is one route edit in a 200-route app, in one crate and with route groups as crates? | [ADR-0006](../decisions/0006-route-groups.md) | `vivuko-router` and `vivuko dev`, v0.1 |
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

## `route-codegen`

```sh
cd docs/spikes/route-codegen
bun src/main.ts                           # write the app in three layouts, build, measure 10 edits of each kind, print the table
bun src/main.ts --reps 1 --only single    # a quick look
bun src/main.ts --reps 0                  # only build every layout and every edit once
```

- **Test app:** 200 route files in 10 folders, named like `posts/drafts/{id}/history.rs`. Every route uses the shared `Db`, domain types,
  layout and typed links, and links to a route in another folder. `fixture/fw` and `fixture/Cargo.lock` come from
  [`js/rebuild-bench`](../../js/rebuild-bench/README.md), so the dependencies and their versions are the same as in S1.
- **Codegen:** `fixture/codegen` scans `src/routes`, reads each param type from the `load` function and writes one module per route with
  `#[path]`, the router and the typed links. It finds the type by searching the text; the real scanner will parse the file.
- **Layouts:** `single` is one crate whose `build.rs` runs the codegen. `groups` has the shared code and the links in a library, one crate
  per top-level route folder above it, and a small binary. There the `split` tool stands in for `vivuko dev`: it writes the crates and
  rewrites a generated file only when its text changes. `groups-scan` is the same split with a `build.rs` in every crate instead.
  The route files and the shared files are the same in all three.
- **Edits:** `text`, `logic` and `struct` (a field added to a serialized type) change one route file. `param` changes the type of a route
  param, `add` adds a route file, `shared` adds a field to a type that every route serializes. The run fails when the generated code changes
  on an edit that leaves the tree and the signatures alone.
- **Fair turns:** the idle gate, the turns and the median come from `js/rebuild-bench`. A sample counts only when the CPU was idle before it
  and no other Rust build ran right before or right after it. Each sample is saved at once. After 60 minutes (`--minutes`) the run stops with
  exit code 2, and the same command goes on where it stopped. A changed test app, compiler or CPU starts again from zero.
- **Output:** two tables on stdout (to the first response, and the build alone) and every sample in `target/s4/result.json`.

On Windows the app links the framework as a dylib with `rust-lld`, on Linux statically, as ADR-0001 decided. For Linux, run the same command
in a container that has Rust 1.100.0 and Bun, from the repository root, with the output in a volume:

```sh
docker run --rm -v "$PWD:/repo" -v vivuko-s4:/out -w /repo/docs/spikes/route-codegen <image> bun src/main.ts --out /out
```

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
