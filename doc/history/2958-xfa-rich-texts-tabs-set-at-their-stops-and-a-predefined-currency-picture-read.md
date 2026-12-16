# 2958 — XFA rich text's tabs set at their stops, and a predefined currency picture read

2026-12-16, `pdf-viewer-lane7`, branch `round-2958` on `main` `6f4200463`. ADR 7869; ADRs 7870 to
7876 and Q2459 are unused.

- **Tabs** (pages 61–65, 802, 1205–1208, ADR 7869): `xfa_form::layout::tabs` finds the stop a tab
  reaches — the stated stops, then `tab-interval`'s beyond the last — and `layout::rich::tabbed`
  sets a record that holds a tab stop by stop: `xfa-tab-count` stops from where the text reached,
  the text after it placed left, right, centred or on its radix's left edge (page 1207), the room
  filled with dots or content on the margin's grid (ADR 1722). `Para` reads `tabDefault` and
  `tabStops`, which serve rich text that states none. A rule leader and a page-aligned leader are
  declined by name. Choices (ADR 7869): no stop beyond, no advance; text never set back over what
  precedes it; a tab whose first unit cannot start on its line breaks before it; a tabbed line is
  set from its margin; the radix is the container's locale's decimal symbol.
- **The number picture** (pages 955, 1155–1156, ADR 7869): the census's one unformatted field
  states `num.currency{}`, and its locale's pattern is `$z,zz9.99|($z,zz9.99)`; the reader read a
  predefined body as one clause and refused its `|`. A predefined clause alone in its alternative
  now becomes its pattern's alternatives; `num.integer{}` keeps each alternative's closing
  bracket. Round 2955's fixture failed for another reason, its want of a `localeSet` (page 158):
  it is page 222's Example 5.9 again, `s$zz,zz9.99` under en_US's symbols, reading "$52,981.89".
- **Tests**: `layout::tests::rich`'s Examples 27.26, 27.27 and 27.28, Example 2.17's leader with
  right, centre and `para` stops, a rule leader declined, and the embed fixture;
  `picture::tests::a_predefined_pattern_of_alternatives_is_read_as_alternatives`. Not looked at on
  a rendered page (trap 1): the runs' positions are the tests' values.
- **Census** (`census.sh`, before and after on this branch): the rich-text tab hold (21 documents,
  188 times), the tab-stop hold (16, 168) and the unread format picture (1, 29) are gone, and no
  new line appears; no document's decision changed (generated: 3 in the corpora, 1 linked, before
  and after). The UAX #14 hold stays on 49 documents, 834 times to 856: tabbed records now break
  where text after a stop passes the room.
- **Not done**: plain text's tab (page 61, 12 documents) on the same module; a rule leader; UAX #14
  beyond LB18 (49 documents), not started. Ledger: Annex K's rows `implemented` before and after.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz; pdf-model's walks;
the census), second run on the final source: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0
(9586 of 9586; audit-diff: 0 failed, 0 expected), doc 0, conf 100, fuzz 0, corpus 0, raster_golden
0, drawn_while_read 101, audit_diff 0, census 0; stamps equal. drawn_while_read's one failure,
`bug1771477.pdf`'s first page read in pieces, passed in the first run and in its stage rerun on the
same source (exit 0, 2 of 2): intermittent. conf's one failure: this paragraph's placeholder. The
first run failed clippy (sccache reset a connection, os error 104) and conf (three defaults the
repair census named, marked). This paragraph written, conf rerun on the final source: conf 0.
