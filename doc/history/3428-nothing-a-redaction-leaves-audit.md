# 3428 — Nothing a redaction leaves is unsaid, read by somebody else

2026-12-27, `pdf-viewer-audit3428`, `round-3428` at `5915f1250`. A read-only audit; no code changed.

- **Subject.** Round 3420 (`5915f1250`), which mends review 3418, with ADRs 10634 to 10637 and 10538.
- **Result.** [Review 3428](../reviews/3428-nothing-a-redaction-leaves-audit.md), `3428-C01` to `C11`: 1 high, 4 medium, 6 low. C01 and C03 should
  be mended before the patch lands.
- **C01.** A proxy form that was cut keeps its /Ref, and with it the whole page it stands for. Older than the patch.
- **C02.** 3420-N02, judged medium: words no operator shows stay in the stream the removal wrote.
- **C03.** A picture of one sample behind a page goes black for any mark on it, and no line says so.
- **C04 to C07.** 3D artwork and annotations written in place, attached files that cannot be searched, point data, destinations by name.
- **C08 and C09.** Two lines said where nothing is wrong.
- **C10 and C11.** Cost of comparing copies, and rules no test would miss.
- **Held.** Writing a stream as null, which no counterexample was found to, and the comparison of arrays.
- **Question.** None; Q2923 is unused.
- **Not covered.** What the review lists as not read, the meshes and the codecs first.
- Three fix groups; they share a test file, so one round takes them.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
