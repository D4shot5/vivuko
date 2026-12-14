# vivuko

**The full-stack Rust framework where agents are first-class users, as builders and as callers.**

Rust 1.100 · edition 2024 · tokio · axum · tower · hyper. Licensed MIT OR Apache-2.0.

> Status: **v0.0, foundations.** Nothing here is usable yet. The workspace, the guards and CI come first;
> the server core lands in v0.1. The plan for 1.0 is in [docs/plan/](docs/plan/README.md).

## Build

```sh
rustup toolchain install          # reads rust-toolchain.toml (1.100.0)
cargo build --workspace
cargo xtask guard --fast          # local checks, < 15 s
cargo xtask guard --full          # what CI runs
```

Guard tools for v0.0, at the versions pinned in [`.vivuko/guard/tools.toml`](.vivuko/guard/tools.toml):

```sh
cargo install --locked cargo-nextest@0.9.152 cargo-deny@0.22.0 cargo-vet@0.10.5 cargo-geiger@0.14.0 \
  cargo-shear@1.14.1 typos-cli@1.53.0 ast-grep@0.51.4
cargo xtask tools                 # checks what you have against the pins
```

The CI-only nightly (Miri) is pinned there as well; to run it by hand:

```sh
rustup toolchain install "$(cargo xtask tools --nightly)" --profile minimal --component miri,rust-src
cargo "+$(cargo xtask tools --nightly)" miri test -p vivuko-diag
```

## Layout

| Path | What |
|---|---|
| `crates/vivuko` | facade crate |
| `crates/vivuko-diag` | diagnostics in the `vivuko.diag/1` format |
| `xtask` | `cargo xtask guard` |
| `.vivuko/guard/rules` | ast-grep anti-slop rules, with fixtures in `.vivuko/guard/rule-tests` |
| `schemas` | versioned contracts (`diag.v1.json` first) |
| `docs/plan` | the framework plan |

Contributors and coding agents start with [AGENTS.md](AGENTS.md).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
