# 2999 — XFA's captions holding an image or a figure, and lines broken by UAX #14 in every block

2026-12-17, `pdf-viewer-lane7`, branch `round-2999` on `main` `16908a043`. ADRs 8197 and 8198;
ADRs 8199 to 8204 and Q2500 are unused.

- **Captions holding an image or a figure** (pages 54–55, 643–645, 1513, ADR 8197): page 645's
  `value` "encloses a single unit of data content", and an `image`, `arc`, `line` or `rectangle` is
  one. `template::Caption` reads them; the layout places the caption's region as for text and the
  image or figure fills it less the caption's margin (`layout::Node::caption_graphic`), with the
  natural size 0 page 54 allows, since a caption states no `w` or `h`; `pdf-model` draws it as a
  draw's (`Painter::figure`, shared). Declined by name: an inline caption holding either (page 643
  places text before text), and, in a remark of its own, a `value` element the grammar does not
  list. No document in either census holds such a caption, so the old decline matched no template.
  Tests: a left caption's line, a bottom caption's image and an invisible caption's region, each
  rectangle derived by hand, and an inline one declined; a caption's line drawn in its region.
- **The look.** A throwaway example (deleted before the gates) drew page one of a form of four
  bordered draws: a circle in a left caption, a rectangle in a top one, an image fitted in a right
  one and a rising line in a bottom one. Each lies in its region beside the text, as pages 643–644
  place it.
- **Lines broken in every block** (UAX #14 revision 57, `LineBreak.txt` 18.0.0, ADR 8198): the
  table reads every block `Blocks.txt` 18.0.0 names but Basic Latin, Latin-1, Latin Extended-A
  (the match's) and the surrogates: 192 blocks more, Glagolitic among them, 1 963 class ranges.
  Checked against the files at 355 116 code points, 0 disagreements, a planted error named. Tests:
  the first `AL` letter of each new block breaks after a space and holds to the one before; each
  all-`ID` block breaks between two; one test per class the new blocks bring; and the match and
  the table agree wherever both read. Unread now: unlisted code points (U+0378), the Latin
  controls and the hard breaks.
- **Census**, before and after, against round 2996's final census: identical (no document reaches
  either construction).
- Left: issue13597's ✃ (a font gap, lane 3's).
- Ledger: no ISO 32000-2 clause touched, no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz, since `layout::Node`
gained a field; pdf-model's walks; the census), one run on the final source, the stamps equal:
fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9717 of 9717; audit-diff: 0 failed, 0
expected), doc 0, conf 100, fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0, audit_diff 0,
census 0. conf's one failure was this paragraph's placeholder. This paragraph written,
conformance rerun alone: conf 0 (559 of 559).
