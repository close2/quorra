# 3440 — What a redaction covered is nowhere else, read by somebody else

2026-12-27, `pdf-viewer-audit3440`, `round-3440` at `73fa4580c`. A read-only audit; no code changed.

- **Subject.** Round 3431 (`73fa4580c`), which mends review 3428, with ADRs 10678 to 10683.
- **Result.** [Review 3440](../reviews/3440-what-a-redaction-covered-audit.md), `3440-C01` to `C14`: 2 high, 4 medium, 8 low. C02 should
  be mended before the patch lands, and C01 with it.
- **C01.** The removed words are looked for only as the whole marked stretch: with `SECRET.` marked, a bookmark `SECRET` gives no line.
  Older than the patch, and two of its new rules rest on it.
- **C02.** The new rule for tables takes one bar code printed twice, one above the other, for a table, and the line on it is gone.
- **C03.** Attached mail, RTF and HTML count as searched though they spell their words otherwise.
- **C04 to C06.** Work nothing bounds: the search, the grid a cut picture is written on, and a picture decoded at each `Do`.
- **C07 to C13.** Smoothing, names, a glyph's stand-in, separations, one line a page, point data of forms, bytes past a picture's end.
- **C14.** Five rules no test would miss.
- **Held.** The cut of large samples: no uncovered sample changes its value, and there are no seams. Stand-ins in tiling cells are refused.
- **Question.** None; Q2933 is unused.
- **Not covered.** What the review lists as not read, the meshes and paths first.
- Four fix groups; three share a test file, so one round takes them.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
