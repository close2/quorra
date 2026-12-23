# 3209 — A page put into a document keeps its own geometry, and a certified document's pages are asked about

2026-12-23, `pdf-viewer-lane3`, branch `round-3209` on `592f805c4`. ADRs 9693 to 9697; no owner question (Q2710 unused).
Review 3199's fifteen findings D01 to D15 and review 3242's C03. A draft written without a compiler was applied: three files
conflicted, and it had no compile error. Of its and this round's 31 tests 28 failed on the base's code; the other three are
controls (`a_default_…`, `…_may_be_put_into_another`, `a_note_beside_…`). The owner's audit files are untouched.

- **D01, C03** One function says what a page takes from its ancestors, by the page reader's own test; a page joining a tree has
  its defaults written where that tree would answer otherwise (ADR 9693). Asked by insert, replace, merge, split, `pages`, the
  template save and, for its test of a value, the rebuild, which keeps its own walk (ADR 9778) and records a page's node when it
  arrives there. The linearised push-down asks the same test. `preserve.rs` states all four already.
- **D02, D03** An added template page is saved as it was shown, with its `/UserUnit` and its boxes (ADR 9694).
- **D05** Pages changed in place are asked of the certification as a change is, at every level (ADR 9695). Only a mount does it;
  the file manager's worker is given the question, and a yes to reading a page out is not spent on deleting one.
- **D14** A filed annotation is in a standard namespace (ADR 9696). **D12** `/RF` is read at extraction (ADR 9697).
- **D09** A linearised file's own metadata stays in the clear under `/EncryptMetadata false`.
- **D10** `/T` and `/FT` are resolved where a file is written whole and where a form is cut. The draft's half in
  `pdf-signature`'s `revision.rs` was dropped: that walk is gone, and rounds 3210 and 3231 follow the reference.
- **D04, D07, D08, D13** Registration points stay paired; a projected display system shows its grid; a datum known by name is one
  datum; a grid point off an equal-area map is refused. **D15** An action many links share is read once.
- **D11** A premultiplied sample is divided before `/Decode`. **D06** A qualified XMP value is what its `rdf:value` states; an
  array item that is a structure stays an empty string, which a test pins on purpose.

**Changed from the draft.** D11 rounded the quotient to a whole sample, which moved an 8-bit image by up to a level: the map is
now read between two samples. A root stating `/Rotate 0` no longer has the default written on the page. One fixture was wrong.

**What moved.** Of 947 pinned files under 1 MiB, seven plans each: one insertion and one replacement, into `issue8125.pdf`, whose
root states `/Rotate 180`; split, merge, rotate and linearise none (`issue17069.pdf` is encrypted and differs from run to run on
the base too). The geospatial census over 11 418 files, every tenth of the corpus cache among them, reads the same on both.

**Left.** A page that names another `/Parent` than the node holding it is split and merged by the node it names (ADR 9693, no
witness). `Operation::Assemble`'s words read oddly for a deletion. No teaching stage was stamped: every stage the gate names is
stale on the base.

**Gates.** `final.sh` over 37 packages (the changed crates and every reverse dependency), its stamp equal at start and end: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (13 065 passed; audit failures 0, expected 0), engine 0, rustdoc 0, fuzz 0,
`raster_golden` 0 (974 held, 0 moved), `corpus` 0, `drawn_while_read` 0, `pdf-transform`'s five corpus walks 0, `launch_path` 0
(0 outside; every instruction row within 0.06 % of the base's). Conformance without `records` 100: the teaching stamps alone.
`pdf-vfs`'s `write_corpus` 101, and 101 on the base with the same lines: it asks that an inserted page lose its
`/StructParents`, which ADR 4601 carries. `records` alone: 0.
