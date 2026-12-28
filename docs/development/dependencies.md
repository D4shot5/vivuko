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

`cargo vet` (`supply-chain/`): `cargo vet init` exempted the v0.0 tree, and the `toml` crates were exempted with it in the same bootstrap PR; every later dependency or version bump needs an audit or an imported one (Mozilla, Google, Bytecode Alliance). `xtask` is held to `safe-to-run`, every shipped crate to `safe-to-deploy`. Unsafe uses per crate are ratcheted in `supply-chain/unsafe.json` (`cargo xtask unsafe`).

Transitive build scripts allowed: `proc-macro2`, `quote` (through `serde_derive`), `crossbeam-deque`, `crossbeam-epoch`, `crossbeam-utils` (through `ignore`).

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
