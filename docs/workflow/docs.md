# Docs

Where each kind of fact lives, how docs are written here, and how to check them. The steps are in
[`fw-docs`](../../.agents/skills/fw-docs/SKILL.md).

## One home per fact

Each fact has one home. Other places link to it instead of repeating it, because a copy goes stale the day the original changes.

| Fact | Home |
|---|---|
| a rule that fails the build, a protected path, the fix protocol | [AGENTS.md](../../AGENTS.md) |
| how we work and why | [`docs/workflow/`](README.md) |
| the steps for one task | a skill in [`.agents/skills/`](../../.agents/skills); it links to its doc |
| what a subagent may do | its file in [`.claude/agents/`](../../.claude/agents) |
| setup and pinned versions | [setup](../development/setup.md) for the commands; `.vivuko/guard/tools.toml`, `rust-toolchain.toml`, `js/package.json` for the numbers |
| what the code does today | [architecture](../architecture/overview.md), rustdoc on the items, the crate map in AGENTS.md |
| what will be built, and when | [`docs/plan/`](../plan/README.md) |
| why a decision was made | an ADR in [`docs/decisions/`](../decisions/README.md) |
| what a diagnostic means and how to fix it | its registry entry in `crates/vivuko-diag/codes/` |
| why a dependency is here | [development/dependencies.md](../development/dependencies.md) |
| a bug that reached `main` | a record in [`docs/bugs/`](../bugs/README.md) |
| a spike's prototype and how to rerun it | [`docs/spikes/`](../spikes/README.md): code, so only [`fw-spike`](../../.agents/skills/fw-spike/SKILL.md) and the guard's checks apply to it, not the style below |
| what the project is and its status | the root [README](../../README.md) |

Code carries no comments ([AGENTS.md](../../AGENTS.md#rules-that-fail-the-build)), so the why of a piece of code goes in an
ADR or the commit message, never next to the code.

## What lives in the root

A file stays in the repo root only when its tool or GitHub must find it there. Everything else lives with its owner.

| In the root | Found there by |
|---|---|
| `Cargo.toml`, `Cargo.lock` | Cargo; `Cargo.toml` also holds the `typos` settings in `[workspace.metadata.typos]` |
| `rust-toolchain.toml` | rustup |
| `AGENTS.md`, `README.md`, `LICENSE-MIT`, `LICENSE-APACHE` | agent tools and GitHub |
| `.gitignore`, `.gitattributes`, `.pre-commit-config.yaml` | Git and the pre-commit runner |
| `.cargo/`, `.config/`, `.github/`, `.agents/`, `.claude/` | the tools that own each folder |

So Clippy and cargo-deny read `.config/clippy.toml` and `.config/deny.toml` (Clippy through `CLIPPY_CONF_DIR` in
`.cargo/config.toml`), ast-grep reads `.vivuko/guard/sgconfig.yml` when called with `-c` (the guard does; a bare `ast-grep scan` finds no config), GitHub reads `.github/CODEOWNERS` and
`.github/SECURITY.md`, the dependency log is [development/dependencies.md](../development/dependencies.md), and Claude Code
reads `.claude/CLAUDE.md`, which imports `AGENTS.md`. Before adding a file to the root, check that its tool cannot find it
anywhere else.

## Style

- Short sentences and plain words. No marketing, no em dashes.
- A table where the reader compares rows; a list where order matters; prose for reasons.
- About 1,000 words at most per doc, 450 per skill. Split a page that grows past that.
- Claim only what you checked in the tree. A doc under `workflow/`, `development/` or `architecture/` describes today's code;
  something not built yet is marked as planned and links to the plan.
- Relative links that resolve, LF line endings, no byte-order mark.
- Commands in code blocks, copied from a run that worked.

## The plan and its § numbers

`docs/plan/` is split into files, but its section numbers are permanent: `§25.3` means the same section forever, wherever it
moves. A new section takes the next free number listed in [the plan index](../plan/README.md#keeping-these-files-right). Keep
headings as they are, since links point at their anchors. When a milestone item moves, update the roadmap, the week-by-week file
and the release matrix in the same commit.

The plan describes the target. When the code turns out differently, fix the plan (or write an ADR); do not bend the code to an
outdated plan line.

## ADRs

One file per decision in `docs/decisions/`, named `NNNN-<slug>.md` and copied from
[TEMPLATE.md](../decisions/TEMPLATE.md):

- front matter: `id`, `title`, `status` (`proposed`, `accepted`, `superseded` or `rejected`), `date`, `owner`, `review_by`,
  `revisit_when`, and `superseded_by` when replaced;
- sections: Context, Decision, Alternatives considered, Consequences, and Fallback for a spike.

A changed decision gets a new ADR; the old one is marked superseded, never rewritten. `cargo xtask guard --fast` checks the format
(`G1-ADR-ENTRY`). A spike's result is an ADR too ([`fw-spike`](../../.agents/skills/fw-spike/SKILL.md)).

## Keeping the README true

The root README is the first thing a visitor reads. Update it in the same change when much changes or the approach shifts: a new
top-level folder, a feature that starts working, a status change. Mark unbuilt things as planned, with the marker the README tables already use, never as working.

## Checking links

No CI job checks Markdown links yet. Before a docs PR:

- `typos docs README.md` must exit 0; the guard runs `typos` over the whole repo (`G1-TYPOS`).
- Check every relative link and anchor you added. An anchor is the heading in lower case, with punctuation dropped and spaces
  turned into hyphens: `## 25. Build Kit: Zero Gaps on Day 1` becomes `#25-build-kit-zero-gaps-on-day-1`.
- Rust docs are checked by `G1-DOC` in `guard --full`, which denies broken intra-doc links.
- Skills are checked by `G1-SKILL-LINT`: each path a skill names must exist.
