# 3265 — The converter's answers and the drawing fixes, read as changes

2026-12-24, `pdf-viewer-audit3265`, `round-3265` at `3d0e67bb3`. A read-only audit; no code changed.

- **Subject.** Two changes in train T: round 3246's answer to review 3262, and the drawing half of round 3256.
- **Result.** [Review 3265](../reviews/3265-the-converters-answers-and-the-drawing-fixes-read-as-changes-audit.md), `3265-C01` to `C03`:
  1 high, 2 medium.
- **What holds the train.** C01, of round 3256. A page's frame lost a pixel of rounding that its place on the screen kept. At some zooms
  the GTK and Qt windows stretch a finished page by a pixel and go on waiting for a frame.
- **Also found.** A radial blend between touching circles falls into bands on the device (C02, older than the train); a page becomes a
  picture for marks the picture leaves out (C03, round 3246).
- **Review 3262.** C01 to C06 hold for the shapes tried, but for the second way into C01 that C03 here describes.
- **Question.** None.
- **Not covered.** ADRs 9885 to 9887, the mechanical test changes, and the pictures behind the moved golden lines. Round 3266 has the
  other half of round 3256.
- Three fix groups, no two sharing a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
