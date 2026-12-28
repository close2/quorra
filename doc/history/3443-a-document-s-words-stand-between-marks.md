# 3443 — A document's words stand between marks, and a card is told to who cannot see it

2026-12-27, a reading-and-fixing round over `eab0984ed`: a draft, gated by a build round. Mends review 3442 (C01 to C11). ADRs 10555, 10654,
10656 and 10658 were corrected in place; 10704, 10705 and 10706 are new. Q2935 was not used.

- **One place writes a document's words into a sentence (C01, C05, ADR 10704).** `pdf_model::quoting`: between marks, on one line, cut in the
  middle, two values shown where they differ. A print's question says its values before the field's name.
- **What was cut from a list is said, and is never a value (C02); the list stands under the line that announces it (C03); Page Down passes over
  no line (C04)** (ADR 10656).
- **`quorra` tells its password, question and print cards to assistive technology (C11, ADR 10705)**: the card in place of the page, the focus
  where the keys go, the page again when the card is gone.
- **`quorra-confined` counts its password card among the questions in a row (C06, ADR 10706).**
- **A key held down is one act in the confined GTK window (C07, ADR 10654).**
- **A press that is not taken is heard and puts off none after it (C08); in Qt a list belongs to the dialogue that opened it (C09)** (ADR 10658).
- **`quorra-qt`'s questions have a name and a description (C10, ADR 10555).**

**Sentences that carry a document's words and do not use the one place yet**, each escaped already unless it says otherwise:

- `viewer-core`: the notes of signatures and their validation, of attachments and of schemas (`notes.rs`), of an edit refused
  (`viewer/editing.rs`), of media (`viewer/media.rs`), of what was not drawn (`report.rs`), of scripts and of fragments.
- `viewer-host`: the answers of a server with the address asked (`submit.rs`, `revocation_fetch.rs`, `trusted_list_fetch.rs`), titles and tab names
  (`documents.rs`, one line each), the rows of the side panel, posters and clips, the kept edits (`kept_edits.rs`, round 3416's file).
- `viewer-ffi`: a launched file that could not be handed over (`window/opening.rs`, round 3416's crate).
- `viewer-gtk`: a field whose options changed (`confined/filling.rs`, round 3416's file); the titles of media windows.
- A script's own text in the dialogue titled with its document, by ADR 10555.

**Left.** `quorra-confined` publishes no accessibility tree at all, of a page or of a card. `quorra`'s archive card, levels and notices are not
told. `pdf_sandbox::untrusted::escaped` lets U+2028 and U+2029 through, at which a toolkit breaks a line; `quoting` escapes them itself.

**Gates.** Compiled and tested in the slot rounds share, each run filtered to what changed. The tests of C01 to C04 and C06 to C11 pass, and each
was seen to fail with its mend taken out; the ABI's C program passes with its changed sentences. `viewer-gtk`'s `in_a_tab` was one line too long
for clippy at the base already. Left to the build round: the whole suites of the crates changed, the conformance tests, `tools/drive-windows.sh`
and the teaching stamps. No drawing of a page changed, so no raster comparison is owed.
On the tree that joins the waiting trains (round 3456): clippy over the workspace with warnings as errors exit 0, the Windows
lint exit 0, the fuzz targets exit 0; the tests of eighteen crates, 13 956 run, three red ones mended there and green, and the 226 of GTK that want a
display green under one. No walk ran there.
