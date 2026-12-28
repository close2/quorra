# 3413 — Offsets, identifiers and submissions

2026-12-27, `pdf-viewer-audit3413`, at `33373f895`. A read-only audit; no code changed.

- **Subject.** Round 3397 (`33373f895`, ADRs 10530 to 10537).
- **Result.** [Review 3413](../reviews/3413-offsets-identifiers-and-submissions-audit.md), `3413-C01` to `C08`: 1 high, 1 medium, 6 low. The patch
  should not be gated before C01 is mended; C02 is new with it too.
- **C01.** The first save of a blank XFA form can put its data after the end of the XDP.
- **C02.** A certified blank form filled and saved here is no longer reported as form filling.
- **C03.** A whole copy of a protected file with `/O` or `/U` by reference opens for nobody. Older than the patch.
- **C04 to C08.** A stale `/ID`, a bound for each command, a direct `/Root`, a refusal without a test, and the record.
- **Held.** The width of the offsets, the saved identifier, the wrong password, the fragment and the line breaks.
- **Question.** None; Q2908 is free.
- **Not covered.** What the review lists as not read.
- Five fix groups; no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
