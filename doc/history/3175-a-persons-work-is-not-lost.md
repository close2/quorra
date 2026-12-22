# 3175 — A person's work is not lost

2026-12-21, `pdf-viewer-lane6`, branch `round-3175` on `main` (`a7599dc94`). ADRs 9527 to 9530 (9531 to 9534
unused); no question. Review 3170's C02, C10, C01, C09 and C08, in that order, each reproduced before it was fixed.

- **C02 and C10, the unsaved mark** (ADR 9527). The mark compared two positions in the log; it now compares the work a
  save would write with the work the file holds (`pdf_model::view::Work`). C02's sequence as written passed before the
  fix, because a save commits typing and so adds an entry; the same loss was reproduced with notes and with a fill and
  its commit. An import of field values and a reset by an action are both seen now, and so is a script's change made
  after the opening. Three more were found on the way: `this.dirty` left out appended pages, moves and deletions; the
  three windows wrote a background document's mark on the one in front; a cancelled typing marked the document.
- **C01, one number for two objects** (ADR 9528). A test saves every single, pair and triple of the changes a save can
  hold: 11 of 134 sets lost a change before, none after. qpdf reads every set clean (its test is ignored by default;
  run by hand, exit 0).
- **C09, a copied field's `/Kids` behind a reference** (ADR 9529) named the original's widgets, and names its copies.
- **C08, a shared font's program** (ADR 9530) was made for the first field's codes only, and is made for the union.
- **Siblings searched.** Every other start of `next_object_number` (`pdf-signature`'s store update, `pdf-transform`'s
  attachments, update and redaction, `pdf-archive-convert`'s preparation) runs one count per update; none has C01's
  defect.
- **Found, not fixed.** A link or an embedded go-to that replaces the open document
  (`crates/viewer-core/src/viewer/outcomes.rs`, `apply`) drops its unsaved edits with no question.
- **Left.** 3162's V06, V07, U06 and U08 were not started.
- **Ledger.** §7.5.6, §12.7.4.3 and §12.7.8.3.3 gained tests, §7.5.6 a note; no status moved. **Teaching**: 16 stages
  of four walks re-read whole and stamped; the form walk's Stages 3 and 6 now say what the mark is measured against.

**Gates.** `final.sh` on the final source at `main` (`a7599dc94`), over the 32 crates that rest on `pdf-model`: fmt 0, clippy 0,
bins 0, Windows lint 0, rustdoc 0, conformance 0 without `records`, fuzz check 0, and under `--profile gates` corpus 0,
raster_golden 0 and drawn_while_read 0. **nextest 100**: 9 747 of 9 749 passed; audit-diff failed 2, expected 0. One is
`quorra-transform`'s confined `every_verb_writes_what_the_in_process_route_writes`, a known flake fixed on another
branch: three more runs passed, failed, passed. The other is `viewer-gtk`'s
`page_one_s_marks_are_drawn_on_the_graphics_device`, which reached its two-minute limit at a load near 120; run again
three times it passed in 102.5 s, 0.5 s and 0.5 s. A wait for the shared graphics device would explain that, and was not
shown. The two stamps are equal. Then `records` alone, on this paragraph: exit 0.
