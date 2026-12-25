# Review 3320 — A scroll's mends, read before they are gated

2026-12-25. A read-only audit of round 3313's mends (`ae1d0695d`) of round 3307's draft (`c8b400fb2`) on `6d02dfe7d`, ADRs 10139 to
10142, 10154 and 10155, in the worktree `pdf-viewer-audit3320`. Nothing was built or run: the findings rest on the code read, and each
names the test a fix round writes first.

Findings: [findings.json](3320-a-scrolls-mends-audit/findings.json). **1 high, 4 medium, 1 low.**

| id | severity | what | group |
|---|---|---|---|
| 3320-C01 | high | Of several keys typed in quorra while the third read is out, only the last is kept | G1 |
| 3320-C02 | medium | An edit that waits for a read is lost without a question when the window is closed | G1 |
| 3320-C03 | medium | In quorra a long zoom over a page with a tiling still shows no new picture | G1 |
| 3320-C04 | medium | The sharp pass's time is taken as the margin's price, so margins that fit are not drawn | G2 |
| 3320-C05 | medium | The margin has no benchmark and by its own ADR no smoother picture | G2 |
| 3320-C06 | low | A scroll stands still too, once a pointer move waits for the read | G1 |

**The patch should not be gated as it stands.** C01 loses what a person types, and it is new. Recommended: mend G1, leave the margin
out, and gate items 1 to 4.

## The one that matters most

**3320-C01.** ADR 10155 holds every edit back while the third read is out. That is safe only for a window that knows its own text.
quorra does not: `aimed` asks the viewer for the field's value, the key is put into that value, and the whole value is sent. While the
edits wait, each key starts from the same old value. When the read lands they are carried out in order, and the last one wins.

The simplest mend is that an edit never waits. The third read then has to be allowed to land under older ink: the page is shown as it
was read, and read once more when it comes in. Or quorra keeps the value it has sent until the viewer has it. The first also mends C02.

## Point 1: the eight findings of review 3312

| 3312 | verdict |
|---|---|
| C01 | Mended: a margin is begun only where the predicted price fits. The price is too high after a sharp pass (3320-C04) |
| C02 | Mended: free time comes with the present, and a job that arrives resets it |
| C03 | Mended: frames of a page that lost its reading are withheld. The price is that the whole window keeps its last picture |
| C04 | Mended for the reading of the page, but it loses typing (3320-C01) and brings a zoom in quorra nothing (3320-C03) |
| C05, C08 | Mended by the type `Put`: a moved frame cannot carry parts |
| C06 | Mended |
| C07 | Mended: the text says what the code does |

## Point 2: the render thread and the window's word

No sequence was found that leaves a still page unsharpened for ever or leaves the thread waiting for a word that never comes. Walked:

- a job after a word, and a word after a job: one channel keeps the order, and a job clears what was said before it;
- a view that goes away and comes back to its place: the moved present is followed by one that says the view stands there;
- a window minimised, covered, resized or with its surface lost; a zoom within a scroll; a second document; a transition; frames
  withheld for a read: each ends in a later job or present, which frees the thread;
- the window dropped: the channel closes and the thread ends;
- no refresh rate known: the window's own floor of 60 Hz is used on both sides;
- presents that never stop: the time of stillness still runs out, and the sharp pass is drawn.

A frame can wait behind a sharp pass that began just before it. That is the bound ADR 1289 accepted, and the base has it too.

Two small things, not filed. The window can drop its margin (at a resize, or for other pages) while the thread believes it is still there;
a new one then comes later than it could, and no picture is wrong. On an adapter without timestamps a frame drawn in the atlas lane may
be measured too short; no such adapter was checked.

## Point 3: the view beside a read

- **Lost, reordered, answered twice.** Commands are neither reordered nor answered twice. Edits are lost in effect (C01), and at a close
  (C02).
- **What the person sees.** The last picture until the read lands. The base withheld frames too, so this is no step back. With a pointer
  move in the queue the scroll stands as well (C06).
- **GTK and Qt** share `loading.rs`. Their entry controls hold their own text, so C01 should not reach them; this was judged from the
  commands they send, not from their whole code. C02 does reach them.
- **C interface and Windows.** Only the calls that reach `through_the_viewer` were looked at. Nothing there was found wrong, and it is
  not a full reading.
- With a pointer move at the front and a page turn behind it, `read_on` hands out a read of pages the turn will leave. Rare; not filed.

## Point 4: is the margin worth its size?

**No. Leave item 5 out, and keep item 3.**

- **What a person gains.** On a light page, frames that are not drawn again and a little latency. Such a page already gets its frame
  within the refresh, so the scroll is no smoother; ADR 10142 says so. On the heavy page of 3303-P03, nothing.
- **What it costs.** `margin.rs` and `asked.rs` are 848 lines. To that come the two-way talk between window and thread, a second kind of
  present, and a texture of about one window. C01, C02, C05 and C08 of review 3312 and 3320-C04 are all about it.
- **No benchmark** stands behind it (3320-C05).

**Item 3 stays**: idle drawings beside the page's cache stand on their own, answer 3303-P07 and rest on a measured replay (ADR 0443).
The sharp and the retained pass use them without the margin. **Items 1, 2 and 4 stay** as well; ADR 10141 is needed for the stand-in and
the frame to agree, and its test `a_moved_frame_is_the_frame_there.rs` stays with it.

To go with item 5: `margin.rs`; `asked.rs`, with the channel back to jobs alone and `retained.rs` back to its former check;
`Finished::Margin`; `Put`, `Within` and `put_up_moved`; `Cadence::next_present`; the calls in `surface.rs` and `device_frame.rs`; the arms
in `gesture.rs`; the thread tests of the margin; ADRs 10142 and 10154. References to them in ADRs 10139 to 10141 are to be reworded.

This is a choice within the work and needs no answer from the owner, so Q2819 is not used.

## The draft's doubts

1. **No present was seen on a screen.** True, and it stays open: types and reading hold, and a person should still look.
2. **The free time.** Sound. No path was found that asks for a frame outside a present.
3. **The predicted price.** The doubt is fair, but the error found is the other way round, and it lasts (C04).
4. **The last picture stays through a zoom** over a page the magnification marks. True. The window stood still before too, for the length
   of that reading; in a long zoom the mend does not help quorra (C03).
5. **An unread page that holds a replacement is still read in place.** True, and as before the draft.
6. **Three leftovers of 3307.** Costs only; no wrong picture follows from them.

## What was read, and what was not

Read whole: `renderer.rs`, `renderer/{asked,margin,thread,window,retained}.rs`; quorra's `cadence.rs`, `surface.rs`,
`surface/device_frame.rs`; viewer-core's `anticipation.rs`; the diff of the mends outside viewer-device; ADRs 10141, 10142, 10154, 10155;
the draft of round 3313; review 3312 with its findings.

Read in part: `loading.rs` 430-909; `native_window.rs` 712-775, 1155-1169, 2700-3119; `layout.rs` 128-547; quorra's `dispatch.rs` 1-470
and 1045-1100, `window.rs` 1-420, `app.rs` around the waiting read and the close, `processor_frame.rs` 379-419, `typing.rs` 454-481,
`typing/keys.rs` 17-225 but for a few arms, `choices.rs` 380-410, `obscured.rs` 140-185, `clipboard.rs` 60-130; render-raster's
`present.rs` 329-376, 560-811, 1318-1396; `sharp.rs` about 60-170; ADRs 0443, 1289 and 10140 for what is cited.

Not read: `kept.rs`, `read_ahead.rs`, the changes in render-raster's `cache.rs`, `geometry.rs` beyond its hunk, the processor window beyond
its arrangement, the GTK, Qt, C interface and Windows hosts beyond their callers, the confined worker beyond a search, the tests of
render-raster in full, and the teaching page in full.

## Fix groups

- **G1, reads that must land** (C01, C02, C03, C06): viewer-core `viewer/anticipation.rs`; viewer-host `loading.rs`, `native_window.rs`,
  `native_window/closing.rs`, `tests/moving_beside_a_read.rs`; quorra `dispatch.rs`, `app.rs`, `typing/keys.rs`; ADR 10155.
- **G2, the margin** (C04, C05): viewer-device `renderer.rs`, `renderer/{margin,asked,thread,window,retained}.rs`; quorra `cadence.rs`,
  `surface.rs`, `surface/device_frame.rs`; ADRs 10142 and 10154. If the margin goes, C04 goes with it.

No source file is in both groups.
