# Toolchain + Dependencies

> Rust 1.100 toolchain, compile-time budgets, JS (Bun) and Python (uv) policies, every pinned crate and dev tool.
> Sections: [§2](#2-toolchain), [§6](#6-dependencies-workspacedependencies). Part of the `vivuko` framework plan; index and § map in [README](README.md).

## 2. Toolchain

### `rust-toolchain.toml`
```toml
[toolchain]
channel = "1.100.0"
components = ["rustfmt", "clippy", "rust-analyzer", "rust-src"]
profile = "minimal"
```

### Root `Cargo.toml`
```toml
[workspace]
resolver = "3"
members = ["crates/*", "extensions/*", "labs/*", "examples/*", "tests/e2e", "tests/compat/*", "tests/sim", "tests/fuzz", "tests/models", "xtask"]
exclude = ["fuzz"]
default-members = ["crates/*", "examples/*"]          # e2e runs explicitly with -p

[workspace.package]
version = "0.1.0"                                       # lockstep for crates/* only; extensions + labs set their own
edition = "2024"
rust-version = "1.100"
license = "MIT OR Apache-2.0"
repository = "https://github.com/vivuko/vivuko"

# [workspace.lints.rust] + [workspace.lints.clippy]: full verified set in §20 (G2).
# The same set ships to user apps via `vivuko new`.

# Fast dev builds (also generated into user apps)
[profile.dev]
debug = "line-tables-only"
split-debuginfo = "unpacked"

[profile.dev.package."*"]
opt-level = 1                                           # deps optimized once, app code stays fast to compile

[profile.release]
lto = "thin"
codegen-units = 1
overflow-checks = true
debug = "line-tables-only"
split-debuginfo = "packed"
strip = "debuginfo"                                      # symbols stay; split debug file uploaded for Sentry / R9xxx bundles
```

### Why 1.100 matters
- `!` (never type) stable → used only for **infallible** extractors and services (`Infallible` is now an alias of `!`, matching tower/axum error types).
- **Not** for control flow: `not_found()` / `forbidden()` return `vivuko::Error` values and `redirect()` returns a `Redirect` response value, because diverging in an async handler would mean panicking (`panic = "deny"`, `G4-PANIC-PATH`).
- Cargo **dependency cooldowns** (opt-in) → on in CI (G7).
- Cargo **unused-dependency warnings** → part of G7.
- Upgrade policy: follow stable every 6 weeks. MSRV = latest stable until 1.0, then stable − 2.
- **CI-only pinned nightly** for tools that need it: `cargo-public-api` (Q7/Q8, every PR), `cargo-minimal-versions` (Q5), `cargo-fuzz` (Q9 nightly runs), Miri (Q23 nightly runs), `dylint` (later). One dated nightly, pinned in `.vivuko/guard/tools.toml`, bumped monthly by the upgrade bot. `kani` brings its own toolchain. Users and app builds never need nightly.

### Compile-time budgets (measured in CI, fail on regression)
| Metric | Budget |
|---|---|
| `vivuko new --template minimal` cold build | baseline measured in v0.1, then fixed (target < 60 s) |
| `vivuko new --template saas` cold build | tracked from v0.5, when the template exists, regression ≤ +10% per release (expect minutes, not seconds) |
| incremental rebuild after editing one route | < 3 s for text, logic and type edits. Linux meets it; on Windows the limits are < 4 s for text and logic and < 6 s for type changes until it does ([ADR-0006](../decisions/0006-route-groups.md)) |
| markup edit → browser (HMR, no rebuild) | < 300 ms |
| `vivuko guard --fast` on changed files | < 15 s |
| macro expansion size per route | tracked, ≤ +10% per release |

How: rustc compiles a crate as a unit, so per-route files only help incremental compilation. Spike S1 measured what helps ([ADR-0001](../decisions/0001-dev-rebuilds.md)): on Windows a **dev-only dylib** (deps + framework prebuilt, only the features the app uses) with `rust-lld`; on Linux a static build is enough; on both, splitting the routes into crates helps type changes most: in the 200-route app of spike S4 a type change took 4.4 s in place of 13.8 s on Windows and 1.8 s in place of 10.8 s on Linux ([ADR-0006](../decisions/0006-route-groups.md)), so `vivuko dev` builds each top-level route folder as its own crate. HMR covers markup. Also: light proc macros ([§4.2](02-architecture.md#42-crates)), `opt-level = 1` for deps, LLD (the default linker on x86_64 Linux). Budgets come from the measured v0.1 baseline, not from guesses.

### 2.1 JS policy: Rust first, Bun as the minimal fallback
| Need | Tool | Lang |
|---|---|---|
| bundle runtime, action chunks, TS islands (`.ts` transform included) | `rolldown` | Rust |
| minify / parse / emit JS | `oxc` | Rust |
| lint + format JS/TS | `biome` 2.6 | Rust binary |
| CSS | `lightningcss` | Rust |
| Tailwind (suggested utility layer, [§12](05-ui-and-components.md#12-components--ui-library-shadcn-style)) | Tailwind v4.3.5 standalone binary, pinned + checksummed, fetched by `vivuko tools fetch` into a local cache (CI and the docker preset cache it, so builds work offline) | no Node |
| browser e2e | `chromiumoxide` (CDP), `fantoccini` (WebDriver) | Rust |
| load test / MCP tests | `oha` / `rmcp` client | Rust |
| **npm packages for islands** | **`bun install`** | Bun |
| **TS type-check** (runtime, generated SDK, islands) | **`tsc` (TypeScript 7.0.2, native) via Bun** | Go binary |
| **runtime unit tests in a DOM** | **`bun test` + `happy-dom`** | Bun |
| **TS SDK / Query hooks tests** | **`bun test`** | Bun |

Rules:
- Bun pinned: `"packageManager": "bun@1.4.5"` in `js/package.json` + `bun-version: 1.4.5` in CI. Lockfile `js/bun.lock` committed, `--frozen-lockfile` in CI.
- Framework JS lives only in `js/`. `runtime.js` is built by `cargo xtask build-runtime` (rolldown, Rust) and embedded with `include_bytes!`.
- TS islands **without** npm packages build with rolldown alone; rolldown strips types without checking them. Type-checking islands (and their generated props `.d.ts`) needs `tsc` via Bun. No Bun → `S0510` warning, never silent.

### 2.2 Python policy: uv as the single entry point, only when Python is used
Python appears in exactly two places: Python job workers and generated Python clients ([§14](06-python-and-data.md#14-python--data-interop)). Apps without them need no Python at all, and the framework's own tooling never uses Python.

| Need | Tool | Lang |
|---|---|---|
| get the toolchain | `vivuko tools fetch uv`: uv 0.13 standalone binary, pinned + checksummed in `tools.toml`, cached like Tailwind | Rust binary |
| CPython | `uv python install` from `.python-version` (uv-managed builds, no system Python) | — |
| venv, dependencies, lockfile | `uv sync --locked`; `uv.lock` committed | Rust |
| build + publish (`vivuko-py`, `vivuko-django`) | `uv build` (`uv_build` backend) + `uv publish` (trusted publishing) | Rust |
| format + lint | `ruff format` / `ruff check` 0.17 (`select = ["ALL"]`) | Rust |
| type check | `ty check` 1.2 (warnings are errors) | Rust |
| tests | `pytest` 9.2 | Python |
| vulnerabilities | `uv audit --locked --output-format json` | Rust |
| supply-chain cooldown | `[tool.uv] exclude-newer = "7 days"`, the same idea as Cargo cooldowns | — |

Rules:
- ruff, ty and pytest are **dev-group pins in `uv.lock`**, run through `uv run --locked …`; never global installs, never ambient `uvx` or `uv format` / `uv check` tool versions. The lockfile is the one source of versions, the cooldown applies to the tools too, and the upgrade bot bumps them like any dependency.
- Pins respect the cooldown: the newest release older than 7 days. Checked 2026-12-12: ruff 0.17.6, ty 1.2.0, pytest 9.2.0, pydantic 2.14.4 (verified: the cooldown rejects ruff 0.17.7, released 2 days earlier).
- Supported CPython: the three newest minors (today 3.13, 3.14, 3.15) plus the free-threaded build of the newest (3.15t; `pydantic` 2.14.4 installs from wheels there with the GIL off). The floor moves every October with the new CPython release.
- Framework Python lives only in `py/` (a uv workspace). `vivuko-py` has one runtime dependency, `pydantic` 2; HTTP uses the standard library, so a worker image carries no web stack.
- No pip, Poetry, conda, tox, nox or `setup.py`. Zero-comment policy applies to Python too (`G3-COMMENT-PY`, [§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)).
- Without uv, `vivuko check` warns `S0701 python worker not checked`, never silent (same as `S0510` for islands).

---

## 6. Dependencies: `[workspace.dependencies]`

> Resolves cleanly (`cargo generate-lockfile`, 2026-12-13): **991 packages** for core, batteries, compiler and test crates; 704 of them reach release builds (normal edges, Linux). The earlier count (879) left out the compiler crates (`oxc`, `rolldown`, `lightningcss`) and a few batteries; the complete list resolved to 1,016 before the fixes below. One `axum` 0.8.9, one `sqlx` 0.9.1, one `reqwest` 0.13.5, one `tower-sessions-core` 0.15. Release-build duplicates of direct dependencies, on the `cargo deny` skip list (5, the whole budget; [§22](10-stability-and-evergreen.md#22-stability-engineering) admission rule 5): `syn` 1 + 2 + 3, `tower-http` 0.6 + 0.7, `toml` 0.8 + 1.2, `thiserror` 1 + 2, `rand` 0.8 + 0.9 + 0.10.
> Fixes from that resolve: `oauth2` without default features (no reqwest 0.12); `apalis-postgres` without `tokio-comp` and `sqlx` with `tls-rustls-aws-lc-rs` (Postgres TLS is chosen explicitly instead of arriving through apalis-postgres, and on aws-lc instead of `ring`, so release builds carry one TLS crypto backend; checked on all four tier targets); `image` with three decoders (−39 packages, a smaller surface for user uploads); `comrak` without `onig` (no C regex library).
> With the interop and 3D crates (extensions + labs, [§14](06-python-and-data.md#14-python--data-interop), [§34](17-extensions-motion-3d.md#34-motion--3d)) added: 1,102 packages, still one `sqlx` 0.9.1 and one `object_store` 0.14.2. Their transitive duplicates (`darling` and `fancy-regex` via the Candle backend's tokenizers, `fancy-regex` and `quick-xml` via comrak's highlighter, `atoi` via `arrow`, `base64` 0.13 via `gltf`) go on the extensions' own skip lists, never the core one.

```toml
[workspace.dependencies]
# ── foundation ───────────────────────────────────────────────
tokio              = { version = "1.54",   features = ["full"] }
tokio-util         = { version = "0.7.20", features = ["io"] }
axum               = { version = "0.8.9",  features = ["macros", "ws"] }
hyper              = { version = "1.13",   features = ["full"] }
tower              = { version = "0.5.3",  features = ["full"] }
tower-http         = { version = "0.7.1",  features = ["compression-full", "cors", "trace", "fs", "timeout", "request-id"] }
http               = "1.6"
bytes              = "1.12"
futures            = "0.3.34"
serde              = { version = "1.0.230", features = ["derive"] }
serde_json         = "1.0.157"
serde_qs           = "1.1"
percent-encoding   = "2.3"
uuid               = { version = "1.29", features = ["v7", "serde"] }
thiserror          = "2.0.21"
anyhow             = "1.0.105"          # CLI only
tracing            = "0.1.44"
tracing-subscriber = { version = "0.3.23", features = ["env-filter", "json"] }

# ── macros / schema / compiler ───────────────────────────────
syn                = { version = "3.0.10", features = ["full", "visit", "extra-traits"] }
quote              = "1.0.47"
proc-macro2        = "1.0.107"
rstml              = "0.13"             # view! markup parser (syn 3)
tw_merge           = "0.1.22"           # cn! class merge, Tailwind v4 aware
prettyplease       = "0.3.0"            # vivuko expand
schemars           = { version = "1.2.3", features = ["uuid1"] }   # single schema source
oxc                = "0.162"
rolldown           = "1.5"
lightningcss       = "1.0.0-alpha.72"   # behind `css` feature

# ── agent / security ─────────────────────────────────────────
rmcp               = "3.13"
jsonwebtoken       = "12.0"
governor           = "0.10"             # own tower rate-limit layer on top

# ── dev / CLI ────────────────────────────────────────────────
clap               = { version = "4.6.10", features = ["derive"] }
notify             = "9.0"
notify-debouncer-full = "0.8"
cargo_metadata     = "0.23"
toml               = "1.2"
ignore             = "0.4.35"
rust-embed         = { version = "8.14", features = ["axum"] }
mime_guess         = "2.0.5"            # last release 2024-06: admitted as "done/stable" (docs/development/dependencies.md)
subsecond          = "0.7.10"           # experimental flag only

# ── batteries (wrapped by vivuko::*, users never import these) ─
sqlx               = { version = "0.9.1", features = ["runtime-tokio", "tls-rustls-aws-lc-rs", "postgres", "sqlite", "uuid", "migrate"] }   # TLS to managed Postgres on the same aws-lc crypto as rustls
jiff               = { version = "1.1", features = ["serde"] }
rand               = "0.10"             # vivuko::rand (apalis already pulls 0.10)
ammonia            = "4.2"
garde              = { version = "0.23", features = ["derive", "email", "url"] }
tower-sessions     = "0.15"
tower-sessions-sqlx-store = { version = "0.16", features = ["postgres"] }
tower-sessions-moka-store = "0.16"      # memory store
# redis session store: own ~150-line impl on `redis` 1.8 (tower-sessions-redis-store pulls `fred`, last release 2025-02 → fails admission rule 1)
cookie             = "0.18"
axum-extra         = { version = "0.12", features = ["cookie", "typed-header"] }
moka               = { version = "0.12.16", features = ["future"] }
redis              = { version = "1.8", features = ["tokio-comp", "connection-manager"] }
argon2             = "0.6"
oauth2             = { version = "5.0", default-features = false }   # our reqwest 0.13 client via its AsyncHttpClient trait: no second reqwest
webauthn-rs        = "0.6"
totp-rs            = "6.0"
genai              = "0.7"
pgvector           = { version = "0.4.2", features = ["sqlx", "serde"] }   # vivuko::db Vector (§14.3)
object_store       = { version = "0.14", features = ["aws", "gcp", "azure"] }
image              = { version = "0.25", default-features = false, features = ["jpeg", "png", "webp"] }   # three decoders for user uploads; no rayon pool next to tokio
lettre             = { version = "0.11.26", default-features = false, features = ["builder", "smtp-transport", "tokio1-rustls", "aws-lc-rs", "rustls-platform-verifier", "hostname"] }
apalis             = "1.3"
apalis-postgres    = { version = "1.2", default-features = false, features = ["migrate"] }   # its tokio-comp adds sqlx's ring TLS; our sqlx sets runtime + TLS
apalis-redis       = "1.3"
apalis-cron        = "1.3"
croner             = "5.0"
rust-i18n          = "4.2"
opentelemetry      = "0.33"
opentelemetry-otlp = "0.33"
tracing-opentelemetry = "0.34"
metrics            = "0.25"
metrics-exporter-prometheus = "0.19"
sentry             = { version = "0.49", default-features = false, features = ["backtrace", "contexts", "panic", "reqwest", "rustls", "tracing"] }

# ── extensions + labs only (§14; never in core builds) ───────
ort                = { version = "2.0.0-rc.15", default-features = false, features = ["std", "ndarray", "tracing", "api-31"] }   # vivuko-ext-ml; ONNX Runtime 1.31 lib via `vivuko tools fetch`
ort-candle         = "0.6.0"            # vivuko-ext-ml pure-Rust backend (Candle 0.11.1)
arrow              = { version = "60.2", default-features = false, features = ["csv"] }              # vivuko-ext-data
parquet            = { version = "60.2", default-features = false, features = ["arrow", "snap"] }   # vivuko-ext-data
rust_xlsxwriter    = "0.105"            # vivuko-ext-data
comrak             = { version = "1.4", default-features = false, features = ["syntect-fancy"] }   # vivuko-ext-content; pure-Rust regex for highlighting, no onig C library
gltf               = { version = "1.4", default-features = false, features = ["utils", "names"] }   # vivuko-ext-3d asset validation
meshopt            = "0.7"              # vivuko-ext-3d mesh compression; build time only (C++ via cc)
pyo3               = { version = "0.30.1", features = ["auto-initialize"] }   # vivuko-labs only (§14.6)

# ── testing (dev-dependencies only) ──────────────────────────
insta              = { version = "1.49", features = ["json", "yaml"] }
trybuild           = "1.0.127"
proptest           = "1.12"
proptest-state-machine = "0.9"         # T26 model-based tests
stateright         = "0.31"             # Q25 protocol models
arbitrary          = { version = "1.5", features = ["derive"] }   # fuzz + property inputs (Q9)
html5ever          = "0.40"             # Q24 HTML oracle
loom               = "0.7.3"            # Q10
turmoil            = "0.7.2"            # Q11
dhat               = "0.3.3"            # Q22
axum-test          = "21.1"
reqwest            = { version = "0.13.5", features = ["json", "stream"] }
wiremock           = "0.6.5"
testcontainers     = "0.28"             # GenericImage for Postgres + Redis; no modules crate (it lagged a major)
chromiumoxide      = { version = "0.9.1", default-features = false, features = ["rustls"] }   # no `tokio-runtime` feature in 0.9
fantoccini         = { version = "0.22", default-features = false, features = ["rustls-tls"] }
assert_cmd         = "2.2"
predicates         = "3.1"
tempfile           = "3.27"
pretty_assertions  = "1.4"
dssim-core         = "3.5"              # visual regression on UI previews
serial_test        = "4.0"
divan              = { package = "codspeed-divan-compat", version = "6.1" }   # divan API, CodSpeed instruction counts (Q19)
```

Admitted so far (task `web-deps`, 2026-12-23), with fewer features than the list above: `tokio` with `rt-multi-thread`, `macros`, `net`, `time`, `sync`, `signal` in place of `full`; `axum` without default features, with `http1`, `json`, `query`, `form`, `matched-path`, `original-uri`, `tokio` and without `macros` and `ws`; `tower` without default features, with `util`, `timeout`, `limit` in place of `full`. Every crate a feature pulls in needs a `cargo vet` exemption or an audit ([§22](10-stability-and-evergreen.md#22-stability-engineering) rule 3), so a feature comes in with the task that first uses it. Locked: `tokio` 1.55.0 and `tracing` 0.1.45, the newest in their lines; the rows are in [`dependencies.md`](../development/dependencies.md).

`fuzz/` is its own workspace (nightly only, `libfuzzer-sys` 0.4), so libFuzzer's C++ never builds in normal or release builds; its targets live in `tests/fuzz` and run on stable as corpus replay (Q9).

Deliberately not used: `bolero` (its derive crate pins `indexmap = "=2.11.2"`, which can't resolve next to `toml` 1.2's `^2.13`; verified), `server_fn` (own RPC; it reaches an app only inside a Leptos island's Wasm build, [§33.6](17-extensions-motion-3d.md#336-island-kinds-beyond-ts-11)), `utoipa` + `specta` (schemars only), `tower_governor` (stale; own layer on `governor`), `polars` in Rust (pulls a second `object_store` major; Polars stays on the Python side, [§14.3](06-python-and-data.md#143-l1-in-process-no-python)). `async-stripe` lives only in the `vivuko-ext-billing` extension.

### Dev tools (install, not deps)
```
cargo install cargo-nextest cargo-deny cargo-vet cargo-semver-checks cargo-mutants \
              cargo-llvm-cov cargo-shear cargo-geiger cargo-expand release-plz \
              typos-cli ast-grep prek oha mdbook \
              cargo-hack cargo-minimal-versions cargo-msrv cargo-public-api \
              cargo-unmaintained cargo-sort cargo-bloat cargo-fuzz kani-verifier \
              similarity-rs dprint rumdl lychee zizmor ripsecrets committed
cargo kani setup                                               # Kani's own toolchain (Q12, from v0.3)
vivuko tools fetch squawk                                      # Q26 from v0.2 (pinned binary; Linux + macOS builds only)
rustup toolchain install <pinned nightly> --component miri     # Q23 (pin in .vivuko/guard/tools.toml)
curl -fsSL https://bun.sh/install | bash -s "bun-v1.4.5"        # js/ tests only
cd js && bun install --frozen-lockfile
curl -LsSf https://astral.sh/uv/0.13.14/install.sh | sh        # py/ only (§2.2); apps use `vivuko tools fetch uv`
cd py && uv python install && uv sync --locked
# Chrome/Chromium on PATH (CI: browser-actions/setup-chrome); geckodriver + safaridriver nightly
# docker for DB tests (testcontainers)
# later, type-aware lints: cargo install cargo-dylint dylint-link (lint libs build on a pinned nightly)
```
