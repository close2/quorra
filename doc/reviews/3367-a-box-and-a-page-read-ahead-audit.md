# Review 3367 — A box turned in one step, a page read ahead, and their join

2026-12-26. A read-only audit of `625825d26` (round 3347, ADRs 10318 to 10320), `aebb5de8f` (round 3335, ADRs 10246 and 10247) and the join of
both with `6662c7a2c` (round 3355, ADRs 10348 and 10349), at `7a6062bc5`. It was worked in the worktree `pdf-viewer-audit3367`. Nothing was
built or run: every finding rests on the code read, and each names the test a fix round writes first. A test named here has not been seen red.

Findings: [findings.json](3367-a-box-and-a-page-read-ahead-audit/findings.json). **1 high, 5 medium, 3 low.**

| id | severity | what | older than the commits | group |
|---|---|---|---|---|
| 3367-C01 | high | A key pressed while the confined worker is busy is given to the card its answer puts up: an Enter typed into a form sends the form, or opens a link, before the person was asked | yes (ADR 1827 with 2040 and 2076) | G1 |
| 3367-C02 | medium | A letter from before a click finds its field gone after the click, and every letter for the field just clicked is refused | no | G1 |
| 3367-C03 | medium | `r` never waits: typed for a field that was just clicked, it opens the restrictions card | yes | G1 |
| 3367-C04 | medium | With a field being typed into, the window offers Escape to stop a slow page, and holds the key | yes | G1 |
| 3367-C05 | medium | A next page that ends the worker is read ahead again after each restart, and the page before it stops answering | yes (ADR 4244); 3335 widened it to scrolls | G1, last |
| 3367-C06 | low | Three first changes are not named when the confined window closes: a box out with the worker, a held click, letters behind a click | no | G1 |
| 3367-C07 | low | The worker dies at a click in a field, and a `q` typed for it closes the window over the edits just made again | no | G1 |
| 3367-C08 | medium | Fitted to the window, a next page of another size is read again from its start when it is reached | no | G2 |
| 3367-C09 | low | A page just left that no longer answers is read ahead and thrown away | no | G2 |

## Whether the train may carry it

By reading, yes. The high finding is older than these commits and they do not make it worse. Of what they brought
themselves, C06 to C09 leave nobody worse off than the base did. **C02 does**: in its sequence the base typed the letters into the field just
clicked, though it gave the stray letter before them to the page's keys, and now they are refused, with a line on the terminal only. Another
click in the field, once the worker has answered, ends it, and nothing already typed is lost. The high finding should still be mended soon: it takes a slow answer and an Enter typed ahead, and what it does cannot be taken back.

## The join

The three commits share `viewer-core/src/open.rs` (3347 and 3335) and six files (3335 and 3355): `viewer-ffi/src/window.rs`,
`viewer-host/src/native_window.rs`, `viewer-host/tests/moving_beside_a_read.rs` and quorra's `app.rs`, `dispatch.rs` and `window.rs`.

| what meets | result |
|---|---|
| A box turned while a read ahead is out | the edit moves the ink, so the read is cancelled and nothing of it is kept |
| A read taken over by a scroll, with a box's three commands behind it | it is a turn's read from there on: the box waits as behind any turn, in order, and is one act |
| A read taken over, and an editor, a chooser or a card from before it | the question which file is asked at the act, not at the read; the read's end changes no file |
| A read ahead out, and another document opened in the tab, or another tab chosen | cancelled by the document's identity or by the focus |
| Commands replayed to a new worker, a read ahead out in the old one | the old worker's read ends with its process; for what follows see C05 |

No fault was found that needs two of the commits.

## The read ahead: sequences walked

| sequence | result |
|---|---|
| Scroll down, up, down over one boundary | the wanted page changes with the way; the read is cancelled when it is wanted no more; never two at once |
| Scroll onto the page being read | taken over, by turn or scroll, in every window that runs the viewer itself |
| Turn onto it, fitted, the page of another size | C08 |
| Zoom, layer switched, edit, reference supplied, file replaced, during a read | cancelled, and looked at again when the read lands |
| The read ends between two commands | landed before the next command is carried out |
| The read lands, the page has no room | dropped, and not read again while the kept pages stand |
| Scroll past a page, zoom, scroll back | C09 where the page depends on the magnification |
| Two pages side by side | the pages of the next spread are asked for one after the other |
| One page, or page one not yet presented | nothing is read ahead |
| The reading thread needs a face from the host | it waits for the next exchange (ADR 4300) |
| The reading thread's page is deeply nested | its stack is the 2 MiB `MAX_FORM_DEPTH` is argued for |
| The read ends the confined worker | C05 |

## The box: sequences walked

| sequence | result |
|---|---|
| Click on the page's own box, then undo, then redo | one act each, with what its action, its calculation, its `/D` and its `/U` changed |
| A click with a question at the value | the question holds value and action together; a no does neither |
| An undo between the value and the press | the press starts an act of its own |
| Another command between the value and the press | two acts, as the ADR says |
| A radio button that must stay on, a read-only box | no value is sent; press and release are done |
| A control of GTK's or Qt's over the box, by mouse and by key | one `Edit::Turn`; the place of the click is used once and forgotten at the next pointer event |
| Pressed on the box, let go beside it | nothing turns |
| Turned, the worker dies, made again | the value alone, as the window says |

## The confined window's keys: sequences walked

| sequence | result |
|---|---|
| Click in a field, type `q`, all while the worker is busy | the field has it |
| Tab, then `q` | the same |
| Click in a field, type `r` | C03 |
| Type, page turned by the wheel, type on | said, and nothing reaches the page's keys |
| The same, then click in a field of the new page and type | C02 |
| Type an Enter, and a question comes with the answer | C01 |
| Escape while a page is drawn for ever, a field having the keyboard | C04 |
| Escape over an idle worker with unsaved changes | nothing is ended, and it is said |
| `q` held behind a click, and another document opens | dropped with what else waited for the old one |
| The worker dies with a letter out | the edits come back, the letter among them |
| The worker dies with a click in a field out | C07 |
| Close with a letter out or held | named |
| Close with a box out, or a click held | C06 |
| The worker is stopped while the focus is being asked | what was held is cleared; the close button always acts |

## What was attacked and held

- quorra and the GTK, Qt and confined GTK windows do not have C01: quorra gives a key to a card only if the card stood when the key was
  looked at, and lets what waits be done after that; the confined GTK window gives a key its meaning at once and asks in a window of its own.
- No sequence was found that shows a page read under another state, reads two pages ahead at once, or leaves host and core disagreeing on
  whether a read is out.
- A reader of a one-page document, or of a page that has not been shown yet, pays nothing for the read ahead.

Costs seen and not filed: a cancelled read runs to its next check; a page over the budget is known to be so only when it has been read; a read
taken over shows no progress figure, which ADR 10247 states; a panic in a read ahead ends an in-process window in a release build, which ADR 8634 states.

## Fix groups

- **G1, the confined window's keys**, in this order: C01, C03, C02, C07, C04, C06, C05. It owns `viewer-ui/src/bin/quorra-confined/`
  (`input`, `typing`, `exchange`, `asking`, `permissions`, `printing`, `window`, `worker`, `keyboard_tests`, `tests`) and `quorra-confined.rs`;
  `viewer-host/src/unsaved.rs` and `kept_edits.rs` only if C06 needs a word there; for C05 `viewer-confined/src/resume.rs`.
  C01, C02, C03 and C07 have one root: a held key does not carry what the person was looking at when it was pressed.
- **G2, the read ahead in the core**: C08, C09. It owns `viewer-core/src/viewer/read_ahead.rs`, `src/open/kept.rs` and
  `tests/scroll_reads_ahead.rs`.

The groups share no file. Round 3360 has files of `viewer-host` and `viewer-core` in hand and was given C01, so both groups look at what it left first.

## What was read, and what was not

Read: the read ahead, the kept pages and the undo acts of `viewer-core`; the in-order queue, the kept edits, the unsaved words and the read-ahead
parts of `native_window.rs` in `viewer-host`; the whole of the confined quorra window's input, typing, exchange, worker and cards; the box
and read-ahead paths of quorra, GTK, Qt and the C interface; the worker's side in `viewer-confined` and the gate in `confined-transport`;
3355's changes to the shared files; ADRs 10246, 10247 and 10318 to 10320, and parts of those they lean on.

Not read: ADRs 10348 and 10349, but through 3355's code and review 3359; the Windows application; the confined GTK window's panels, media, speech and tests; the confined quorra window's device, screen and pricing
modules; the teaching pages; most of 3355's own tests. C05 and C08 rest on no document that was tried. The sequences for the confined window
were walked by hand over the queue, and no timing was measured.
