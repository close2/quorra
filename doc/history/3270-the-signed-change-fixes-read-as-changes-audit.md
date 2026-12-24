# 3270 — The signed-change fixes, read as changes

2026-12-24, `pdf-viewer-audit3270`, `round-3270` at `3c8875c9c`. A read-only audit; no code changed.

- **Subject.** Round 3268's written fixes to review 3266, before they are compiled: what a change to a signed file was, scripts,
  redaction, the parser's padding, XFA data and file writing. After them, the rules a signature policy states.
- **Result.** [Review 3270](../reviews/3270-the-signed-change-fixes-read-as-changes-audit.md), `3270-C01` to `C15`: 2 high,
  7 medium, 6 low. The base has both high ones too.
- **The first to fix.** C01: a document certified against every change can be drawn over by an update that adds a timestamp nobody
  checked and shows its own cross-reference stream; the change is disregarded.
- **The second.** C05: a redaction leaves a covered drawing in a tiling cell where the painted area only touches a second tile.
- **Honest files.** C02 and C03: a timestamp or a store after a second signature, in an array of its own or with a visible seal is
  refused.
- **Scripts.** C07 and C08: a queued trigger calculates with an old value, and a restarted library writes over a new one.
- **Policy rules.** C10 to C14: five ways a rule is judged on something not checked. C15 is the draft's own low note, half
  confirmed.
- **The author's doubts.** 1, 2 and 4 are answered from the clauses without a finding; the third part of 3 is C04, and 5 is C06.
- **Question.** None.
- **Not covered.** The script worker's form messages, the engine modules the patch leaves alone, and the ledger's other notes.
- Five fix groups, and no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
