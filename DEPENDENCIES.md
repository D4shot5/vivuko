# Dependency admission log

Every direct dependency is admitted here before it lands in `[workspace.dependencies]`
([plan §22](docs/plan/10-stability-and-evergreen.md#22-stability-engineering)). `cargo deny` enforces licenses,
sources, duplicate versions and build scripts; this file records why each one is here.

| Crate | Version | Used by | Why | Build script |
|---|---|---|---|---|
| `serde` | 1.0.230 | `vivuko-diag`, `xtask` | serialization of every wire format | yes (`serde`, `serde_core`), allowed in `deny.toml` |
| `serde_json` | 1.0.157 | `vivuko-diag`, `xtask` | `vivuko.diag/1` JSON | yes (`serde_json`, `zmij`), allowed |
| `ignore` | 0.4.35 | `xtask` | `.gitignore`-aware file walk for `G1-CONFIG-COMMENT` | via `crossbeam-*`, allowed |
| `toml` | 1.2 (`std`, `serde`, `parse` only) | `xtask` | reads `supply-chain/audits.toml` to find `unsafe-reviewed` audits (Q27) | no |

`cargo vet` (`supply-chain/`): `cargo vet init` exempted the v0.0 tree, and the `toml` crates were exempted with it in the same bootstrap PR; every later dependency or version bump needs an audit or an imported one (Mozilla, Google, Bytecode Alliance). `xtask` is held to `safe-to-run`, every shipped crate to `safe-to-deploy`. Unsafe uses per crate are ratcheted in `supply-chain/unsafe.json` (`cargo xtask unsafe`).

Transitive build scripts allowed: `proc-macro2`, `quote` (through `serde_derive`), `crossbeam-deque`, `crossbeam-epoch`, `crossbeam-utils` (through `ignore`).
