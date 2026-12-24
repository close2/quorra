# 3298 — Typing, closing and assistive technology, read as changes

2026-12-24, `pdf-viewer-audit3298`, `round-3298` at `bf060dbd8`. A read-only audit; no code changed.

- **Subject.** Round 3289 (`bf060dbd8`), with ADRs 10050 to 10056.
- **Result.** [Review 3298](../reviews/3298-typing-closing-and-assistive-technology-read-as-changes-audit.md), `3298-C01` to
  `C10`: 0 high, 5 medium, 5 low.
- **C01.** What a script does after the person answers its question is no step of its own to undo.
- **C02.** In a full field of several lines whose file states CR, the first key typed is taken and a line break is lost.
- **C03, C04.** Space turns a check box without its action, and Down stays on a radio button whose twin is on with it.
- **C05.** After Tab, quorra types into the field lying on top of the focused one.
- **C06 to C10.** A second cut said by nothing, an undo that stops inside a typing, a hidden box turned by a key, a focus left behind by
  an arrow, and a sliver of picture that excuses a field's whole text in the print check.
- **The join by hand** in `appearance.rs` does what each of its parents did.
- **Tests.** By reading, those that compile on the old code are red with their fix taken out, but for the gaps the review lists.
- **Question.** None.
- **Not covered.** What the review lists as not read, and the imported templates, which are round 3297's.
- Five fix groups; no two share a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
