# 🌉 Vivuko: the agent-first, full-stack Rust web framework

[![CI](https://github.com/D4shot5/vivuko/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/D4shot5/vivuko/actions/workflows/ci.yml)
[![Rust 1.100](https://img.shields.io/badge/rust-1.100-orange?logo=rust)](rust-toolchain.toml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#-license)
[![Status: pre-alpha](https://img.shields.io/badge/status-pre--alpha-red)](#-project-status)

**Vivuko is an open-source, agent-first, full-stack web framework for Rust, built on Tokio, Axum, Tower and Hyper.**
It is designed around the [Model Context Protocol (MCP)](https://modelcontextprotocol.io), tools and skills, so that AI coding
agents can build your app and AI agents can call it. You will write a server function once: it can be an MCP tool first, then a
type-safe RPC endpoint, and then part of a page with server-side rendering (SSR) and file-based routing, for people.

*Vivuko* is Swahili for "crossings": it bridges agents and your app, and server and browser.

> [!WARNING]
> 🚧 **Pre-alpha: you can't build an app with Vivuko yet.** The repository is at v0.0 (foundations). What works today is
> the error and diagnostics crate and the quality tooling. Everything else on this page is planned, and marked 🗓️ in the tables.

**Contents:** [Why Vivuko](#-why-vivuko) · [Features](#-features) · [Code](#-what-the-code-looks-like) ·
[Tech stack](#-tech-stack) · [Status](#-project-status) · [Roadmap](#-roadmap) ·
[Contributing](#-build-and-contribute) · [FAQ](#-faq)

## 💡 Why Vivuko

Coding agents now write a lot of web code, and apps are increasingly called by agents as well as by people. Vivuko puts agents
first in both roles. People set the goals, approve what must not be automatic, and use the finished app.
[ADR-0004](docs/decisions/0004-agent-first-surface.md) records why. These are the ideas it is being built on:

🎯 **The main goal: make bugs hard to write.** The compiler and the guards should stop a mistake before it merges, whether an
agent or a person made it. No framework can promise zero bugs, so Vivuko plans to test each protection against real buggy code and
publish how many bugs still slip through.

- 🤖 **Agents as builders.** Errors are structured JSON with a stable code, a cause and a fix, and guards check every change.
  This already runs on Vivuko's own code. A development MCP server will let agents inspect routes, functions and errors.
- 📞 **Agents as callers.** One attribute on a server function will expose it as an MCP tool with a scope. Destructive actions
  will wait for a person's approval, and no destructive tool ships before that approval does.
- 📚 **Skills included.** The crate will ship skills that teach agents each task, at the same version as the code. A feature
  will count as done only when an agent can reach it, a skill teaches it, and its errors carry a fix.
- 🖥️ **A web UI for people.** Pages will be the second surface of the same functions: rendered on the server, accessible, and
  working without JavaScript.
- 🦀 **Bugs that don't compile.** Typed ids, permissions, secrets and validated input will turn whole classes of web bugs
  into compile errors.
- 🔋 **One crate.** Database, auth, sessions, forms, cache, jobs, mail and storage will come from `vivuko`, not from a dozen
  crates you wire together yourself.
- 🧩 **Your choice.** Our parts are the suggestion. You'll be able to point one at another service, plug in your own, or leave it
  out, and Vivuko will list any protection that choice switches off. Our own parts will have to earn being the default: they'll be
  compared with the strongest alternatives on features, speed and how well agents work with them.
- ☁️ **Stateless servers.** Any server will be able to answer any request, with no sticky sessions. Sessions, jobs and files
  live in shared stores, and UI state lives in the page.
- 📏 **Measured, not promised.** Risky ideas are tested before they're built, and the results are published even when they
  miss the target, as in [ADR-0001](docs/decisions/0001-dev-rebuilds.md) on rebuild times.

## ✨ Features

### ✅ Working today (v0.0)

| | Feature | Where |
|---|---|---|
| 🩺 | Machine-readable diagnostics in the `vivuko.diag/1` JSON format, backed by a registry of error codes | [`crates/vivuko-diag`](crates/vivuko-diag) |
| 🚦 | Typed errors and results for handlers: `Error`, `Result`, `Status`, `not_found()`, `forbidden()`, `redirect()` | [`crates/vivuko`](crates/vivuko) |
| 🛡️ | One command for formatting, strict Clippy, ast-grep rules, dependency audits and tests: `cargo xtask guard` | [`xtask`](xtask) |
| 📐 | Versioned JSON Schemas for the diagnostics, guard and project files defined so far | [`schemas`](schemas) |
| ⏱️ | A benchmark for how long a code edit takes to show up in a 50-route app | [`js/rebuild-bench`](js/rebuild-bench) |

### 🗓️ Planned for 1.0

| | Feature | Target |
|---|---|---|
| 🧠 | Development MCP server, so coding agents can inspect routes, functions and errors | v0.1 |
| 🛰️ | `#[tool]` functions served to AI agents over a stateless `/mcp` endpoint, with scopes and idempotency | v0.1 for development, v0.2 for production |
| 📚 | Skills for coding agents, shipped in the crate | from v0.1 |
| ✋ | Destructive tools that wait for a person's approval, with an audit table | v0.3 |
| 🗂️ | File-based routing with typed links, search params, layouts and loaders | v0.1 |
| ⚡ | Server-side rendering with an HTML-like `view!` macro; streaming from v0.2 | v0.1 |
| 🔌 | Type-safe RPC through `#[server]` functions, with CSRF protection and idempotency keys | v0.1 |
| 🐘 | PostgreSQL and SQLite with compile-time checked SQL | v0.1 |
| 🧩 | Public adapters, so you can use another service, your own code or another crate in place of a built-in part | from v0.1 |
| 📝 | Forms that work without JavaScript, plus sessions, cache and authentication | v0.2 |
| 🧭 | SPA navigation and partial page updates from a runtime of 2 KB or less | v0.2 |
| 🏝️ | Signals, optimistic updates and TypeScript islands, with no hydration and no required WebAssembly | v0.3 |
| 📦 | Static generation (SSG), incremental regeneration (ISR), background jobs, mail, file storage and OpenAPI 3.1 | v0.4 |
| 📱 | Progressive web app (PWA) support and a UI starter set | v0.5 |

The [release matrix](docs/plan/15-release-matrix.md) lists every feature and the release it is planned for.

## 👀 What the code looks like

**Today**, the error values handlers will return:

```rust
fn find(id: u32) -> vivuko::Result<u32> {
    (id != 0).then_some(id).ok_or_else(vivuko::not_found)
}

let error = find(0).unwrap_err();
assert_eq!(error.code(), "R1401");
assert_eq!(error.status(), vivuko::Status::NOT_FOUND);
```

**Planned**, one server function that is also an MCP tool, and the loader behind its page. This doesn't compile yet, and the
API may change:

```rust
use vivuko::prelude::*;

/// Like a post. Returns new like count.
#[server]
#[tool(scope = "posts:write")]
async fn like(id: PostId, user: Auth, db: Db) -> Result<u32> {
    let can = user.can::<LikePost>(id)?;
    db.posts().like(can).await
}

/// Load a post by id.
#[loader]
async fn load(id: PostId, db: Db) -> Result<Post> {
    db.posts().find(id).await?.ok_or_else(vivuko::not_found)
}
```

## 🧰 Tech stack

| Area | Technology | State |
|---|---|---|
| 🦀 Language | [Rust](https://www.rust-lang.org) 1.100, edition 2024 | ✅ in use |
| 🧾 Serialization | [Serde](https://serde.rs), JSON, TOML | ✅ in use |
| 🟨 Client runtime tooling | [TypeScript](https://www.typescriptlang.org) 7, [Bun](https://bun.sh) 1.4, [Biome](https://biomejs.dev) | ✅ in use |
| 🧪 Testing | [cargo-nextest](https://nexte.st), doctests, [Miri](https://github.com/rust-lang/miri), happy-dom, axe-core | ✅ in use |
| 🔍 Code quality | Clippy, rustfmt, [ast-grep](https://ast-grep.github.io), typos | ✅ in use |
| 🔐 Supply chain | [cargo-deny](https://github.com/EmbarkStudios/cargo-deny), [cargo-vet](https://mozilla.github.io/cargo-vet/), cargo-geiger, cargo-shear | ✅ in use |
| 🌐 Async and HTTP | [Tokio](https://tokio.rs), [Axum](https://github.com/tokio-rs/axum) 0.8, [Tower](https://github.com/tower-rs/tower), [Hyper](https://hyper.rs) | 🗓️ v0.1 |
| 🐘 Database | [SQLx](https://github.com/launchbadge/sqlx) with PostgreSQL or SQLite | 🗓️ v0.1 |
| 📜 Schemas | [schemars](https://github.com/GREsau/schemars) for MCP tool schemas, OpenAPI 3.1 and TypeScript types | 🗓️ from v0.1 |
| 🎨 Styling | [Tailwind CSS](https://tailwindcss.com) v4 standalone, no Node.js needed | 🗓️ v0.2 |
| 🤖 Agent protocol | [Model Context Protocol](https://modelcontextprotocol.io) | 🗓️ from v0.1 |

There is no Node.js or npm in the toolchain. [The dependency log](docs/development/dependencies.md) records why each dependency is here.

## 📍 Project status

**Current milestone: v0.1, server core and agent tools.**

- ✅ **In place:** the workspace, CI on Linux, macOS and Windows, the guard runner, the diagnostics registry, the first v1
  schemas, seven of them frozen, and experiments for [rebuild times](docs/decisions/0001-dev-rebuilds.md), the
  [`view!` macro](docs/decisions/0002-view-parser.md) and the [browser runtime](docs/decisions/0003-browser-runtime.md).
- 🧾 **Planned in detail:** v0.1 is split into small tasks in [`tasks/v0.1`](tasks/v0.1), each with acceptance tests written before the code.
- 🚧 **Started:** the frame of the `vivuko` program, without commands so far, and the test helpers for v0.1.
- 🔨 **Still open from v0.0:** some tooling and the accounts and names a release needs.

There is no MCP server and there are no app skills yet. They come with the server core, in v0.1. The
[roadmap](docs/plan/13-roadmap.md) has the full checklist.

Nothing is published to crates.io yet. ⭐ Star or watch the repository to follow along.

## 🧭 Roadmap

| Release | Theme |
|---|---|
| **v0.0** 👈 | Foundations: workspace, CI, guards, diagnostics |
| v0.1 | Server core and agent tools: development MCP, `#[tool]` on `/mcp`, skills, routing, RPC, SSR, database |
| v0.2 | Server-driven interactivity: forms, sessions, cache, auth, SPA navigation, streaming |
| v0.3 | Resumable client and agent approvals: signals, islands, `confirm` for destructive tools |
| v0.4 | Production batteries and deployment: jobs, mail, storage, SSG, ISR |
| v0.5 | Polish, PWA, UI starter set, feature freeze |
| v1.0 | Security audit, API freeze, launch |

Details are in the [roadmap](docs/plan/13-roadmap.md) and the [full framework plan](docs/plan/README.md).

## 🔨 Build and contribute

You need [rustup](https://rustup.rs); the Rust version comes from [`rust-toolchain.toml`](rust-toolchain.toml).

```sh
git clone https://github.com/D4shot5/vivuko.git
cd vivuko
rustup toolchain install
cargo build --workspace
```

Install the guard tools at the versions pinned in [`.vivuko/guard/tools.toml`](.vivuko/guard/tools.toml), then run the checks:

```sh
cargo install --locked cargo-nextest@0.9.152 cargo-deny@0.22.0 cargo-vet@0.10.5 cargo-geiger@0.14.0 \
  cargo-shear@1.14.1 typos-cli@1.53.0 ast-grep@0.51.4
cargo xtask tools
cargo xtask guard --fast
cargo xtask guard --full
```

`guard --fast` is the local loop and `guard --full` is what CI runs. The JavaScript workspace needs Bun:

```sh
cd js
bun install --frozen-lockfile
bun run lint && bun run typecheck && bun test
```

<details>
<summary>🔬 Run Miri with the pinned nightly</summary>

```sh
rustup toolchain install "$(cargo xtask tools --nightly)" --profile minimal --component miri,rust-src
MIRIFLAGS=-Zmiri-disable-isolation cargo "+$(cargo xtask tools --nightly)" miri test -p vivuko-diag --locked
```

On Windows, in PowerShell:

```powershell
rustup toolchain install "$(cargo xtask tools --nightly)" --profile minimal --component miri,rust-src
$env:MIRIFLAGS = "-Zmiri-disable-isolation"
cargo "+$(cargo xtask tools --nightly)" miri test -p vivuko-diag --locked --target x86_64-unknown-linux-gnu
```

</details>

### 📁 Repository layout

| Path | What it is |
|---|---|
| [`crates/vivuko`](crates/vivuko) | The public crate that apps will depend on |
| [`crates/vivuko-diag`](crates/vivuko-diag) | Diagnostics, errors and the code registry |
| [`crates/vivuko-cli`](crates/vivuko-cli) | The `vivuko` program: one output format and one set of exit codes, no commands yet |
| [`crates/vivuko-testing`](crates/vivuko-testing) | Test helpers: compile probes and fixture apps |
| [`xtask`](xtask) | Repository tooling behind `cargo xtask` |
| [`js`](js) | The start of the browser runtime, its tests and the rebuild benchmark |
| [`docs/spikes`](docs/spikes) | Throwaway prototypes that tested the riskiest ideas |
| [`schemas`](schemas) | Versioned JSON Schemas |
| [`.vivuko/guard`](.vivuko/guard) | Guard rules, the ast-grep config, tool pins and exceptions |
| [`.config`](.config) | Clippy, cargo-deny and nextest settings |
| [`docs/bugs`](docs/bugs) | Records of bugs that reached `main`, and the check each one added |
| [`docs/decisions`](docs/decisions) | Architecture decision records |
| [`docs`](docs/README.md) | How the repo works today: workflow, setup, architecture |
| [`docs/plan`](docs/plan/README.md) | The framework plan: what will be built, and when |
| [`.agents/skills`](.agents/skills) | Skills for coding agents working on the framework, one source for every agent tool |
| [`.claude`](.claude) | Claude Code entry point, links to the skills, and subagents |

Contributors and coding agents both start with [AGENTS.md](AGENTS.md), then [docs/README.md](docs/README.md). To report a
vulnerability, see [SECURITY.md](.github/SECURITY.md).

## ❓ FAQ

**Is Vivuko ready for production?**
No. It is pre-alpha, and there is no server to run yet.

**How does Vivuko relate to Axum?**
It builds on Axum. Vivuko will generate an `axum::Router` from your route files, and you will be able to add raw Axum routes
and Tower layers at any point.

**Will I need WebAssembly, Node.js or npm?**
No. Pages are rendered on the server, with a small JavaScript runtime for interactivity. Optional TypeScript islands use Bun
for type-checking.

**Do I have to use Vivuko's database, auth or styling?**
No. They will be suggestions, and you will be able to replace or leave out each one. Tokio, Axum, the router, `view!` and the
permission core stay, because everything else is built on them.

**What does "agent-first" mean?**
Agents are the main user: AI coding agents that write the app, and AI agents that call it through MCP. When a design has to
choose, the agent's path wins, but never over a protection or a person's approval. People set the goals, approve what matters
and use the app through its pages. You can also write the code by hand, with the same commands, errors and checks.

## 📄 License

Vivuko is free and open source, including for commercial use. It is dual-licensed, so **you pick the one that suits you**:

| | License | Choose it when you want | What you keep in copies |
|---|---|---|---|
| 🟢 | [MIT](LICENSE-MIT) | The shortest, simplest terms | The copyright and license notice |
| 🪶 | [Apache-2.0](LICENSE-APACHE) | An explicit patent grant from contributors | The license and notices, with changed files marked |

Both come without a warranty. This table is a summary, not legal advice; the license files are what counts.
