# 3419 — No save forgets another

2026-12-27, `pdf-viewer-audit3419`, at `8d5ec8925`. A read-only audit; no code changed.

- **Subject.** Round 3401 (`8d5ec8925`, ADRs 10546 to 10550).
- **Result.** [Review 3419](../reviews/3419-no-save-forgets-another-audit.md), `3419-C01` to `C08`: 0 high, 2 medium, 6 low. C01 and C02
  are new with the patch and should be mended before it is gated.
- **C01.** After a worker's restart GTK's note editor shows the file's old words, and the next key writes them over what was typed.
- **C02.** A dead worker's word that save 1 is on disk is taken for the new worker's save 1.
- **C03 to C08.** U+2028 in Qt, changes behind a print job, U+0000 of a field on another page through C, a mask's name, a test that
  cannot fail, and wrong ADR numbers in comments.
- **Held.** Two saves in flight in the core, the C interface's bounds and version, the cut names, one protocol magic.
- **Question.** None; Q2914 is unused.
- **Not covered.** What the review lists as not read; the C# callers and the other rounds' sides of the joins among it.
- Five fix groups; no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
