# 3223 — Each requirement traced from the clause to the code

2026-12-22, `pdf-viewer-audit3223`, `round-3223` at `4270a794a`. Read-only. No ADR and no owner question (Q2724 unused).

- **Subject.** What review 3202 left untraced, and the rows of clauses 7, 8, 9, 11 and 12 that had not changed since
  December, with most of 13 and 14: each clause's `shall`s and table keys followed to the line that does them.
- **Result.** `doc/reviews/3223-requirements-traced-from-the-clause-to-the-code-audit.md` and its `findings.json`: 28
  findings, one high, nine medium, eighteen low, in seventeen fix groups.
- **The high one.** A shading's `/Coords` with an element that is not a number is indexed past its end, and the release
  build aborts (T01).
- **The medium ones.** A signature whose field inherits `/FT` is not listed (T15). Validation data added as the standard's
  own example writes it makes a certification unrankable (T10). An ordinary FDF's parent fields are called missing (T04).
  A button with `/V` and no `/AS` is on and drawn as nothing (T03). Pages past an understated `/Count` are lost in silence
  (T16). A vertical CMap whose dictionary omits `/WMode` is refused (T17). A table's caption is inline (T11). Files of a
  structure element cannot be reached (T12). Four markup subtypes open no window (T02).
- **The classes.** Two readers of one entry that disagree, a legal reference not followed, and an array read after an
  element was dropped from it make up more than half.
- **Read.** Nineteen sweeps by clause; each finding was read again here in the code and the clause, and held against
  the open findings, which removed three that were filed already. The review lists the files not read. No test was run and
  no corpus was searched.
- **Tried and dropped.** `/RI` in an uncoloured cell, `/ListNumbering` without inheritance, a popup's own entries, an import
  declined by its file's name, and others the review names.

**Gates.** The round changes no code and its brief allows no build, so nothing could be gated and no finding was shown
by a run. No gate ran (0 of 0).
