# Review 3329 — A document's edits and its window, read as changes

2026-12-25. A read-only audit of what rounds 3289, 3297, 3305, 3315 and 3316 do together to a document a person has open: `1147239d5`,
`885557f75`, `dd1b46149`, `4c5e5127f` and `c3b177840`, read at `1c6e028a2`. It was worked in the worktree
`pdf-viewer-audit3329`. Nothing was built or run: the findings rest on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3329-a-documents-edits-and-its-window-read-as-changes-audit/findings.json). **0 high, 6 medium, 1 low.**

| id | severity | what | group |
|---|---|---|---|
| 3329-C01 | medium | Tab finds no field on a page an import added | G1 |
| 3329-C02 | medium | The actions of a brought page's fields, and moves to the page, are not performed | G1 |
| 3329-C03 | medium | An undo that takes the shown page away tells no window | G1 |
| 3329-C04 | medium | A submission leaves out the annotations of an added page | G2 |
| 3329-C05 | medium | What a brought page makes a save write is not bounded | G3 |
| 3329-C06 | medium | A script goes on seeing the fields of a page an undo took away | G4 |
| 3329-C07 | low | Usage rights that do not grant new pages survive a save that adds them | G5 |

## The two that matter most

**3329-C05.** A string named by reference is written out where it stands, and only the place is charged. In memory the bytes are shared,
in the saved file they are not. A small second file can so make a save of gigabytes, and the save ends in a failed allocation with the
person's work in it.

**3329-C03.** The page a person reads can now go away under them. The picture follows and the caption does not, and the actions of
the page left and the page arrived at are not performed. Before round 3297 an undo could not change the pages of a document.

## One cause under four

C01 to C04 are one thing. `Open::page` answers every page the reader counts, and `Pages::new(&document)` answers those of the tree.
What draws, fills and saves asks the first; the tab walk, the page's events, the moves by a page's object and the submission
still ask the second, and an added page is to them no page at all, in silence. A fix that gives these callers one way to ask for a
page mends the pages of a document's own templates too, which have had the same gap for longer.

## What was attacked and held

- **The joins.** `write.rs` has the supplement of 3297 and the appended save of 3316 in one section: the metadata, a fresh copy, the
  cross-reference stream and table, the file identifier and what is carried forward read the right document. The new events and edits
  have one number and one form in the core, the C interface, its header, the C# constants and the confined window's wire.
- **A save that does not copy.** A confined worker cannot name a shorter prefix than the file: length, digest and the file's standing
  are all asked. Documents held in memory stand as opened. Saves nobody asked for are refused. A password given later replaces the
  document, the file as opened and the file as it stands together.
- **A page brought.** Undone, redone, imported twice and undone, the numbers given to objects do not collide and a late answer goes
  to the right step. The inherited defaults of the other form, the place in the tree and a note on the page are saved. A focus, a
  selection or a search left on a removed page does no harm.
- **A picture kept.** Every change of ink, layer, view or colour found gives the pixels a new serial, and none writes in place without
  one. GTK, Qt and the C interface each keep by the serial. A named colour space is kept for one interpretation, by dictionary, name
  and reading.
- **Undo and redo.** One turn of a box is one step in the four windows, is kept in the kept edits and is held with the other commands.
  Where the viewer holds the log, the event that says nothing was passed is not taken for the window's own.

## Doubts not filed

- A template refused in the middle leaves its mark in the form's owed appearances and in the names of its subsets.
- The thumbnails' query, the presentation's steps and the script's list of page states do not know an added page. Its transition and
  steps are left out of the copy, so little is lost.
- After a mere touch of the file's time a save copies again. ADR 10158 says so.
- Each undo walks the page tree again for the scripts, and two imports undone and redone in turn build the supplement each time. A cost
  only, not measured.
- Comments in `viewer-ffi/src/session/editing.rs`, `abi/edits.rs`, `quorra.h` and `viewer-core/src/command.rs` name the copied save
  alone.
- In GTK the place of a click on a box can outlive a click that turns nothing. Only a script's pointer coordinates would show it.
- A second file's form brought into a document that also has an XFA form was not followed.

## What was read, and what was not

Read whole: `document/supplement.rs`, `write.rs`, `view/writing.rs`, `view/pages/supplied.rs`, `view/added_pages.rs`,
`view/beside_the_log.rs`, `page_pixels.rs`, `open/edits.rs`, `open/pages.rs`, `open/deferred.rs`; the ADRs of the five rounds and
their history records.

In part: `view/pages.rs` 1–1100, `viewer/editing.rs` around the focus and the log, `viewer/navigation.rs`, `viewer/scripts.rs`,
`viewer-host`'s `saving.rs` 1–700, `kept_edits.rs` 1–1240 and `open_file.rs` 170–300, `submission.rs` 1700–1885,
`view/scripts/events.rs`, the realm's request in `pdf-script`, `content/named_spaces.rs` 1–190.

As changes only: the other files of `pdf-syntax`, `pdf-model`, `viewer-core`, `viewer-host`, the GTK, Qt, C and plain windows, and
the confined wire.

Not read: the rest of those files, most tests, the fuzz targets, the ledger's rows. Scrolling and typing beside the reading, hatch
tilings, the confined window's picture at a zoom, and text extraction are other rounds' and were left.

## Fix groups

No two share a source file.

1. **G1, the added page in the viewer** (C01, C02, C03): `viewer/editing.rs`, `viewer/navigation.rs`, `viewer/scripts.rs`,
   `interact.rs`, `open/deferred.rs`, `open/edits.rs` of `viewer-core`, and `view/script_sites.rs`. Round 3324 works on scrolling and
   typing in the same crate.
2. **G3, the bounds of a supply** (C05): `view/pages/supplied.rs`, `forms_data.rs`.
3. **G4, the realm** (C06): `view/scripts/events.rs`, `pdf-script`'s `engine/mod.rs` and `request.rs`, and the worker's wire.
4. **G2, the submission** (C04): `submission.rs`.
5. **G5, the usage rights** (C07): `view/writing.rs`.
