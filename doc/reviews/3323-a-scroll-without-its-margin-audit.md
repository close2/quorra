# Review 3323 — a scroll without its margin, read before the gates

A read-only review of round 3321's changes (`127bee142`) and of the 3313 draft under them
(`d5a6e8284`), against `538d96cfb`. Nothing was compiled or run, so every finding is from reading.

Findings: [`findings.json`](3323-a-scroll-without-its-margin-audit/findings.json). **0 high, 5 medium, 2 low.**

| id | severity | what | group |
|---|---|---|---|
| 3323-C01 | medium | quorra: a letter typed into a field becomes a page command after a waiting turn | G1 |
| 3323-C02 | medium | quorra: a password is lost at the key after a waiting turn (also in the base) | G1 |
| 3323-C03 | medium | quorra: box clicks and list keys start from the old value | G1 |
| 3323-C04 | medium | steady typing beside a slow page stops timers, search and opening | G1 |
| 3323-C05 | medium | assistive technology reads a page shown behind in full, on the window's thread | G2 |
| 3323-C06 | low | a page behind for a zoom is a state the document never had | G3 |
| 3323-C07 | low | GTK/Qt: a page slow to draw may not be seen while typing | G2 |

**May it be gated as it stands? No.** Group G1 comes first, in one piece with round 3315's
`Edit::Turn`, because both change the same lines. C05 should come with it. C06 and C07 can follow.
The rest of the draft (the margin's removal, the kept pages, the raster cache) showed no reason to wait.

## The findings

### 3323-C01 — quorra: a letter typed into a field becomes a page command after a waiting turn

In quorra a letter typed into a field becomes a page command when the catch-up before it carries out a waiting page turn. With a read out, a page turn waits, then a press in a field of the page still shown. The press sets the typing at once and is itself queued behind the turn. The first key catches up: the turn is made, the press lands on the new page, the field is off the screen, the typing is dropped, and the key falls through to the page's keys. 's' saves, 'e' arranges, 'm' measures, Delete deletes what is held. Every later letter does the same.

Tried to refute: looked for a check that a typing exists before the catch-up and is gone after it. There is none: typed_into_value answers false when aimed finds no field, and pressed goes on to key_on_the_page. ADR 10181 walks this sequence and the draft's try list promises that nothing is lost.

Test: Headless, in typed_during_a_read.rs: read out, GoTo(last page), press in a field of page one, key 's'. Expect no command from the key: it is in the field, or consumed and said.

Code: `crates/viewer-ui/src/bin/quorra/window.rs:699-708; crates/viewer-ui/src/bin/quorra/typing/keys.rs:17-39; crates/viewer-ui/src/bin/quorra/typing/aiming.rs:101-115 and 135-153; crates/viewer-ui/src/bin/quorra/dispatch.rs:122-128`

### 3323-C02 — quorra: a password is lost at the key after a waiting turn (also in the base)

In quorra a password typed before a waiting page turn is lost at the next key. `send` leaves the field when the turn is queued, not when it is carried out, and leaving clears the typed password kept beside the echo. The typing itself stays. The next key finds the text unread, selects the whole echo and replaces it: 'ab', PageDown, 'c' gives 'c'. The same early leaving cancels a half-typed file path. The base has the fault too; the draft now names this sequence as safe.

Tried to refute: looked for a second place holding the typed password, and for the turn being made before the key. The catch-up runs after leave_field has already cleared it.

Test: Headless: password field, 'a', 'b', PageDown while a read is out, 'c'. Expect three characters held, 'abc'.

Code: `crates/viewer-ui/src/bin/quorra/window.rs:844-852; crates/viewer-ui/src/bin/quorra/typing/aiming.rs:250-263; crates/viewer-ui/src/bin/quorra/typing/obscured.rs:54-69`

### 3323-C03 — quorra: box clicks and list keys start from the old value

In quorra a click on a check box, and a key on a focused button or list, work out the new value from the viewer's old one without catching up first. Only typing, a chooser and a script's question catch up. With a GoTo waiting the first value passes to the viewer and the press waits; with an Activate waiting everything waits. In the second case two clicks both send the same value, so the box ends changed where it should end as it was.

Tried to refute: read every caller of catch_up_before_an_edit; neither toggle_button nor key_on_the_page is reached through one. ADR 10181 gives as the reason for catching up that the value is made from what the document holds, and that reason covers these two as well.

Test: Headless: read out, Activate waiting, click one check box twice, let the reads end. Expect the box as before.

Code: `crates/viewer-ui/src/bin/quorra/typing/aiming.rs:380-397; crates/viewer-ui/src/bin/quorra/window.rs:811-836; crates/viewer-ui/src/bin/quorra/dispatch.rs (catch_up_before_an_edit)`

### 3323-C04 — steady typing beside a slow page stops timers, search and opening

While someone types steadily beside a slow page, a read is always out, and the loops do nothing but frames meanwhile. In quorra script timers, a script question's deadline, the next document opened beside, held cards and the steps of a search all stop for as long as the chain lasts; in the native windows the search does. In the base the chain ended: a read that came back changed was dropped and made in place. Now each landing starts the next read. ADR 10181 names the processor cost of the re-reads and not this.

Tried to refute: looked for a turn of the loop between one landing and the next read going out. read_on hands the next one out in the same step, so waiting_for_a_read is never seen false.

Test: Search running (or a script timer due), five reads in a row each met by a change of the ink. Expect at least one search step, or one tick, before the fifth lands.

Code: `crates/viewer-ui/src/bin/quorra/window.rs:506-511 and 1060-1063; crates/viewer-host/src/native_window.rs:746`

### 3323-C05 — assistive technology reads a page shown behind in full, on the window's thread

A question about the text of a page shown behind reads the whole page again on the window's own thread. A first read leaves the structure out, so on a tagged page the accessibility tree, published each time the page goes up while assistive technology is attached, interprets the slow page in full at every landing. This is the stand-still the draft exists to remove. ADR 10181 says only that the text may be newer than the picture.

Tried to refute: Query::Readback leaves a behind page out, so I looked for the same in structure() and Query::Text. They call readback(open) with no such condition. Only while attended, so nobody else pays.

Test: Tagged page, ink changed during its read, landed behind, then the accessibility question. Expect no content operator interpreted on the answering thread.

Code: `crates/viewer-core/src/open.rs (OnScreen::readback); crates/viewer-core/src/viewer/accessibility.rs:419; crates/viewer-core/src/viewer/answers.rs (Query::Text)`

### 3323-C06 — a page behind for a zoom is a state the document never had

ADR 10181 says a page shown behind is 'a state the document had, whole'. For a change of magnification that is not so: the page is drawn at the new size with marks read for the old one. Section 12.5.3 says a NoZoom annotation 'shall always maintain the same fixed size on the screen', and 8.11.4.5 that the usage dictionaries 'shall be reapplied' when the zoom level changes. For the length of one read a NoZoom mark can stand at the wrong size, and a layer the zoom switches off can show. At rest it is right.

Tried to refute: marks alone are replaced when only the size moved, which covers NoZoom in the common case; it is not when the ink moved too, and never for a layer.

Test: Page with a layer whose usage names a zoom range: zoom out of it during a read. Decide what the picture shows until the next read, and say it.

Code: `crates/viewer-core/src/viewer/anticipation.rs:356-380; crates/viewer-core/src/open/interpretation.rs:147-160`

### 3323-C07 — GTK/Qt: a page slow to draw may not be seen while typing

In the GTK and Qt windows a page shown behind that takes longer to draw than to read may never be seen while typing goes on. Each landing makes a new revision, and asking for its picture interrupts the drawing of the last one. ADR 10181 says the page 'goes up as it was read'. No worse than the base, which showed nothing either. The draft's tests answer each frame at once and cannot see it.

Tried to refute: a read over the glimpse bound is drawn ahead of its landing, which helps long reads. A short read of a page slow to draw stays uncovered.

Test: Native window model with a drawing that ends only after the next landing, five changes. Expect at least one frame shown before the last.

Code: `crates/viewer-host/src/drawing.rs:674-690`

## What holds

- **Edits and their order.** Beside a read only view moves pass. Behind an activation, a click or a
  focus everything waits, in order. The catch-up loop makes progress at every step. A save commits
  the open typing itself, so a page turn passing it is safe. Closing with an edit waiting asks.
- **A page shown behind** is read again next, and the reading ends when the typing does. It is not
  kept, and nothing is read ahead from it.
- **The margin is out.** No code or record in use still refers to it. 3312-C02 holds without it: each
  step that moves the page by a pixel sends a job. Touchpad steps that round to the same pixel send
  none, and are bounded.
- **The kept pages** are bounded in bytes and in number, and go in the order earlier, ahead, behind. A
  raster held in two places is counted twice, which only drops pages sooner.
- **The raster cache** keeps the held scene from eviction while a second one is drawn beside it.

## The join with round 3315 (`Edit::Turn`)

Read in `pdf-viewer-lane7` while it was still being edited.

- `Edit::Turn` stays in `may_turn`, so it does not count as working on the document alone. That is
  right: its action may turn the page. `holds_an_edit` must count a waiting one, so that closing asks.
- With nothing waiting, `loading.rs:817-819` should let it through beside a read, as it does a view
  move. Otherwise the first letter after a box click makes quorra stand still for the read.
- With something waiting, it waits, and each host must catch up **before** it works out the new value:
  in quorra before `toggle_button` and `decide`, and likewise in the native windows. Qt puts a button
  back to the viewer's value at its next update. This is C03's mend as well.
- Both change: viewer-core `viewer.rs`; viewer-host `loading.rs`, `native_window.rs`; quorra
  `dispatch.rs`, `window.rs`, `typing/choices.rs`, `typing/aiming.rs`, `window/headless.rs`,
  `typing_and_its_field.rs`. The draft's undo test expects one undo step per edit; run it again after
  the join.

## The draft's own doubts

1. *Nothing was compiled.* True. No line was found that cannot compile.
2. *Two states on the screen.* True, and for a zoom one of them never existed (C06).
3. *A slow page is read again while typing.* True, one read at a time. The cost is more than
   processor time: C04 and C05.
4. *A later key reads in place.* True, and wider than said: an edit drops every page on the screen that
   is not behind, the neighbour included. That is 3303-P01, open already, so it is not filed again.
5. *Quorra stands still by choice.* True. The stand-still does not always keep the key (C01), and
   clicks are not covered (C03).
6. *Only a field's text was walked.* Free text was checked here by reading and behaves the same.
7. *The question at closing.* Only its wording can be wrong, or a clean document asked about. No
   silent loss was found.

## What was read, and what was not

Whole: the brief, the draft's note, review 3320, ADRs 10155 and 10181, `anticipation.rs` from line 55,
`kept.rs`, `loading.rs` from line 36, `typing/keys.rs`, and the diffs of viewer-core, viewer-host,
quorra, viewer-ffi, viewer-gtk, viewer-accessibility, viewer-device and render-raster sources.
In part: `read_ahead.rs`, `layout.rs`, `opening.rs`, `native_window.rs`, `closing.rs`, `drawing.rs`, quorra's
`window.rs`, `dispatch.rs`, `app.rs`, `aiming.rs`, `obscured.rs`, `choices.rs`, `access.rs`, viewer-device's
`thread.rs`, render-raster's `present.rs` and `cache.rs`, and the test `moving_beside_a_read.rs`.

Not read: the tests `read_ahead.rs`, `whole_pixel_places.rs`, `headless.rs` and render-raster's two new
ones, beyond their size; viewer-device's `gesture`, `window` and `plan`; quorra's `composer` and
`processor_frame`; the GTK, Qt, C, Windows and confined hosts beyond the calls that reach the changed
code; ADRs 10138 to 10141 and 10180 in full; the teaching page.

## Fix groups

- **G1-quorra-beside-a-read**: C01, C02, C03, C04 and the join. Files: crates/viewer-ui/src/bin/quorra/window.rs, crates/viewer-ui/src/bin/quorra/dispatch.rs, crates/viewer-ui/src/bin/quorra/typing/aiming.rs, crates/viewer-ui/src/bin/quorra/typing/keys.rs, crates/viewer-ui/src/bin/quorra/typing/obscured.rs, crates/viewer-ui/src/bin/quorra/window/headless/typed_during_a_read.rs, crates/viewer-host/src/loading.rs, crates/viewer-host/src/native_window.rs.
- **G2-a-page-shown-behind**: C05, C07. Files: crates/viewer-core/src/open.rs, crates/viewer-core/src/viewer/accessibility.rs, crates/viewer-core/src/viewer/answers.rs, crates/viewer-core/src/viewer/anticipation.rs.
- **G3-what-the-records-say**: C06. A record only, unless the build round keeps the last picture for a page whose layers
  the zoom switched; that would be G2's `anticipation.rs`.
