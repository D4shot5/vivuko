# Rebuild benchmark (spike S1)

Measures how long a route edit takes from saving the file to the first response. It produced the numbers in
[ADR-0001](../../rfcs/decisions/0001-dev-rebuilds.md).

```sh
cd js
bun run rebuild-bench                                         # every variant for this platform, 10 edits each
bun run rebuild-bench --reps 1 --only static --only dylib     # a quick look
bun run rebuild-bench --full                                  # with most batteries compiled in
```

- **Test app:** [`fixture/`](fixture) with 50 generated routes, in one crate or split into 5 crates of 10. `fixture/Cargo.lock` pins the
  dependencies, so runs stay comparable. The toolchain comes from the repository's `rust-toolchain.toml`.
- **Edits:** `text` changes a string, `logic` changes expressions, `struct` adds a field to a serialized type.
- **Fair turns:** every variant builds the same kind of edit in each round, and a different one goes first each time. A sample starts only
  when no other Rust build runs and the CPU is idle. After 3 minutes it starts anyway, and the report counts that.
- **Output:** a table on stdout and every sample in `target/rebuild-bench/result.json`. On Windows it also prints how many of the 65,535
  possible exports the DLL uses.

The first run compiles all dependencies once per variant, which takes minutes and several GB in `target/rebuild-bench`. Leave the machine
alone while it runs. CI doesn't run it: shared runners are too noisy for budgets
([E4](../../docs/plan/12-environments.md#e4--bench-machine-week-1)).
