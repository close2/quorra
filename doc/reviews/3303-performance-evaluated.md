# Review 3303 — Performance, evaluated: faults that cost time, and what would make the program faster still

2026-12-25. One round by one reader who had not worked on this code, asked for by the owner on 2026-12-24. Worked in the worktree
`pdf-viewer-audit3303` at `a08f73cf5`. It evaluates and lands no code. Counts were taken on a `gates`-profile build of that commit while
four build lanes ran (load average about 180), so every figure below is a count that does not move with load — instructions, page reads,
bytes, pixels that differ — and every millisecond is left to the scripts in the `clocks` directory of its scratch for the daily quiet run.

Findings: [findings.json](3303-performance-evaluated/findings.json). **4 high, 7 medium, 9 low**; 8 rest on a count this round took, 12 on
the code read, and each says which.

## For the owner, in plain words

**What is fast.** Opening a document and showing its first page: nothing is read that page one does not need, the graphics device is
used before it is warm, the outline and the page numbers are read on another thread, and no helper process, font list or screen-reader
bridge is started before the page is up. Turning a page, and repainting a page that is already on the screen (a selection, a caret, the
find bar): the picture is replayed, not rebuilt. Long documents: finding page 5 000 costs what finding page 5 costs, and a scroll does
no work that grows with the number of pages. The caches are all bounded.

**What is not.** Four things a person does after the first page.

1. **Typing in a form field.** Every key pressed makes the program read the whole page again from its content stream, on the thread
   that must answer the next key. On the tax form in the corpus one keystroke costs as much as reading the page did when it was opened
   (22 million instructions, counted). It also empties the search cache and the page kept for turning back.
2. **The GTK and Qt windows.** After every event — a pointer moving over the page is enough — they copy every visible page's pixels
   into a new picture for the toolkit, whether or not a pixel changed. That is 8 to 80 MB copied per event.
3. **Scrolling over a complex page**, which is the owner's example. This program draws the window anew at every scroll step; while
   that frame is being made it moves the last picture and fills the strip that has just appeared from a small blurred copy of the
   page. A viewer that feels smoother draws more than the window once and then only moves it. This round measured that a frame moved
   by a whole number of pixels is the frame this program would have drawn there (no pixel differs on a text page; on a large drawing 2
   pixels in 100 000 differ by one level of 255), and that drawing half a window more costs about 1.4 times one frame.
4. **Scrolling down a long document.** At each page boundary the scroll stops while the next page is read: the window shows no new
   frame and holds every later scroll until the read ends. The page could have been read ahead, but the read ahead is started only
   when the window is idle and is cancelled by any input, so during a scroll it never runs. Scrolling back up reads every page again.

**The five things worth doing first, and why.**

1. **P01, typing rereads the page.** A fault, counted, felt on every form; the repair reuses a seam the tree already has (rerun the
   annotation pass, keep the page's own marks). It also repairs hovering over a button with a rollover picture, which pays the same.
2. **P02, the GTK and Qt windows copy every page at every event.** A fault with a small repair: keep the picture until its pixels
   change. The C library's window already tells the two cases apart.
3. **P06, a named colour space is parsed again at every use.** A fault, counted: 285 000 instructions for each `cs` operator where
   17 000 would do. A drawing with a million of them, of which the owner has one, spends minutes there. About sixty lines.
4. **P04, the scroll that stops at each page.** Half of it needs no decision (let the view move while a page is read); the other half
   is a question for the owner, Q2806, because the read ahead's two conditions are the owner's own words.
5. **P03, a picture drawn larger than the window and moved.** The largest change of the five and the one that answers the owner's
   example. It does not trade a correct frame for a smooth one: the moved picture is the correct frame, and the measurement that
   says so is in this review.

## The findings, ranked by what a person would feel for the work it takes

| id | severity | kind | what | evidence |
|---|---|---|---|---|
| 3303-P01 | **high** | fault | a keystroke in a field, and a pointer crossing a rollover button, reread every page on the screen on the answering thread and empty two caches | counted |
| 3303-P02 | **high** | fault | the GTK and Qt windows copy every visible page into a new picture after every event | read |
| 3303-P03 | **high** | improvement | every scroll step is a whole frame made from nothing; a picture with a margin, moved by whole pixels, is the same frame | counted |
| 3303-P04 | **high** | fault and improvement | a scroll stops at each unread page; the read ahead never runs during a scroll; scrolling back rereads | counted in part |
| 3303-P05 | medium | fault | every pointer move is handled at once and costs 0.65 to 1.6 million instructions, part of it for nothing | counted |
| 3303-P06 | medium | fault | a named colour space that is not ICC-based is parsed at every `cs` and `CS` | counted |
| 3303-P07 | medium | fault | the idle sharp pass and the small page pictures throw away the window's kept frame, so the first selection or caret after a rest rebuilds the page | read |
| 3303-P08 | medium | fault | the confined GTK window blanks a page at each zoom step and takes the whole frame across the pipe after every exchange | read |
| 3303-P09 | medium | improvement | a signed document's signatures are verified on the answering thread just after page one | read |
| 3303-P10 | medium | fault | the field hit test copies the whole document's field table at each question | counted |
| 3303-P11 | medium | fault | saving one filled field copies the whole file twice and keeps it in memory | read |
| 3303-P12 | low | fault of fidelity | a fine hatch over a large area is cut at 65 536 cells; a 2 pt cell on A4 trips it | counted |
| 3303-P13 | low | improvement | a search reads its pages on the event thread, and a second search of a long document finds its cache evicted | read |
| 3303-P14 | low | improvement | the C library's window hashes every visible pixel at every drain | read |
| 3303-P15 | low | improvement | the side panel builds every row of the document at every draw and every hover | read |
| 3303-P16 | low | improvement | a Type 3 glyph is interpreted again at each occurrence: 33 000 instructions a glyph | counted |
| 3303-P17 | low | improvement | the device makes its small objects again each frame: an image page's buffers and bind groups, each group's texture | read |
| 3303-P18 | low | improvement | a large photograph is decoded whole whatever the view, and past 64 MiB again at every read of its page | read |
| 3303-P19 | low | improvement | the window's place is asked of the display server after page one and at each move with no assistive technology attending | read |
| 3303-P20 | low | improvement | a print job sends nothing until its last page is drawn; the redrawn-font search may convert a long document 18 times | read |

### 3303-P01 (high, fault) — typing in a field rereads the page

**Gesture.** A key pressed in a text field; the pointer entering or leaving an annotation with a rollover or down appearance.
**Where.** `crates/viewer-core/src/open/edits.rs:363` (`Open::commit` ends in `self.stale()`), `crates/viewer-core/src/open/interpretation.rs:32`
(`stale` drops every on-screen page's interpretation and replaceable half, clears `readbacks` and `kept`),
`crates/viewer-core/src/viewer/pointer.rs:172` (the same `stale` where the appearance under the pointer changes). The windows send the
whole value at each key (`crates/viewer-ui/src/bin/quorra/typing/keys.rs:167`) through `Viewer::handle` (`quorra/dispatch.rs:341`), which
is synchronous.
**Evidence, counted.** `gesture_cost` (this round's prototype, in the `proto` directory of its scratch) on `prefilled_f1040.pdf` page 1 (4 086
commands, 116 fields): 20 keystrokes, 20 page reads; 40, 40. `perf stat -e instructions:u`: 491.4 M at 20 keys, 931.2 M at 40, so **22.0 M
instructions a keystroke**, where opening the document and reading that page once is 39.5 M in all. The hover half is read, not counted;
ADR 0177 priced one such invalidation of its page at about 2 000 M.
**Cost now, and after.** One page read per page on the screen per key, one to four pages by the arrangement; a tagged page pays a second
read for its structure at the next pointer question (ADR 3285). After: the annotation pass alone over the kept content half, which is
what ADR 0777's seam does for a `NoZoom` page; a field's value and the pointer's state reach only that pass.
**How sure.** Sure of the path and the count. The share of a keystroke the annotation pass keeps is not measured.
**Size.** Medium: keep the content half for a page that carries widgets (`interpret_replaceable`), a lighter sibling of `stale` that
keeps `replaceable` and drops only the changed page's readback, and the census test that a replaced page is the page a full read gives.
**What it could break.** Fidelity, where a value reaches the content half: a script that switches a layer on a keystroke (that path
calls `stale` itself), a calculation that changes another page. The readback of the page typed in must still go.
**First measurement.** A counted row: page reads per `Edit::SetField` on a page of widgets is 0, and instructions per keystroke on the
form, banded. Clock 2 gives the milliseconds on the quiet machine.

### 3303-P02 (high, fault) — the GTK and Qt windows copy every page after every event

**Gesture.** Any event in `quorra-gtk` or `quorra-qt`: a pointer move, a wheel notch, a drag, a key.
**Where.** GTK: `crates/viewer-gtk/src/host/react.rs:67` (`pump` always ends in `refresh`), `:188` (`refresh`),
`crates/viewer-gtk/src/host/stand_in.rs:133` (`picture_of` builds a texture per placement), `crates/viewer-gtk/src/page.rs:87`
(`glib::Bytes::from(data)` copies, then a new `gdk::MemoryTexture`). Qt: `crates/viewer-qt/src/host/react.rs:218` (the frame flag set at
every refresh), `crates/viewer-qt/cpp/window.cpp:3935` (`borrowed.copy()`), and the paint at `window.cpp:1599` draws a straight-alpha
`Format_RGBA8888` image, which the painter converts at each paint.
**Evidence.** Read, not measured. The copy is unconditional on both sides; `Topic::Frames` already prints the bytes and the textures of
each refresh, so the count is one trace away.
**Cost now, and after.** An A4 page at twice the scale is 8 MB, fitted to the width of a 4K display 83 MB, two or three of them on
the screen: that many bytes copied, and uploaded again by the toolkit because the object is new, per event. After: nothing where no
pixel changed.
**How sure.** Sure of the copies. That GSK uploads a new texture again, and that Qt converts at the paint, are this reader's
knowledge of the toolkits and not a profile.
**Size.** Small to medium: keep the texture or the image per slot under a serial the core raises wherever it stores or writes a
raster, rebuild only when it moves, convert once in Qt (`Format_ARGB32_Premultiplied`). The C library's window already separates a
fresh frame from a moved one (ADR 2168).
**What it could break.** A page drawn in parts is written in place and must count as new each time; the address of the pixels is not
a key (ADR 2168 says why); the zoom probe's byte counts.
**First measurement.** A counted row from the trace: bytes into textures for a pointer move over a still page is 0.

### 3303-P03 (high, improvement) — a scroll step is a whole frame; a moved picture would be the same frame

**Gesture.** Scrolling over a page that takes more than a refresh to draw. This is the owner's example and is given its share here.
**What the design does.** The window keeps the last frame it rendered, at the window's size (`crates/viewer-device/src/stale.rs`,
`Settled`), and up to eight whole pages at 512 pixels. A view change asks for a new frame of the window; raster encodes the page again
for it, since a kept encode survives no change of transform (`raster/crates/raster-gpu/src/retained.rs:218`, the table: a scroll of
whole pixels is re-encoded). While that frame is out, a refresh that would be missed shows the last frame moved, with the strip the
scroll uncovered filled from the 512-pixel page. Three things follow, and they are what a person sees:
- the uncovered strip is blurred until the frame lands, at every step, because nothing sharp exists outside the window;
- the frame that lands was drawn for a fractional scroll offset, while the stand-in was snapped to whole pixels
  (`crates/viewer-device/src/stale/placement.rs:269`), so the text can move by half a pixel as the frame replaces the stand-in, and
  a glyph's place in the atlas (kept by sixteenths of a pixel) is seldom the one the last frame used;
- on a page whose frame costs several refreshes, most refreshes of a scroll carry a stand-in (ADR 0386 counted 15 renderings in 524
  refreshes on the owner's document).
A viewer that feels smoother on such a page draws tiles around the window once and lets the scroll move them.
**Evidence, counted.** `scroll_shift` (prototype) draws a 1600 by 1000 window of a page at twice its size, the same view 96 pixels
further down, and compares:
- ISO 32000-2 page 101, atlas lane: **0 of 1 446 400 pixels differ** between the first frame moved by 96 rows and the frame drawn
  there. Compute lane (the lane a moved view takes on a hardware adapter, ADR 0700): 32 pixels differ, by 1 level.
- `22060_A1_01_Plans.pdf` page 1, atlas lane: 20 of 1 446 400 pixels differ, by 1 level.
- every moved frame is encoded again (`encode_source: Encoded`) and hands the device 271 196 bytes (text, atlas lane), 6 096 356
  (text, compute) or 2 082 212 (plans) for a view that shares nine tenths of its pixels with the last one;
- a frame half as tall again holds 2 813 commands where the window's holds 2 041 and hands over 638 296 bytes for 464 504: **1.38
  times the work for 1.5 times the area**, and it covers 500 more rows of scroll.
`crates/render-raster/src/tiles.rs` already rests on the same property for the correctness gate: a tile is the page under a whole-pixel
translation.
**The proposal.** (a) The scroll origin is a whole number of device pixels in the frame as it already is in the stand-in; where a
fractional page lands is one of the places CLAUDE.md names as a documented choice. (b) The page texture is drawn with a margin in the
direction of travel, and a scroll inside it presents that texture moved: a correct frame at the cost of a present. (c) A new margin
frame is asked for before the margin is used up; at rest the view is drawn at its own place, which also settles the one-level pixels.
This does not reopen what ADR 0386 section 3.3 records the owner as declining: the frame is not deferred, more refreshes carry a
correct one.
**Cost now, and after.** Now: one frame of the page per step, or a stand-in. After: about 1.4 frames per margin, then presents.
**How sure.** Sure of the counts. Not measured: the margin's cost on the compute lane for a heavy page, the texture memory (a margin
of half a window is half a window's pixels more), and how the price prediction of ADR 1831 reads a larger target.
**Size.** Large: the scroll's snap in `viewer-core`'s layout or the window's surface, the margin in the render thread's job and
target, `Stale`'s plan (a moved exact picture is not an approximation and must not be traced as one), the sharp pass at the new size.
**What it could break.** Fidelity by one level in a few pixels in 100 000 until the view rests, where the lane is not exactly
invariant under a whole-pixel move: either that is accepted as ADR 1758 accepts it between strips, or the margin frame takes the
lane that measured 0. Memory. The rule that a stand-in is never the last word stays: at rest the view's own frame is drawn.
**First measurement.** A test that a frame moved by whole pixels equals the frame drawn there, per lane, on the corpus (0 pixels, or
the stated level); then a counted row: frames encoded per 1 000 rows scrolled. Clock 1 gives the times.

### 3303-P04 (high, fault and improvement) — the scroll that stops at each page

**Gesture.** A scroll down, or back up, a continuous arrangement; a zoom or a resize that brings a page on.
**Where.** `crates/viewer-host/src/loading.rs:772` and `:790` (`may_turn` includes `Scroll`, `Zoom` and `Resize`),
`crates/viewer-ui/src/bin/quorra/dispatch.rs:276` (a command that may turn waits behind a read that is out, and every command after
it), `crates/viewer-ui/src/bin/quorra/surface.rs:147` (no frame while a read is out, ADR 2360 item 4),
`crates/viewer-ui/src/bin/quorra/dispatch.rs:146` and `crates/viewer-core/src/viewer/read_ahead.rs:7` (the read ahead starts only where
the loop rests and any command cancels it, ADR 4227, the owner's conditions in A1203).
**Evidence.** The path is read. Counted with the tree's own `wheel_cost` on ISO 32000-2 from page 101: of 400 ticks down, 12 read a
page; of 400 back up over the same pages, **12 read a page again**; the other ticks cost microseconds. Each of those 24 ticks is a stop
of the length of one page's read, in which the winit window shows nothing new and moves nothing. ADR 8365 states the wait as a
consequence and did not price it for a scroll in progress.
**Cost now, and after.** Now: a stall of one page read at every boundary, and none of the cores read the next page meanwhile. After:
(1) the view goes on moving over the pages already read while a read is out, the unread page shown from its small picture or as
ground; (2) the read ahead survives a command that leaves its page wanted and may start during a scroll for the page ahead in the
direction of travel (Q2806); (3) more than one page just left is kept inside the memo's budget, so a scroll back finds them.
**How sure.** Sure of the mechanism. The length of the stall is a clock (clock 3).
**Size.** Medium for (1), small for (2) once answered, small for (3) (ADR 4228 set the cap at one page and priced it for a turn, not
for a scroll).
**What it could break.** The order of commands behind a read (ADR 2344's reason: two reads at once on the same cores); a frame that
shows ground where a page is being read must say so in the trace. Toolkit windows, the confined worker and the C library have no read
ahead at all (ADR 4227's consequences): they owe it under `doc/todo/30`'s rule that the hosts stay level.
**First measurement.** A counted row: over a scripted scroll of a continuous document, ticks that find the page they uncover unread,
and presents withheld while a read is out.

### 3303-P05 (medium, fault) — every pointer move is handled, and each costs a million instructions

**Gesture.** Moving the pointer over a page.
**Where.** `crates/viewer-ui/src/bin/quorra/window.rs:351` (each `CursorMoved` is dispatched), `crates/viewer-core/src/viewer/pointer.rs:79`
(`position_at`, a pass over every placed glyph, computed for every move and read only by a press or a drag), `:301` (a drag raises
damage for the whole viewport whether or not the selection moved).
**Evidence, counted.** `gesture_cost move`: **0.65 M instructions a move** on ISO 32000-2 page 101 (two pages on the screen, no
field), **1.58 M** on the tax form's first page. The first move after a page is drawn also pays the page's deferred structure read
(ADR 3285): the worst event of each run was 40 to 75 ms even under this load's noise.
**Cost now, and after.** A mouse reports 125 to 1 000 moves a second; at 1 000 that is 0.65 to 1.6 G instructions a second on the
thread that presents. After: one pointer command per refresh (the last position wins), no glyph pass on a plain move, damage only
where the selection changed.
**How sure.** Sure of the counts; which part of the 1.58 M is the annotation walks and which the glyph pass is not split.
**Size.** Small. **What it could break.** ADR 0424's order (the anchor is found before an appearance change drops the list); a press
must still see the position of its own event, so only moves are merged.
**First measurement.** Instructions per `Pointer::Moved` on the two pages, banded; pointer commands handled per refresh is at most 1.

### 3303-P06 (medium, fault) — a named colour space is parsed at every `cs`

**File.** Output of InDesign, Illustrator or a CAD program that names a Separation, DeviceN, Indexed or Lab space before each object.
**Where.** `crates/pdf-model/src/content/colour.rs:519` to `:552`: the remembered-space table is asked first, and only an ICC-based
space is ever put in it (`stated.is_icc_based`), so every other named space goes through `ColourSpace::parse_under` at each operator:
its tint transform unpacked or compiled, its boxes allocated.
**Evidence, counted.** `callgrind_interpret` under `perf stat` on synthetic pages (written by `gen.py` of its scratch): N times
`/CS1 cs 1 scn x y 2 2 re f` with `/CS1` a Separation whose tint transform is a sampled function of 1 024 entries: 5.71 G instructions
at N = 20 000 and 11.66 G at 40 000, **285 000 an operator**. The same marks with `/CS1` naming DeviceRGB: 0.21 G and 0.70 G, 10 000
to 17 000 an operator. ADR 1813 found the same shape for ICC-based spaces on the owner's drawing (1 288 210 `CS` operators) and
remembered those alone.
**Cost now, and after.** At that drawing's count a Separation space would cost about 370 G instructions; after, the control's cost.
**How sure.** Sure. **Size.** Small, about sixty lines: key the parsed space as the raster cache keys an image, by the object, the
resource entry and the group's identity, which answers ADR 0288's reason for remembering ICC only.
**What it could break.** A default space or a named base read from the resources: the key must hold the resource entry. The initial
colour must still be set through `take_colour_space`.
**First measurement.** A counted row on the synthetic page at N and 2N: instructions per `cs` within a band of the DeviceRGB control.
The control itself grew from 10 600 to 17 400 an operator between 20 000 and 40 000 and stayed there at 80 000; this round did not
find why, and the build round's callgrind will.

### 3303-P07 (medium, fault) — the idle passes throw away the window's kept frame

**Gesture.** Resting on a page, then selecting text, clicking into a field, or opening the find bar.
**Where.** `crates/render-raster/src/present.rs:1279` (`render_page_only` draws through the window's own page slot),
`crates/viewer-device/src/renderer/retained.rs:131` and `renderer/sharp.rs:129` (the small page pictures and the sharp pass, both
drawn through that slot when the thread is idle, `renderer/thread.rs:300` to `:365`). A slot keeps one encode, so each idle draw
replaces the window's, and the next frame of the unchanged view is built again where it would have been replayed.
**Evidence.** Read. ADR 0443 measured the pair on its witness: 82.0 ms for the frame after a small picture against 1.9 ms as a replay,
and ADRs 0443 and 0699 record it as a cost taken. The idle build of ADR 2134 restores the encode only where a walk culled a line.
**After.** A slot of their own for idle draws, sharing the page lane's resources, its encode dropped after the draw. **Size.** Small
to medium. **What it could break.** No pixel; the device section's release order (`present.rs:316`), and memory for a second slot's
scratch. **First measurement.** A counted row: after a rest long enough for the idle passes, the first chrome-only frame is a replay
(`encode_source`), on the three page classes of `frame_budget`.

### 3303-P08 (medium, fault) — the confined GTK window blanks on zoom and resends its frame

**Where.** `crates/viewer-gtk/src/confined.rs:1931` to `:1966` (a page that crossed as marks becomes `Content::Drawing` when its
target changes, and its old pixels are dropped), `:2120` (only `Content::Pixels` is shown), `crates/viewer-gtk/src/confined/courier.rs:179`
(`Query::Frame` after every batch), `confined.rs:1977` and `:2123` (every slot's texture built again).
**Evidence.** Read. **Cost.** Each zoom step, and each resize under a fit mode, shows nothing where a page is until the host's draw
lands; most pages cross as marks (ADR 0607). A page that crossed as pixels crosses whole again after each exchange. The in-process
windows show the last frame scaled at once (ADR 1843). **After.** The last raster kept and shown scaled while the draw is out
(`viewer_host::stand_in`), and a per-page answer that says the page is the one last sent. **Size.** Medium. **What it could break.**
A picture of ink that an edit has changed (`Retained` already keys on the ink); the pipe's codec and its price per byte (ADRs 2256,
2017). **First measurement.** Bytes across the pipe for a scroll step over a still page, and frames with no picture of a page that
had one.

### 3303-P09 (medium, improvement) — signatures verified on the answering thread after page one

**File.** A large PAdES-signed document. **Where.** `crates/viewer-core/src/viewer/scripts.rs:63` (the first `Presented` calls
`report_the_document`), `crates/viewer-core/src/viewer/navigation.rs:84`, `crates/viewer-core/src/open/deferred.rs:77` (`about`, a
`OnceLock` filled where it is first asked), which digests each signature's byte range and builds its chain. ADR 2969 moved this behind
the first frame so page one waits for no digest; it is still inside `Viewer::handle`.
**Evidence.** Read. **Cost.** The file's length hashed once per signature on the thread that answers the first scroll. **After.** The
report made in `Preparation` (`crates/viewer-core/src/open.rs:1794`), which already runs on a host's thread with the document, and
sent when it lands. **Size.** Medium: the trust policy and the fetched revocation material cross to it. **What it could break.**
The report's place among the first frame's events, and tests that expect it in that batch. **First measurement.** Bytes digested
inside `handle` for `Command::Presented` on a signed fixture: 0.

### 3303-P10 (medium, fault) — the field hit test copies the document's field table

**Gesture.** A click, and every key typed (`quorra` asks `Query::FieldAt` at each, `quorra/typing/aiming.rs:34`, `:103`, `:172`).
**Where.** `crates/pdf-model/src/view/field_tree.rs:120` (`listed.walked.clone()` before the match, for every arm) and
`crates/pdf-model/src/view/fields.rs:1583` (`named` turns the whole table into a map of every widget to answer for the few under the
pointer). **Evidence, counted.** `gesture_cost fieldat` on the tax form: **0.74 M instructions a question** with 116 fields on the
page; the work grows with the document's fields, not the page's. ADR 4458 took one copy of the table per page asked; this is one
per event. **After.** A lookup. **Size.** Small. **What it could break.** A widget two names reach: the page's own recovered roots
decide today (ADR 4458's tie rule) and must still. **First measurement.** Instructions per `FieldAt` on a synthetic form with F and
2F fields elsewhere in the document: flat.

### 3303-P11 (medium, fault) — saving one field copies the whole file

**Where.** `crates/pdf-syntax/src/write.rs:454` (`document.bytes().whole()`, which reads a file on disk whole and keeps it,
`crates/pdf-syntax/src/file.rs:357`) and `:479` (`original.to_vec()`); `crates/viewer-core/src/event.rs:199` (`Event::Saved` carries
the whole file); `crates/viewer-host/src/saving.rs:288`, `:390`, `:523`; `crates/pdf-transform/src/update.rs:414` (the written file
opened again from one more copy). **Evidence.** Read; the field save's road into `write.rs:443` was confirmed at its two ends and
not line by line. **Cost.** Twice the file in memory during a save and once for the rest of the session; in the confined windows the
whole file crosses the pipe. **After.** The writer hands back the appended section and the prefix's length; the host copies the
prefix from its own descriptor. **Size.** Medium (the event, the confined wire, two writers). **What it could break.** The check
that the prefix is the file that was opened (ADR 4039) must stay as a length and identity check. **First measurement.** Bytes
allocated by one save of a field in a 300 MB fixture, and bytes across the confined pipe.

### The low findings, each in a few lines

- **3303-P12, a fine hatch is cut.** `crates/pdf-model/src/content/pattern/repeat.rs:173`, `MAX_TILE_COPIES = 65 536`. Counted on a
  synthetic A4 page filled with a one-rectangle tiling: 8 132 commands at an 8 pt cell, 31 800 at 4 pt, **65 481 at 2 pt, where the
  page wants about 125 000**, and 65 073 at 1 pt. The cut is said aloud, and ADR 0828 measured it and kept the bound on two documents
  whose cut ink was a pale wash. What is new is a witness where half the hatch is absent. The remedy ADR 0828 priced (a paint
  carrying the cell and its lattice) stands as priced; this is reported for the wrong page, not for speed.
- **3303-P13, the search reads on the event thread.** `crates/viewer-ui/src/bin/quorra/window.rs:549`: one page per turn of the loop,
  each read inside `handle`. A heavy page holds input for its read. ADR 0260 declined reading in parallel for its memory; one reading
  thread, as a turn has, was not priced. And `crates/viewer-core/src/readback.rs:169`: least-recently-used eviction under a sweep
  evicts each page just before the next search wants it, once the document's text passes the 4 MiB budget.
- **3303-P14, the C library's window hashes its pixels.** `crates/viewer-ffi/src/window/repainted.rs:150`, at every drain, pointer
  moves included; ADR 2168 measured 6.3 ms per 32 MiB. P02's serial is the key it needs.
- **3303-P15, the side panel builds every row.** `crates/viewer-ui/src/chrome.rs:1615` and `:1675`: a `String` and a row for every
  page of the document at each draw, scroll and hover, before the rows off the screen are skipped. Felt at tens of thousands of pages.
- **3303-P16, a Type 3 glyph is interpreted at each occurrence.** `crates/pdf-model/src/content/text/type3.rs:68`. Counted: 669.6 M
  instructions for 20 000 shows of one glyph and 1 336.9 M for 40 000, **33 000 a glyph**, with two strings formatted per glyph before
  anything is drawn. ADR 0018 names the cache and nothing has built it. Beside it, a `q` after a `Tf` and an Indexed space costs
  7 700 instructions against 6 400 plain (`content/run/machine.rs:248`, ADR 4488): counted, and small.
- **3303-P17, small device objects made each frame.** `raster/crates/raster-gpu/src/device_objects.rs:3` (an image page's 36 buffers
  and 34 bind groups, 13 to 14 % of a repeat frame, decided in ADR 8802 and not built), `device/binds.rs:118` (a buffer and a bind
  group per composite), `layers.rs:111` (a group's texture is made each frame; ADR 0040 measured a larger texture serving a smaller
  plan at 0.06 ms and declined it, and a pool kept across frames was measured only when every layer was target-sized, ADR 0035).
- **3303-P18, a large photograph.** `crates/pdf-model/src/image.rs:97` and `content/document_memo.rs:222`: decoded whole whatever the
  scale, and a raster past the 64 MiB memo is decoded again at each read of its page. A decode at a reduced scale changes pixels
  against the oracle and is not proposed here; keeping the one most recent raster past the budget changes none.
- **3303-P19, the window's place.** `crates/viewer-ui/src/bin/quorra/access.rs:226`: two round trips to the display server after the
  first present, at each resize and at each `Moved`, with no assistive technology attending (`Bridge::attended` exists). ADR 0228
  measured 1.8 to 3.2 ms for the pair.
- **3303-P20, two long jobs.** `crates/viewer-host/src/print_route.rs:619`: the spool is submitted once, after the last page
  (ADR 9678 bounded its memory, not the wait for the first sheet). `crates/pdf-archive-convert/src/redrawn.rs:63`: up to 18 whole
  conversions bounded by count where the rounds beside it are bounded by bytes (ADR 9901).

## What is good and must be kept

- **One frame in flight, and the newest view wins.** `Window::ask` declines while a frame is out, `superseded` and `abandon` take a
  frame back, and the processor's draw is interrupted. No queue of frames nobody will see was found in any window.
- **A stand-in is always one resample of a real frame**, never a chain, and a scroll's is snapped so text stays text.
- **Nothing grows with the page count on a turn or a scroll**: the layout is placed from an anchor over at most eight rows, a page is
  found through `/Count` and the notes of ADR 9985, the cross-reference table is read lazily, an object stream is expanded once.
- **The launch path defers what page one does not need**: the outline, the page indices and the labels go to `Preparation`; the
  sandbox worker, the machine's font list and the accessibility bridge start at first use; the device's warm-up waits for the first
  frame; no pool is built.
- **Idle work waits out its own length before it starts** (ADR 1289), so a pass that cannot be taken back is never begun in a pause
  shorter than itself.
- **Every cache has a byte bound and an eviction**, and their sum is about 200 MiB: decoded streams 4 MiB, fonts 4 MiB, rasters and
  profiles 64 MiB, readbacks 4 MiB, the atlas 8 MiB, the device's resources half its budget.
- **The processor's rasteriser pays for a group by the group's window**, builds a clip's mask once per strip, and bounds its replay at
  1.25 times the list.
- **The counted rows.** A merge is judged by instructions and bytes, which is why this round could measure at all on a loaded machine.

## Looked at and found sound

The lane choice and its refusals (`viewer-device` `lanes.rs`: a refusal is remembered per pages and magnification and costs one
attempt); the tile price (`compute/price.rs`: arithmetic per tile); the graphics lock (tests only; no lock across a shipped frame);
culling to the window (ADR 1841); the pooled page and chrome textures; the resource caches' identity keys, which no gesture defeats;
the object cache, whose clones share their allocation; the decoded-stream cache's lock (not held over a decode); the continuous
layout; the field table's memo (ADR 4458) apart from P10; the find's step and its cancel; the print spool's bound; the converter's
single content walk per check and its carried streams; the validator's shared survey; signature digests streamed a window at a time.
The object cache and the expanded object streams never shrink (`crates/pdf-syntax/src/document.rs:186`, `:190`): they grow to the
document and no further, ADR 8936 says why they cannot evict, and nothing in a window reads `bytes_expanded`; a figure for a
2 000-page session is owed, and it is not a finding.

## What was measured and what only read

Measured, as counts: P01 (page reads and instructions per keystroke), P03 (pixels that differ after a whole-pixel move on two pages
and two lanes, bytes and commands of a moved frame and of a frame with a margin), P04 (ticks that read a page, down and back), P05,
P06, P10, P12, P16. Read at the lines given: P02, P07, P08, P09, P11, P13, P14, P15, P17 to P20, and the hover half of P01. Nine
readers (subagents) swept the areas and every finding above was then read at its lines by this round, except P08, P13's second
half, P14, P17 and P20, which stand on the reader's lines and the ADRs they name.

## The clocks, for the quiet run

The scripts in the `clocks` directory of its scratch, most telling first, about 26 minutes in all after one build of about 25 minutes that is outside
the timing: `1.sh` (6 min, P03: a first, a moved, a repeated frame, and a margin, on two pages and two lanes), `2.sh` (3 min, P01,
P05, P10: a keystroke, a pointer move, a field hit test), `3.sh` (4 min, P04: the tick that reads a page), `4.sh` (10 min, the frame
budget of `tools/state.sh frame` the findings are read against), `5.sh` (3 min, P06 and P16: the synthetic pages in seconds). Each
script's head says which answer confirms and which refutes its finding.

## What was not looked at

Windows and macOS hosts, and the Metal path beyond what `raster` shares; the XFA layout and the script worker; the media worker;
the converter beyond its pass structure; `pdf-transform`'s split, merge and optimise; `render-gpu`; fuzz targets; the processor
window (`--cpu`) frame by frame; resize beyond `doc/todo/47`; the device's memory high-water over a session; a real window driven
by hand (no input can be scripted into `quorra` here, and `Xvfb` states no refresh rate), so no cadence was observed, only what the
code does per event. No clock was taken.
