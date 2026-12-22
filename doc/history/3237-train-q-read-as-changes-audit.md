# 3237 — Train Q read as changes, before it lands

2026-12-22, `pdf-viewer-audit3237`, `round-3237` at `5317707a8`. Read-only. No ADR and no owner question (Q2738 unused).

- **Subject.** `13320c282` (round 3232), `ef678c556` (3222), `01ba5f1f8` (3220), `25d464ff4` (3207) and `5317707a8` (3225).
- **Result.** `doc/reviews/3237-train-q-read-as-changes-audit.md` and its `findings.json`: seven findings, one high, four
  medium, two low, in five fix groups.
- **What holds the train.** Round 3222's queue keeps a question while the answer before it replaces the file in the tab,
  and a yes then runs the new file's scripts (C01).
- **New in the train and not high.** Two files of one purpose share one slot of the core (C02), content below another
  page's cell leaves the accessibility tree unsaid (C04), and a walk over replaced sections is quadratic (C05).
- **Left by the train.** An opaque object under a soft mask is composited with itself on two of three backends (C03); ADR
  9686 says it is not.
- **The joins.** The hand-made one in `annotation.rs` and the merged functions of 3222 and 3225 say what both sides meant.
- **Tried and dropped.** That a sitting outlives a replacement without a password prompt (`Arrivals::settle` answers for
  it), that a deleted annotation is read aloud, that a mark cut on its left hides its overlap, and that the
  transfer channel's shared draws depend on their order: each holds.
- **Read.** The source and tests of four commits whole, and 3232's but for its `daily_clocks` test.

**Gates.** The round changes no code and its brief allows no build, so nothing could be gated and no finding was shown
by a run. No gate ran (0 of 0).
