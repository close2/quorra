# 3235 — Train P read as changes, before it lands

2026-12-22, `pdf-viewer-audit3235`, `round-3235` at `785c5dae7`. Read-only. No ADR and no owner question (Q2736 unused).

- **Subject.** `7f083587d` (round 3197), `081f243cb` (3196), `3b38c934f` (3210) and `587502d03` (3204).
- **Result.** `doc/reviews/3235-train-p-read-as-changes-audit.md` and its `findings.json`: ten findings, two high, four
  medium, four low, in four fix groups that share no file.
- **What holds the train.** Round 3210 walks an added signature field's kids with no visited set (C01). The other high
  one, an undefined object of the signed catalog supplied by the update (C02), is on the main line already.
- **New in the train and not high.** A 3D stream named directly is no longer judged unless it states `/Type` (C03).
- **Conflicts.** `doc/conformance/ledger.toml` with 3196 and `doc/teaching/stamps.tsv` with 3210, each with the branch
  and not between two of the four.
- **Read.** The source changes of all four commits and 3210's tests. **Not read whole:** 3197's tests, and the ends of
  some of 3196's and 3204's.
- **Tried and dropped.** The redaction's clips of recorded paths and its group and overprint logic, a warning for
  `/Intent [/View]`, the merge's defaults, and the validator's exemption for content that did not decode: each holds,
  or costs only a warning too many.

**Gates.** The round changes no code and its brief allows no build, so nothing could be gated and no finding was shown
by a run. No gate ran (0 of 0).
