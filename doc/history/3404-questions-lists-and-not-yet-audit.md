# 3404 — Questions, lists and "not yet"

2026-12-27, `pdf-viewer-audit3404`, at `28dfdfb11`. A read-only audit; no code changed.

- **Subject.** Rounds 3402 (`d9f7377fb`, ADRs 10554 to 10556) and 3388 (`db148e0e1`, ADRs 10458 and 10459).
- **Result.** [Review 3404](../reviews/3404-questions-lists-and-not-yet-audit.md), `3404-C01` to `C07`: 0 high, 4 medium, 3 low. The
  patch may be gated; C01 and C02 are new with it and should be mended before it lands.
- **C01.** A print that leaves out many marks is answered no without a question in the confined GTK window.
- **C02.** A second Enter before the first answer ends the search in silence.
- **C03.** At `ask`, this side runs a worker's scripts before any yes.
- **C04.** Alerts one after another can hold the window of every tab.
- **C05 to C07.** A shortened question that can lose an address's host, a page not answered yet at level `print`, and a test that
  compares two constants.
- **Held.** Escaping, withdrawal of dialogues, the queue, the joins, the waiting paths.
- **Question.** None.
- **Not covered.** What the review lists as not read.
- Six fix groups; no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
