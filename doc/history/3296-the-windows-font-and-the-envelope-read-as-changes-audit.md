# 3296 — The window's font and the envelope, read as changes

2026-12-24, `pdf-viewer-audit3296`, `round-3296` at `4653d1e2d`. A read-only audit; no code changed.

- **Subject.** Round 3282, ADRs 10018 to 10023: U+FFFD for a character the file does not state, the window's font first under every
  profile, the envelope around a file nobody can open, and the unreadable TrueType glyph that is said.
- **Result.** [Review 3296](../reviews/3296-the-windows-font-and-the-envelope-read-as-changes-audit.md), `3296-C01` to `C11`: 0 high,
  6 medium, 5 low.
- **The first to fix.** U+FFFD is also written over a character the file does state, where the font's `/ToUnicode` holds a
  placeholder and its program knows better, and where the map is based on another map.
- **The window's font.** `--font` is promised as the way to one result on every machine and is refused for a font without a
  descriptor. A face with outlines this program cannot write is reported as barred by its licence. No gate judges the path over a
  real file.
- **The envelope** keeps to its ratified boundary. A long name should not cost it, and one sentence says less than is known.
- **Question.** None.
- **Not covered.** Vertical metrics and symbolic composite fonts through the writer, and the parts of large files the review names.
- Four fix groups, and no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
