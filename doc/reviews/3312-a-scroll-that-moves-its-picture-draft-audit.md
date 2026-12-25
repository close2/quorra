# Review 3312 — A scroll that moves its picture, the draft

2026-12-25. A read-only audit of the draft of round 3307 (`c8b400fb2` on `6d02dfe7d`; ADRs 10138 to 10142): the view moving while a
page is read, earlier pages kept, idle drawing aside, whole-pixel places, and a margin of half a window. It was worked in the worktree
`pdf-viewer-audit3312`. Nothing was built or run: the findings rest on the code read, times are arithmetic from the code's own
bounds, and each finding names the test a fix round writes first.

Findings: [findings.json](3312-a-scroll-that-moves-its-picture-draft-audit/findings.json). **3 high, 3 medium, 2 low.**

**The patch should not be gated as it stands.** C01, C02 and C03 change it first. C04, C05 and C06 are in the same files and
belong in the same change; C07 and C08 are mostly wording in its records.

| id | severity | what | group |
|---|---|---|---|
| 3312-C01 | high | The margin is drawn straight after each scrolled frame, after frames of up to 400 ms, and the next real frame waits for it | G1 |
| 3312-C02 | high | A scroll inside the margin sends no job, so the sharp pass starts in mid-scroll | G1 |
| 3312-C03 | high | After a zoom, quorra shows a page with a tiling or a zoom-dependent layer from its old list at its old scale | G2 |
| 3312-C04 | medium | A page beside the one worked on stays unread while the ink keeps changing | G2 |
| 3312-C05 | medium | The margin's ground covers the retained picture of a page coming on | G1 |
| 3312-C06 | medium | Pages uncovered during a read are read on the window's thread when a waiting command turns no page | G2 |
| 3312-C07 | low | ADR 10139 says an edit waits; it does not | G2 |
| 3312-C08 | low | The margin is not the sharp picture's equal, so a seam shows from a rested view | G1 |

## The three that matter most

**3312-C01.** The margin is drawn the moment a scrolled frame is done, because the window has not yet sent its next job. It cannot be
taken back. It is allowed after any frame of up to 400 ms, where the sharp pass needs frames of 100 ms or less and a stillness first.
On a page whose frame takes 300 ms, real frames can come half as often as before. The slow pages are where the draft makes it worse.

**3312-C02.** Everything the thread does in idle time waits for a pause in the jobs. A step inside the margin no longer sends one, so a
scroll looks like rest. The sharp pass then starts for a view already left. The thread needs to be told that the view is moving; with
that signal C01's wait can be built on it as well.

**3312-C03.** The draft lets quorra draw while a read is out, which is right for a scroll. A zoom is different: it can drop a page
that was on the screen, and the window still holds that page's old request. The page is then shown at the old scale at the new place.

## The draft's own doubts

| doubt | verdict |
|---|---|
| 10138: a raster the memo also holds is charged twice | Harmless: fewer pages are kept, never more |
| 10139 (a): quorra's own loop during a read has no test | Real: C03 is there |
| 10139 (b): the view waits while the read is of a document not in front | Sound, and as before |
| 10139 (c): an unread page is ground, not its small picture | A fair choice, but it can last: C04 |
| 10140: a glyph atlas repacked for the small picture costs the page its encode | As after any frame; sound |
| 10141: the headless assertion that was loosened | Needed: a whole-pixel place can be half a pixel from the point held. See below |
| 10142 (a): no test presents the margin | Real: C05 and C08 are there |
| 10142 (b): one level off on the compute lane until the view rests | Fine |
| 10142 (c): a step waits for the margin's draw | Real: C01, and C02 beside it |
| 10142 (d): with a selection up the margin is not used | True, and safe |
| 10142 (e): a column of pages shorter than the window gains little | True |

**On 10141.** Within a gesture at a pointer the point held is kept, and nothing adds up. A zoom by key takes the point from the
rounded place each time. A small model of 100 zooms in and out, over 200 starting places, moved the point by less than 0.9 px of
the page at worst, where the unrounded one did not move. It is not filed.

## Whether the tests would catch it

- The margin's tests have no recorded run with the fix taken out.
- `a_thousand_rows…` lets a frame and its margin each land within one tick of 8 ms. That is the cheap page only, so it says
  nothing about C01 or C02.
- No test covers quorra's `withholds_frames` or `moved_beside_the_read`, a present with a margin in it, ink that changes at every landing,
  a page with a magnification-dependent tiling, or a tick that waits behind a read.

## What was attacked and held

- **The band's arithmetic**: both directions, a reversal, a page leaving or coming on, a resize, an edit, a sideways or fractional
  scroll. A margin that lands late for another size is not used.
- **Rest**: a view that stops inside the margin is asked for at its own place after the pace's delay.
- **Kept pages**: the budget and its order hold, and every change of ink clears them. Only uncovered pages are read, so A1203's conditions
  stand and Q2806 stays open.
- **Closing, a second document, the same document opened again, a read that fails or panics**: each lands where it should or nowhere.
- **Whole-pixel places**: hit testing, selection, links and geometry read the same place, and the scroll keeps its fraction.
- **The launch path**: no margin and no aside work before a frame that scrolled; page one waits for nothing new.
- **The scene cache's clock**: an aside scene is not evicted half built, but see the last line below.

## Read and not read

Read whole: the draft's five ADRs and its notes; in viewer-core `viewer/{layout,read_ahead}.rs`, `open/kept.rs`, `layout.rs`, and the changed parts
of `viewer/anticipation.rs`; in viewer-device `renderer/{margin,window,thread}.rs`; in quorra `dispatch.rs` and `surface/device_frame.rs`. Read
where the draft touches them: viewer-host `loading.rs`, `native_window.rs` and `tests/moving_beside_a_read.rs`, raster's `present.rs` and `cache.rs`,
`stale.rs`, `gesture.rs`, `sharp.rs`, and `content.rs` in pdf-model for C03.

Not read, or only glanced at: the tests `whole_pixel_places.rs`, `idle_draws_keep_the_page.rs` and `a_moved_frame_is_the_frame_there.rs`; the
changes to `reading/tests.rs`, `read_ahead.rs` and `headless.rs` in full; the processor window beyond its arrangement; the GTK and Qt code;
the teaching page; raster's atlas; review 3303. Raster's `finish.rs:308` also evicts between passes, and whether that can reach an
aside scene was not followed.

## Fix groups

No file is in both.

- **G1**, what the render thread does in a scroll (C01, C02, C05, C08): viewer-device `renderer/{thread,margin,window}.rs`, quorra's
  `surface/device_frame.rs`, ADR 10142.
- **G2**, what is shown and read beside a read (C03, C04, C06, C07): viewer-core `viewer/{anticipation,geometry}.rs`, viewer-host
  `loading.rs`, `native_window.rs` and `tests/moving_beside_a_read.rs`, quorra's `dispatch.rs` and `surface/processor_frame.rs`, ADR 10139.
