# 3297 — The form a page of another file brings

2026-12-25, `pdf-viewer-lane7`, `round-3297` at `bf060dbd8`. Entry 3202-L01, and what `form::fields` lists of a hidden widget.

- **3202-L01, mended** (ADR 10082). A template an FDF file names in another file is added with its form. Its widgets draw with the `/DR` and
  `/DA` they had there; its fields are typed into, calculated, reset, submitted and reached by scripts as any other; `/Rename` is followed both
  ways; a save writes page, widgets and fields as objects of this document, and the saved file opens to the same form; an undo takes the whole page
  back. ADR 1239 §3 had left the widgets behind and ADR 6157 said so.
- **How.** The brought objects are an update held and not yet written, and the document that stands with them is another immutable `Document` over
  the same bytes. Four constructions were weighed in the ADR.
- **What does not come**, each said to the person or in the ADR: links to other places of that file, its structure tree, a signature's value, its
  document-level scripts, and its optional content configuration. A script's text is not rewritten, so a script that names a renamed field does not
  find it.
- **Found on the way and mended.** A note put on an added page was lost, because the page was looked for in the file's page tree alone. A page added
  is now always a step of its own in the undo. After an act such as a button's reset, what the next act did fell into the same undo step; each
  is its own now.
- **A hidden widget** (ADR 10083). `form::fields` left out what a layer hides and kept what a hide action or the `Hidden` flag hides. It asks both now. In
  `160F-2019.pdf` seven widgets state `/F 6`, so `viewer-qt`'s test counts 59 controls where it counted 66.
- **The census of defaults** was red on one line of the base, in `appearance.rs`; it was read and marked with this round's own four.
- **The tests.** The one for the hidden widget failed on the old code. Those of `supplied_form.rs` do not compile there, since they name what this
  round adds, and that of `viewer-core` was not run there: that they would have failed was read, not seen.
- **The teaching walks.** Stage 5 of the form walk was stale by this round's files alone; it was read, found true and stamped. Stages 1 and 6 were
  read and corrected where this round made them incomplete, and are not stamped: files other rounds changed made them stale too. Not stamped, in
  all: the form walk's 1 to 4, 6 and whole, the page's 1, 2, 3, 7 and whole, the text's 1, 2, 3, 5 and whole, the signature's, the glyph's 1, 3, 4
  and whole, and all of PDF/A.

**Gates.** `final.sh` once over `pdf-syntax`, `pdf-model`, `pdf-signature`, `pdf-transform`, `viewer-core` and everything that depends on them: fmt,
clippy, bins, Windows lint, engine, doc, fuzz check, gates and release builds, `raster_golden`, `drawn_while_read`, `corpus`, `writer_corpus` and the
counted rows of `turn_path` and `launch_path` (no clock) exit 0. nextest exited 100, 13 755 of 13 756: the count above, mended, then `viewer-qt` 131 of
131. Conformance without `records` exited 100, 597 of 598, on the teaching stamps alone. `save_round_trip` exited 101: this machine has no
poppler-glib. With the unpacked package it is 101 on `issue9418.pdf`, as on the base, and every count is the base's; the first such run had 78 fillable
fields for 80, because two documents' only text field is hidden, and the test shows every widget first since. After `final.sh` only those two test files,
ADR 10083 and this record changed; clippy of both crates and conformance were run again on them, with the same results. `records` was run
alone after this paragraph: exit 0.
