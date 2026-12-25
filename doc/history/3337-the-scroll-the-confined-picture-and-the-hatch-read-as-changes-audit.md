# 3337 — The scroll, the confined picture and the hatch, read as changes

2026-12-25, `pdf-viewer-audit3337`, `round-3337` at `93981fe0d`. A read-only audit; no code changed.

- **Subject.** Rounds 3324, 3326 and 3327, which joined one train, read as changes and where they meet.
- **Result.** [Review 3337](../reviews/3337-the-scroll-the-confined-picture-and-the-hatch-read-as-changes-audit.md), `3337-C01` to `C08`: 0 high, 4 medium, 4 low.
- **C01.** In GTK and Qt a box whose click waits loses its tick, and a second click turns it on twice.
- **C02.** A box clicked through a control is turned after its page has gone, and nothing is said.
- **C03.** The check that the same page still stands under a press does not know the document.
- **C04.** The Windows application writes the older value into the box being typed in, against the rule ADR 10192 gives its callers.
- **C05 to C08.** A redaction of several shadings is not yet one file from one document; two ways a fine hatch still loses rows; a close that
  names the wrong document.
- **Held.** The order of what waits beside a read, the confined wire and its claims, the classes of a joined hatch and its bounds, the
  commands near a printed region, the shared array.
- **Question.** None. Q2836 is unused.
- **Not covered.** What the review lists as not read.
- Four fix groups; no two share a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
