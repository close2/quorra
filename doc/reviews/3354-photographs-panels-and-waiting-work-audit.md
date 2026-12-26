# Review 3354 — Photographs, side panels and what waits behind a read, read as changes

2026-12-26. A read-only audit of two commits: `d1aa58142` (round 3338, ADRs 10262 to 10264) and `d9338dbd7` (round 3343, ADRs 10294 to 10299), read at
`fb116d3bf`. It was worked in the worktree `pdf-viewer-audit3354`. Nothing was built or run: every finding rests on the code read, and
each names the test a fix round writes first. A test named here has not been seen red.

Findings: [findings.json](3354-photographs-panels-and-waiting-work-audit/findings.json). **0 high, 3 medium, 4 low.**

| id | severity | what | group |
|---|---|---|---|
| 3354-C01 | medium | A save that waited builds the panels of the document left as those of the tab chosen, and their rows act there | G1 |
| 3354-C05 | medium | A press on a free text while the chosen tab waits opens an editor that then writes into the other document | G2 |
| 3354-C06 | medium | Qt's note editor stays up over a second copy of a file, and the next letter overwrites that copy's note | G3 |
| 3354-C02 | low | A save or an undo that waits a second time is taken for the other tab's and is not made | G1 |
| 3354-C03 | low | A print, a copy, a conversion and a document's restriction levels are not tied to the file they were asked for | G1 |
| 3354-C04 | low | A press that is passed over leaves its drag, which stretches the selection that was there before | G1 |
| 3354-C07 | low | A free text box drawn while a click waits is said to have failed and is then placed, with no editor | G2 |

## Whether the train may carry them

By reading, yes: no finding is high. C01, C02, C04, C05 and C07 each need several acts within the time a slow page takes to read. C05 needs two
versions of one file as well. C06 needs no read and is older than both commits. None was made worse by them except the promise: ADR 10262
says what waits is done where it was meant, and these are the entries it did not reach. The device tests both rounds owe are still owed.

## What waits behind a read: the sequences walked

A read is out in each. "Held" means the command reached the document, page and control it was meant for, or was passed over and said.

| sequence | quorra | GTK, Qt, C interface |
|---|---|---|
| Type into a field, turn the page, type on | held | held |
| Turn twice, then type or save | held: work on the document passes what only moves the view | held |
| Click a box, turn, click it again | held | held, the Windows application too |
| Turn the page twice, then press a control whose page has gone | held | held |
| Click an outline item, choose a tab, press or type a letter | held | held; an annotation pressed is C05 |
| Click an outline item, draw a free text box | C07 | C07 |
| Turn the page twice, sweep text and highlight it | held: the press waits for the reads | C04 |
| Click an outline item, save, choose a tab | C01 | C01 |
| Click two outline items that each turn, save or undo, choose a tab | C02 | C02 |
| Edit, choose a tab, close the tab or the window | held: the question names the document of the edit | held |
| Edit that will be passed over, then close | held: asked about all the same, which loses nothing | held |
| Save held by the language question, tab changed, answered | says no language and saves | held: refused and said |
| Click an outline item that opens another file, then print, copy or convert | C03 | C03 |
| Answer a question about a script or a restriction | held: the answer names its question | held |
| A second document opens behind | held: the front is given back before the next command that waited | held |
| The read's thread panics | the panic goes on in the window's thread, as before the commits | the same |

No command was found done twice, and no wait without an end: each landing takes the read away before it hands out what waited, and
`catch_up` stops when either is gone. No edit was found lost without a word. The confined GTK window hands no read out; the
commit gave it only the shared answer to which field a command changes. What it holds while its worker is busy is given up and said where another
file takes the tab, and goes to a worker started again only for the same file.

## What was attacked and held

- **What a photograph is known by.** The key is the stream's own allocation, held so that no other can take its address, with the colour space
  entry, the stencil's colour and the conversion. A picture shown in part adds the page's placement and boundary, compared bit by bit.
  - Zoom and rotation of the window do not enter: the list is the same at every size.
  - Optional content decides whether a picture is drawn, not its samples.
  - A `/Decode` array, a soft mask and a colour key belong to the immutable stream or to its key. A picture masked at device scale is left out.
  - Another document, or the same one after an edit or a reload, binds the memo afresh and empties it.
- **Its bound.** At most 32 handles, each key at most 32 KiB, and no handle keeps samples alive. The budget of 64 MiB is unmoved, an
  oversize picture is never counted into it, and a memo turned off knows none. A read ahead takes nobody's place.
- **The pixels.** The same by construction: a hit is the very allocation the first list draws. No holder writes into a shared one. A lost device
  uploads again from it.
- **The panel's rows.** The arithmetic of first and last row, the hit under a point, the end of the scroll and a folded item, at thousands of rows and with
  a list that got shorter. A row is built from the lists as they are at that draw, so one changed or removed is not shown from before.
- **Keyboard, screen reader, right to left.** Only quorra's own panel changed. It exposed no row to a screen reader before the commit
  and exposes none after, so no announcement was lost. Labels are laid out by the same function. GTK, Qt, the
  confined and the Windows windows use their toolkits' lists, which the commit does not touch.
- **The search's cache.** A page put on the screen still finds room, and a search drops nothing. The window's place is told to a screen
  reader that arrives late, and at every move after.
- **The redaction.** The map that numbers what is written afresh is ordered by its type. The other maps on that path are looked up or sorted first.

## Doubts not filed

- A file list scrolled far down, then a page whose own list is short: blank until the next scroll. It was so before.
- A thumbnail clicked before another file replaced this one goes to that page of the new file. ADR 10262 counts it as a view moved.
- Of two equal entries among the 32 handles, a dead one in front hides a live one behind it. It costs one decode.

## Fix groups

1. **G1, what waits behind a read** (C01, C02, C03, C04): `viewer-host`'s `in_order.rs`, `loading.rs`, `native_window.rs` and `closing.rs`, the form entries of the three
   windows, and quorra's `dispatch.rs` and `app.rs`. Round 3347 is mending open findings in `viewer-host` and `viewer-ffi`; G1 goes after it.
2. **G2, an annotation pressed while a command waits** (C05, C07): `viewer-host`'s `annotating.rs` and the annotation entries of the four windows. It calls
   `waits_for_its_document`, whose name G1 keeps.
3. **G3, Qt's note editor** (C06): `window.cpp` and Qt's `notes.rs`.

No two share a source file.

## What was read, and what was not

Read: both commits' changes in the sources; whole, `in_order.rs`, `closing.rs`, the C interface's `in_order_tests.rs`, quorra's `typing/in_order.rs`, `lent.rs`, `listing.rs`, `WaitingFields.cs`, `panel_rows_counted.rs`,
GTK's form entries, the C interface's `annotating.rs` and ADRs 10262 to 10264 and 10294 to 10299. Of `loading.rs`, `native_window.rs`, quorra's `dispatch.rs`, `app.rs` and `window.rs`,
`document_memo.rs`, `cache.rs`, `visible.rs`, `chrome.rs`, `readback.rs`, `Controls.cs`, `window.cpp`, `redact.rs` and the annotation, note and tab entries of GTK and Qt, the functions
around the changes.

Not read: the bodies of round 3338's other tests, the teaching pages beyond the changed lines, the state of play whole, the confined window beyond what it holds and sends, and the older reviews
beyond a search by file name.
