# Setup

What a machine needs to build Vivuko and run every check, at the versions CI uses. The versions live in the pin files below; this
page only says how to install them.

## Pin files

| File | Pins |
|---|---|
| [`rust-toolchain.toml`](../../rust-toolchain.toml) | Rust 1.100.0 with rustfmt, clippy, rust-analyzer and rust-src, plus the `x86_64-unknown-linux-gnu` target |
| [`.vivuko/guard/tools.toml`](../../.vivuko/guard/tools.toml) | every guard tool and its exact version, and `ci-nightly`, the dated nightly for Miri |
| [`js/package.json`](../../js/package.json) | Bun (`packageManager`) and every JS dev dependency, exactly |
| [`js/bun.lock`](../../js/bun.lock) | the resolved JS tree; CI installs it with `--frozen-lockfile` |

`guard --full` fails with `G0-TOOL-PIN` when an installed tool differs from its pin. To bump a tool, edit its pin in a PR; the
file is a protected path.

## Rust

Install [rustup](https://rustup.rs), then from the repo root:

```sh
rustup toolchain install
cargo build --workspace --locked
```

`rustup toolchain install` reads `rust-toolchain.toml`. The Linux target is there because `cargo xtask unsafe` counts unsafe
uses for that target on every platform.

## Guard tools

Install the versions in `tools.toml`. `cargo xtask tools --install-spec` prints them as `name@version`, comma separated; that
is what CI feeds its installer. By hand:

```sh
cargo install --locked cargo-nextest@<pin> cargo-deny@<pin> cargo-vet@<pin> cargo-geiger@<pin> \
  cargo-shear@<pin> typos-cli@<pin> ast-grep@<pin>
cargo xtask tools
```

`cargo xtask tools` compares what is installed with the pins and names each tool that is missing or differs. Note that the
`typos` tool comes from the `typos-cli` crate.

`guard --fast` needs rustfmt, clippy, `typos` and `ast-grep`. `guard --full` needs all of them.

## Miri

Only CI runs Miri, nightly, on `vivuko-diag`. To run it locally with the pinned nightly:

```sh
rustup toolchain install "$(cargo xtask tools --nightly)" --profile minimal --component miri,rust-src
MIRIFLAGS=-Zmiri-disable-isolation cargo "+$(cargo xtask tools --nightly)" miri test -p vivuko-diag --locked
```

On Windows, add `--target x86_64-unknown-linux-gnu`. In PowerShell:

```powershell
rustup toolchain install "$(cargo xtask tools --nightly)" --profile minimal --component miri,rust-src
$env:MIRIFLAGS = "-Zmiri-disable-isolation"
cargo "+$(cargo xtask tools --nightly)" miri test -p vivuko-diag --locked --target x86_64-unknown-linux-gnu
```

The flag lets the tests read files of the repo, such as `crates/vivuko-diag/codes/`.

## Bun

The JS workspace in `js/` is pinned to Bun 1.4.5. CI reads the version from `js/package.json`. `js/bunfig.toml` installs exact
versions and refuses releases younger than seven days.

If your local Bun is another version, run every Bun command through the pinned one, so `js/bun.lock` is not rewritten:

```sh
cd js
bunx bun@1.4.5 install --frozen-lockfile
bunx bun@1.4.5 run lint
bunx bun@1.4.5 run typecheck
bunx bun@1.4.5 test
```

With Bun 1.4.5 installed, plain `bun install --frozen-lockfile && bun run lint && bun run typecheck && bun test` does the same.
If `git status` shows `js/bun.lock` changed after a run, revert that file: it means the wrong Bun ran.

## Pre-commit hook

[`.pre-commit-config.yaml`](../../.pre-commit-config.yaml) runs `cargo xtask guard --fast` before every commit. Install it
with a runner that reads that file, such as `pre-commit install` or `prek install`.

## Agent tools

The rules are in [`AGENTS.md`](../../AGENTS.md); Claude Code loads it through `.claude/CLAUDE.md`, which imports that file.
The `fw-*` skills live once, in `.agents/skills/`. Claude Code reads skills only from `.claude/skills/`, so
that folder holds one relative link per skill, `.claude/skills/<name>` to `../../.agents/skills/<name>`. The folder itself
stays a real folder: Claude Code documents linked skill entries, not a linked skills folder.

| Tool | Reads skills from |
|---|---|
| Claude Code | `.claude/skills/` only |
| Codex, Zed, Gemini CLI, Windsurf, Junie | `.agents/skills/` only |
| Cursor, GitHub Copilot, OpenCode | both |

A new skill gets its folder in `.agents/skills/` and its link in the same change; `G1-SKILL-LINT` fails on a missing, wrong or
stray link. From the repo root:

```sh
ln -s ../../.agents/skills/fw-example .claude/skills/fw-example
```

In Git Bash on Windows, run it as `MSYS=winsymlinks:nativestrict ln -s ...`; plain `ln -s` there may copy the folder instead.

The subagents in `.claude/agents/` (`lane-writer`, `verifier`, `scout`) are in Claude Code's subagent format: frontmatter plus a
prompt. Other tools can use the body of a file as a plain prompt.

## Windows

- Both PowerShell and Git Bash work for `cargo` commands. The shell examples in these docs use POSIX syntax; in PowerShell,
  `$(...)` works the same, and `&&` needs PowerShell 7.
- `.gitattributes` sets `eol=lf` for every text file. Keep your editor on LF, and write new files with LF.
- CI's Windows job builds the workspace and runs the tests with nextest. It does not run the guard or the doctests, so run those
  locally before a PR that touches Windows-specific code.
- The browser-runtime spike runs its tests in a Linux container; see [docs/spikes/README.md](../spikes/README.md).
- Symlinks: a clone without symlink support turns each link in `.claude/skills/` into a small text file that holds the target
  path. The guard accepts that on Windows only, and Claude Code then finds no skills. Adding a skill needs real links: Git would
  store the text file as a plain file, and CI rejects it. To get real links, turn on Developer Mode
  (Settings, System, For developers), run `git config core.symlinks true` in the clone, then check the links out again with
  `git checkout -- .claude/skills`.

## First commands

```sh
cargo xtask tools
cargo xtask guard --fast
cargo nextest run -p vivuko-diag
cargo xtask guard --full
```

Then read [AGENTS.md](../../AGENTS.md) and the [workflow](../workflow/README.md).
