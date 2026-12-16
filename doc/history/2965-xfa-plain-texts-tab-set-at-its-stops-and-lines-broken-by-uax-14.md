# 2965 — XFA plain text's tab set at its stops, and lines broken by UAX #14

2026-12-16, `pdf-viewer-lane7`, branch `round-2965` on `main` `d466ba892`. ADRs 7925 and 7926;
ADRs 7927 to 7932 and Q2466 are unused.

- **The plain-text tab** (page 61, ADR 7926): "a tab character (U+0009) is interpreted as a command
  to align with the next tab stop", its group running "until end of record or another tab
  character" — chapter 27's tab with an `xfa-tab-count` of one in a record of one font. So
  `layout::rich::plain_tabbed` cuts a plain record at its tabs and lays it out with `rich::tabbed`,
  and ADR 7869's choices hold for it. It differs in three ways: the stops are the `para`'s alone,
  each tab advances one stop, and the runs are in the object's font. A line of a tabbed record is
  set from its margin; records without a tab are broken and aligned as before.
- **The rule leader** (page 63) stays declined, now for plain text too: a rule is a stroked line in
  a style and a thickness, which needs a primitive in the public `Node` and a host that strokes it.
  No census document states one, and none states a page-aligned leader.
- **UAX #14 beyond LB18** (page 56, ADR 7925): a probe of the 49 held documents' records found every
  character in Basic Latin, Latin-1, Latin Extended-A and U+2010–2027 (with U+25CF). `text::class`
  holds those characters' `LineBreak.txt` 18.0.0 classes (all 357 checked against the file), `AI`
  resolved to `AL` (LB1) and the soft hyphen left unread. `Classified::allowed` takes LB7 to LB31
  in the annex's order, its look-backs indexed once per text. The decline message changed to
  "breaks a line by UAX #14 … whose line-breaking class this layout does not read".
- **Tests**: Examples 2.16 and 2.17 as plain text, default stops past a `textIndent`, a plain rule
  leader declined; the annex's own examples (LB15c, LB22, LB25, LB28 to LB30, sections 5.1 and
  5.3) and the opening, closing, quotation and dash rules; the decline test now uses Greek. Not
  looked at on a rendered page (trap 1): the runs' positions are the tests' values.
- **Census** (`census.sh`, before and after on this branch): the plain-tab hold (12 documents, 60
  times) and the UAX #14 hold (49 documents, 856 times) are gone, and no new line appears. Five
  `unset U+0009` lines are gone too, because a tab is no longer drawn as a glyph. No document's
  decision changed (generated: 3 in the corpora, 1 linked, before and after).
- **Not done**: a rule leader; scripts beyond Latin Extended-A, the soft hyphen and combining
  marks for UAX #14. Ledger: Annex K's rows unchanged (no ISO 32000-2 clause touched).

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz; pdf-model's walks;
the census), one run on the final source: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9603
of 9603; audit-diff: 0 failed, 0 expected), doc 0, conf 100, fuzz 0, corpus 0, raster_golden 0,
drawn_while_read 0, audit_diff 0, census 0 (equal to the after-census); stamps equal. conf's one
failure was this paragraph's placeholder; written, conf rerun on the final source: conf 0.
