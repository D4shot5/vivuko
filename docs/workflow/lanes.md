# Lanes

A lane is a set of paths one writer owns for one change. Lanes that share no file can run in parallel. Pick the lane from the
paths the change touches, then run that lane's checks. Before the PR, the manager also runs `cargo xtask guard --full` on the
whole tree ([protocol](protocol.md#phases)).

## The lanes

| Lane | Paths | Checks | Risk | Cold review |
|---|---|---|---|---|
| diagnostics crate | `crates/vivuko-diag/src/`, `crates/vivuko-diag/codes/` | `cargo nextest run -p vivuko-diag`, `cargo test --doc -p vivuko-diag`, `cargo xtask guard --fast` (`G1-DIAG-ENTRY`, `G1-DIAG-MESSAGE`) | medium; high when the JSON a `Diagnostic` serializes to changes | when the serialized shape or a public item changes |
| facade crate | `crates/vivuko/` | `cargo nextest run -p vivuko`, `cargo test --doc -p vivuko` | medium; high for a public API change | when a public item changes |
| xtask guards | `xtask/`, `.vivuko/guard/` | `cargo nextest run -p xtask`, `cargo xtask guard --full` (adds `G3-RULE-TEST`) | high; protected paths | always |
| schemas | `schemas/`, `schemas/fixtures/` | in `js/`: `bun test` (runs `tests/schemas.test.ts`) | high; a frozen schema never changes | always |
| js | `js/runtime-js/`, `js/tests/`, `js/rebuild-bench/` | in `js/`: `bun install --frozen-lockfile`, `bun run lint`, `bun run typecheck`, `bun test`; `G3-COMMENT-TS` in the guard | medium; low for the benchmark | when runtime code escapes or parses page content |
| workspace and supply chain | `Cargo.toml`, `Cargo.lock`, `supply-chain/`, `docs/development/dependencies.md`, `.github/`, `.config/`, `.cargo/`, `rust-toolchain.toml` | `cargo xtask guard --full` (`G7-DENY`, `G7-VET`, `G7-SHEAR`, `G7-UNSAFE`) | high; mostly protected paths | always |
| docs and ADRs | `docs/` (except `docs/spikes/`), `README.md`, `.agents/skills/`, `.claude/skills/`, `AGENTS.md` | `cargo xtask guard --fast` (`G1-TYPOS`, `G1-ADR-ENTRY`, `G1-BUG-ENTRY`, `G1-SKILL-LINT`), a link check ([docs.md](docs.md#checking-links)) | low; `AGENTS.md`, `.agents/` and `.claude/` are protected | when a rule or a protected path changes |
| spikes | `docs/spikes/` | their own commands in [docs/spikes/README.md](../spikes/README.md); not built by CI | low; nothing depends on them | no; the ADR the spike feeds gets the review |

Bun is pinned at 1.4.5. When your local Bun differs, run each `bun` command as `bunx bun@1.4.5 …` so `js/bun.lock` is not
rewritten ([setup](../development/setup.md#bun)).

A change across two lanes takes the higher risk and both sets of checks. Protected paths need the owner's review in the PR
whatever the risk ([AGENTS.md](../../AGENTS.md#protected-paths-human-review-codeowners)).

## Risk card

Ask these before you call a change low risk. One "yes" makes it risky: it gets a writer on Fable at xhigh effort and a cold
review by the verifier ([protocol](protocol.md#model-and-effort)).

| Area | Question |
|---|---|
| public API | Does a `pub` item in `vivuko` or `vivuko-diag` change name, signature, trait bounds or behavior? Does a doctest change what it asserts? |
| frozen format | Does a file listed in `schemas/frozen.sha256` change, or does code now write data such a schema rejects? |
| wire shape | Does the JSON of `vivuko.diag/1` change, even by a field name or an order an agent may rely on? |
| unsafe | Does any code add `unsafe`? (`unsafe_code` is forbidden in the workspace.) Does a dependency's unsafe count in `supply-chain/unsafe.json` grow? |
| macros, hygiene, spans | Does a macro or a proc macro change? Do its errors still point at the user's code, and do its names stay hygienic? (No macro crate exists yet; the `view!` spike is in `docs/spikes/view-macro`.) |
| dependency | Is a crate or package added or bumped? It needs `[workspace.dependencies]`, `cargo deny`, `cargo vet` and a line in `docs/development/dependencies.md`. |
| guard loosened | Does a lint, a rule state, a threshold, a coverage bar, an exception or a test assertion get weaker? |
| panics | Can library code now panic: `unwrap`, `expect`, indexing, slicing, a lossy `as` cast, arithmetic that can overflow? |
| escaping, security | Does untrusted text reach HTML, a shell command, a file path or a log line without escaping or validation? Does a secret reach a log or a diagnostic? |
| tool pins | Does `.vivuko/guard/tools.toml`, `rust-toolchain.toml` or a pinned version in `js/package.json` change? |

## Blocked

Stop and report `blocked` or `too-big` ([bail words](protocol.md#bail-words)) instead of working around it when:

- the only fix is to loosen a check, edit a protected path the brief did not name, or change a frozen schema;
- a required tool is missing or at the wrong version and the brief allows no install;
- the change needs a file another lane owns.
