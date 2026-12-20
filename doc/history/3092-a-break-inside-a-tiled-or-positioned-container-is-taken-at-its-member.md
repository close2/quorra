# 3092 — A break inside a tiled or positioned container is taken at its member

2026-12-20, `pdf-viewer-lane7`, branch `round-3092` stacked on `round-3087` (`67fd02e5d`, on `main` `c7ae6b6e1`).
ADRs 8934, 8935; ADRs 8936 to 8941 and Q2592 are unused.

- **Breaks** (ADR 8934, lifting the decline): XFA 3.3 page 269 acts on a `breakBefore` as the layout processor
  "is about to lay down that subform", with no limit to `tb` flows. The text fixes a tiled member: it is laid
  down in the next content area, where its flow begins again at the top, so `Layout::flow` begins a new line at
  a tiled member that breaks before itself and after one that breaks after (only while a flowing root's galley
  is laid, page 290), and the cut is the member's top or the bottom of the line it ends. A positioned member's
  place is a choice: the cut at its top or bottom, as a tiled one's. A cut another member of a tiled or
  positioned container spans, and a break inside a table's row (page 291), are declined by name; a `tb`
  container is cut at any height, as before. Events from such containers are sorted by height, stably.
- **Script objects** (ADR 8935, closing ADR 8894's gap): `scripted` reads `resolveNode` given a literal as the
  path it names (page 107; `#variables[0]` transparent, pages 95 and 375) — called on another node, one name is
  qualified — and a name bound to a path (`var u = Utils`, page 1065) as that object. A non-literal argument
  is decided only by running and is followed nowhere. `doc/todo/78` section 5 and the module say so.
- **Census** (both corpora, `Scripts::Withheld`; before: `round-3087`'s final census, the same source): corpus 4
  of 7 generated, unchanged; linked 26 → 27 of 53. `xfa_bug1718670_1` now generated (1922 commands; breaks in
  an `lr-tb` page subform); page one rendered and looked at whole: the form's first page as its producer drew
  it, one line in a stand-in serif and the address field's text wrapping narrow, neither this change's.
  `xfa_bug1718521_3`'s six breaks are taken; it stays held by a presence script. The break rows (2 documents,
  8 sayings) are gone; the scripted row holds 17 documents, said 452 times (was 449): `xfa_bug1717668_3`'s
  `Question_YNRadio` scripts bind `objectToUpdate.resolveNode("fieldScript")` and call its `setGuidance`.
- **Tests**: `paginated` gains six (tiled before and after, positioned taken, a spanned cut and a row declined,
  a positioned root begins no line, a `tb` neighbour's reach holds nothing back); `scripted::tests` two
  (literal `resolveNode` read as its path, bindings); `switch::tests` two (held through a binding, a literal
  `resolveNode` and a `#variables` path; shown for a function that sets none, a non-literal argument and a
  binding to no object).
- Ledger: no row cites the files; Annex K's rows `implemented` before and after. Owner audit files: none
  edited. Stamps: none named.

**Gates.** `final.sh` (the same `-p` set as 3087; fuzz; pdf-model's walks; the census), one run, both stamps equal:
fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (10069 of 10069; audit-diff 0 failed, 0 expected), doc 0, conf 0
(562 of 562, `records` left out), fuzz 0, corpus 0, raster_golden 0, audit_diff 0, census 0 (27 linked, 4 corpus).
**drawn_while_read 101**: `every_tracked_first_page_read_in_pieces` names `bug1771477.pdf` (no XFA, no form), one
figure, `resident.rasters`, 4029976 read divided against 4182320 whole; the other test passes. It repeats (3 of 3)
under `tools/bounded.sh` with this whole diff, and passes with 3087's source, with either crate's half alone, and
with the whole diff unbounded. The cause is older than the round: two threads that missed `pdf_syntax::Document`'s
object cache together each stored their own `Arc<Stream>` for the image's number, so the page's two `Do`s found two
streams and the account charged the raster twice (41 of 300 whole readings of the page, 0 of 300 after). The fix is
`Document::keep` (ADR 8936), where the first copy stored answers every later load. After it: drawn_while_read under
`tools/bounded.sh` 0, 0, 0 (both tests); `pdf-syntax` + `pdf-model` fmt 0, clippy 0, `pdf-syntax` doc 0, nextest 0
(4338 of 4338); conformance 0 (562 of 562) after the two teaching stages it named were re-read and stamped. `final.sh`'s `-p` set now needs `pdf-syntax` and its dependents.
