# Review 3359 — A mark and the document it belongs to, read as a change

2026-12-26. A read-only audit of one commit: `47bdb9d36` (round 3355, ADRs 10348 and 10349), which mends review 3354's C01 to C07. It was
worked in the worktree `pdf-viewer-audit3359`. Nothing was built or run: every finding rests on the code read, and each names the test
a fix round writes first. A test named here has not been seen red.

Findings: [findings.json](3359-marks-and-the-document-they-belong-to-audit/findings.json). **0 high, 2 medium, 7 low.**

| id | severity | what | older than the commit | group |
|---|---|---|---|---|
| 3359-C01 | medium | A change of tab that waited is carried out after another act moved the window's front: one tab is selected and another document shown, and it stays so | yes | G1 |
| 3359-C02 | medium | A file that opened in a tab left behind is taken in as the front tab's: its panels, its layout, its cleared levels | yes | G1 |
| 3359-C03 | low | Print, convert, save, undo, attach and a document's level are still carried out on another file in the same tab; six more commands too | yes; the mend of 3354-C03 left it | G1 |
| 3359-C04 | low | A drag ends when a document opens behind, which it need not, and goes on into the next tab's selection, which it should not | in part | G1 |
| 3359-C05 | low | A print that waited before a change of tab opens its dialogue and prints nothing | yes | G1 |
| 3359-C06 | low | The confined window's archive chooser converts whatever file is in the tab by then | yes | G2 |
| 3359-C07 | low | The confined window plays its gestures on a new file before it counts it as new | the check is new | G2 |
| 3359-C08 | low | The confined window's note editor stays up over another file | yes | G2 |
| 3359-C09 | low | quorra leaves its two cards, its file line and its typing up over an embedded file | yes, but for the cards the commit was to mend | G1 |

## Whether the train may carry it

By reading, yes. No finding is high, and the commit makes none of the two mediums worse. The seven findings of 3354 are mended for the sequences
they were filed with, but for C03, of which only the copy is.
The commit's own promise is wider than its code: "whatever acts later than it was opened" holds where the window and the viewer agree on
the front, and C01 and C02 are two ways for them to disagree.

## What acts later than it was opened

The round's list was read before this one was made, so the two are not independent. This one was made from the code: every dialogue,
popup and menu constructor in the GTK and Qt windows, every use of `OpenedOver`, `Asker`, `Sitting` and `standing`, and quorra's cards. "File" means one file's stay in a tab.

| what | GTK, Qt, C interface | quorra | confined GTK window |
|---|---|---|---|
| free text editor | file, asked at OK | typed in place, parked with its tab; C09 | file, asked at OK; C07 |
| note editor | file, asked at every letter | typed in place, parked with its tab; C09 | file, asked at every letter; stays up, C08 |
| file to attach | file, asked at the choice | a line, put down with its tab; C09 | file, asked at the choice |
| list of files to remove | file, asked at the choice | the same line | file, asked at the choice; C07 |
| target to convert to | file, asked at the choice | a card, put down with its tab; C09 | nothing, C06 |
| levels menu | built at each opening, file asked at the choice; the C interface carries no number | a card, put down with its tab; C09 | has none |
| command menus, find bar, preferences, open chooser | the window's, about whatever is in front | the same | the same |
| form controls and a field's file chooser | file, asked at each change | typed in place | placed afresh for another file |
| panel rows | the file they were built for; C02 | asked once the front has settled; C02 | built from the last answer |
| password, restriction, script, link, fetch, close and fresh-copy questions | the tab and which of its files, asked at the answer | the same | the same |
| language question | the save's own file | the save's own file | file, asked at the answer |
| `e`'s mode, an armed rectangle, a carried file | the tab's state, renewed for another file in front; C02 for one behind | the same | file, asked at each event; C07 |
| a drag | ends with its tab; C04 | the same | one document in a window, so no change of tab |
| print | the window's inputs are held; C05 | a preview of the front | held |

The round's list lacks the confined window's archive chooser and its `Opened` read last, and it counts quorra's two cards as mended, which holds for a change of tab only. Its "Left" entry, that the C interface's
`choose_restriction` has no number to hand back, is right and is not filed again.

## Sequences walked

| sequence | result |
|---|---|
| Free text editor up, its document saved, or its page turned by a clock, then OK | the text goes to the annotation; it names an object and not a page |
| Editor up, another file opens in the tab, then OK | refused and said |
| Text typed, another tab chosen, OK | lost and said; back on the first tab before OK it is set |
| Editor up, its tab moved to another place | not possible: no strip here lets a tab be moved |
| Note typed into, another tab chosen | the editor closes; each letter was already sent |
| Annotation dragged, a document opens behind | the drag is lost, C04 |
| Annotation dragged, tab changed by the keyboard | held where it was; the rest of the drag is C04 |
| Outline item, file dropped, tab clicked, all behind one read | C01 |
| Outline item to an embedded file, tab clicked | C02 |
| Outline item to an embedded file, then print, save or attach | C03 |
| Two commands that each put a read out, then a save and a change of tab | order and document kept |
| Save, close the tab or the window, behind a read | both come |

## What was attacked and held

- **A command waiting for itself.** `Order` counts what a drain still holds after each command is taken, so the last one is carried out with the count at nought.
- **Two drains.** The inner one finds its own list empty and counts only its own; the outer count is back when it returns.
  Nothing is counted twice, and no drain was found that leaves early with commands in hand.
- **A close or a save that never comes.** `documents_with_an_edit` reads only what waits behind a read, but no close is asked from inside a drain. A
  search's step and the catalog wait for the drain's end and are asked again there.
- **What waits a second time** goes back in order, with what it was first given for.
- **A gesture passed over.** The mark is cleared by the next press or release, so it cannot swallow a later drag.
- **Edits behind a turn only.** They pass it, so a rectangle drawn then is placed at once and gets its editor.
- **quorra's half-drawn rectangle** is armed again when its tab is parked, and its cards are not put down by a document opened behind.
- **The confined window's numbers.** Each tab is a window of its own with its own count, so two tabs' numbers never meet. A worker started again for the
  same file keeps the number. No path was found that writes into the wrong document. The new test, which had not run, reads as right; it does not reach C07.

## The round's doubts, answered

- **A drag while a document opens behind.** The reader sees their annotation jump back for a file they are not looking at. The smaller rule is C04's: a drag
  ends when its tab is left, and the moment's exchange of fronts is not that.
- **A press while something waits.** The window stands still for the read that is out and then for each further read that what waits puts out, one after the
  other, with no bound and no Escape. ADR 10192 accepted that for a form's control. The commit adds `Delete`, a measured point, the opening of the
  levels menu, the archive chooser and the list of files to remove. A read is one page's; on pages that take long it is felt. Not filed: it is a cost stated in an ADR.
- **Dropping the rest of a gesture**, shown only in `viewer-host`: the three windows take every command through the same function.

## Fix groups

1. **G1, one front and one file** (C01 to C05, C09): `viewer-host`'s `in_order.rs`, `native_window.rs`, `native_window/requests.rs`, `documents.rs`, `kept_edits.rs`,
   `presentation_pump.rs` and `annotating.rs`; the `react` and `tabs` entries of GTK and Qt; the C interface's `window.rs`; quorra's `app.rs`, `dispatch.rs`, `sidebar.rs` and `window.rs`. C01 first:
   it decides which act owns the front, and C05 follows from it.
2. **G2, the confined window after a replacement** (C06 to C08): `confined.rs` and its `archiving.rs`, `arranging.rs`, `annotating.rs`, `filling.rs` and tests.

No two share a source file.

## What was read, and what was not

Read whole: `opened_for.rs`, `annotating/in_a_window.rs`, `in_order.rs`, `closing.rs`; the confined window's `annotating.rs`, `arranging.rs`, `archiving.rs`, `files.rs`, `saving.rs`,
`scripts.rs` and `tabs.rs`; quorra's `typing/in_order.rs`; the C interface's `window/restrictions.rs`; both ADRs; review 3354.
Read in the changes and the functions around them: `annotating.rs`, `loading.rs`, `native_window.rs`, `requests.rs`, `documents.rs`, `kept_edits.rs`, `panel.rs`; the annotation, note, reaction, tab, level,
input and print entries of GTK and Qt, with `window.cpp`; the C interface's `window.rs` and `annotating.rs`; quorra's `app.rs`, `dispatch.rs`, `window.rs`,
`sidebar.rs`, `filing.rs`, `typing/annotations.rs`; `confined.rs`, `filling.rs`, `printing.rs`, `asking.rs`; the viewer's focus, pointer, print and outcome functions; the whole list of commands against `Given::to`; the commit's new tests.

Not read: `quorra-confined` beyond its typing and what it gives up when another file opens; the confined window's `panels.rs`, `media.rs`, `speaking.rs` and `courier.rs`; the Windows application; the teaching pages; the older
reviews the brief lists, which were searched by subject only.
