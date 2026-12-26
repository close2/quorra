# 3348 — Passwords, rebuilt saves and one reading, read as changes

2026-12-26, `pdf-viewer-audit3348`, `round-3348` at `05e27d686`. A read-only audit; no code changed.

- **Subject.** Rounds 3334, 3339 and 3342, and round 3333 in its final form: ADRs 10226 to 10232, 10238, 10241, 10270 to 10274 and 10286 to 10289.
- **Result.** [Review 3348](../reviews/3348-passwords-rebuilt-saves-and-one-reading-read-as-changes-audit.md), `3348-C01` to `C03`: 1 high, 0 medium, 2 low.
- **C01.** Where a rebuilt file's catalog leads to no page, the offered whole copy holds none of the pages shown and none of the edits on them, and
  the unsaved mark comes off. The train waits for this one.
- **C02.** An undo takes the focus off an annotation the person added.
- **C03.** A save that ends in the offer of a copy fires `preSave` without its `postSave`.
- **Held.** The list of passwords, the reading order of object streams, the dates, an added page for every caller, and the report made beside
  the document when it is closed, edited or replaced.
- **Question.** None; Q2847 is unused.
- **Not covered.** What the review lists as not read.
- Three fix groups; they share no source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
