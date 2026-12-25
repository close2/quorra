# 3318 — Undo, keys and focus: the mends, read as changes

2026-12-25, `pdf-viewer-audit3318`, at `9dbda18ba`. A read-only audit; no code changed.

- **Subject.** Round 3310's mends on round 3301's draft (ADRs 10106 to 10112 and 10146 to 10148), and that draft joined with round 3297.
- **Result.** [Review 3318](../reviews/3318-undo-and-focus-mends-audit.md), `3318-C01` to `C07`: 1 high, 2 medium, 4 low.
- **C01, high.** In the GTK, confined GTK and Qt windows a mouse click on a check box or a radio button runs its action twice: once for the
  release told to the core, once for the control's own `Edit::Turn`.
- **C02.** In quorra, with filling at `ask`, a yes turns a clicked box and never runs its action.
- **C04.** After a worker's death an undo made again can take back what the person typed.
- **C03, C05 to C07.** A click that is two steps to undo, a media question taken for the edit's, held runs of a replaced runner, and a
  line separator that still counts one too many.
- **Review 3308.** Nine findings are mended; C04 and C05 are not for the mouse, and C11 not for two Unicode separators.
- **The join** with round 3297 is right by reading.
- **Question.** None.
- **Not covered.** What the review lists as not read.
- Three fix groups; no two share a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
