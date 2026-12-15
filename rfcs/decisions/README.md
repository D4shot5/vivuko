# Architecture decision records

One file per decision: `NNNN-<slug>.md`, numbered in order, copied from [TEMPLATE.md](TEMPLATE.md).
Every ADR names an owner, a `review_by` date and a `revisit_when` trigger ([§23](../../docs/plan/10-stability-and-evergreen.md)).
A decision that changes is not edited: write a new ADR, set the old one to `status: superseded` and `superseded_by` to the new id.
`cargo xtask guard --fast` checks the format (`G1-ADR-ENTRY`).
