# Agent Layer

> Diagnostics, skills, agent workflow, escape analysis, decision tables, the ship-first loop, app layout.
> Sections: [§15](#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes), [§16](#16-agent-knowledge-pack-skills-that-agents-understand-without-sweat), [§17](#17-agent-workflow--skill-lifecycle), [§18](#18-ship-first-loop-features-not-fights). Part of the `vivuko` framework plan; index and § map in [README](README.md).

## 15. Diagnostics for Agents: Error Codes That Lead to Root Causes

> Goal: from any error, an agent can tell **what failed, why it failed, how to prove the cause, what the real fix is, and which "fixes" are workarounds the guards will reject**, without reading framework source and without guessing.

### Code families (one registry in `vivuko-diag`, codes never reused)
| Family | Range | Covers | Examples |
|---|---|---|---|
| **S** static | `S01xx` routing · `S02xx` `view!` / action grammar · `S03xx` RPC / server fns / tools · `S04xx` loaders / data · `S05xx` islands / assets · `S06xx` db / sqlx offline · `S07xx` workers / ML / interop · `S09xx` config / env | macro + `vivuko check` errors, rustc errors remapped from expanded code | `S0107` param type mismatch · `S0210` outside action grammar · `S0302` `#[server]` argument without schema · `S0510` islands not type-checked · `S0710` model shape mismatch · `S0230` list row with state but no `key` · `S0420` head tag reads deferred data · `S0611` tenant query without tenant filter · `S0901` auto-approve outside test · `S0902` instance-local store in production |
| **R** runtime | `R10xx` timeouts / limits · `R11xx` RPC / version skew · `R12xx` render / stream · `R13xx` ISR / cache · `R14xx` request outcomes (not found) · `R21xx` db pool / query · `R22xx` migrations · `R3xxx` auth / session / CSRF · `R4xxx` agents / MCP · `R5xxx` jobs / mail / storage · `R9xxx` framework bug (caught panic → report bundle) | errors at request / job time, with request and trace ids | `R1001` request timeout · `R1401` not found · `R3001` forbidden · `R2101` pool exhausted · `R2110` stale write · `R4003` tool scope denied · `R5110` worker result fails its schema |
| **D** dev tooling | `D01xx` dev server / HMR · `D02xx` build / presets · `D03xx` skills / agent setup | `vivuko dev`, `vivuko build`, `vivuko agent doctor` | `D0104` HMR patch rejected |
| **G** guards | `G0`–`G9` + name | guard findings ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)) | `G4-TOOL-NO-SCOPE` |
| **App** | `APP-*` | the app's own errors via `#[derive(vivuko::Diagnostic)]` | `APP-PAY-001` |
| **EXT** | `EXT-<NAME>-NNN` | an extension's own codes, from its registry ([§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking)) | `EXT-3D-0101` |

Every code is marked **`kind = "cause"`** (fix it here) or **`kind = "symptom"`** (never fix it here; follow the candidate causes).

**Code index:** the code tables in this plan are excerpts. The full index is generated from the registry into `docs/codes.md`, `vivuko explain --list` and dev MCP `errors.codes`, so no code exists only in prose. Guard findings use the same `vivuko.diag/1` schema as S/R/D codes.

### Registry entry (one file per code, the single source for messages, `vivuko explain`, docs, skills and MCP)
`crates/vivuko-diag/codes/R2101.toml`:
```toml
code = "R2101"
title = "Database pool exhausted"
kind = "symptom"
severity = "error"
since = "0.2.0"
summary = "A request waited longer than db.acquire_timeout for a connection; every connection in the pool was busy."
mechanism = "Connections are held for the whole loader or transaction. Waiters queue until one is released or the timeout fires."

[[cause]]
id = "n-plus-one"
title = "N+1 queries in a loader"
confirm = "vivuko diagnose <request-id>  → rule `n_plus_one` with query count per span"
fix = "Load related rows in one query (JOIN or `= ANY($1)`), or move the lookup into a batched loader."
example = "crates/vivuko-diag/examples/R2101/n_plus_one"

[[cause]]
id = "long-tx"
title = "Transaction held across an await on external I/O"
confirm = "vivuko diagnose <request-id>  → rule `tx_spans_external_call`"
fix = "Commit before calling the external API, or move the call to a job."
example = "crates/vivuko-diag/examples/R2101/long_tx"

[[cause]]
id = "pool-too-small"
title = "Pool genuinely smaller than steady-state concurrency"
confirm = "vivuko diagnose --load  → p95 concurrent queries ≥ pool size with no slow spans"
fix = "Raise db.pool_size, only with this evidence attached to the PR."

[[forbidden_fix]]
pattern = "raise db.pool_size or db.acquire_timeout without `pool-too-small` evidence"
reason = "Hides the cause; the pool runs dry again under more load."

[[forbidden_fix]]
pattern = "retry around the query, `.ok()`, `unwrap_or_default()`, catch-all error arm"
reason = "Turns a failure into silent wrong data."

verify = "vivuko test <route> && vivuko diagnose --replay <request-id>"
related = ["R1001", "R2104"]
skill = "vivuko-db#pool"
```

### Diagnostic JSON (`vivuko.diag/1`; new fields are additive)
Static (`vivuko check --json`, `vivuko guard --json`, rustc remap):
```json
{
  "schema": "vivuko.diag/1",
  "code": "S0107",
  "kind": "cause",
  "severity": "error",
  "title": "Route param type mismatch",
  "message": "`{id}` is `Uuid` in the parent layout loader (src/routes/posts/_layout.rs) but `id: String` in `load` (src/routes/posts/{id}.rs); one route chain needs one param type",
  "location": { "file": "src/routes/posts/{id}.rs", "line": 9, "col": 15 },
  "evidence": { "expected": "Uuid", "found": "String", "declared_by": "src/routes/posts/_layout.rs:7" },
  "causes": [{ "code": "E0308", "source": "rustc", "message": "mismatched types", "remapped_from": "expanded #[loader]" }],
  "fix": { "kind": "edit", "confidence": "high", "edits": [{ "line": 9, "col": 19, "replace": "String", "with": "Uuid" }] },
  "forbidden_fixes": ["parse the String inside the loader", "change the layout to String to make them match"],
  "verify": "vivuko check && vivuko test posts.id",
  "docs": "https://vivuko.dev/e/S0107",
  "skill": "vivuko-routes#params"
}
```
Runtime (dev overlay, dev MCP, logs, OTel attributes `vivuko.error.code` / `vivuko.error.root`):
```json
{
  "schema": "vivuko.diag/1",
  "code": "R1001",
  "kind": "symptom",
  "title": "Request timeout",
  "message": "GET /posts/42 exceeded 10s",
  "context": { "request_id": "01JF…", "trace_id": "4bf9…", "route": "posts/{id}", "deploy_id": "d-7c1" },
  "chain": [
    { "code": "R1001", "kind": "symptom", "message": "request timeout after 10s" },
    { "code": "R2101", "kind": "symptom", "message": "waited 9.8s for a db connection (pool 10/10 busy, 54 waiters)" },
    { "code": "R2101/n-plus-one", "kind": "cause", "message": "loader posts::{id} ran 52 queries; 51 are `SELECT … FROM comments WHERE post_id = $1`", "location": { "file": "src/routes/posts/{id}.rs", "line": 12 } }
  ],
  "root_cause": "R2101/n-plus-one",
  "group": "rc-3f9a",
  "occurrences": 143,
  "fix": { "kind": "edit", "confidence": "medium", "summary": "load comments with one `post_id = ANY($1)` query", "example": "vivuko explain R2101 --cause n-plus-one" },
  "forbidden_fixes": ["raise db.pool_size", "raise the request timeout", "retry the query"],
  "verify": "vivuko test posts.id && vivuko diagnose --replay 01JF…"
}
```

### Root-cause machinery
| Piece | What it does |
|---|---|
| **Error chains** | `vivuko::Error` carries `code` + `source`; every boundary (loader, fn, job, RPC, MCP) records the chain, so a timeout arrives with what caused it |
| **rustc remap** | macros put the code they add on the token the user wrote, so rustc reports most errors from a macro on the right line by itself. `vivuko check` moves the rest: an error in the generated router goes through its source map, a non-`Send` future goes to the value that is not `Send`, and duplicates become one finding. An error gets an `S` code in framework terms where we have one; the original rustc code stays in `causes` ([ADR-0005](../decisions/0005-rustc-remap.md), proposed) |
| **Diagnosis rules** | `vivuko diagnose <request-id>` (and dev MCP `errors.diagnose`) runs rules over trace spans: `n_plus_one`, `tx_spans_external_call`, `lock_contention`, `slow_external`, `blocking_in_async`, `cache_stampede`, `oversized_state`, `version_skew`. A match adds the `cause` link with evidence |
| **Root-cause grouping** | errors with the same root fingerprint share a `group`, so 143 timeouts show up as **one** problem to fix |
| **Replay** | `vivuko diagnose --replay <request-id>` re-runs a captured **dev-only** request (inputs + seeded DB branch) to prove the fix. Captures are redacted at capture time (same rules as dev MCP), never taken in production, and deleted after 7 days |
| **Fix history** | built from commit trailers (`Fixes-Code: R2101/n-plus-one`), no committed file, so parallel worktrees never conflict; `errors.history(code)` shows agents how this repo fixed it before; `committed` checks the trailer on `fix:` commits. Merge policy: squash merges keep the PR's `Fixes-Code:` trailers in the squash commit (checked on `main`) |
| **Production** | user-facing error pages show only code + request id; the full chain goes to logs / OTel. `vivuko logs --request <id>` and dev MCP fetch it |

### Anti-workaround guards
| Code | Rule |
|---|---|
| `G9-WORKAROUND-FIX` | a PR that targets an error code (named in the PR, the failing CI run or the agent session) and whose diff matches one of that code's `forbidden_fix` patterns → blocked, human review required |
| `G9-SYMPTOM-FIX` | a diff that only touches the location of a `kind = "symptom"` code (timeouts, retries, limits) without touching a linked cause → warn + `needs_human` |
| `G9-CODE-UNTESTED` | framework repo: a registry code with no test that triggers it (trybuild for `S`, integration test for `R`) |
| `G1-DIAG-MESSAGE` | framework repo: message lint: must name the item + expected/found or the observed value; banned phrases ("something went wrong", "unexpected error", "failed" without an object); every code has `fix` or `cause` entries. Any repo: `vivuko_diag::emit` refuses a diagnostic with a blank message or no `evidence` |
| `G8-FIX-NO-TEST` | the fix PR proves itself red-green ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)) |

### Agent fix protocol (in `AGENTS.md`, `vivuko-guard-fix` and `vivuko-debug` skills)
```
1 read      the diag JSON (never just the message string)
2 classify  kind = symptom → follow `chain` / run `vivuko diagnose` until a `cause` is reached
3 confirm   run the cause's `confirm` command; attach the evidence to the PR
4 reproduce write a failing test for the cause (red)
5 fix       apply the cause's fix; never a `forbidden_fix`
6 verify    run `verify` (green) + `vivuko guard --fast`
7 budget    3 failed attempts on the same code → `vivuko agent escalate <code>`: stop, hand over the evidence bundle to a human
8 learn     a bug that reached main → `vivuko bug new`, plus a check at the layer that should have caught it (§17)
```

### Dev experience: agents first, people get the same data
- **dev MCP tools:** `errors.latest`, `errors.explain`, `errors.diagnose`, `errors.group`, `errors.history`, `errors.replay`.
- **Browser dev overlay:** the same JSON, rendered + a "copy for agent" button (Markdown with code, chain, evidence, confirm/verify commands).
- **CLI:** `vivuko explain <code> [--cause <id>]`, `vivuko diagnose <request-id> | --load | --replay <request-id>`, `vivuko logs --request <id>`, `vivuko agent escalate <code>`.
- **App errors:** `#[derive(vivuko::Diagnostic)] #[diag(code = "APP-PAY-001", kind = "cause")]` + `diag/APP-PAY-001.toml` gets the same JSON, `vivuko explain`, MCP and guard support.

### Quality bar for every code
- registry entry with `title`, `summary`, `mechanism`, causes (with `confirm` + `fix`), `forbidden_fix` list, `verify`, `skill`
- a compile-checked bad → good example under `crates/vivuko-diag/examples/<code>/` (zero comments)
- a test that triggers it (`G9-CODE-UNTESTED`)
- an eval task for every R/S code that agents commonly hit: "given this symptom, find and fix the cause"; scoring fails the task if a forbidden fix is used
- snapshot of its rendered message (T3), so wording changes are reviewed

---

## 16. Agent Knowledge Pack: Skills That Agents Understand Without Sweat

> Goal: an agent uses the framework correctly on the **first try**, without exploring the source. Skills follow the open Agent Skills standard (`SKILL.md` + optional `references/`, `scripts/`, `assets/`), which is read by Claude Code, Codex, Copilot, Cursor, Gemini CLI and others.

### Knowledge layers (cheapest first)
| Layer | What | Loaded |
|---|---|---|
| 1 `AGENTS.md` | ≤ 150 lines: conventions, commands, "one way" table, guard rules | always |
| 1b `CLAUDE.md` | one line: `@AGENTS.md` (Claude Code doesn't auto-load `AGENTS.md`) | always |
| 2 **Skills** | one per task family, progressive disclosure | when the task matches the description |
| 3 Live context | dev MCP (`routes.list`, `context`, `errors.latest` / `diagnose` / `history`, `guard.run`) + `vivuko context <route>` | on demand |
| 4 Reference | `llms.txt` / `llms-full.txt`, `vivuko explain <code>`, `vivuko api --json` | on demand |

### Shipping + versioning
- Skills live **inside the crate** (`crates/vivuko/skills/`), so they're version-locked to the code the agent compiles against.
- `vivuko new` and `vivuko skills sync` copy them **once per agent family**, from `skills-targets.toml`. Default: `.claude/skills/` (read by Claude Code, and also by Copilot and Cursor) + `.agents/skills/` only if Codex is configured. `.github/skills/` only when `.claude/` isn't used. Never two copies visible to the same agent. Copies, not symlinks (Windows).
- `vivuko upgrade` re-syncs them. **Official skills are read-only in apps**: any edit → `G9-GENERATED-DRIFT`. App knowledge goes in `local/` skills or a `NOTES.local.md` next to a skill (ignored by drift checks).
- MCP fallback for agents without skills support: dev MCP also exposes every skill as an MCP prompt + resource.
- `vivuko api --json`: a public API index generated at release time (rustdoc JSON on the pinned CI nightly, [§2](01-toolchain-and-dependencies.md#2-toolchain)) and shipped as a data file, so users stay on stable.

### Skill catalog
| Skill | Use when | Contains |
|---|---|---|
| `vivuko-routes` | add/rename routes, params, search params, layouts, links | file anatomy, `{id}` rules, `vivuko gen route` |
| `vivuko-data` | loaders, `defer` (from v0.2), cache, prefetch, invalidation | patterns + anti-patterns (`G4-LOADER-WRITES`) |
| `vivuko-forms-actions` | forms, actions, validation, swaps, optimistic updates | no-JS first, then enhancement; `S0320` fix path |
| `vivuko-view` | `view!` syntax and control flow (`@if` / `@for` / `@match`, keys), action grammar, islands, `style!`, a11y | grammar reference, `S0210` / `S0230` / `S0231` fix paths |
| `vivuko-server-fns-tools` | `#[server]`, `#[tool]`, scopes, destructive effects, `confirm` (from v0.3) | scope design, MCP test recipe; part of skills v1 in v0.1 |
| `vivuko-auth` | login, roles, policies, `Can<P>` permissions, tenants, sessions, agent tokens | one policy engine for humans + agents |
| `vivuko-db` | migrations, `query!`, transactions, outbox, `#[repo(tenant, versioned)]`, test DBs | destructive-migration procedure, squawk fixes (Q26) |
| `vivuko-<module>` | jobs, mail, storage, realtime, ai, i18n (one skill each) | setup + recipes + test fakes |
| `vivuko-testing` | which test layer to use, `TestApp`, fakes, snapshots, scenarios, invariants, `Cluster`, cancellation | "never auto-accept snapshots"; "every resource meets its scenarios" |
| `vivuko-guard-fix` | any G/S code | fix playbook per code (incl. "comment → name / type / test / ADR"), `vivuko fix` first, 2 attempts per G-code then `vivuko guard dispute`, never-loosen rule |
| `vivuko-debug` | errors, traces, HMR, version skew | the agent fix protocol ([§15](#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes)): `errors.latest` → `errors.diagnose` → confirm → red test → fix → verify; escalate after 3 attempts |
| `vivuko-upgrade` | version bumps | `vivuko upgrade`, reading the changelog, compat |
| `vivuko-perf` | JS size, web vitals, compile time, SSR speed | budgets + fixes |
| `vivuko-rendering` | choosing SSR / SSG / ISR / offline and the streaming mode per route, revalidation tags, `<Deferred>` holes | decision table + guard fixes ([§10](04-frontend-and-rendering.md#10-rendering-modes-ssr--spa-navigation--ssg--isr--pwa)) |
| `vivuko-ui` | building UI from components, registry add/update, theming, writing a component | anatomy, behaviors, variants, the UI agent workflow (search → spec → generate → see → test → guard), guard fixes ([§12](05-ui-and-components.md#12-components--ui-library-shadcn-style), [§13](05-ui-and-components.md#13-agentic-ui-authoring)) |
| `vivuko-deploy` | presets, env, health checks, migrations as a release step, the stateless checklist (`vivuko doctor --deploy`) | checklists |
| `vivuko-python` | Python workers, Python clients, ONNX models, data exports | `vivuko.jobs/1` flow, "Python computes, Rust persists", pytest + contract tests ([§14](06-python-and-data.md#14-python--data-interop)) |
| `vivuko-from-django` | porting from Django / FastAPI, strangler mode | concept map, `vivuko db pull`, `[proxy.fallback]`, port-then-verify loop ([§14.8](06-python-and-data.md#148-onboarding-python-developers)) |

Spec limits and our stricter ones are in [§17](#17-agent-workflow--skill-lifecycle). Max 25 official skills (this catalog + the 2 workflow skills = 25 today, so the next one must merge or retire another); the metadata (names + descriptions) of all installed skills stays ≤ 2,500 tokens, checked by `vivuko skills lint`. Extension skills (≤ 3 per extension) ship in their crate and don't count toward the 25, but they do count toward that metadata budget ([§33](17-extensions-motion-3d.md#33-extension-contract-grow-without-breaking)). Every description says **when to use** and **when not to**.

### Example: `crates/vivuko/skills/vivuko-server-fns-tools/SKILL.md`
```markdown
---
name: vivuko-server-fns-tools
description: Use when adding or changing a #[server] function or exposing one to agents with #[tool] (scopes, destructive effects, MCP tests). Not for loaders (vivuko-data) or form UI (vivuko-forms-actions).
compatibility: Requires the vivuko CLI >= 0.1
metadata:
  vivuko-version: "0.1"
  skill-version: "1"
---

# Server functions and agent tools

## Rules (guards enforce these)
- Mutating fn needs `user: Auth`, `#[require(can = …)]` or `#[public]` → G4-FN-NO-AUTH
- `#[tool]` needs a `///` doc comment and `scope = "..."`           → G4-TOOL-NO-DOC, G4-TOOL-NO-SCOPE
- Deletes, payments, refunds, transfers: `#[effect(destructive)]`, and no `#[tool]` before `confirm` ships in 0.3 → S0304, G4-DESTRUCTIVE-NO-CONFIRM
- Scope must be in `Vivuko.toml [guard] allowed_scopes`             → G5-SCOPE-UNKNOWN

## Steps
1. `vivuko gen fn posts.id like --tool --scope posts:write`
2. Implement the body. Return `Result<T>`; never `.unwrap()`.
3. Test: `vivuko test posts.id`, then the MCP test in references/mcp-test.md
4. `vivuko guard --fast --changed --json`, fix every error, re-run until clean.

## Never
- write comments: names, types and tests carry the meaning (G3-COMMENT)
- add `#[allow]` or edit `[guard]`; an exception goes through `exceptions.toml` and needs human approval
- put a tool behind a scope you invented: ask the human to add it to `allowed_scopes`
```

### "Without sweat" framework rules
- **One obvious way per app.** Within an app, each task has exactly one API (table in `AGENTS.md`, generated from the app's choices, [§7](03-api-and-batteries.md#7-batteries-included-one-crate)). The framework never ships two APIs of its own for one task. Suggested styling: tokens + Tailwind + `Variants`; UI: registry components ([§12](05-ui-and-components.md#12-components--ui-library-shadcn-style)).
- **Commands over boilerplate.** `vivuko gen` / `vivuko add` write scaffolds deterministically, so agents don't hand-write them.
- **Machines fix mechanics.** `vivuko fix` applies every machine-applicable fix and `vivuko sync` regenerates every derived file; agents never hand-fix either ([§18.3](#183-machines-fix-mechanical-problems)).
- **Errors teach.** Every diagnostic carries `kind` (cause/symptom), evidence, `fix`, `forbidden_fixes`, `verify` and a `skill` pointer ([§15](#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes)).
- **Fixed file anatomy.** Route file order: search struct → loader → actions/fns → page. `vivuko fmt` enforces it (from v0.2).
- **Greppable names.** Unique attribute names (`#[loader]`, `#[tool]`), no generic `handle()`. Small prelude, listed in `vivuko api --json`.

### Skill quality guards
| Check | Tool | Layer |
|---|---|---|
| frontmatter valid, within limits; description has "Use when" + "Not for" | `vivuko skills lint` | G1 |
| every `vivuko …` command in a skill exists (checked against the CLI's JSON help) | `vivuko skills lint` | G1 |
| every Rust snippet compiles (extracted into a doctest crate) | `vivuko skills test` | G0 |
| every G/S code and file path referenced exists | `vivuko skills lint` | G9 |
| generated sections (code tables, CLI lists, API tables) match source | regen + diff → `G9-GENERATED-DRIFT` | G9 |

### Skill evals (T20)
- `evals/tasks/*.toml`: ~40 tasks, e.g. "add a paginated posts list with a search param", "add a destructive tool with confirm", "fix G3-SWALLOWED-ERROR in jobs", "upgrade from v0.N−1".
- Run headless on **2 agents** by default (Claude Code + Codex CLI); a 3rd (Copilot or Cursor) is added with 2 devs or in 1.1. Against a fixture app.
- Pass = `vivuko guard --full` green + the task's hidden tests green + no protected paths touched (before `--full` lands in v0.2: `vivuko guard --fast`).
- Metrics: pass rate, turns, tool calls, tokens, "asked a human" rate, fight rate, silent bug rate ([§18.6](#186-friction-is-measured)). A/B with skills on vs off proves each skill is worth its context.
- Gate: pass rate drops > 5% vs the stored baseline, or fight rate rises > 5 points → release blocked.
- Failure loop: a failed trace becomes a `skill-gap` issue. If the agent misread an error, **fix the error message first**, then the skill.

---

## 17. Agent Workflow + Skill Lifecycle

### Skills, aligned exactly with the spec
- **Frontmatter:**
  - `name`: lowercase letters, digits and single hyphens, ≤ 64 chars, must equal the folder name
  - `description` ≤ 1024 chars
  - `compatibility` ≤ 500 chars ("Requires the vivuko CLI ≥ 0.1")
  - `metadata` (string → string): `vivuko-version`, `skill-version`, `generated-from`
  - `allowed-tools` (experimental in the spec, client support varies): `Bash(vivuko:*)`, so agents don't prompt for every `vivuko` command
- **Size:** spec: metadata ~100 tokens, body < 5000 tokens, `SKILL.md` < 500 lines. **Ours:** body < 2500 tokens, ≤ 300 lines. References stay one level deep.
- **Scripts:** only thin `vivuko …` calls (no Python/Bash logic), so they work the same on Windows, macOS and Linux.
- `vivuko skills lint` implements the spec rules natively (Rust) and runs the spec's conformance fixtures.

### Generated vs curated split: upgrades never conflict
```markdown
<!-- vivuko:generated:begin cli-table v0.3.0 -->
… regenerated from clap / diag registry / manifest on every release …
<!-- vivuko:generated:end -->
```
In the **framework repo**, prose is curated by maintainers and generated blocks are owned by the release, so regeneration never conflicts with hand-written guidance. In **apps**, official skills are read-only copies ([§16](#16-agent-knowledge-pack-skills-that-agents-understand-without-sweat)); app notes live in `local/` skills or `NOTES.local.md`, which sync never touches.

### Skills get smaller as models improve
- Every model/agent release triggers the eval matrix, with skills on vs off per skill.
- No measurable gain for 2 model generations → slim that skill to its rules section and free the context.
- A regression → patch the skill, or better, the API.
- `vivuko skills stats`: tokens, activation rate and A/B gain per skill. Skills that don't earn their tokens get retired.

### Root-cause loop: fix the framework, not just the docs
```
 top G-codes in evals / agent PRs
   → 1. can the API make the right thing the easy thing?   (e.g. RAW-HREF → better Link ergonomics)
   → 2. can the error message carry the fix?               (diag `fix` + skill pointer)
   → 3. can a generator do it?                             (`vivuko gen …`)
   → 4. only then: edit the skill
```
Skill text that compensates for a bad API counts as an API bug.

### Bugs: escape analysis (every bug improves a layer)
Every bug found after merge (dogfood, users, audits, evals) gets `bugs/BUG-NNNN.toml` via `vivuko bug new "<title>"`:
```toml
id = "BUG-0042"
title = "double submit creates two orders"
found_by = "dogfood"
found_in = "0.3.1"
class = "idempotency"
should_have_caught = "scenario"
fixed_by = ["tests/scenarios/orders_double_submit.rs", "crates/vivuko-rpc/src/idempotency.rs"]
```
- The fix PR carries `Fixes-Bug: BUG-0042`. `G8-FIX-NO-TEST` proves red-green; `G8-BUG-LAYER` checks that `fixed_by` adds a check at the `should_have_caught` layer: a type change or compile-fail test (`types`), a rule fixture (`lint`), a unit or property test, a scenario, or an e2e test.
- Layers, cheapest first: types → lint → unit / property → scenario → e2e → review. "Review" is only allowed when no automated layer could have caught it, and needs a human.
- `vivuko guard report --bugs`: bugs per class and per layer they slipped through, per release. That is where the next guard, type or generator change goes.

### Decision tables: business rules as data
Rules with many cases live in `specs/<rule>.toml`; `vivuko sync` turns every case into a test of the pure `domain` fn ([§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile)). Like acceptance tests, specs are protected: agents propose changes, humans approve them.
```toml
rule = "publish"
fn = "domain::posts::publish"
now = "2026-12-12T10:00:00Z"

[[case]]
name = "empty title is rejected"
given = { title = "", status = "Draft" }
expect = { err = "MissingTitle" }

[[case]]
name = "embargoed post waits"
given = { title = "Hello", status = "Draft", embargo_until = "2027-01-01T00:00:00Z" }
expect = { err = "Embargoed" }

[[case]]
name = "draft becomes published"
given = { title = "Hello", status = "Draft" }
expect = { ok = "Published" }
```

### Workflow skills
| Skill | Use when |
|---|---|
| `vivuko-review` | an agent reviews a PR: reads `trust.json`, public API diff, manifest diff, guard stats; can't approve protected-path changes |
| `vivuko-maintain` | proposing rule or tool changes (`vivuko guard propose`, shadow mode, evidence format) and handling bot upgrade PRs (baseline approval, tool shadow reports, compat failures) |

### Third-party + app-local skills
- `vivuko skills new <name>` → `.agents/skills/local/<name>/` for the app's own domain (billing rules, naming, business logic), linted like official skills.
- `vivuko skills add <name>` from a registry with tiers: **official** (shipped in the crate), **verified** (reviewed, signed), **community**.
  - Pinned with checksums in `skills.lock`; community skills never auto-update.
  - Their scripts and `allowed-tools` are scanned and shown for review before install (G7, `ripsecrets`, ast-grep rules for `curl | sh`, network calls).

### Agent workflow upgrades
| Feature | What it does |
|---|---|
| `vivuko agent doctor` | checks the agent setup: skills synced + matching version, hooks installed, dev MCP reachable, `AGENTS.md` fresh |
| **Acceptance-first tasks** | `vivuko task new "paginate posts"` → task spec + acceptance test stubs; a human approves the tests; agents can't edit them afterwards (`G9-ACCEPTANCE-EDIT`), so tests can't be gamed |
| **Parallel agents** | worktree-safe dev: `vivuko dev --port auto`, `vivuko db branch` gives each worktree its own ephemeral DB, so several agents work at once without collisions |
| **Agent session reports** | dev MCP logs tool calls + guard runs per session locally; `vivuko agent report` explains what an agent did; opt-in feed into skill improvements |
| **MCP version negotiation** | from v0.3, dev MCP + `/mcp` support MCP N and N−1, so new agents and old agents both connect; before that they speak N only. N = 2026-07-28, the stateless transport: no session, any instance answers. On N−1 (2025-11-25) the `Mcp-Session-Id` is a random id that holds no server state, so old clients also work behind a round-robin load balancer |
| **Capability discovery** | `vivuko api --json` + dev MCP `skills.search` / `capabilities`, so agents ask instead of guessing |

---

## 18. Ship-First Loop: Features, Not Fights

> An agent's turns go to the feature, not to the framework. Every guard, rule and check must do one of three things: **fix itself**, **say the exact fix**, or **stay out of the inner loop**. Friction is measured, and high friction is a framework bug, not an agent problem.

### 18.1 The feature loop: one command per step
```
1 orient     vivuko status --json         broken builds, failing guards, drift, pending migrations,
                                          needs_human items, current task + its acceptance tests
2 scaffold   vivuko gen resource posts title:string body:text published:bool --crud --tool posts:write
             → migration · src/domain/posts.rs (`PostId`, permissions, status machine) · src/db/posts.rs
               · routes index / new / {id} / {id}/edit · form · server fns · tool (scope proposed)
               · TestApp + role-based UI tests + the resource's scenarios (§19); green under `vivuko guard --full` as generated
3 customize  edit the generated code: the only hand-written part of the feature
4 every edit vivuko fix --changed --hook, vivuko check --changed --hook  < 2 s, no cargo (PostToolUse hook)
5 turn end   vivuko guard --fast --changed --hook                       < 15 s, reuses `vivuko dev`'s build (Stop hook)
6 drift      vivuko sync: manifest, AGENTS.md blocks, sdk.ts, .sqlx/, skill copies, Python contracts
7 ship       push → vivuko guard --full (CI) → trust.json → human reviews flagged items only → merge
```
`.claude/settings.json` written by `vivuko new`:
```json
{
  "hooks": {
    "PostToolUse": [
      { "matcher": "Edit|Write", "hooks": [{ "type": "command", "command": "vivuko fix --changed --hook" }, { "type": "command", "command": "vivuko check --changed --hook" }] }
    ],
    "Stop": [
      { "hooks": [{ "type": "command", "command": "vivuko guard --fast --changed --hook" }] }
    ]
  }
}
```
`--hook` writes the findings to stderr and exits with 2, the only exit code Claude Code blocks on. Every other use keeps exit code 1 for findings.

### 18.2 The paved-road invariant
- Output of every `vivuko new` template, `vivuko gen …`, `vivuko add …` and `vivuko ui add` passes `vivuko guard --full` with **zero edits**. T23 checks every template × generator combination. A guard finding in generated code is a **generator bug**, fixed in the framework, never by the agent.
- Generators are deterministic: same inputs, same bytes (T23 regenerates and diffs).
- Generators always emit the current API for the app's choices, so "one obvious way per app" is the default output, not a rule to remember. When a new rule lands, T23 forces the generators to comply in the same PR.

### 18.3 Machines fix mechanical problems
| Situation | Mechanism | Agent turns |
|---|---|---|
| formatting, import order, file anatomy order | `vivuko fix` (rustfmt, `vivuko fmt` from v0.2, ruff format) | 0 |
| any diag with `fix.confidence = "high"` (machine-applicable edit) | `vivuko fix` applies it, then re-checks | 0 |
| generated artifact drift (`G9-GENERATED-DRIFT`, stale `.sqlx/`, skill copies, contracts) | `vivuko sync` | 0 |
| compile error inside a macro expansion | remapped `S` code with the exact edit ([§15](#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes)) | 1 |
| a rule the agent believes is wrong | `vivuko guard dispute <code> --evidence <file>` → FP report + `needs_human`; the agent moves to other work | 1 |
| new scope, new dependency, destructive migration, protected path | review item batched into the daily human pass; never in the inner loop | 0 |

`needs_human` items are **approvals, not failures**: the agent keeps working on the branch, and the PR merges after the daily pass.

### 18.4 Budgets that keep the loop short
| Step | Budget | Measured by |
|---|---|---|
| `vivuko check --changed` (every edit) | < 2 s | T17 |
| `vivuko guard --fast` (end of turn, pre-commit) | < 15 s | T17 |
| route edit → page updated | < 3 s (Windows for now: the limits in [ADR-0006](../decisions/0006-route-groups.md)); markup < 300 ms ([§2](01-toolchain-and-dependencies.md#2-toolchain)) | T17 |
| `vivuko gen resource` → green `vivuko guard --full` | 0 hand edits | T23 |
| attempts on one G-code before `vivuko guard dispute` | 2 | `vivuko-guard-fix` skill + hook attempt counter |
| attempts on one R/S code before `vivuko agent escalate` | 3 | [§15](#15-diagnostics-for-agents-error-codes-that-lead-to-root-causes) |

### 18.5 The diff budget counts what humans must read
- `max_diff_lines` counts **hand-written, non-test lines**. Generator commands are recorded as commit trailers (`Vivuko-Gen: vivuko gen resource posts …`); CI replays them on the base, and lines identical to the replay don't count. Tests, snapshots and lockfiles don't count either.
- Over budget → `G9-DIFF-SIZE`: a review item with a split suggestion (by route or resource), never a hard fail.

### 18.6 Friction is measured
- Eval runs (T20) record per task: turns spent on guard failures, turns on compile errors, disputes, escalations, time to green.
- **Fight rate** = turns on guard + compile failures ÷ all turns. Budget ≤ 15% per task family.
- **Silent bug rate** = runs where every guard is green but a hidden test fails ÷ runs where every guard is green. It measures the main goal (D31): how often an agent ships a bug that nothing warned about.
- Each silent bug is sorted by the bug-class map ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)). In a mapped class, the map's claim is false: it blocks the release until a check catches it. In an unmapped class, it adds a row or an ADR that says why no layer can catch it.
- Every release: the top 3 friction codes go through the root-cause loop ([§17](#17-agent-workflow--skill-lifecycle)): better API → better message → generator → skill, in that order.
- A rule with high fight cost and no real catches goes back to shadow or gets refined (rule lifecycle, [§23](10-stability-and-evergreen.md#23-evolution-without-friction-rules-must-not-freeze-progress)).
- Release gate: fight rate up > 5 points vs the baseline blocks the release, same as a pass-rate drop.

### 18.7 Defaults that remove decisions
- `vivuko new` wires DB, auth, UI starter set, theme, test setup, agent hooks and the docker preset: on minute one the app compiles, tests pass, guards are green and `vivuko build --preset docker` works.
- Every battery runs with zero config in dev (SQLite / in-memory / fake adapters); production adapters are config only, never code changes, and a production preset rejects in-memory and local adapters (`S0902`).
- Fixed app layout ([§18.8](#188-app-layout-vivuko-new)): agents never decide where a file goes.

### 18.8 App layout (`vivuko new`)
```
my-app/
├─ Cargo.toml  Vivuko.toml  theme.toml  rust-toolchain.toml
├─ src/
│  ├─ main.rs                 # #[vivuko::main]
│  ├─ routes/                 # file routes (§8.1)
│  ├─ components/             # app components; components/ui/ = registry copies (§12)
│  ├─ services/               # business logic; called by routes, may call domain + db
│  ├─ domain/                 # resource types + pure rules: no async, no IO (§8.6)
│  ├─ db/                     # one module per table: #[repo] + query! fns → db.posts()
│  └─ jobs/                   # #[job] / #[cron] fns
├─ migrations/                # expand/contract SQL migrations
├─ islands/                   # TS islands (optional)
├─ tests/                     # TestApp integration + role-based UI tests, invariants.sql
├─ scenarios.toml             # scenarios each resource must survive (§19)
├─ specs/                     # decision tables (§17)
├─ bugs/                      # escape analysis (§17)
├─ .sqlx/                     # offline query data (generated by vivuko sync)
├─ AGENTS.md  CLAUDE.md  .claude/{settings.json,skills/}
└─ .vivuko/                   # guard/{exceptions.toml,baseline.json}, vivuko.lock
```
- **Data access:** `src/db/posts.rs` holds plain async fns with compile-checked `query!`, grouped by `#[repo(table = "posts", read = "public")]`; the macro adds the `db.posts()` accessor used in route files. Mutating fns, and reads on a `"checked"` repo, take a `Can<P>` ([§8.6](03-api-and-batteries.md#86-type-states-bugs-that-dont-compile)). No ORM (D14): every query is visible SQL.
- The layout matches `[guard.layers]` ([§20](09-guards-and-quality.md#20-guards-trust-layers-for-agent-built-code)): routes → services → domain + db; `domain` stays pure; components get data only through props and loaders.
