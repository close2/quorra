# 3197 — A redaction takes what it was asked to take, and a merge keeps each source's own

2026-12-22, `pdf-viewer-lane4`, `round-3197` off land-O with round 3193 on it (6b5a2e2a1). ADRs 9661 to 9668. Review 3201's
T11, T15 to T24, T29 to T31; review 3194's O04 and O05; one item found by round 3192. One crate: `pdf-transform`.

- **What stayed and should have gone.** A segment after `h` starts a new subpath where the closed one began (T20, 9661), and
  the painted paths of the written page are now read a second time by the interpreter. A projecting cap's corner (T18) and
  a tile past the 65th (T21) are met (9662). A redaction whose region cannot be read refuses its page (T16, 9664).
  Associated files go or are named, and a field value held as a stream is looked for (T11, T31; 9665).
- **What went or moved and should have stayed.** `q`, `Q` and `Do` keep the text state (T15), `gs` sets the font (T17), a
  figure of eight is cut and not dropped (T19), a split mask keeps its state (T22; 9662). An object is the page's own only
  through resources that are (9663). A shading painted again elsewhere keeps its entry (T29, 9666). A translucent `B` stays
  one object (T30, 9667).
- **The merge** (9668): each source's fields keep the `/DA` and `/Q` they inherited, a silent `/Intent` counts as `View`, and
  a dropped `/URI` is said (T23); a destination named through a reference is renamed (T24); `same_value` compares to a bound
  (O04), and class descriptions are one per class with the rest counted (O05).
- **Siblings fixed**: the `"` operator's spacing; `sh` and path operators read their last operands; a cell starts from its
  parent stream's state; what a soft mask's group draws is always copied; the image listing's form with no `/Resources`.
- **Left**: a pattern-painted translucent `B` is refused by name; two placements of one shading that both meet the region
  still take the union of what each loses. For another round: `pdf-model`'s `paint_composites` passes over a soft mask, so
  the viewer draws `B` under a mask alone as two objects (§11.7.4.4).
- **Tests**: every new one failed on the old code; O04's ran past its 20 s.
- Ledger: §8.11.4.3, §11.7.4.4, §12.3.2.4, §12.5.6.23, §12.6.4.8, §12.7.3, §14.13.6, §14.13.7 extended, statuses unchanged.
  Audit files: none. Teaching: no stage re-read or stamped.
- **1 500 corpus files with a region put over the middle of page one**, before and after: 70 refused before are written
  (§8.4.2: the spacing was carried past its `Q`; two by their count of codes); `4113254.pdf` is refused now (§8.7.3.1, an
  image in more than one tile); `5589393.pdf`'s text right of the region stands where the producer put it (§8.4.2, a size
  carried past its `Q`). Of the rest that differ, 81 differ between two runs of the old program and the others draw alike.
- **The crate's walks, before and after**: `merge_corpus`, `split_corpus` and `pages_corpus` 0 and 0, no line moved;
  `optimize_corpus` and `writer_corpus` 0, run after only, and neither reaches a changed file. `foreign_corpus` 0 after:
  `checkbox_no_appearance.pdf` leaves its held list (Table 224), since the merged form no longer carries another source's
  `/DA`; `bug1796741.pdf`, drawn the same by the old program and in no list, enters it (§12.7.4.3).

**Gates.** `final.sh` over 15 crates: fmt, clippy, bins, windows, nextest (4 068 of 4 068, 46 skipped), audit-diff
(failed 0, expected 0), doc, fuzz 0; conformance 100 (571 of 572, `records` left out), the teaching stamps alone; the one
stage over a file changed here (`redact.rs`) was on that list before. After it `tests/foreign_corpus.rs` and ADR 9668 changed: fmt, clippy and nextest of
`pdf-transform` (588 of 588) 0, conformance 100 on the stamps again. Then `records` alone: 0.
