# Guards + Quality

> G0–G9 trust layers, the bug-class map, zero-comment policy, quality checks Q1–Q28, the per-PR gate commands.
> Sections: [§20](#20-guards-trust-layers-for-agent-built-code), [§21](#21-quality-checks-q1q28-beyond-g0g9), [§28](#28-quality-gates-every-pr). Part of the `vivuko` framework plan; index and § map in [README](README.md).

## 20. Guards: Trust Layers for Agent-Built Code

> The framework *proves* that what agents (and humans) build is safe to merge. Every layer emits the same `vivuko.diag/1` JSON ([§15](07-agent-layer.md#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes)), so agents run → read → fix → re-run without a human.

### Pipeline
```
 edit (agent or human)
   │
   ▼  vivuko guard --fast     pre-commit · agent hook · dev MCP `guard.run`      budget < 15 s (fast subsets)
 ┌─────────────────────────────────────────────────────────────────────────────┐
 │ G0 compile → G1 fmt+typos → G2 clippy strict → G3 anti-slop → G4 framework  │
 └─────────────────────────────────────────────────────────────────────────────┘
   │  fail → JSON diagnostics → agent fixes → loop
   ▼  push / PR
   ▼  vivuko guard --full     CI                                                budget < 15 min
 ┌─────────────────────────────────────────────────────────────────────────────┐
 │ G5 manifest policy → G6 architecture → G7 supply chain → G8 test integrity  │
 │ → G9 diff scope + protected paths                                           │
 └─────────────────────────────────────────────────────────────────────────────┘
   │
   ▼
 .vivuko/trust.json + PR comment
   │
   ▼  human reviews ONLY the flagged parts:
      protected paths · new tools/scopes · new deps · destructive migrations · API breaks
   │
   ▼
 merge
```

### Fast vs full subsets (the 15 s budget covers fast only)
| Layer | `--fast` (changed files/crates) | `--full` adds (CI) |
|---|---|---|
| G0 | `cargo check` on changed crates (reuses the running `vivuko dev` build when there is one) | all crates, `cargo msrv verify`, `cargo hack` powerset, `vivuko skills test` |
| G1 | `rustfmt` / `vivuko fmt` / `typos` / `ripsecrets` on changed files | `cargo doc -D warnings`, `dprint`, `cargo sort`, `rumdl`, `lychee`, `vivuko skills lint` |
| G2 | `clippy` on changed crates | workspace + expanded-code fixtures (Q2) |
| G3 | `ast-grep` on changed files | `similarity-rs` (Q13) |
| G4 | `vivuko check` on changed routes | all routes |

### Severity model
- **rustc / clippy:** lint levels in `[lints]` (`warn` / `deny`). Locally `warn` is non-blocking; in CI every rustc/clippy warning is an error (`-D warnings`).
- **Guard rules (G3–G9):** their own severity. `error` blocks; `warn` (shadow rules, `G3-DUPLICATE`, …) never blocks and is reported in `trust.json`.

### Layers
| Layer | Catches | Tool | When |
|---|---|---|---|
| **G0 compile** | type errors, hallucinated APIs, `unsafe` | rustc 1.100, `unsafe_code = "forbid"`, rustc warnings = errors in CI; Python: `ty check` (warnings = errors) | fast |
| **G1 hygiene** | formatting (incl. `view!` bodies), typos | `rustfmt`, `vivuko fmt --check` (from v0.2), `typos-cli` 1.53; Python: `ruff format --check` | fast |
| **G2 clippy strict** | unwrap/expect/panic/todo/dbg/print, indexing that can panic, lossy casts, any `#[allow]` (only registry-backed `#[expect]`), blocking in async, giant fns; disallowed: wall clock, unseeded randomness, bare `tokio::spawn`, unbounded channels, local-disk writes, `thread_local!` | `clippy` + `clippy.toml`; Python: `ruff check` (`select = ["ALL"]`) | fast |
| **G3 anti-slop** | comments (incl. commented-out code and TODOs), workaround attributes, placeholders, swallowed errors, hollow tests, sleep in tests | `ast-grep` 0.51 rules (Rust, TS, Python) | fast |
| **G4 framework** | framework misuse, a11y, CSP breaks, secrets, effects inside transactions, instance-local state, catch-all arms on own enums | `vivuko check` (syn + manifest, stable) | fast |
| **G5 manifest policy** | new routes/fns/tools/scopes/migrations vs base; scope allowlist; destructive migrations; migrations that lock hot tables (squawk) | `vivuko guard policy` | CI |
| **G6 architecture** | layer violations ([§4.1](02-architecture.md#41-layer-stack-who-may-call-whom)), forbidden module imports | `cargo metadata` + `[guard.layers]` | CI |
| **G7 supply chain** | advisories, licenses, sources, git deps, unused deps, unaudited deps, new unsafe or native code in deps (Q27) | `cargo-deny` 0.22, `cargo-vet` 0.10, `cargo-shear` 1.14, Cargo cooldowns; Python: `uv audit`, `uv lock --check`, `exclude-newer` cooldown | CI |
| **G8 test integrity** | hollow tests, coverage drop, deleted/ignored tests, auto-accepted snapshots, missing scenarios, expired fixtures, bug fixes without a check at the right layer | `cargo-mutants` 27 `--in-diff`, `cargo-llvm-cov`, `insta --check` | CI |
| **G9 diff scope** | oversized agent PRs, protected paths, **loosened guards**, API breaks, stale generated files, JS/vitals budget regressions | `vivuko guard diff`, `cargo-semver-checks` 0.52, T12/T16 results | CI |
| **R runtime** | agent overreach in prod | default-deny scopes, `confirm`, audit, rate limits, redaction, untrusted output marking | always |

### Bug-class map: the cheapest layer that kills each class
Types first, then lints, then checks, then tests, then review. A bug that slips past its layer gets an escape analysis ([§17](07-agent-layer.md#17-agent-workflow--skill-lifecycle)) that adds a check at the layer that should have caught it.

| Bug class | Killed by (cheapest first) | Backed by |
|---|---|---|
| wrong id passed (`UserId` as `PostId`) | typed ids ([§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile)) | `G4-UNTYPED-PARAM` |
| missing authorization; authorize one row, change another | `Can<P>` on mutating repos ([§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile)) | `G4-FN-NO-AUTH`, T10 scope tests |
| reading a row the caller may not see | `#[repo(read = …)]` is required (`S0614`); `"checked"` reads take a `Can<P>` ([§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile)) | unauthorized-read scenario ([§19](08-testing.md#19-testing-environments)) |
| unbounded list query | `Page` or a literal `limit` in list queries (`S0615`) | row-count assertion in the resource's scenario tests |
| cross-tenant reads and writes | `TenantDb` + `#[repo(tenant)]`, `S0611` | cross-tenant scenarios ([§19](08-testing.md#19-testing-environments)), T24 |
| unvalidated input reaching logic | `Valid<T>` | T4 properties on validators |
| XSS | `TrustedHtml` (no plain-string constructor), escaping `view!` | Q9 fuzz, Q12 Kani, Q24 html5ever oracle |
| SQL injection | compile-checked `query!`; `sqlx::query` disallowed | — |
| secrets in logs, errors or MCP output | `Secret<T>` | T10 redaction, `G4-SECRET-LITERAL`, Q16 |
| LLM or webhook data driving actions | `Untrusted<T>` (`S0311`) | T10 untrusted marking |
| destructive tool without approval | `S0304`: `#[tool]` refuses an `#[effect(destructive)]` fn (all of them until v0.3, then those without `confirm`); from v0.3 also `Confirmed<Op>` (framework-internal) | `G4-DESTRUCTIVE-NO-CONFIRM` (finds destructive fns that aren't marked, by name), T10 |
| lost updates | `#[repo(versioned)]` → `R2110` | concurrent-edit scenario ([§19](08-testing.md#19-testing-environments)) |
| illegal status transitions | `#[derive(StateMachine)]` | generated transition property test |
| effects of rolled-back transactions | `tx.after_commit` / `tx.enqueue` (outbox) | `G4-EFFECT-IN-TX`, Q25 outbox model |
| float money, overflow, truncation | `Money`; `cast_*` lints; `overflow-checks = true`; `arithmetic_side_effects` in parser / encoder crates | `S0621` |
| time-zone and DST bugs | `Timestamp` (UTC), `timestamptz` only (`S0620`) | randomized `TZ`, DST fixtures ([§19](08-testing.md#19-testing-environments)) |
| panics in request paths | `unwrap_used` / `expect_used` / `indexing_slicing` / `string_slice` deny | `CatchPanicLayer`, `G4-PANIC-PATH` (Q21) |
| unhandled new enum variant | `G4-WILDCARD-OWN-ENUM`, `match_wildcard_for_single_variants` deny | — |
| flaky time or randomness | injected `Clock` + `Rng`; `SystemTime::now`, `rand::rng` disallowed | `G3-SLEEP-IN-TEST`, protected seeds |
| in-process races and deadlocks | `vivuko::sync`, `await_holding_lock` | Q10 loom |
| client disconnect mid-request | transactions + outbox | T25 cancel at every `.await` |
| distributed races (leases, idempotency, skew, approvals) | protocol models before code (Q25) | T26 model-based tests, Q11 turmoil, T24 |
| instance-local state | stateless rules ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)): `thread_local!`, local disk, `G4-GLOBAL-MUTABLE-STATE` | T24, Q28, `S0902` |
| migration downtime and lock storms | squawk (`G5-MIGRATION-LOCK`) + rehearsal (Q26, T27) | `G5-MIGRATION-COMPAT` |
| undefined behavior in dependencies | `unsafe_code = "forbid"` in our code | Q23 Miri, Q27 unsafe ratchet + audits |
| logic errors | pure `domain` + decision tables ([§17](07-agent-layer.md#17-agent-workflow--skill-lifecycle)) + property tests | mutation score (G8), invariants after every test ([§19](08-testing.md#19-testing-environments)) |
| list state attached to the wrong row | keyed `@for` + key-aware `use_id()` (`S0230`) | duplicate keys in dev (`R1210`) |
| head tags missing for crawlers | `S0420` (head reads only shell data) | `ssr = "async"` for crawler-critical routes |
| form fields that don't match their server fn | `S0320` | T5 |
| broken asset paths | typed `assets::` (`S0520`) | — |
| regressions | red-green proof (`G8-FIX-NO-TEST`) + escape analysis | protected regression seeds |

**Bug corpus: the map is tested, not claimed.** `tests/corpus/<class>/` holds, for every row above whose check has shipped, the smallest realistic program with that bug, written the way an agent would write it, plus its corrected twin.
- The buggy program must fail at the first layer its row names, with the expected code or compiler error. The twin must pass every guard, so a check that flags correct code fails here too.
- A shipped row with no corpus entry, or an entry that fails at a later layer than its row says, is `G9-CLASS-UNTESTED` (framework repo).
- An entry lands in the same PR as the type or check it proves. Every escape analysis ([§17](07-agent-layer.md#17-agent-workflow--skill-lifecycle)) adds one.
- Rows that only tests can catch (logic errors, races) use a program that the named test layer must turn red.

### G2: lint config shipped by `vivuko new`
```toml
[lints.rust]
unsafe_code = "forbid"
unreachable_pub = "warn"
unused_crate_dependencies = "warn"
unused_qualifications = "warn"
let_underscore_drop = "warn"

[lints.clippy]
all       = { level = "deny", priority = -1 }
pedantic  = { level = "warn", priority = -1 }
allow_attributes = "deny"
allow_attributes_without_reason = "deny"
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
todo = "deny"
unimplemented = "deny"
dbg_macro = "deny"
print_stdout = "deny"
print_stderr = "deny"
let_underscore_must_use = "deny"
let_underscore_future = "deny"
assertions_on_constants = "deny"
exit = "deny"
mem_forget = "deny"
should_panic_without_expect = "deny"
tests_outside_test_module = "warn"
indexing_slicing = "deny"
string_slice = "deny"
cast_possible_truncation = "deny"
cast_possible_wrap = "deny"
cast_sign_loss = "deny"
as_conversions = "warn"
float_cmp = "deny"
match_wildcard_for_single_variants = "deny"
redundant_clone = "warn"
clone_on_ref_ptr = "warn"
large_futures = "warn"
unused_async = "warn"
too_many_lines = "warn"
cognitive_complexity = "warn"
wildcard_imports = "warn"
needless_pass_by_value = "warn"
shadow_unrelated = "warn"
disallowed_methods = "deny"
disallowed_types = "deny"
disallowed_macros = "deny"
```
`clippy.toml`:
```toml
too-many-lines-threshold = 80
cognitive-complexity-threshold = 20
allow-unwrap-in-tests = true
allow-expect-in-tests = true
allow-print-in-tests = true
allow-indexing-slicing-in-tests = true
allow-panic-in-tests = true
disallowed-methods = [
  { path = "std::thread::sleep", reason = "blocks a tokio worker; use vivuko::time::sleep" },
  { path = "std::env::var", reason = "use vivuko::config (typed, redacted)" },
  { path = "sqlx::query", reason = "unchecked SQL; use vivuko::db::query! (compile-time checked)" },
  { path = "std::time::SystemTime::now", reason = "use the injected vivuko::time::Clock" },
  { path = "std::time::Instant::now", reason = "use vivuko::time::Instant, which follows the test clock" },
  { path = "rand::rng", reason = "use the injected vivuko::rand::Rng (seeded in tests)" },
  { path = "rand::random", reason = "use the injected vivuko::rand::Rng (seeded in tests)" },
  { path = "tokio::spawn", reason = "use vivuko::sync::spawn (tracked, drained on shutdown) or a #[job]" },
  { path = "tokio::sync::mpsc::unbounded_channel", reason = "unbounded queues hide overload; use a bounded channel" },
  { path = "std::fs::write", reason = "instances are stateless; use vivuko::storage" },
  { path = "std::fs::File::create", reason = "instances are stateless; use vivuko::storage" },
  { path = "tokio::fs::write", reason = "instances are stateless; use vivuko::storage" },
  { path = "vivuko::types::Secret::expose", reason = "pass the Secret to the framework client; exposing it needs a registry exception" },
]
disallowed-types = [
  { path = "std::sync::Mutex", reason = "in async code use vivuko::sync::Mutex" },
]
disallowed-macros = [
  { path = "std::println", reason = "use tracing" },
  { path = "std::thread_local", reason = "instances are stateless; per-request data goes in the request context" },
]
```
- `#[expect(lint, reason = "…")]` backed by the exception registry, never `#[allow]`; `#[should_panic]` must state the expected message.
- Release builds keep `overflow-checks = true` ([§2](01-toolchain-and-dependencies.md#2-toolchain)), so an overflow panics (caught by `CatchPanicLayer`, Q21) instead of wrapping silently. Framework crates that parse or encode (`vivuko-router`, `vivuko-rpc`, `vivuko-render`, `vivuko-session`, `vivuko-policy`) also deny `clippy::arithmetic_side_effects` with `#![deny(…)]` in `lib.rs`, because Cargo can't extend workspace lints per crate. Apps use `Money` for amounts.
- Catch-all arms: `match_wildcard_for_single_variants` is denied, and `_` arms on the workspace's own enums are `G4-WILDCARD-OWN-ENUM`. Clippy's `wildcard_enum_match_arm` stays off: it also fires on foreign `#[non_exhaustive]` enums such as `std::io::ErrorKind` (verified), where a catch-all is required.
- Every `warn` lint has a counter in `ratchet.toml` that can only go down; at 0 a bot PR promotes it to `deny` ([§23](10-stability-and-evergreen.md#23-evolution-without-friction-rules-must-not-freeze-progress)).
- Verified on rustc / clippy 1.97 with tokio 1.54 and rand 0.10: every lint name and `clippy.toml` key is accepted, and every disallowed path fires.

### G3: anti-slop rules (`.vivuko/guard/rules/*.yml`)
| Code | Slop | Required fix |
|---|---|---|
| `G3-COMMENT` | any `//` or `/* */` comment in Rust (doc comments `///` `//!` excepted), incl. commented-out code, TODOs, `// SAFETY`, `// ast-grep-ignore` | delete it; encode the meaning per the zero-comment policy |
| `G3-COMMENT-TS` | any comment in TS/JS, incl. JSDoc, `@ts-ignore`, `@ts-expect-error`, `biome-ignore` | types, names and tests instead |
| `G3-COMMENT-PY` | any `#` comment in Python, incl. `# noqa`, `# type: ignore`, `# ty: ignore`, `# pragma: no cover`, shebangs | names, types and tests; docstrings only on the public `vivuko-py` / `vivuko-django` API |
| `G3-WORKAROUND` | `#[rustfmt::skip]`, `#[cfg(any())]`, `#[cfg(all())]`, `#[cfg(FALSE)]`, `#[cfg(not(test))]` | fix the code instead of hiding it from tools or tests |
| `G3-SWALLOWED-ERROR` | `.ok();`, `let _ = fallible().await;` | handle or `?` |
| `G3-PLACEHOLDER` | `Ok(Default::default())`, `Ok(vec![])` in loaders/fns | implement it, or don't add the fn |
| `G3-HOLLOW-TEST` | no assert, `assert!(true)`, only `is_ok()` | assert real values |
| `G3-SLEEP-IN-TEST` | `sleep` in tests | `vivuko::test::clock` / await the event |
| `G3-IGNORE-NO-REASON` | bare `#[ignore]` | `#[ignore = "reason + issue"]` |
| `G3-TEST-NAME` | test names like `test_1`, `it_works`, `test_foo` | name the behavior: `rejects_tool_call_without_scope` (warn) |
| `G3-SILENCED` | new `#[expect]` or `#[vivuko::exception]` | follow the exception policy below |

`.vivuko/guard/rules/comment.yml` (tested: flags `//`, trailing `//`, `/* */`, `////` and bare `//`; passes `///`, `//!`, `/** */`):
```yaml
id: G3-COMMENT
language: rust
severity: error
message: Comment in code. Say it with a name, a type or a test; put the why in an ADR or the commit message.
rule:
  any:
    - kind: line_comment
      regex: '^//([^/!]|$)|^////'
    - kind: block_comment
      regex: '^/\*([^*!]|\*/|\*\*)'
```
`.vivuko/guard/rules/comment-ts.yml` (tested: flags `// @ts-ignore`, JSDoc and trailing `/* */`):
```yaml
id: G3-COMMENT-TS
language: typescript
severity: error
message: Comment in code (incl. @ts-ignore / biome-ignore). Types, names and tests carry the meaning.
rule:
  kind: comment
```
`.vivuko/guard/rules/comment-py.yml` (tested: flags `# noqa`, `# type: ignore[…]` and a plain `#` line; passes docstrings and `"#"` inside strings):
```yaml
id: G3-COMMENT-PY
language: python
severity: error
message: Comment in code (incl. noqa / type-ignore pragmas). Names, types and tests carry the meaning.
rule:
  kind: comment
```
`.vivuko/guard/rules/workaround.yml` (tested: flags `#[rustfmt::skip]`, `#[cfg(any())]`, `#[cfg(not(test))]`; passes `#[cfg(test)]`):
```yaml
id: G3-WORKAROUND
language: rust
severity: error
message: Workaround attribute. Fix the code instead of hiding it from tools.
rule:
  kind: attribute_item
  regex: '^#\[(rustfmt::skip|cfg\(any\(\)\)|cfg\(FALSE\)|cfg\(all\(\)\)|cfg\(not\(test\)\))'
```
`.vivuko/guard/rules/swallowed-error.yml` (tested: flags `x.ok();` + `let _ = f().await;`, ignores `let y = x.ok();`):
```yaml
id: G3-SWALLOWED-ERROR
language: rust
severity: error
message: Result discarded. Handle it or propagate with `?`.
rule:
  any:
    - pattern: $E.ok();
    - pattern: let _ = $E.await;
```
### Exception policy (the single rule for allows, everywhere; no comments involved)
- Every exception is an entry in the registry `.vivuko/guard/exceptions.toml` (protected path):
```toml
[[exception]]
id       = "EXC-0012"
rule     = "G3-SWALLOWED-ERROR"
path     = "src/jobs/metrics.rs"
item     = "flush_metrics"
reason   = "best-effort metrics flush; failure is reported by the next run"
until    = "2027-03-01"
issue    = 412
approved = "@lead"
```
- In code, the exception points at the registry id with an **attribute**, never a comment:
  - rustc/clippy lints: `#[expect(clippy::let_underscore_must_use, reason = "EXC-0012")]`
  - guard rules: `#[vivuko::exception("EXC-0012")]` on the item (a no-op attribute the guard reads)
- `#[allow]` is banned (`allow_attributes = "deny"`); `reason` must be a registry id (`G3-SILENCED` checks it).
- **Python has no attributes**, so a Python exception is the registry entry alone: `path` + `item` + a tool rule (`rule = "ruff:S608"`, `rule = "ty:invalid-assignment"`). `vivuko guard` applies it at run time as a per-file override (`ruff check --config 'lint.per-file-ignores = …'`, `ty check -c 'overrides = …'`, both tested), never written into `pyproject.toml`. `G9-EXCEPTION-ORPHAN` fails when the path or item no longer exists.
- On `main`, a new exception needs human approval (`G3-SILENCED`, CODEOWNERS). In the `labs` lane it's free.
- After `until`, it fails again (`G9-ALLOW-EXPIRED`). An attribute without a registry entry, or a registry entry without an attribute, fails (`G9-EXCEPTION-ORPHAN`). Each one is counted in `trust.json`.
- `G9-LOOSEN` covers guard **configuration** (lint levels, thresholds, `[guard]`, baseline growth), not individual exceptions.

### Zero-comment policy: code and tests are the truth

> A comment is a claim nobody checks. It drifts, excuses, and teaches agents to annotate instead of fix. In this framework, everything that matters is either **executed** (code, tests, doctests) or **recorded in a checked place** (ADRs, registries, commit messages).

**Scope:** Rust, TS/JS, Python, CSS, and every committed config file (TOML, YAML, JSON), in the framework repo **and** in apps generated by `vivuko new`. Code snippets in docs and skills follow the same rule, because agents copy them. Tool-written lockfiles (`Cargo.lock`, `uv.lock`, `js/bun.lock`) are out of scope: tools write them, and `--locked` / `--frozen` verify them.

| Allowed | Banned |
|---|---|
| `///` and `//!` API docs on public items; public fns carry a runnable doctest (framework repo: `G4-DOC-NO-EXAMPLE`) | `//` and `/* */` in Rust, including trailing comments, commented-out code, `TODO`/`FIXME`, `// SAFETY` (unsafe is forbidden anyway) |
| `///` on `#[tool]` fns: it's the agent-facing contract, shipped in MCP | every comment in TS/JS/CSS, including JSDoc |
| `reason` / `rationale` **fields** in config schemas (`clippy.toml`, `deny.toml`, `rules.toml`, `exceptions.toml`) | `#` comments in TOML/YAML, comments in JSONC (`tsconfig.json`, `biome.json` stay plain JSON) |
| machine markers in Markdown (`<!-- vivuko:generated:… -->`) | suppression directives: `@ts-ignore`, `@ts-expect-error`, `biome-ignore`, `eslint-disable`, `ast-grep-ignore`, `prettier-ignore` |
| | workaround attributes: `#[rustfmt::skip]`, `#[cfg(any())]`, `#[cfg(FALSE)]`, `#[cfg(not(test))]`; `cfg!(test)` branches in non-test code |
| | ```` ```ignore ```` doctests; `no_run` only with a registry exception |
| docstrings on the public `vivuko-py` / `vivuko-django` API (Python's `///`) | every `#` comment in Python, incl. `# noqa`, `# type: ignore`, `# ty: ignore`, `# pragma: no cover` |

**Where the meaning goes instead**
| You wanted to write… | Write this instead |
|---|---|
| what the code does | a better name, a smaller function, a newtype (`PostId`, not `Uuid`) |
| an invariant or edge case | a test named after it (`rejects_expired_magic_link`), or a type that makes the bad state unrepresentable |
| how to use an API | a doctest in `///` (it runs in CI) |
| why this design | an ADR in `docs/decisions/` |
| why this change | the commit message / PR description (`committed` checks the format) |
| why this rule is broken here | an `exceptions.toml` entry + `#[expect(…, reason = "EXC-…")]` |
| TODO | an issue, linked from the PR |

**Enforcement**
| Check | Tool | Layer |
|---|---|---|
| Rust comments | `G3-COMMENT` (ast-grep) | G3 |
| TS/JS comments + suppression directives | `G3-COMMENT-TS` (ast-grep) | G3 |
| Python comments + pragmas | `G3-COMMENT-PY` (ast-grep) | G3 |
| workaround attributes | `G3-WORKAROUND` (ast-grep) | G3 |
| `cfg!(test)` / test-only branches in production code | `G4-TEST-BRANCH` (`vivuko check`, knows test modules) | G4 |
| config comments in TOML/YAML/JSONC | `G1-CONFIG-COMMENT` (built-in scanner in `vivuko-guard`) | G1 |
| `ignore` doctests, `no_run` without exception | `G4-DOCTEST-IGNORE` | G4 |
| public framework fn without a runnable doctest | `G4-DOC-NO-EXAMPLE` (framework repo) | G4 |
| `#[should_panic]` without `expected =` | `clippy::should_panic_without_expect` | G2 |
| meaningless test names | `G3-TEST-NAME` (warn) | G3 |
| **fix without proof** | `G8-FIX-NO-TEST`: a `fix:` PR must add or change a test that **fails on the base commit and passes on the head** (red-green proof, run in CI) | G8 |
| hollow tests | mutation score ≥ 0.85 on changed fns (`cargo mutants --in-diff`) + `G3-HOLLOW-TEST` | G8 / G3 |
| exceptions | registry + attribute pairing, expiry (`G9-EXCEPTION-ORPHAN`, `G9-ALLOW-EXPIRED`) | G9 |

Existing violations go into the ratchet baseline ([§23](10-stability-and-evergreen.md#23-evolution-without-friction-rules-must-not-freeze-progress)), so adopting the policy on an old app never blocks work. The baseline only shrinks, and "remove N comments by encoding them as tests or names" is a good standing agent task.

### G4: framework lints (`vivuko check`)
| Code | Rule |
|---|---|
| `G4-FN-NO-AUTH` | mutating `#[server]` without an auth extractor, `#[require(…)]` (which authenticates) or explicit `#[public]` |
| `G4-TOOL-NO-DOC` | `#[tool]` without `///` (it's the agent-facing description) |
| `G4-TOOL-NO-SCOPE` | `#[tool]` without `scope` |
| `G4-DESTRUCTIVE-NO-CONFIRM` | `#[effect(destructive)]` or `delete*`/`refund*`/`pay*`/`transfer*` without `confirm`. `confirm` ships in v0.3; before that `#[tool]` doesn't accept it, so no destructive `#[tool]` passes ([§11](04-frontend-and-rendering.md#11-rendering-security-details)) |
| `G4-LOADER-WRITES` | loader calls a mutating API (loaders are read-only) |
| `G4-RAW-HREF` | `href="/…"` string in `view!` → `routes::…` |
| `G4-INLINE-SCRIPT` | `<script>` / `on*=""` strings in `view!` (breaks CSP) |
| `G4-RAW-ROUTE` | raw axum route skipping CSRF/auth layers without an exception-registry entry (`#[vivuko::exception("EXC-…")]`) |
| `G4-SECRET-LITERAL` | keys/tokens/passwords as literals |
| `G4-UNTYPED-PARAM` | route param or server-fn argument typed `String` / `Uuid` / integer where the resource has a typed id such as `PostId` (heuristic on names + the manifest; `S0107` covers mismatches inside one route chain) |
| `G4-BLOCKING-IN-ASYNC` | known blocking calls inside loaders/fns |
| `G4-PANIC-PATH` | code that can panic in a request path (Q21) |
| `G4-NO-TIMEOUT` | http / db / smtp / LLM client call without a timeout (Q21) |
| `G4-TOOL-NOT-IDEMPOTENT` | a mutating `#[tool]` / `#[server]` fn or `#[job]` that opts out of idempotency keys without `#[effect(idempotent)]` ([§11](04-frontend-and-rendering.md#11-rendering-security-details)) |
| `G4-EFFECT-IN-TX` | mail, HTTP, LLM, storage or job calls inside a `db.tx(…)` body; use `tx.after_commit` (best effort) or `tx.enqueue` (must happen) ([§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile)) |
| `G4-GLOBAL-MUTABLE-STATE` | a `static` with interior mutability (`Mutex`, `RwLock`, `RefCell`, atomics, concurrent maps) outside `vivuko::cache` and metrics: process memory isn't shared between instances ([§4.7](02-architecture.md#47-stateless-instances-any-request-any-instance)) |
| `G4-WILDCARD-OWN-ENUM` | a `_` or catch-all binding arm in a `match` on an enum defined in this workspace, so a new variant would compile silently (foreign `#[non_exhaustive]` enums are exempt) |
| `G4-ISLAND-NO-FALLBACK` | an island without a `fallback` (static HTML or a poster) for no-JS ([§33.1](17-extensions-motion-3d.md#331-hooks-reserved-in-the-v1-specs)) |
| `G4-A11Y-REDUCED-MOTION` | an animation or transition with no `prefers-reduced-motion` path ([§34.1](17-extensions-motion-3d.md#341-motion-the-platform-first-vivuko-ext-motion)) |
| `G4-A11Y-IMG-ALT` | `<img>` without `alt` |
| `G4-A11Y-BUTTON-LABEL` | `<button>` with no text or `aria-label` |
| `G4-A11Y-FORM-LABEL` | input without an associated label |
| `G4-A11Y-HEADING-ORDER` | skipped heading levels |
| `G4-STATE-LEAK` | a signal holding fields marked `#[private]` (would be serialized to the client) |
| `G4-TEST-BRANCH` | `cfg!(test)`, `#[cfg(not(test))]` or test-only behavior in production code |
| `G4-DOCTEST-IGNORE` | ```` ```ignore ```` doctests; `no_run` without a registry exception |
| `G4-DOC-NO-EXAMPLE` | framework repo: public fn without a runnable doctest |
| `G4-ISR-PERSONALIZED` | loader on a `prerender` / `revalidate` page uses `Auth`, `Session`, cookies or request headers ([§10](04-frontend-and-rendering.md#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa)) |
| `G4-OFFLINE-PERSONALIZED` | offline-capable route loads user data |
| `G4-REVALIDATE-NO-TAG` | action mutates data a `revalidate` page reads without revalidating it (warn) |
| `G4-NAV-CACHE` | a `/_nav/*` response of a personalized page is sent with public cache headers ([§10](04-frontend-and-rendering.md#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa)) |
| `G4-ROUTE-LIFETIME` | explicit lifetimes or custom generic bounds in `src/routes/**` (warn): app code takes owned types ([§14.8](06-python-and-data.md#148-onboarding-python-developers)) |
| `G4-INLINE-STYLE` · `G4-STYLE-OVERUSE` · `G4-UI-RAW-ELEMENT` · `G4-A11Y-ICON-LABEL` · `G4-BEHAVIOR-ARIA` | UI rules, see [§12](05-ui-and-components.md#12-components--ui-library-shadcn-style) |
| `G4-UNKNOWN-CLASS` · `G4-RAW-STYLE-VALUE` · `G4-PROPS-BOOL-SPRAWL` · `G4-PROP-NOT-SLOT` · `G4-PROP-VOCAB` · `G4-REIMPLEMENTED-BEHAVIOR` | UI authoring rules, see [§13](05-ui-and-components.md#13-agentic-ui-authoring) |

Extension packs ([§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking)) add their own rules, named `G<layer>-<PACK>-…` (`G4-MOTION-LAYOUT-PROP`, `G4-3D-EAGER`). They run only where the extension is installed and count against the pack's budget (≤ 15), not the core's.

### G5 / G9: policy, protected paths, anti-loosening
```toml
# Vivuko.toml
[guard]
profile = "agent"                  # labs | agent | strict (default: agent; see below)
max_diff_lines = { agent = 300, strict = 600 }   # hand-written non-test lines (§18.5)
allowed_scopes = ["posts:read", "posts:write", "billing:read"]

[guard.protected]                  # human approval required (CODEOWNERS)
paths = [
  "Cargo.toml#lints", "clippy.toml", "deny.toml", "supply-chain/**",
  ".vivuko/guard/**", "Vivuko.toml#guard", "Vivuko.toml#security",
  ".github/**", ".config/**", "migrations/applied/**",
  ".claude/settings.json", ".claude/hooks/**", "AGENTS.md", "CLAUDE.md",
  ".pre-commit-config.yaml", "rust-toolchain.toml", "Cargo.toml#profile",
  ".agents/skills/**", ".claude/skills/**",         # official skills are read-only (local/ excepted)
  ".vivuko/guard/exceptions.toml",
  "tests/ui/baselines/**", "src/components/specs/**",
  "specs/**", "scenarios.toml", "tests/invariants.sql", "**/proptest-regressions/**", "fuzz/corpus/**",
  "**/pyproject.toml#tool", ".python-version",       # ruff / ty / uv config = guard config
]

[guard.layers]
routes     = ["services", "domain", "components", "vivuko"]
components = ["domain", "vivuko"]
services   = ["domain", "db", "vivuko"]
domain     = ["vivuko::types", "vivuko::time::Timestamp"]
db         = ["domain", "vivuko"]
```
Components get data only through props and loaders, never from `db` or `services`, so queries can't hide inside markup. `domain` may import only `vivuko::types` and `Timestamp`, and G6 rejects `async fn` in it, so business rules stay pure functions ([§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile)).
Hard fails:
- `G9-LOOSEN`: lowering a threshold, removing or downgrading a lint, growing the baseline, or editing `[guard]`. **Agents never weaken their own guards.** The sanctioned paths for change are a bot upgrade PR (baseline update, approved once by a human) or `vivuko guard propose` ([§23](10-stability-and-evergreen.md#23-evolution-without-friction-rules-must-not-freeze-progress)).
- `G9-GENERATED-DRIFT`: manifest / `AGENTS.md` / `sdk.ts` / props `.d.ts` don't match a regen.
- `G9-API-BREAK`: semver-checks finds a break without a version bump.
- `G9-BUDGET`: JS size (T12), web vitals (T16), CodSpeed bench (Q19) or binary/compile budget (Q20) regressed.
- `G9-FOREIGN-TYPE`: an upstream type outside the [§1](00-overview.md#1-vision--core-pillars) allowlist appears in the public API (Q8).
- `G9-WORKAROUND-FIX` / `G9-SYMPTOM-FIX` / `G9-CODE-UNTESTED`: see [§15](07-agent-layer.md#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes). `G9-CLASS-UNTESTED`: a bug-class map row without a passing corpus entry. `G9-UI-LOCAL-DRIFT`: see [§12](05-ui-and-components.md#12-components--ui-library-shadcn-style). `G9-SPEC-DRIFT`, `G9-UNUSED-COMPONENT`, UI baseline protection: see [§13](05-ui-and-components.md#13-agentic-ui-authoring).
- `G9-SKILL-DRIFT`: a shipped skill doesn't match the crate version, or references a missing command, code or path ([§16](07-agent-layer.md#16-agent-knowledge-pack-skills-that-agents-understand-without-sweat)).
- `G5-SCOPE-UNKNOWN`: a tool scope isn't in `allowed_scopes` (blocks merge until approved; never the inner loop). It runs in CI from v0.1, before the rest of G5, because tools ship in v0.1. `G9-LOOSEN` for `Vivuko.toml#guard` starts in the same week: adding a scope to the list is itself a change that needs human approval.
- `G5-DESTRUCTIVE-MIGRATION`: `DROP` / column removal without the `allow-destructive` label.
- `G5-WORKER-DB-ACCESS`: a worker's environment gets database credentials (Python computes, Rust persists; [§14.4](06-python-and-data.md#144-l2-python-workers-over-vivukojobs1)).
- `G5-MODEL-CHANGE`: a new or changed model file hash in the manifest; reviewed like a migration ([§14.3](06-python-and-data.md#143-l1-in-process-no-python)).
- `G5-MIGRATION-COMPAT`: a migration breaks the previous release's queries (the previous release's `.sqlx/` query data is checked against the new schema), so rolling deploys can't fail.
- `G5-MIGRATION-LOCK`: a new migration fails squawk (Q26), for example an index built without `CONCURRENTLY`, a constraint added without `NOT VALID`, or no `lock_timeout` / `statement_timeout`. Exceptions only through the registry.

Review items, never hard fails: `G9-DIFF-SIZE` (over `max_diff_lines`, with a split suggestion, [§18.5](07-agent-layer.md#185-the-diff-budget-counts-what-humans-must-read)), `G5-SCOPE-UNKNOWN` approvals, disputed findings (`vivuko guard dispute`, [§18.3](07-agent-layer.md#183-machines-fix-mechanical-problems)). They go to the daily `needs_human` queue; the agent keeps working.

### G8: test integrity
- changed-line coverage ≥ 80% · mutation score on changed fns ≥ the crate's floor (0.85 at least, rising with its best result; [§23](10-stability-and-evergreen.md#23-evolution-without-friction-rules-must-not-freeze-progress)) (`cargo mutants --in-diff`), every survivor listed in `trust.json` · test count can't drop · snapshots never auto-accepted
- `G8-FIX-NO-TEST`: every `fix:` PR carries a red-green proof (new/changed test fails on base, passes on head)
- `G8-SCENARIO-MISSING`: a scenario in `scenarios.toml` has no `#[scenario("…")]` test ([§19](08-testing.md#19-testing-environments))
- `G8-FIXTURE-EXPIRED`: a recorded provider fixture is older than 90 days; a refresh task opens ([§19](08-testing.md#19-testing-environments))
- `G8-BUG-LAYER`: a `Fixes-Bug:` PR adds no check at the layer its bug file says should have caught it ([§17](07-agent-layer.md#17-agent-workflow--skill-lifecycle))
- `tests/invariants.sql` runs after every integration test. Seeds are tests: deleting a file under `proptest-regressions/` or `fuzz/corpus/` counts as deleting a test

### CLI + agent integration
```
vivuko guard --fast [--changed]  vivuko guard --full  vivuko guard --json
vivuko guard --profile agent     vivuko guard --explain G3-PLACEHOLDER  vivuko guard report
vivuko guard dispute <code> --evidence <file>      vivuko fix [--changed]  vivuko sync
vivuko guard ratchet [--tighten]  vivuko guard report --bugs  vivuko guard unsafe  vivuko bug new "<title>"
```
```json
{
  "schema": "vivuko.diag/1",
  "code": "G4-TOOL-NO-SCOPE",
  "kind": "cause",
  "severity": "error",
  "title": "Tool without scope",
  "message": "#[tool] `like` has no scope; agents could call it with any token",
  "location": { "file": "src/routes/posts/{id}.rs", "line": 14, "col": 1 },
  "fix": { "kind": "manual", "confidence": "medium", "summary": "add a scope from allowed_scopes; if none fits, ask the owner for a new one" },
  "forbidden_fixes": ["scope = \"*\"", "#[public] on a mutating fn"],
  "verify": "vivuko guard --fast --changed",
  "docs": "https://vivuko.dev/e/G4-TOOL-NO-SCOPE",
  "skill": "vivuko-server-fns-tools#rules"
}
```
Generated by `vivuko new`:
- `AGENTS.md`: "Follow the fix protocol ([§15](07-agent-layer.md#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes)): read the diag JSON, chase symptoms to their cause, prove it with a failing test, never apply a `forbidden_fix`, escalate after 3 attempts. Run `vivuko guard --fast --json` before you finish. Fix every error. Never edit protected paths or guard config. **Write no comments**: use names, types and tests; put the why in the commit message. Exceptions only through `exceptions.toml`, and they need human approval."
- `.claude/settings.json`: PostToolUse runs `vivuko fix --changed` + `vivuko check --changed` (< 2 s); Stop runs `vivuko guard --fast --changed` (< 15 s). Full file in [§18.1](07-agent-layer.md#181-the-feature-loop-one-command-per-step).
- `prek` 0.6 pre-commit → `vivuko guard --fast --changed` · dev MCP `guard.run` / `guard.explain`.
- **Profile selection:** `agent` is the default for every PR. `strict` applies only when all commits are by verified human authors (signed, in CODEOWNERS), and `strict` ⊇ `agent` checks, so a missing `Agent:` trailer can never loosen anything.

### `.vivuko/trust.json`
```json
{
  "commit": "a1b2c3d",
  "guards": { "G0": "pass", "G1": "pass", "G2": "pass", "G3": "pass", "G4": "pass",
              "G5": "pass", "G6": "pass", "G7": "pass", "G8": "pass", "G9": "review" },
  "changed_line_coverage": 0.91,
  "mutation_score_changed": 0.88,
  "exceptions": 1,
  "comments_added": 0,
  "fix_red_green": "proved",
  "scenarios_missing": [],
  "ratchet": "pass",
  "unsafe_in_deps_delta": 0,
  "js_budget": { "runtime_gz": 1840, "worst_route_gz": 6120 },
  "new_deps": [{ "name": "foo", "vetted": false }],
  "new_tools": [{ "name": "delete", "scope": "posts:write", "confirm": true }],
  "uncovered": [
    { "class": "cross-tenant", "cause": "#[repo(external)] in src/db/reports.rs", "lost": ["S0611"] }
  ],
  "protected_paths_touched": [],
  "needs_human": ["new_deps: foo (unvetted)"]
}
```
`uncovered` lists the bug classes the app's own choices switched off ([§7](03-api-and-batteries.md#7-batteries-included-one-crate)): the class, the choice behind it, and the checks that no longer apply. It covers the whole app, not only the commit; an empty list means nothing is switched off. `vivuko status --json` uses the same shape.

The framework repo passes its own `vivuko guard --full` on every PR. Our crates keep `unsafe` at 0 (`forbid`); unsafe code in dependencies is ratcheted by Q27.

---

## 21. Quality Checks Q1–Q28 (beyond G0–G9)

> These fold into the guard layers (column "Layer"). Fast checks run on every PR; slow ones run nightly and block releases.

| # | Check | Why it matters | Tool (crates.io, 2026-12-11) | Layer · When |
|---|---|---|---|---|
| Q1 | **Macro hygiene** | user code that shadows `Result`/`Option`/`Box`, renames `std`/`core`, or uses `#![no_implicit_prelude]` must still compile | `trybuild` fixtures under `tests/hygiene/` | G0 · PR |
| Q2 | **Generated code is lint-clean** | macro output gets the same G2 lints as hand-written code; no `#[allow]` blankets in expansions | expand fixtures + `cargo clippy -D warnings` on the expanded crate | G2 · PR |
| Q3 | **Docs completeness** | every public item documented, links valid, examples compile | `missing_docs = "deny"`, `[lints.rustdoc]` (below), `RUSTDOCFLAGS="-D warnings" cargo doc`, doctests | G1 · PR |
| Q4 | **Feature matrix** | 20+ battery features: each must build alone and in combination | `cargo-hack` 0.6.48 `check --feature-powerset --depth 2 --no-dev-deps` | G0 · PR (depth 1) / nightly (depth 2) |
| Q5 | **Declared version bounds are real** | `serde = "1.0.230"` must actually work at 1.0.230, not only at latest | `cargo-minimal-versions` 0.1.40 | G7 · nightly |
| Q6 | **MSRV is real** | `rust-version = "1.100"` verified, not assumed | `cargo-msrv` 0.19 `verify` | G0 · PR |
| Q7 | **Public API diff** | every PR shows exactly which public items changed | `cargo-public-api` 0.53 `diff` → PR comment | G9 · PR |
| Q8 | **No foreign types in public API** | enforces the facade rule (allowlist from [§1](00-overview.md#1-vision--core-pillars): tokio, axum, tower, tower-http, http, serde) outside the opt-in `vivuko::raw` | `cargo-public-api` output scanned → `G9-FOREIGN-TYPE` | G9 · PR |
| Q9 | **Fuzzing** | parsers face hostile input: route matcher, search decoder, `view!`/action grammar parser, RPC decoder, state escaper, MCP JSON-RPC (from v0.2), multipart, cookies | `cargo-fuzz` + `libfuzzer-sys` 0.4 with `arbitrary` 1.5 inputs; the same targets run on stable in PRs as corpus replay + random inputs (`tests/fuzz`). Not `bolero`: its derive crate pins `indexmap = "=2.11.2"`, which can't resolve next to `toml` 1.2 (verified) | G8 · PR (replay) + nightly (1 h) |
| Q10 | **Concurrency correctness** | query cache, rate limiter, session store, job claiming: no races or lost updates | `loom` 0.7 (exhaustive interleavings) | G8 · nightly |
| Q11 | **Deterministic network simulation** | RPC retries, realtime reconnects, jobs under partitions / latency / drops, reproducible from a seed | `turmoil` 0.7 | G8 · nightly |
| Q12 | **Bounded proofs** | six security properties, proved for every input up to a bound: the state escaper never emits `</script`; path normalization never leaves the root; `Search` keys are canonical; the `Origin` check has no bypass; cookie parsing never panics; rate-limit math never overflows | `kani-verifier` 0.68 (own toolchain), on the pure fns these properties live in | G8 · weekly from v0.3; the full set (route matcher ambiguity and more) 1.1 · v0.5 |
| Q13 | **Duplicate code** | agents copy-paste; catch near-duplicate functions in changed files | `similarity-rs` 0.5 → `G3-DUPLICATE` (warn) | G3 · PR |
| Q14 | **Repo hygiene** | TOML/JSON/MD/YAML format, `Cargo.toml` key order, Markdown lint, dead links | `dprint` 0.66, `cargo-sort` 2.1, `rumdl` 0.4, `lychee` 0.24 | G1 · PR |
| Q15 | **CI security** | GitHub Actions injection, unpinned actions, excessive permissions | `zizmor` 1.33 | G7 · PR |
| Q16 | **Secrets in the whole repo** | config/fixtures, not just Rust literals (`G4-SECRET-LITERAL`) | `ripsecrets` 0.1 | G1 · pre-commit + PR |
| Q17 | **Commit hygiene** | conventional commits → automated changelog + semver hints | `committed` 1.1 | G9 · PR |
| Q18 | **Dependency health** | unmaintained / archived deps flagged before they rot | `cargo-unmaintained` 2.1 | G7 · weekly |
| Q19 | **Stable perf numbers in CI** | instruction counting instead of noisy wall time; regression > 5% fails | `codspeed-divan-compat` 6.1 (CodSpeed) | G9 · PR |
| Q20 | **Binary size + compile timings** | budgets from [§2](01-toolchain-and-dependencies.md#2-toolchain) enforced per crate | `cargo build --timings`, `cargo-bloat` 0.12 | G9 · nightly |
| Q21 | **Request-path safety** | no panics reach users; every outbound call has a timeout | `CatchPanicLayer` + `G4-PANIC-PATH`, `G4-NO-TIMEOUT` (http/db/smtp/LLM clients without a timeout) | G4 · PR |
| Q22 | **Heap budget per request** | SSR allocations per render tracked, no leaks across requests | `dhat` 0.3 tests on the example apps | G8 · nightly |
| Q23 | **Undefined behavior in dependencies** | our code forbids `unsafe`, but dependencies such as `bytes` and `hashbrown` run unsafe code on our inputs; Miri executes our IO-free tests and flags UB on the paths they reach | `cargo miri test` on the pinned nightly, for the IO-free crates (router, render, RPC codecs, policy, `vivuko::types`) | G8 · nightly from v0.1 |
| Q24 | **Differential oracles** | the same input through two independent implementations must agree: escaped HTML parsed by `html5ever` gives back the original text, the route matcher matches a naive reference matcher, the `Search` codec matches `serde_qs`, the cookie parser matches `cookie`, the RPC codec matches `serde_json` | `proptest` + `html5ever` 0.40 | G8 · PR from v0.3 |
| Q25 | **Protocol models** | distributed protocols are checked before they're coded: idempotency (v0.1), sessions + version skew (v0.2), confirm / MRTR (v0.3), job leases, cron slots, ISR revalidation and the outbox (v0.4, week 28). Each model's transitions also drive model-based tests against the real code (T26) | `stateright` 0.31 (model checker + linearizability tester), `proptest-state-machine` 0.9 | G8 · PR (bounded) + nightly (deep) |
| Q26 | **Migration safety** | a correct migration that locks a hot table still takes production down | `squawk` 2.75 on every new migration (`require-concurrent-index-creation`, `constraint-missing-not-valid`, `require-timeout-settings`, `prefer-timestamptz`, …) → `G5-MIGRATION-LOCK`; T27 rehearsal on a production-sized copy while N−1 code runs, with a duration budget | G5 · PR (squawk) + nightly (rehearsal) from v0.2 |
| Q27 | **Unsafe + native code in dependencies** | a new crate can bring unsafe code or a C build into every app | `cargo geiger` counts per crate in `supply-chain/unsafe.json`, which may grow only in a PR that admits or bumps a dependency with a `cargo vet` `unsafe-reviewed` audit; `cargo-deny` `[bans.build]` allowlist of crates that may run build scripts. Today 4 crates compile C or assembly in release builds: `aws-lc-sys` (TLS crypto), `zstd-sys` (compression), `libsqlite3-sys` (SQLite) and `blake3` (SIMD, inside the CLI's bundler); `ring` and `onig_sys` are out of release builds (verified on the four tier targets, [§6](01-toolchain-and-dependencies.md#6-dependencies-workspacedependencies)) | G7 · PR when `Cargo.lock` changes, from v0.0 |
| Q28 | **Statelessness** | a feature that keeps state in one process breaks as soon as there are two | T24 lane (3 instances, round-robin, kills + restarts), `G4-GLOBAL-MUTABLE-STATE`, disallowed `thread_local!` and local-disk writes, `S0902` / `S0903`, startup < 2 s and drain budgets (T17) | G8 · PR from v0.2 |

### Added lint config (verified: rustdoc lints accepted; broken intra-doc link fails the build)
```toml
[lints.rust]
missing_docs = "deny"              # framework public crates; apps get "warn"

[lints.rustdoc]
broken_intra_doc_links = "deny"
private_intra_doc_links = "deny"
invalid_codeblock_attributes = "deny"
missing_crate_level_docs = "warn"
bare_urls = "warn"
```

### Stale dev tools (allowed, but watched)
`cargo-bloat` (last release 2024-05), `dhat` (2024-02), `ripsecrets` (2025-05) and `taplo-cli` (2025-05, replaced by `dprint`) are dev-only, never shipped to users. `cargo-unmaintained` reports them weekly; swap one out when it breaks.

---

## 28. Quality Gates (every PR)

`vivuko guard --full` + tests:
```
cargo fmt --check && vivuko fmt --check && typos          # G1
dprint check && cargo sort --check --workspace && rumdl check . && lychee docs/ crates/vivuko/skills/  # G1 (Q14)
ripsecrets                                                # G1 (Q16)
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace   # G1 (Q3)
vivuko skills lint && vivuko skills test                  # G0/G1 (§16)
cargo msrv verify                                         # G0 (Q6)
cargo hack check --feature-powerset --depth 1 --no-dev-deps  # G0 (Q4)
cargo clippy --workspace --all-targets                    # G2 (+ Q2 expanded fixtures)
ast-grep scan -c .vivuko/guard/sgconfig.yml && similarity-rs --changed                  # G3 (+ Q13)
vivuko check --json                                       # G4
vivuko guard policy --base origin/main                    # G5
vivuko guard arch                                         # G6
cargo deny check && cargo vet && cargo shear && zizmor .github/   # G7 (+ Q15)
cargo mutants --in-diff git.diff                          # G8
cargo llvm-cov nextest --lcov                             # G8
vivuko guard diff --base origin/main && cargo semver-checks # G9
vivuko guard ratchet                                      # G9 (§23)
squawk --reporter json migrations/*.sql                   # G5 (Q26, when migrations change)
vivuko guard unsafe                                       # G7 (Q27, when Cargo.lock changes)
cargo public-api diff origin/main..HEAD                    # G9 (Q7, Q8 → PR comment)
committed origin/main..HEAD                               # G9 (Q17)
cargo nextest run --profile ci                            # T1–T10, T23 (default template), T25, T26
cargo nextest run --profile ci -E 'test(/cluster::/)'     # T24 (db job: Postgres + Redis)
cargo xtask plan-check                                    # G1-PLAN-READY (§25.8, before a milestone starts, not a PR gate)
cargo insta test --check                                  # T3
cargo xtask build-runtime && cargo xtask size             # T12
mdbook test docs                                          # T19
cd js && bun install --frozen-lockfile && bunx biome check . && bun run typecheck && bun test   # T11, T13
cd py && uv sync --locked && uv run --locked ruff format --check . && uv run --locked ruff check . && uv run --locked ty check && uv run --locked pytest && uv audit --locked   # T21 + Python in G0–G7 (py job)
vivuko test --contract jobs                                # T22 (py job)
cargo nextest run --profile ci -p vivuko-e2e              # T14, T16 (e2e job)
```
- New public API → T1 + T3 + docs example. New macro syntax → T2 pass + fail case. New server fn feature → T5 + T10.
- New protocol (lease, retry, approval, cache freshness) → a Q25 model + T26 first, then the code. New migration → squawk + T27. New resource → its scenarios in `scenarios.toml`.
- Flaky test → quarantined + issue within 24 h. Retries only in `vivuko-e2e`.
