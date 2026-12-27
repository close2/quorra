# 3400 — What a window believes

2026-12-27, `pdf-viewer-audit3400`, at `f760cc9b0`. A read-only audit; no code changed.

- **Subject.** Round 3379 (`f3579fce3`, ADRs 10442 to 10448) and `f760cc9b0`.
- **Result.** [Review 3400](../reviews/3400-what-a-window-believes-audit.md), `3400-C01` to `C08`: 0 high, 4 medium, 4 low. The
  patch may be gated as it stands; no finding is a regression.
- **C01.** Field-name links and a frame's pages are read past the bound on a message's lists.
- **C02.** A script's dialogue and the password prompt stand outside the one queue of questions.
- **C03.** An `Open` with a fragment may be answered by 1024 documents, each with a claim of its own.
- **C04.** The *ask* question shows the worker's words unescaped and at any length.
- **C05 to C08.** Claims that outlive a document, a loss the title leaves out, a source reading that skips the files it is for, and a
  search result that makes the window send.
- **Held.** Honest later answers, batches, restarts, bounds on counts, titles, and the signature title.
- **Question.** None.
- **Not covered.** What the review lists as not read; the C interface, the Windows host and the display list's readers among it.
- Five fix groups; no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
