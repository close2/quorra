# Road B — ship the confinement and let the OS hold the bounds

Status: **open, and one thing is left: moving the three established windows onto the boundary.**
The confinement ships in one window. `quorra-confined` takes every page from `pdf-view-worker` on
both payload arms — a frame carries a page's pixels or its marks, and the worker never draws marks
it sends — and presents them through the device. Escape there ends the worker and takes the
drawing thread back by `pdf_render::Interrupt`, without blocking (the key is the abort in all four
windows, ADR 0729); and a breach is answered by refusing the page and restoring the reader's view in a
new worker. `viewer-gtk` has the same boundary behind `--confined`, off by default (ADR 5005),
for pages alone; `quorra`, `viewer-gtk`'s default window and `viewer-qt` still interpret in process, so
the counting bounds this road would relax still stand, and the confined window's bring-up and
present cadence on the real adapter wait for the owner's session. ADR 0633 is the tier change, 0650
and 0657 the stoppable draw, 0713 and 0725 the window, 0734 and 0737 the refusal.
Priority: 15 — the second road of [`10`](10-bounds-that-cap-size.md), whose §5 table prices all
four and whose §6 binds whatever lands here
Witness: **a large ordinary document**, rebuildable — a valid one-page file padded to a stated size
with a stream nothing refers to, which is the shape `examples/confined_page` builds in memory.
Bomb B, rebuildable from `doc/todo/10` §2's description, is what the ceiling *used* to be for and
no longer is; `tmp/Entwurf.pdf` for the ordinary-document side is **not in the repository**.
Instrument: `VmPeak` from `/proc` against `INTERPRETER_ADDRESS_SPACE_LIMIT` — the counter
`RLIMIT_AS` actually compares against. `cargo run --release -p viewer-confined --example
confined_peak -- <file.pdf>…` is that instrument, and it is load-immune.
Clauses: none — this is an architecture decision, not a clause reading. `CLAUDE.md` principle 3 is
the standard it answers to.
Code: `crates/viewer-confined/src/{lib,worker,protocol}.rs`,
`crates/pdf-sandbox/src/lockdown_linux.rs`, and whatever host takes the tier change
Blocked on: nothing technical — but see [`34`](34-sandbox-the-interpreter.md) §2, which is the tier
question, and [`35`](35-confinement-off-linux.md), which is why it is Linux-only

## Why second rather than first

`doc/todo/14`'s road removes the allocation; this one survives it by handing the bound to the
kernel. Taken in the other order, this road's ceiling would still be the thing standing between a
1.85 MB file and the machine — and a ceiling breach is a kill, which is the bluntest answer in
`doc/todo/10`. Taken after it, the ceiling becomes a backstop for what streaming does not cover
(the font, image and profile paths that are read whole by design) rather than the primary defence.

**That prediction is now measured rather than argued** (ADR 0597). Bomb A and Bomb B, in the
confined worker, move `VmPeak` by **nothing at all** — the peak is reached during start-up, at 3.5%
of the ceiling, and neither bomb passes it. So what the ceiling is for has moved from *catches the
bomb* to *catches what we have not thought of*, which is a different and still-good argument, and
it is the one to make when this item is next picked up.

---

*What follows was `doc/todo/10` §5.1's B section and moved here whole when the owner chose the
order, so that the argument lives with the item.*

Make `viewer-confined` the viewer's actual path (`doc/todo/34` is written for it), then relax the
counting bounds hard: keep the cycle guards and the decode bounds, drop the size caps. The ceiling
becomes the memory answer, the `Canceller` the time answer, and the host offers "this is taking a
while — stop?" backed by a kill the document cannot decline.

- **For**: it is the owner's "maybe that's now up to the OS", answered *by* the OS. Already built,
  already verified against the kernel rather than the source. Cancel measured at about a
  millisecond. Principle 3's other half finally reaches the program.
- **Against**: it is a **tier change**, and moving `viewer-ui` onto this boundary is a change of
  tier rather than a switch (`doc/PLAN.md` section 6) — page one would go through a pipe.
  Linux-only (`doc/todo/35`).

**Two of those objections have since been answered, each by a different round.** The original ended
"and the 4 GiB ceiling is currently *smaller than* what one 2 GiB stream can demand" — true while
`filter::inflate` doubled past its own bound, and answered by ADR 0354. And "a ceiling breach
arrives as `WorkerDied { detail: "killed by signal 6" }`, indistinguishable from a crash" was
answered by ADR 0597, which found it was in fact *worse* than that: see below.

## What ADR 0597 carried out, so that a round taking this does not redo it

- **A ceiling breach is not a crash.** The worker derives a message budget from its own ceiling —
  every term read or measured, `doc/todo/10` §6's first rule — and refuses a document it cannot
  hold *before* the first byte is read, in a sentence naming the size, the ceiling and the budget.
  It reads past the message rather than closing, so **the worker survives the refusal with whatever
  it had open**, which is why the "worker restart plus document re-open" this item used to ask for
  is not owed for that population. For a worker that does die, both confined windows start another,
  open the document again and send it the edits its predecessor was sent (ADR 9821).
- **The open path held three copies of the document** and now holds two, because the frame buffer
  was alive across the work for no reason. `VmPeak` was the worker's start-up size plus exactly
  three times the document's length; it is now plus twice.
- **The worker's own last words reach the host.** Its standard error was *inherited*, and
  `RLIMIT_FSIZE` is 0 — so on any host that logs to a file the worker was killed by `SIGXFSZ`
  before it could print the one line explaining itself, and the host was told the wrong cause. It
  is a pipe now, drained on a thread, echoed onward and carried in `WorkerDied`.
- **The tier change has its number**: page one through a pipe, both arms in one sitting, in ADR
  0597's last table.

## The window on this boundary, which a round starts from

**A window on this boundary exists**: `quorra-confined` (in `viewer-ui`, ADR 0713 for why
there), the smallest complete host — open, arrange, turn, scroll, zoom, report, abort — with
everything outside that scope refused by name. **That scope includes §7.6.4.1's prompt** (ADR
0718): an encrypted document was the one
refusal standing in front of *open* itself, and the prompt is the shared card and the shared
policy, with the password crossing into the confinement inside `Command::Open` — the direction
argued in that ADR, not an accident. Both payload arms reach its screen: rasters are
placed as they arrive, marks are drawn by `render-cpu` on `viewer_host::drawing`'s thread, which
became generic over its request (`DrawRequest`) because a confined host cannot hold a
`RenderToken`. **The cancel path is proven from a host**: Escape kills the worker and interrupts the in-flight draw, without blocking, driven under `Xvfb`
on the amplification fixture.

What that sharpens rather than closes: the three *established* windows still interpret in
process, so "make `viewer-confined` the viewer's actual path" now means moving them — their
panels already have owned `Reply` counterparts for every answer, and the page path has a working
model to copy. **The confined window presents through the device** (ADR 0725): the marks as they
crossed, the worker's rasters wrapped as one-image lists, the interruptible drawing thread kept
for the frames the device refuses, and the `Arc` identity of an unchanged page now surviving the
pipe, without which every host-side scene and drawing cache misses on every scroll. What Xvfb
cannot measure is owed rather than guessed: the window's bring-up and present cadence
on the **real adapter** need the owner's session — Xvfb's llvmpipe numbers are in ADR 0725 as
illustration only — and the device lane's coverage choice stays quorra's default until such a
measurement asks for more.

## The GTK window on this boundary, behind `--confined`

`quorra-gtk --confined` is the ordinary window, `viewer_gtk::Host`, over `Seat`'s confined side: each
document has a worker of its own, this machine's fonts are lent (`--no-machine-fonts` turns that off), and a
missing worker is an error that is said (ADR 11640). What a command caused is heard at a later turn of the
window's loop, and an act made out of an answer waits for it, while what is drawn stands as it was last said (ADRs 11641, 11642). `tools/drive-windows.sh --confined`
drives it with the ordinary window's steps, and `QUORRA_TESTS_CONFINED=1` runs the crate's suite over workers.

**The former window stands under `--former-confined-window`** until a round of its own takes it away. It is
`viewer_gtk::ConfinedWindow` (ADR 5005): this process reads no byte of the
document, pages come from `pdf-view-worker` on both payload arms, the exchange runs on a courier
thread so GTK's never waits on the pipe, Escape kills the worker and takes the drawing thread back,
and a worker killed mid-page is replaced at the reader's view by `Resuming`. The marks that cross are
offered to the graphics device's read-back lane before the drawing thread, as the default window's
pages are (ADR 5023: `PageLane` and `ReadBack` generic over `DrawRequest`). Its tests drive it through
GTK under `Xvfb`, the breach with `SIGKILL` and the device on the adapter the environment selects.
**The window asks a viewer that may be behind the pipe** (ADR 5069):
`viewer_host::answering::Answering` has `Viewer::query`'s signature, the in-process viewer answers it itself and the confined window
answers it from `Heard`, the answers its courier asks for in the same exchange as the frame. The
chrome layer's questions, the copy's guard and the search's sentences are written once against it
in `viewer-host`, and on it the confined window selects all (Ctrl+A), draws the selection, copies
(Ctrl+C) and finds (Ctrl+F). **The pointer is on it** (ADR 5101): a move, a press, a drag and a
release go to the worker's viewer as `Command::Pointer`, the pointer's last point travels with each
batch and the courier asks `LinkAt`, `TextAt` and `FieldAt` about it in the same exchange, so a drag
selects, a link is followed — a URI at the reader's `--links` level, through the in-process
window's decision and question (ADR 5102) — the cursor is `viewer_host::Under`'s, and a click on a
field names it. **It asks for a password and follows the fragment** (ADR 5103): §7.6.4.1's prompt is
the GTK window's own, the password crosses inside `Command::Open` and is kept for a restart, and
Annex O's fragment reaches the first open. **It fills fields and opens popups through the worker**
(ADRs 5141, 5142): the courier asks `Fields` and `Popups` with each exchange, the in-process window's
own controls (`controls::build_all`, `controls::place`) stand over the widgets the answer names and
send its commands, §12.5.6.14's windows the worker's viewer opened on a click are shown in a layer
of their own; a press on a control is told to the worker's viewer too, so a widget's `/AA` `/D` and
`/U` run there, and a note's window takes the in-process window's editor (ADR 5165). **It holds a
second document in a worker of its own** (ADR 5166): a strip of tabs, Ctrl+O, Ctrl+Tab and Ctrl+W,
the device's lane with the front tab. **It saves** (ADR 5167): the worker sends the update's bytes,
the language question is the in-process window's, and this side writes the file beside the
document. **It shows the panels of one answer** (ADR 5189): the panel's key asks for §12.3.3's
outline, §8.11.4.3's layers, §12.4.3's threads and §14.3.3's properties with the next exchange,
and their rows are `viewer_host::panel::rows`', the in-process window's; §12.3.4's page list asks
for a row when GTK binds it, the row is `Busy` until the next exchange brings the worker's label and
`/Thumb` for that page, and it is then `viewer_host::page_entry`'s row read from those answers (ADR
5294). **It opens a file the
document names on this side** (ADR 5190): `Event::NeedsFile` is decided at the reader's
remote-documents and import levels by the in-process window's functions, this process reads the
file and the worker is given its bytes as `Command::Supply`; a remote go-to's document replaces
the tab's in its worker, and the tab names it. **It publishes §14.7's reading** (ADR 5214):
`viewer_accessibility::Reading::of` over the worker's answers, asked with the exchange after the
page, the viewport or the tree moved, through the in-process window's bridge; a client's click is
decided by the worker's `FieldAt` at its point. **It prints** (ADR 5261): the grant brings `Preferences` and every
page's `PrintSize` with it, the dialogue is the in-process window's (`run_the_print_dialogue`), the
job's hold is the worker's losses counted on the courier's thread at the first deferred `draw-page`
with no display list kept past its count, a refusal cancels and *then* finishes the deferred page —
GTK 4.18.6 reads its cancel only once that page is finished and then sends nothing — and each page's
marks cross and are drawn on this side. What a type 1 shading's programs met while this side drew a
page, for the screen or the printer, is not asked: that record is the worker's interpretation's.
**It lists, previews and extracts §7.11.4's embedded files** (ADR 5301): the panel, a §12.3.5
collection included, is `viewer_host::panel::files_panel` over a listing both sides implement,
Table 155's compressed size crosses with each file, a preview is asked per key in the next batch, and
`Event::Extracted` is written beside the document by the in-process writer; Table 45's checksum is the
worker's viewer's to check. **It hands a launched file that is not a PDF to this machine** at the
reader's launched-documents level (ADR 5302), and **it fetches Annex O.4's import named by a URL** at
the submissions level, answered as `Command::Respond` (ADR 5303). **It opens a document on the panel
it asks for** (ADR 5317): Table 29's `/PageMode`, or a §12.3.5 collection whose `/View` is not `H`, by
`viewer_host::panel::Tab::at_opening`, asked once page one is on the screen; the in-process GTK window reads the same rule from the
answer its panels are built from (ADR 5333). **It opens §O.2.1's `ef` in a
tab of its own** (ADR 5318), from the extracted bytes held on this side, at the embedded-documents level. **It plays
§13.3's sound** (ADR 5334): `Event::Media` is decided at the reader's media-files level by the
in-process window's `handing_here`, played by the in-process window's `viewer_host::sound::Sounds` —
`pdf-media-worker` confined, the `quorra-sound` helper — or handed through the desktop portal, a
rendition's stop, pause and resume reach the sound, and Escape stops a sound first. **It shows a
clip's pictures and §13.4's poster** (ADR 5357) by the in-process window's own functions, which
`viewer_gtk`'s `ShowsPictures` lends both windows: `viewer_host::video::Pictures` decodes in
`pdf-media-worker`'s confinement, the picture, its controller bar, the posters and the floating or
full-screen media window are held up as in process, and the rectangle `Query::Screen` answers is asked
by the courier in the same exchange as the frame for each annotation a picture or poster is over.
**A document's scripts run in the in-process window's runner** (ADRs 5382, 5397, 5398): the level
crosses as a command, the worker's viewer holds a relay per document, each run and each question call is
a frame the courier answers with the runner `viewer_host::scripting` made, and *ask*'s question and a
script's `app.alert` and `app.response` are put in the in-process window's dialogues; a relay that has
asked for no run answers the viewer's polls itself (ADR 5416), and so does one whose runner the window
says holds nothing, with each answer (ADR 5447); a script's beep and console requests are sounded and said
by the in-process window's functions (ADR 5445). **A restriction's *ask* is the in-process window's
question** (ADR 5446): `Event::Asking` is put in `question_window` in `viewer_host::asked`'s words, and the
answer crosses as `Command::Answer`, a `no` said by name. **It converts for the archive and writes a
copy encrypted afresh** (ADRs 5413, 5414): Shift+A, the in-process chooser and Shift+Escape's stop, the
worker's grant converted in `quorra-transform-worker` over this side's copy of the file, and the
worker's refused update offered in the in-process chooser and its copy written beside the document; a
worker's update is written only where it extends the file (ADR 5415).
**A form's scripts run in the window's runner against the worker's form** (ADR 5501): an XFA form's
script crosses as a run on the same frame, and while it runs the window's runner asks the worker's
form `pdf_model::xfa::FormAnswers`' three questions — the containers a path names, a container's
value, an assignment — each answered from the form in the worker, so the form never crosses. A batch
crosses at once whatever level is held: the worker's link holds the commands written ahead of a
call's answer for its reader (ADR 5486).

**`--confined` is off by default.** What follows, in this order: the former window goes, `viewer-qt` and
`quorra` follow on the same `viewer-host` work, `--confined` becomes the default, and only when all three are confined does `doc/todo/10` §6 let the counting
bounds relax.

## What a round taking this still owes

- **The tier change itself is carried out** (ADR 0633), and what it still owes is one thing rather
  than the three ADR 0626 §6 listed. Those three were not independent — which host rasterises
  decided what the reply carries, which decided what breaks, which decided when `MAGIC` moves —
  and all three are settled. `viewer-confined` takes **no** rasteriser: the device is the host's
  by necessity, because a process holding one dies on its first `ioctl` under this confinement, so
  `Reply::Frame` carries a `Payload` per page and a host draws the marks with whatever backend it
  has. `MAGIC` moved once, `PDFVCF03` → `PDFVCF04`.

  **And the `viewer-core` outcome that was per viewer where it needed to be per page is
  `Rendered::Listed`** (ADR 0640). It says *the host took this request's own list*, about one page:
  the page holds its place, the viewer holds no pixels of it, and `holds_rasters` does **not** move
  — so `MAX_PIXELS` goes on bounding every request a confined process makes and `Query::Frame` goes
  on answering for the page's neighbours, which is precisely what reusing `Rendered::Presented`
  would have cost. The worker draws nothing it does not send: a sparse page's open falls from 8.7
  ms to 2.8 ms, ISO 32000-2's densest first page by about 8.5 ms, and a 1.5 kB document amplifying
  to ten thousand page-covering fills from **26.5 s to 18 ms**, with the two pixel-arm documents
  flat beside them as the control.

- **What that left was a *host-side* debt, new here rather than caused here — and the mechanism
  half of it is carried out** (ADR 0650). A cancel stops the work the worker does, and on the
  marks arm the worker does not rasterise, so the drawing of a page that will not finish is the
  host's, outside the confinement. `pdf_render::Interrupt` is what reaches it:
  `render_cpu::CpuRasterizer::interruptible` takes one and honours it between commands, which is
  the loop nothing bounds. The witness draws for **27.6 s** in the host from 990 kB of marks the
  worker shipped in 14 ms and never drew, and an interrupt returns the drawing thread in **1.3 to
  2.1 ms**.

  **What ADR 0650 also settled is that there is no budget to derive, which this entry expected
  there to be.** The only pre-draw cost estimate in the tree — `row_costs` over
  `command_extents`, which every CPU draw already computes to place its strips — correlates with
  the measured draw at **0.115** by Pearson over `doc/pdf.js`'s first pages. Two pages of the same
  size make it concrete: one painted **0.2** times over draws for **162 ms** and one painted
  **593** times over draws in **16 ms**. `render-raster`'s budget refusals are not the answer
  either: that budget is the *device's resources*, not the frame's cost. `examples/host_draw` is
  the instrument and carries the finding.

  **The policy is decided and built** (ADR 0657), and the two sentences this entry used to carry
  here were both wrong in the same way — they assumed the interrupt's question belongs to *this*
  boundary. It does not. It is asked wherever a display list this program did not write is drawn
  by `render-cpu`, and `viewer-ui`'s `--cpu` window has been such a host since ADR 0461 gave it a
  composing thread. So the policy has a host today and is wired into that one.

  - **The rule reads no clock**: a draw is interrupted where finishing it would produce a picture
    the program has already decided it will never show — `crate::stale::could_stand_in`, which is
    `doc/todo/37`'s own question asked of a frame not yet drawn. A page turn, a resize, a
    re-interpretation and a zoom of a column are interrupted; a scroll and a zoom of a single page
    are **not**, because their frame is the next stand-in's base.
  - **A deadline was priced and refused, on a stronger measurement than ADR 0650's.** That one
    says the tree cannot predict a draw's cost; this one says the cost is not the question. At
    twice device scale, 6.1% of `doc/pdf.js`'s first pages take longer than one 60 Hz period and
    the slowest of 957 takes 252 ms, while the amplification fixture takes 27.6 s — and a
    document's author picks where in that gap to sit.
  - **The message this entry said was owed is not owed**, and the reading that found it is in ADR
    0657 §3: `viewer_core::Rendered::Failed` records a page as *answered* and stops the scheduler,
    deliberately, so a host saying it about a draw it abandoned itself would freeze that page. An
    abandoned draw produces no `Rendered` at all, and `viewer-core`'s
    `a_refusal_is_final_for_this_view_and_a_token_never_answered_is_not_re_asked` pins both halves.

  **The owner's callback is in the three established windows** (ADR 0729). *"Warn the user and allow the user to
  abort, however don't block"* is `viewer_host::drawing::WARN` (a second, measured against
  `doc/pdf.js`'s first pages, and a clock that raises nothing), `viewer_host::still_drawing` and
  its two companions, and `viewer_host::keys::Waiting` giving Escape a third row — offered only
  while the window is saying the sentence that names the key, and never in a presentation, where
  Table 29 forbids the sentence. All three established windows have it and the confined one has
  had its own since ADR 0713, so four windows now mean the same thing by the key.

  Two findings came with it and are the reason it was not three lines. **`viewer-qt` forwarded
  Escape to the shared table only in full screen**, so §12.4.2's clear-the-selection row had never
  reached that host at all since ADR 0526 — a shared key table is only as level as the narrowest
  path a key takes to reach it, and nothing looks at that path. And **on `viewer-ui`'s composing
  surface an abort without a record is a loop**: that host asks for its own frame once a tick, so
  the abandoned frame was re-asked at the next tick, warned about again and stopped again, until
  `Composer::declined` recorded the arrangement the person had stopped. A native window needs no
  such field, because a viewer's token never answered is never re-issued.
- **The cancel path is proven from the host**, not only from a test (ADR 0713): Escape in `quorra-confined` ends the worker
  and takes the drawing thread back, without blocking, on the amplification fixture under `Xvfb`.
- **The device path warns about nothing**, which ADR 0729 states rather than guards against:
  quorra has no interrupt (ADR 0725), so the flagship's render thread cannot be taken back and a
  key offered for it would name a key that does nothing. `--cpu` is the surface with the
  interruptible thread. Whether quorra should have one at all is a question for that dependency,
  not a debt of this item.
- **A breach an allocation budget cannot see** — a decode deep inside the interpreter, sized by
  the work rather than declared by a sender — **is a refusal of the page** (ADR 0734). It still
  ends the worker, and a refusal the **worker** makes still needs a fallible allocation on a path
  this crate does not own. What the *reader* needs is a refusal of the **page**, and that costs nothing inside
  the confinement: `viewer_confined::Resuming` decides which errors are worth another worker and
  how many in a row, and `quorra-confined` starts one, opens the file again — it is on this
  side by rule 2 — and goes back to the page the reader was on without re-sending the command that
  killed the last one. The budget is **consecutive**, put back by every frame that reaches the
  screen, so what it bounds is a recovery that is not working rather than the length of a reading.

  **The magnification and the position on the page are restored, exactly** (ADR 0737). `Query::View`
  is the question, answered by the viewer and held by the host per frame, and `Viewing` is the page,
  the magnification and the scroll as one value. The answer needs a way *back* too — `GoTo` and `Zoom` are absolute and `Scroll` is not, so the third part of a view could
  be asked for and not stated — so `Command::View(Viewing)` is the other half, and the host echoes
  the value rather than composing one. The exactness is the point rather than a nicety: replaying
  the three commands lands within a rounding of the place, and 16% of `f32` pairs in a device
  pixel's range do not survive `have + (want - have)` at all.

  What the boundary gained is in `doc/ui-boundary.md` with its argument, and what it cost is two
  consumers failing to compile, two C entry points, one struct passed by value and `PDFVCF04` →
  `PDFVCF05`.
- `doc/todo/10` §6's four rules, which bind every road.
