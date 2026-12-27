# 3421 — A stream that invokes itself ends, read by somebody else

2026-12-27, `pdf-viewer-audit3421`, `round-3421` at `3afdaa469`. A read-only audit; no code changed.

- **Subject.** Round 3392 (`3afdaa469`), with ADRs 10506 to 10510.
- **Result.** [Review 3421](../reviews/3421-a-stream-that-invokes-itself-ends-audit.md), `3421-C01` to `C11`: 1 high, 7 medium,
  3 low. The patch should not be gated before C01 and C02 are mended.
- **C01.** The cut leaves matrix and clip out of what it compares, so a form that draws itself moved or smaller loses every round after
  the first. The line of `raster_golden.tsv` for `issue19800.pdf` should go back.
- **C02 to C04.** A form without resources: a page that only lists it, copies for each page past 256, and a form in a form or an
  annotation each end in a refused document.
- **C05, C09.** One form with six patterns still has no end in the window, and a finite file is cut at the third pattern.
- **C06, C07.** A page's PDF/X intent is asked what the clause asks of a PDF/A one, and a page's short profile has no mitigation.
- **C08.** A PDF/UA claim is kept where the survey stopped at its allowance.
- **C10, C11.** A wrong `/Decode` for an Indexed JPEG 2000 image, and three parts without a test that fails without them.
- **The joins.** No source file of the commit was touched by the rest of the train.
- **Question.** None; Q2916 is unused.
- **Not covered.** What the review lists as not read, the decoder in the confined worker first.
- Six fix groups; G2 and G3 share a test file, G5 and G6 another.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
