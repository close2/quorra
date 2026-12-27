# 3394 — Inks that stand in, and profiles that are shared, are read by somebody else

2026-12-27, `pdf-viewer-audit3394`, `round-3394` at `05c8b43e7`. A read-only audit; no code changed.

- **Subject.** Round 3385's commit `a51d8a92b`: refused `Separation` and `DeviceN` spaces drawn by their inks, shared profiles, what is said of
  a space, an intent's damage, and the converter's destination profile (ADRs 10474 to 10479).
- **Result.** [Review 3394](../reviews/3394-inks-that-stand-in-audit.md): 0 high, 4 medium, 3 low.
- **C01.** An intent's profile under a wrong check value is dropped, and the colours it moves are on no list.
- **C02.** A sound intent this reader does not read makes every page incomplete, and a redaction then refuses.
- **C03.** A refused default space is dropped in silence at `g`, `rg` and `k`.
- **C04 and C05.** The converter moves greys through a supplied profile unsaid, and refuses `/N 1` and `/N 4` for a stale reason.
- **C06 and C07.** One dictionary's reading answers for another's; parts without a test.
- **Held.** No sound space, profile or table was found refused; equal profiles are compared by their bytes; the charge passes on.
- **Gating.** Not as it stands: C01 to C04 first.
- **Question.** None to the owner; Q2889 is unused.
- **Not covered.** The ICC texts, the ledger's long rows, the overprint callers, the fuzz targets, the converter's survey.
- **Fix groups.** Three, no two sharing a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate to judge. No gate ran (0 of 0).
