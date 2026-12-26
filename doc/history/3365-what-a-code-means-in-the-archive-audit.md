# 3365 — What a code means in the archive, read as a change

2026-12-26, `pdf-viewer-audit3365`, at `eec0f36d7`. A read-only audit; no code changed.

- **Subject.** Round 3345, ADRs 10302 to 10305, and where it meets rounds 3351 and 3358 in the converter.
- **Result.** [Review 3365](../reviews/3365-what-a-code-means-in-the-archive-audit.md), `3365-C01` to `C04`: 0 high, 2 medium, 2 low.
- **C01.** Where the new map cannot keep every part, an encoding taken from a font still takes its characters with it, and nothing says so.
- **C02.** A TrueType font written as Type1 is named by its program's glyph names, which replace the text it stated. Older than the commit.
- **C03.** A font is declined for redrawing where a count reaches a code the file says nothing of. This is new with the commit.
- **C04.** Names this reader assumed are written as the file's beside an embedded face. Older than the commit.
- **Held.** The order of the sources, the loss in each profile, the bounds, the sorted names and the joins.
- **Beside it.** Round 3364 has C01's first case in its brief; its second case is new.
- **Question.** None; Q2864 is unused.
- **Not covered.** What the review lists as not read.
- Three fix groups; they share no source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
