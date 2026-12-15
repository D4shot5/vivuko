# Escape analysis

One file per bug that reached `main`: `BUG-NNNN.toml` in the `vivuko.bug/1` format ([schemas/bug.v1.json](../schemas/bug.v1.json), [§17](../docs/plan/07-agent-layer.md)).

```sh
cargo xtask bug new "<title>" --found-by dogfood|user|audit|eval --class <kebab-case> --layer types|lint|unit|property|scenario|e2e|review
```

`--layer` is the cheapest layer that should have caught it; `--found-in` defaults to the workspace version.
The fix PR adds `fixed_by` (the files whose checks now catch it) and carries a `Fixes-Bug: BUG-NNNN` trailer.
`cargo xtask guard --fast` checks every file (`G1-BUG-ENTRY`).
