# Guards

`cargo xtask guard` is the one command that says whether a change may merge. It stands in for `vivuko guard` until that
self-hosts in v0.1 ([§25.2](../plan/11-build-kit.md#252-guards-before-vivuko-exists)). The design of the guard layers is in
[§20](../plan/09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code); the rule lifecycle is in
[§23](../plan/10-stability-and-evergreen.md#23-evolution-without-friction-rules-must-not-freeze-progress). This page says what
the code in `xtask/src/guard.rs` runs today.

## What `--fast` runs

Every check runs, even after one fails, so one run shows every finding.

| Code | Check |
|---|---|
| `G1-FMT` | `cargo fmt --all --check` |
| `G1-TYPOS` | `typos --format brief` over the repo, hidden folders such as `.agents/`, `.claude/` and `.github/` included; settings in `[workspace.metadata.typos]` of `Cargo.toml` |
| `G1-CONFIG-COMMENT` | no comments in TOML, YAML or JSON (`.git`, `target` and the `cargo vet` files are skipped) |
| `G1-DIAG-ENTRY` | every `crates/vivuko-diag/codes/*.toml` parses, is named after its code and passes the wording lint (`G1-DIAG-MESSAGE`) |
| `G1-DIAG-DRIFT` | `crates/vivuko-diag/registry.json`, the copy the crate embeds, is byte for byte what `cargo xtask diag-registry` prints; runs with `G1-DIAG-ENTRY`, once every entry parses |
| `G1-RULE-ENTRY` | `.vivuko/guard/rules.toml` against the registry and the rule files |
| `G1-SKILL-LINT` | the skills in `.agents/skills/`: frontmatter, known codes, paths that exist, listed in `AGENTS.md`; and one link per skill in `.claude/skills/` ([setup](../development/setup.md#agent-tools)) |
| `G1-BUG-ENTRY` | every `docs/bugs/*.toml` is `vivuko.bug/1` |
| `G1-ADR-ENTRY` | every ADR in `docs/decisions/` has the required front matter and sections |
| `G1-TASK-ENTRY` | every `tasks/vN.N/*.toml` is `vivuko.task/1`, its order and references hold, and its accept file has real tests ([§25.8](../plan/11-build-kit.md#258-readiness-check-before-every-milestone)) |
| `G2-CLIPPY` | `cargo clippy --workspace --all-targets --locked -- -D warnings`, with the workspace lints and `.config/clippy.toml`, which Clippy finds through `CLIPPY_CONF_DIR` in `.cargo/config.toml` |
| `G3` | `ast-grep scan -c .vivuko/guard/sgconfig.yml` with the rules in `.vivuko/guard/rules/` (`G3-COMMENT`, `G3-COMMENT-TS`, `G3-WORKAROUND`) |

## What `--full` adds

| Code | Check |
|---|---|
| `G0-TOOL-PIN` | runs first: installed tools match `.vivuko/guard/tools.toml` |
| `G3-RULE-TEST` | `ast-grep test -c .vivuko/guard/sgconfig.yml --skip-snapshot-tests`: each rule flags its invalid cases and passes its valid ones |
| `G1-DOC` | `cargo doc --workspace --no-deps --locked` with warnings denied, so a broken intra-doc link fails |
| `G7-DENY` | `cargo deny --locked check`: advisories, bans, build scripts, licenses, sources |
| `G7-VET` | `cargo vet --locked`: every dependency audited, imported or exempted |
| `G7-SHEAR` | `cargo shear`: no unused dependencies |
| `G7-UNSAFE` | `cargo geiger` counts of the Linux build, on every machine, against `supply-chain/unsafe.json` (`G7-UNSAFE-GROWTH`, `G7-UNSAFE-STALE`). Two warnings that never block: a file it can't parse (`G7-UNSAFE-UNREAD`), and each growth that `cargo xtask unsafe --update` saves (`G7-UNSAFE-ACCEPTED`) |
| `G8-TEST` | `cargo nextest run --workspace --locked --no-tests pass` |
| `G8-DOCTEST` | `cargo test --doc --workspace --locked` |

CI runs `--full` in the `guard` job. The `js` checks are a separate CI job, not part of the guard. There is no `--changed`
mode yet: both modes look at the whole tree.

## Reading a finding

The human output lists one `ok` or `FAIL` line per check, then each finding:

```text
error[G3-COMMENT] src/lib.rs:3:5: Comment in code.
  fix: delete it; encode the meaning in a name, a type or a test
```

- The **code** names the check and has a registry entry, `crates/vivuko-diag/codes/<code>.toml`. Read it: it has the
  `summary`, the `fix`, a `verify` command and the `forbidden_fix` patterns that are not allowed.
- When an outside tool fails, the message holds the last 30 lines of its output.
- When a tool is missing, the fix is the install command. Install the pinned version ([setup](../development/setup.md)).
- `--json` prints one `vivuko.diag/1` report on stdout instead ([schemas/diag.v1.json](../../schemas/diag.v1.json)). Each
  diagnostic gets `kind` and `title` from the registry, plus `verify`, `skill`, `forbidden_fixes` and a fix where the tool gave none.
- A code with no registry entry is itself an error (`G1-DIAG-ENTRY`).

Exit codes: `0` no errors (warnings allowed), `1` at least one error, `2` bad arguments, `3` the report could not be written.

Then follow the [fix protocol](../../AGENTS.md#fix-protocol): fix the cause, never silence the check.

## Rule states

Every guard rule has an entry in `.vivuko/guard/rules.toml` ([schemas/rules.v1.json](../../schemas/rules.v1.json)) with an
owner, a `review_by` date, a rationale and a false-positive budget.

| State | ast-grep severity | Effect in the report |
|---|---|---|
| `proposed` | `warning` | findings become warnings |
| `shadow` | `warning` | findings become warnings; a new rule starts here |
| `enforced` | `error` | findings stay errors; the entry names its `evidence` file |
| `retired` | none | any finding left is an error: the rule should be gone |

Codes that have no `rules.toml` entry, such as `G1-FMT` or `G2-CLIPPY`, keep the severity the check gave them. The steps to add,
promote or retire a rule are in [`fw-add-guard-rule`](../../.agents/skills/fw-add-guard-rule/SKILL.md).

## Exceptions

`#[allow]` is denied by Clippy (`allow_attributes`). An exception is two things together:

1. an entry in `.vivuko/guard/exceptions.toml` with an id, the rule, the path, the item, a reason, an `until` date and who
   approved it; the `js` schema tests validate the file against [exceptions.v1.json](../../schemas/exceptions.v1.json);
2. `#[expect(<lint>, reason = "EXC-NNNN")]` on the item. If the lint stops firing, `expect` warns and `-D warnings` fails, so a
   stale exception cannot linger.

The file is a protected path, so each exception gets the owner's review. Checks that match each attribute to its entry and fail
after `until` are planned (`G9-EXCEPTION-ORPHAN`, `G9-ALLOW-EXPIRED`), not built.

## Never

- loosen a lint, a rule state, a threshold or a test to make a change pass;
- add an exception without the owner;
- move a comment into a doc on a private item, or hide code from rustfmt or the compiler (`G3-WORKAROUND`).
