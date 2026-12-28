# 3403 — What is said of what stays

2026-12-27, `pdf-viewer-audit3403`, `round-3403` at `28dfdfb11`. A read-only audit; no code changed.

- **Subject.** Round 3399 (`28dfdfb11`), with ADRs 10538 and 10539, which mends review 3398.
- **Result.** [Review 3403](../reviews/3403-what-is-said-of-what-stays-audit.md), `3403-C01` to `C10`: 3 high, 4 medium, 3 low. The
  patch should not be gated before C01 to C03 are mended.
- **C01.** Text painted later is met by three times its metric box. A glyph of width 0, or one past its stated box, covers a kept picture.
- **C02.** An annotation is held to its /Rect. A polygon without an appearance stream, or a fixed-print watermark, is drawn outside it.
- **C03.** A Type 3 code that nobody sees counts as showing its description.
- **C04.** An operand left over before `BDC` keeps the walk from seeing a layer.
- **C05.** The bound refuses a 600 dpi A4 scan with 121 marks, because every region is tested on one block around them all.
- **C06.** A tiling cell that paints over its own marks is kept and not named, where a form would be.
- **C07 to C10.** Inline images outside the bound, one line a page for one object, a false word on a lost /D, conditions without a test.
- **Held.** The cuts, equal placements cut once, the comparison of copies, and the picture's own dictionary.
- **Question.** None; Q2898 is unused.
- **Not covered.** What the review lists as not read.
- Three fix groups. G1 and G2 share `redact.rs`, so one round takes both.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
