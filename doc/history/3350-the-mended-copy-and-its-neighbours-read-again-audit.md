# 3350 — The mended copy and its neighbours, read again

2026-12-26, `pdf-viewer-audit3350`, `round-3350` at `7447200be`. A read-only audit; no code changed.

- **Subject.** Rounds 3349, 3334, 3339, 3342 and 3333, read a second time: ADRs 10226 to 10232, 10238, 10241, 10270 to 10274, 10286 to 10289 and 10326 to 10331.
- **Result.** [Review 3350](../reviews/3350-the-mended-copy-and-its-neighbours-read-again-audit.md), `3350-C01` to `C05`: 1 high, 3 medium, 1 low.
- **C01.** In the whole copy of a file cut short, the person's annotation takes the number of the first object lost. Where the page's `/Annots` names
  that number, the save writes the array over the annotation, and the unsaved mark comes off. The train waits for this one.
- **C02.** A file with usage rights in an indirect `/Perms` and a rebuilt table is refused its copy, since round 3349.
- **C03.** An update says a page read in part was written, and wrote only its `/Annots`.
- **C04.** On a page made from the document's own template, a note, text box, markup or attached file is dropped and nothing says so.
- **C05.** The archive verb numbers its new objects the same way, so a reference to a lost object can name one of them.
- **Held.** The list of passwords; the dates, in a table; the readings, with one order that changes an answer no person can see.
- **Question.** None; Q2849 is unused.
- **Not covered.** What the review lists as not read.
- Two fix groups; they share no source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
