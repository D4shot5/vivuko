# Dependency admission log

Every direct dependency is admitted here before it lands in `[workspace.dependencies]`
([plan §22](../plan/10-stability-and-evergreen.md#22-stability-engineering)). `cargo deny` enforces licenses,
sources, duplicate versions and build scripts; this file records why each one is here.

| Crate | Version | Used by | Why | Build script |
|---|---|---|---|---|
| `serde` | 1.0.230 | `vivuko-diag`, `vivuko-testing`, `xtask` | serialization of every wire format | yes (`serde`, `serde_core`), allowed in `.config/deny.toml` |
| `serde_json` | 1.0.157 | `vivuko-diag`, `vivuko-cli`, `vivuko-testing`, `xtask` | `vivuko.diag/1` JSON, `--json` answers, messages of cargo and rustc | yes (`serde_json`, `zmij`), allowed |
| `ignore` | 0.4.35 | `xtask` | `.gitignore`-aware file walk for `G1-CONFIG-COMMENT` | via `crossbeam-*`, allowed |
| `toml` | 1.2 (`std`, `serde`, `parse` only) | `xtask` | reads `supply-chain/audits.toml` to find `unsafe-reviewed` audits (Q27), `.vivuko/guard/tools.toml` and the diag registry `crates/vivuko-diag/codes/*.toml` | no |
| `tokio` | 1.55.0 (`rt-multi-thread`, `macros`, `net`, `time`, `sync`, `signal`; tests add `io-util` and `test-util`) | `vivuko` | async runtime under the server, its tasks and its timers | via `libc`, allowed |
| `axum` | 0.8.9 (no default features; `http1`, `json`, `query`, `form`, `matched-path`, `original-uri`, `tokio`) | `vivuko` | router and extractors that the generated routes use | via `httparse` (through `hyper`), allowed |
| `tower` | 0.5.3 (no default features; `util`, `timeout`, `limit`) | `vivuko` | `Service` and `Layer` for the framework's middleware | no |
| `http` | 1.6.0 | `vivuko` | request, response, header and status types | no |
| `tracing` | 0.1.45 | `vivuko` (dev-dependency until a task logs with it) | structured logs and spans | no |
| `syn` | 3.0.10 (`full`, `visit`, `extra-traits`) | `vivuko` (dev-dependency until the macros use it) | parses Rust in the macros | no |
| `quote` | 1.0.47 | `vivuko` (dev-dependency until the macros use it) | writes Rust in the macros | yes, allowed |
| `proc-macro2` | 1.0.107 | `vivuko` (dev-dependency until the macros use it) | token streams for `syn` and `quote` | yes, allowed |

`cargo vet` (`supply-chain/`): `cargo vet init` exempted the v0.0 tree, and the `toml` crates were exempted with it in the same bootstrap PR. The owner exempted the web crates on 2026-12-23 and 2026-12-24 (task `web-deps`): 42 new crate versions at `safe-to-deploy`, each at its locked version, and `windows-sys` 0.61.2 and `windows-link` 0.2.1 raised from `safe-to-run`, because `tokio` ships them on Windows. Four of the 42 (`atomic-waker`, `futures-core`, `futures-sink`, `percent-encoding`) also have imported audits; their exemption is for the unsafe ratchet, which doesn't count those. The exemption list only gets shorter: `tasks/v0.1/accept/web-deps.rs` holds every name, version and criteria and fails on a new one. Every other dependency or version bump needs an audit or an imported one (Mozilla, Google, Bytecode Alliance); the web crates brought 13 more imported audits from Mozilla and Bytecode Alliance, and no new source. `xtask` is held to `safe-to-run`, every shipped crate to `safe-to-deploy`. Unsafe uses per crate of the Linux build are ratcheted in `supply-chain/unsafe.json` (`cargo xtask unsafe`): 10,293 in 53 crates, up from 3,110 in 13 before the web crates. `cargo geiger` 0.14.0 can't parse `src/lib.rs` of `signal-hook-registry` 1.4.9 (through `tokio`), so that file's unsafe uses are missing there, `forbids_unsafe: true` for that crate is wrong, and the guard warns about it (`G7-UNSAFE-UNREAD`). Code that only runs on Windows or macOS isn't counted. For the ratchet, a count may grow with an `unsafe-reviewed` audit, or with an exemption for exactly that crate and version. An exemption covers the version, not the count: a new feature can bring more unsafe code of the same version, so `--update` names every growth it accepts (`G7-UNSAFE-ACCEPTED`).

Transitive build scripts allowed: `proc-macro2`, `quote` (through `serde_derive`), `crossbeam-deque`, `crossbeam-epoch`, `crossbeam-utils` (through `ignore`), `libc` (through `tokio`), `httparse` (through `axum` and `hyper`). No admitted crate compiles C.

License exception: `BSD-3-Clause` for `matchit` only (through `axum`; `MIT AND BSD-3-Clause`).

Duplicate versions on the `cargo deny` skip list (1): `windows-link` 0.2.1 (through `windows-sys` 0.61.2) next to 0.101.0 (through `tokio`).

### JS (`js/`, dev only, never shipped)

Pinned exactly in `js/package.json`, locked in `js/bun.lock` (`bun install --frozen-lockfile` in CI). `js/bunfig.toml` sets a 7-day `minimumReleaseAge` cooldown, so a pin is the newest release older than a week (checked 2026-12-14: biome 2.6.11 is 2 days old, so 2.6.10).

| Package | Version | Why |
|---|---|---|
| `typescript` | 7.0.2 | native `tsc --noEmit` type-check of the runtime, SDK and islands |
| `@biomejs/biome` | 2.6.10 | lint + format for TS/JS and the JSON configs in `js/` |
| `happy-dom` | 21.0.4 | DOM for runtime unit tests (T11) |
| `@happy-dom/global-registrator` | 21.0.4 | registers happy-dom globals in the `bun test` preload |
| `@types/bun` | 1.4.5 | types for `bun:test` and the Bun runtime, matching Bun 1.4.5 |
| `axe-core` | 4.14.1 | accessibility checks in DOM tests |
| `ajv` | 8.20.0 | validates every `schemas/*.v1.json` in strict mode against its fixtures and the repo files it describes; brings `fast-deep-equal`, `fast-uri`, `json-schema-traverse`, `require-from-string` |
