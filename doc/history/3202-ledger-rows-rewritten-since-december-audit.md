# 3202 — The ledger rows rewritten since 2026-12-04, read against their clauses

2026-12-22, `pdf-viewer-audit3202`, `round-3202` at `d836292e2`. Read-only. No ADR and no owner question (Q2703 unused).

- **Subject.** The 481 rows of `doc/conformance/ledger.toml`, of 883, that changed since `b4fb6627c`.
- **Result.** `doc/reviews/3202-ledger-rows-rewritten-since-december-audit.md` and its `findings.json`: 21 findings, none
  high, seven medium, fourteen low, in six fix groups.
- **The medium ones about behaviour.** An FDF template of another file brings no fields (L01). A push-button named for an
  FDF is left out (L02). One annotation of a group moves alone (L04). A31 and A39's integer accessor is unbuilt and no
  list holds it (L05). An ICC profile over Lab is composited in (L06).
- **The medium ones about the record.** §7.4.10's row claims the reading the code does not take, where Table 25 states
  the other (L03). §12.8.4.5's row says no certification path is built, and one is (L09).
- **The class.** Most of the low findings are sentences saying that nothing reads an entry, made false by a round that
  rewrote only its own clause's row.
- **Read.** Every sentence added to the 481 rows, every sentence of absence in them, and all their citations by script.
  The whole notes and clause texts were read by sweeps, and each hit filed was read again here. **Not complete:** tracing
  each requirement into the code; the review lists what remains by clause. No test was run and no corpus was searched.
- **Tried and dropped.** The `/Mask` that overrides a soft mask, equal `/Bounds`, an `/OPM` of 2, §9.10.3's code lengths,
  page labels past their bounds, and others the review names.

**Gates.** The round changes no code and its brief allows no build, so nothing could be gated and no finding was shown
by a run. No gate ran (0 of 0).
