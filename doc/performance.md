# Performance: what has been measured, and what each measurement is of

Status: **record and standing** — every number here was printed by an instrument named beside it.
Read by: whoever is about to optimise something, or to quote a number. `doc/todo/40`–`43` and `45`
hold the items still open; `doc/RENDER_LIBRARY.md` holds what a rendering library would have to be.

`doc/HANDOVER.md`'s reader table points a round that measures anything here. The rule that governs all of it
is `CLAUDE.md`'s: an optimisation is justified by a benchmark and explained by a comment, and a
number is quoted against a number taken the same afternoon.

## The launch path

**Page one goes to the graphics device by the project owner's decision**, so GPU bring-up is on the
critical path and what it costs is a number to keep rather than a cost to hide —
`doc/state-of-play.md` states the decision and this is the timeline under it.

**Since the nine-hundred-and-twenty-second session there is a *gate* under all of this**, and it
is the first: `crates/viewer-ui/tests/launch_path.rs` measures principle 2's four numbers and the
fifth it makes a gate of its own, over four documents, with a band on each in
`doc/checks/launch-path.toml`; `tools/state.sh launch` prints them. Nothing below is retracted by
it — every figure here was taken by an instrument named beside it — but **a number in this file is
a round's afternoon and a number that gate prints is today's**, so quote the gate. Two things it
established are worth having in front of the timeline that follows. **This machine has two classes
of core** — four Zen 5 at 5.16 GHz and eight Zen 5c at 3.29 — so an *unpinned* wall-clock figure
here is a draw from a bimodal lottery: the same fixed in-memory work measured 0.75 ms and 1.50 ms
in consecutive processes on an idle machine, and every launch figure in this file was taken that
way. And **the launch's document half is measured on the real adapter now**, headless, where every
number below `lavapipe` is not. ADR 0884 is the construction, ADR 0885 is which of principle 2's
claims survived it.

**Run it at any load — it says which of its figures the machine was fit to judge.** The gate reads
the load average before and after each figure and compares it against the machine's own physical
core count, re-takes a figure the machine was over that ceiling for, and where it still cannot get
a quiet one prints the figure with its load and does not judge it; the population behind every
figure goes out beside it. So the right thing to do with a busy machine is to run the gate and read
what it declined, never to skip it — which is what three rounds in one week did, each deciding
privately that the load was too high and leaving no trace of the judgement. ADR 1226, and
`doc/habits/measuring.md`'s habit 36 for why a neighbour costs a figure what it costs.

**Since the two-hundred-and-seventy-fourth session `--trace` prints the whole
launch as a timeline** — one `Instant` taken at `main`'s first statement, one mark per milestone,
printed when the first frame lands. It was **145 ms from process start to the first frame** on this
machine's software adapter under `Xvfb`, for a 5-page document *and* for ISO 32000-2's 1023 pages,
and is **98.8 to 119** after two rounds of taking things off it. Nothing the window needs has ever
looked at a PDF, so the document opens on a thread of its own (ADR 0182); and a `wgpu::Instance`
needs no window either, so **it is made on a second thread** and handed to quorra, which added the
entry point for it after `doc/QUORRA_FEEDBACK.md` §8 asked with a measurement (ADR 0185). Of what
is left: `EventLoop::new` 20 to 45 ms, the first present 48 to 53, the device **13 to 19**, the
instance 0.006 to 2.6 and the document's join 5. **Re-run in the four-hundred-and-forty-fifth on the
same software adapter**, ISO 32000-2, one launch: **122.6 ms** to the first present — arguments 0.017,
chrome fonts 2.2, event loop 30.6, window 30.7, graphics instance 42.8, graphics device 68.3, document
joined 72.9 — with five arrow keys turning to page 6 presenting in **9.2 to 16.1 ms**. That is one
sample on a machine with a fuzz corpus merge on it, so it is a check that the shape holds rather than
a new bound; the step that is furthest from the range above is `graphics device` at +25.4 ms against
13 to 19, which is where a loaded machine would show first.
**And the table itself ends with the first frame's own phases since the five-hundred-and-eighty-eighth
session** (ADR 0423), which is ADR 0332's lesson one round of optimisation later: `first scene built`
and `first present` are *one frame*, and on a large drawing they are half the launch under two names
that say nothing about what happened inside them. `FrameCost::scene` gained `handover` — the part of
the translation spent inside quorra's own `upload_*` calls, with `outline_segments` as its
denominator — and the launch table prints scene, handover, encode, transfer, execute, elsewhere and
present under the rows they are the inside of. The device's three phases were previously legible only
from the summary at exit, as medians over a whole run, which cannot answer a question about the one
frame a person waited for. What the division found on the owner's own document is
[todo 44](todo/44-a-draft-that-takes-ten-seconds.md) §6's, and the shape of it is worth having here:
**an upload is not a copy** — quorra converts an outline's cubics to quadratics inside
`upload_outline`, four fifths of a cold frame's `scene` phase, for a representation only its GPU
coverage lane reads and no launch of this viewer takes.

**Re-taken whole in the nine-hundred-and-twenty-second**, under `Xvfb` on the software adapter,
ISO 32000-2, one launch: **120.7 ms to the first present** — arguments 0.3, chrome fonts 3.1,
event loop 30.4, window 30.8, graphics instance 33.3, graphics device 47.3, surface configured
69.4, document joined 69.5, page one interpreted (547 commands) 81.1, first scene built 84.5,
first present 120.7 — with five arrow keys presenting in **8.8 to 14.4 ms**. The shape is
unchanged since the four-hundred-and-forty-fifth. What is new beside it is the same launch
**without the window**, which the gate measures nine times per run on the machine's own Radeon
890M through RADV: **39.4 ms to page one's pixels for a five-page document and 43.4 for ISO
32000-2's 1023 pages**, of which the graphics device is 27 to 30 and the document is none of it —
`document joined` and `device up` are the same figure to a tenth of a millisecond in every run,
which is why the two documents cost the same launch.

**Two things on it broke a rule `CLAUDE.md` states and both are closed**, in
[todo 42](todo/42-the-launch-path.md): `Document::open` cost 12 to 22 ms on 101 318 objects
against 0.20 on a small file, where the rule is "a 500-page document must open no slower than a
5-page one", and `Outline::read` 3 to 7 ms for a panel nobody had opened. **41% of the first went
in the two-hundred-and-seventy-sixth** — 40% of it was §7.5.6's "most recent copy" rule being
re-decided once per cross-reference entry instead of once per file (ADR 0180, 130.7 M instructions
to 76.6 M) — and the rest of both went *beside* the window rather than in front of it. Measured in
the two-hundred-and-eighty-ninth: **1023 pages and 5 pages now cost the launch the same**, 5 ms of
join either way. The rule read as a statement about `Document::open` itself is still 10 to 13 ms
against 0.2, and todo 42 keeps that question open as a question about the function. **Both halves
are now one command's output** (ADR 0885): the open is 38× on a cold page cache and 31× warm, the
launch is 1.1×, and the margin is legible — the open would have to grow by another 20 ms before
the launch began to show it. **A third cost on
that path turned out to be a clause nobody had read**: §12.8's signature walk spent 1.681 ms
finding nothing on a document whose form could have said so in one integer, and §12.7.3's Table
225 exists precisely so that a processor need not scan — 0.017 ms now, with the ledger row that
called the entry "signature behaviour" corrected (ADR 0181). **The backend set is the lever on bring-up, and GL is what it takes off**: on the Radeon
890M through RADV, `examples/bring_up` puts an all-backends device usable in 28.8 to 35.2 ms and a
Vulkan-only one in 18.5 to 21.4, six processes each, with `request_adapter` 3 to 8 ms in both —
initialising GL is Mesa's EGL bringing up `radeonsi` for an adapter nobody chooses, and the
instance a launch makes now loads it only where the primary backends have no hardware adapter
(ADR 1532: the enumeration ADR 0179 found paying the saving back costs 3 to 8 ms either way on
today's driver stack). **On the machine's real adapter, headless,
the first frame of ISO 32000-2's page 7 costs 10.3 ms and the steady frame 4.0** (ADR 1668), and
a one-second sleep before it changes nothing for the better. So the difference is not warmth: it is
the page's own coverage, seen for the first time, and the two textures a warm-up could make for it
are worth 0.1 to 0.2 ms. `CLAUDE.md`'s ban on waiting for warmth therefore costs nothing measurable
here; `examples/first_frame` is the instrument. The same arithmetic puts a launch on the
real GPU at **75 to 90 ms** against `lavapipe`'s 145, and nobody has run that — the window half of
it is the user's to measure. The CPU backend keeps its other two jobs:
the correctness oracle, and the frame the device refuses.

**Re-taken on 2026-10-05, and divided** (ADRs 1531 and 1532). The gate now prints when page one
was interpreted and a hash of its frame, so the first page splits into the device's bring-up, what
the document thread still owes after it, and the device's first frame. Before that day's two
levers, minimum of nine children each: bring-up 25.2 to 28.3 ms; first page 33.0 to 36.9, 45.5 to
46.6, 37.8 to 40.2, 52.3 to 62.7 and 33.1 to 35.3 ms over `launch-path.toml`'s five rows, of which
page one's interpretation after the device was up was 1.0 to 1.2, 5.8 to 6.4, 3.5 to 4.3, 18.6 to
20.6 and 0.6 to 0.7 ms. **Page one is now interpreted on the document's thread while the device
comes up** (`Viewer::anticipate`, which `quorra` calls after the open), and **the device comes up
without GL** (`raster_gpu::create_launch_instance`). Three runs after both: bring-up 17.1 to 18.5
ms; first page 24.7 to 26.2, 28.9 to 30.6, 28.1 to 30.0, 34.1 to 34.6 and 24.5 to 26.7 ms; page
turn 3.9 to 4.3, 4.5 to 4.6 and 4.8 to 4.9; every frame's hash unchanged; 4.5 MiB less allocated
on every row and about 21 MiB less resident. What is left of each first page is the device's first
frame, 3.8 to 10.5 ms against a later frame's 4.7 to 8.9 — the driver's first submission, a first
encode, and on `Well-Tagged-PDF-WTPDF-1.0.pdf` a whole-raster `ICCBased` page-group conversion on
every frame, now divided across the pool — except on `bug1815476.pdf`, whose document thread is
the longer of the two by 3.4 to 4.6 ms: its page one is a CCITT image and the machine's font
catalogue, 247 and 28 million instructions of an interpretation the device no longer hides
entirely. ADR 1531 has the per-stage table under callgrind; `doc/checks/launch-path.toml` the
bands, moved down with these figures.

**And the open no longer reads what page one does not need** (ADR 1543): §12.3.3's outline and
§7.7.3's whole page tree, placed — which only the caption's section wanted — are read on a thread
of their own after the join. Three runs of each arm the same day: ISO 32000-2's open 185.1 → 70.3 M
instructions, 4320 → 102 KiB in 1075 → 27 reads, cold 22.0 to 26.8 ms → 5.4 to 6.1, warm 12.5 to
15.9 → 4.4 to 5.4; WTPDF's 26.7 → 13.2 M and 2.3 to 2.8 ms cold → 1.3 to 1.6. Time to first page
does not move, because the device is the longer thread on four rows, and the gate now prints which
(ADR 1544): one line per milestone from the process's spawn, the two threads interleaved — on ISO
32000-2 the document opened at 6.6 to 7.2 ms and page one was interpreted at 11.0 to 12.3, against
a device up at 21.1 to 22.8.

**No lever of ADR 1632 is a launch lever.** Page one of each of the six rows, interpreted once
under callgrind, reads within 0.08% of the tree before it, because no row states a four-component
group composed into a parent of its own and none spends its interpretation on a straight ramp:
`PDF20_AN001-BPC.pdf` 11.29 M instructions, WTPDF 91.61, ISO 32000-2 122.72, `bug1815476.pdf`
124.50, `xfa_filled_imm1344e.pdf` 5.05, `opt_demo.pdf` 4.03. The page-one interpretation the launch
waits on is the CCITT image and the font catalogue on `bug1815476.pdf`, as above.

**A document's scripts cost the launch nothing, and what they cost after it is timed** (ADR 1620).
Every first-page child of the gate hands its viewer the runner a window at `on` hands it, and the
open sequence starts `pdf-script-worker` only at its first trigger, after page one's frame: no row
starts one before. Measured on 2026-10-07 in the gates profile, the worker 14.3 MB: the spawn is 0.85
to 1.72 ms, of which the binary's own load is about 0.6 and the confinement a tenth or two; the
first run is 0.53 to 0.59 ms on a library of one statement, the realm 0.40 to 0.51 of it, and 16.8
to 17.8 ms on the largest library the corpus holds (`evince-LINK-46-2.pdf`, 173 KB), where Boa's
AST optimizer is 70.8% of the instructions. Under `release` the gate's `opt_demo.pdf` row reads
0.68 to 0.71 ms for the spawn and 0.45 to 0.48 for the first run, and prints `script_open` on
every row's timeline. **The warm open is taken from warm cores** (ADR 1621): over six runs each
row's warm open moved by under 8% — the five-page document 0.31 to 0.33 ms — where the idle-born
arm beside it read 0.29 to 0.73.

### 3b. The quorra backend, and what a corpus-scale comparison found in it

**A second GPU backend arrived in the hundred-and-eighty-sixth to -eighth sessions**, written
against `doc/RENDER_LIBRARY.md`'s brief in its own tree and adapted here by `render-raster`; the
window presents through it. It came with eleven cross-backend scenes and four real pages, which
is a better suite than the Vello backend ever had — and trap 12b is about exactly that gap.
**`render-raster/tests/corpus.rs` closes it** (ADR 0156): every one of the 974 documents' first
pages, both backends handed the *same display list*, so a difference is two rasterisers
disagreeing and a refusal is a hole in the new one. Three ratchets held by name — refused,
differing at the edges (similarity above 0.99), differing in shape — and both renders of every
differing page written to `target/tmp/quorra/<stem>/`.

**The first run was 900 agree, 50 differ, 7 refused, and every finding in it has been answered.**
The three were written up for the library's team in `doc/QUORRA_FEEDBACK.md`, with the command
that reproduces each, and the same document now carries what closed them:

- **§10.7.4's rule was not asked for** — trap 2's shape. `issue4260_reduced.pdf` drew an empty
  box at similarity **0.49** because the rule lives in `pdf_render::collapsed` so that both
  backends inherit it (ADR 0154) and the new one did not ask. It asks now: **0.9938**.
- **The caches never evicted**, which only a long run can see: 533 of 952 pages refused at 4×
  with the 512 MB budget full, and a page refused in the full run passing on its own. Entries
  carry recency now and the device releases down to half its budget after every frame —
  **zero** resource refusals at 4×, where 413 pages agreed before and 918 do now.
  **That zero decayed to one and nothing was watching**, which the four-hundred-and-sixty-second
  session noticed while measuring something else and wrote up further down this file.
  `22060_A1_01_Plans.pdf` — 72 sampled images — would hold 548 104 348 resource bytes against the
  536 870 912 `max_resource_bytes` default. It is a ratchet now rather than a sentence
  (`corpus.rs::REFUSED_BY_THE_DEVICE_AT_FOUR`), and that is the answer to a claim of this kind rather than a
  better paragraph: nobody knows how many rounds passed between the zero becoming a one and
  somebody noticing, and a test is the only thing that would have.
  **And the ratchet is back to zero resource refusals since the five-hundred-and-thirty-ninth
  session, on a change that is not the backend's at all**: those 72 uploads were **8 distinct
  rasters**, because `image::decode_parts` ran at every `Do` and each one allocated its own copy.
  A cache of the decoded raster (ADR 0374) leaves the page uploading what it actually holds. The
  refusal was arithmetic against a byte budget, and the question such a refusal asks is *who is
  spending the bytes* — this time the answer was two crates upstream.
- **Six refusal messages named a byte count under the budget they exceeded.** They add up now,
  and the one that replaced the mis-stated limit says what it is.

**And the shape list bought something nobody asked for**: reading it found strokes under an
*anisotropic* transform being given one scalar device width, which is exact for a similarity and
exactly wrong for a shear. Four documents left the list.

**Where it stands is what the gate prints**, and it is not written here: `tools/state.sh` runs it
and `crates/render-raster/tests/corpus.rs`'s `REFUSED_BEFORE_THE_SCENE` and `REFUSED_BY_THE_DEVICE`
hold the refusals to equality — split since the five-hundred-and-seventy-eighth along the *stage*
the refusal happens at, so that a name leaving one of them means one thing — so the count
in a paragraph is always the one a round did not run. **What is worth stating is the *shape* of the
refusal list, because that is an argument rather than a number**: at the page's own scale one page
refuses and its reason is a *device capability* — `bug1721218_reduced.pdf`'s rasterised coverage
outgrows the 16 384 × 16 384 texture this adapter allows. Every refusal that was a **clause** the
backend could not state has been closed (§11.4.4's non-isolated group, §11.4.7's four-component
page, §11.4.6's knockout pair — ADRs 0237, 0262, 0291), and since the four-hundred-and-seventy-eighth
session every refusal that was **arithmetic against a byte budget** has been closed too, upstream
and at every scale (`QUORRA_FEEDBACK.md` §22). This paragraph used to carry three successive counts
and each was stale before it was read.

**Where it stood when this section was written: 914 agree, 42 differ, 1 refused** — and 27 of the 42 are the glyph
antialiasing floor, which shrinks as the page grows (17 pages differ at 2×, 16 at 4×). It was
913/43 until the three-hundred-and-sixty-eighth session: `issue4260_reduced.pdf` returned to
`agrees` the moment a §10.7.4 mark became a whole device pixel row instead of a band at the
shape's fractional position, because a band is exactly what two rasterisers distribute in their
own ways and a whole row is not (ADR 0208).

**Performance, offscreen, readback included** (AMD 890M, RADV, release): at the page's own scale
the CPU backend takes **2.55 s** over 956 pages against quorra's 6.26 s, median page **2.05×**;
at a window's 2× it is 5.21 s against 10.16 s, median **2.87×**; at 4× — comparable for the first
time now that the eviction fix draws 934 of 952 pages — 11.34 s against 24.13 s, median 3.24×.
The totals ratio *improves* with scale while the median *worsens*, and both are true — our CPU cost grows with the pixels
while the median page is dominated by a per-frame floor that does not. Quote the total against
the median and say which. The window is not measured here and this gate is deliberately not the
place to: a presented frame pays no readback.

### 3c. What interpreting one very large page costs, and why the attribution keeps expiring

**The launch path's largest single item on the owner's document is one page's interpretation**,
and `doc/todo/44` is the item. What belongs here is not its number — `examples/callgrind_interpret`
prints that — but the thing three rounds of measuring it have established, which no command prints:

**an attribution of this page has expired every time it has been acted on.** ADR 0332 measured
the lexer at 63.6% and named two candidates under it; ADR 0341 took both and the lexer became
40.9%. ADR 0365 then changed the window the stream arrives through, which added per-token cost
*outside* the lexer. By the time ADR 0370 retook the profile, the function ADR 0332 ranked fourth
— marshalling a path operator's operands — was second at 18.16%, and it had been there all along
under a lexer twice its size. **The rule that comes out of it**: a profile is a statement about a
tree, it decays at the rate that tree changes, and a round that optimises from a table it did not
print is optimising the wrong function. Retaking it costs one callgrind run.

**A fourth retake, in the five-hundred-and-eighty-eighth**, and it is the rule working rather than
failing: ADR 0370's three levers are gone from the profile, and what the interpretation of that page
is now made of is `Lexer::next_token` at 40.2% and §7.4's inflation through ADR 0365's window at
23.1%. **A quarter of the launch's largest step is decompression**, which no table in this tree had
said and which no launch measurement could have told anybody — the instrument is
`examples/callgrind_interpret`, and the run this came off was `examples/zoom_frame` under callgrind,
which interprets the page on its way to drawing it.

**And the five-hundred-and-eighty-ninth divided both halves** (ADR 0424), which is what the rule above
asks a round to do rather than optimise from a share. Three things belong here because no command
prints them.

- **The lexer's 40% is numbers.** That page states 20 831 607 tokens and 17.65 million of them are
  §7.3.3 numbers over 104.5 million digits — a drawing's coordinates — so the lexer's cost is the
  *number* path and not the token dispatch. It walked each of them twice, once to find the run
  §7.2.3 bounds and once to read the value, and fusing the two is worth 5.4% of the page. What the
  fused loop is *spelled* as turned out to matter more than the fusion: `for &byte in body` with a
  `read += 1` beside it measured **750 M worse** than `while let Some(&byte) = body.get(read)` — the
  same function, the same answers, 6.5% of the page in code with no line to attribute it to. ADR
  0370 met that from the other side and this is the second instance; **on a per-byte loop, ask what
  the spelling costs before believing the algorithm.**
- **The inflation is one inflation and there is nothing to memoise.** All of it is inside
  `Window::refill`, 2 409 calls of about 60 KiB producing the stream's 147 972 263 bytes once, at
  16.6 instructions per output byte on a stream that compresses only 2.96:1 and is therefore mostly
  literals. `doc/todo/41`'s cache and `doc/todo/14`'s window were both read and neither applies.
- **What is ours around it costs 613 M**, and is on the launch path rather than on an error path,
  because Table 5 makes `/Length` an indirect reference for a producer that streams its own output:
  §7.3.8.2's `endstream` search scanned 89 MB nine bytes at a time (446 M, now 253 M on a first-byte
  search), and the encoded stream is copied **twice** — once by the parser's guess and once by
  `Document::with_stated_length`'s correction, 99 MB of `memcpy` for a 49.7 MB stream. The second is
  `doc/todo/10` §3's residue, priced and not taken. `memchr` was declined for the search on principle
  3: hand-written `unsafe` SIMD fed a hostile file's bytes in the crate that most wants
  `#![forbid(unsafe_code)]`, for 2.3% of one document's launch.

**And the second rule is about reading a share rather than a number.** ADR 0370 found
`Lexer::next_token` within 0.07% of where ADR 0341 had left it while its *share* had fallen two
points — the denominator had grown. A share that moves because the denominator moved says nothing
about the function, and the only way to tell the two apart is to keep the absolute figure. Both
ADRs' tables carry it for that reason.

### 3d. What a *zoom step* costs, and the two rows of it that were never what they looked like

**The frame a person waits for on a large drawing is a magnification against warm caches**, and
`crates/render-raster/examples/zoom_frame.rs` is the instrument that draws exactly that: two frames
on one device, the second placing the same display list at a new scale. It reports what nothing else
here reported — quorra's `bytes_uploaded`, its `Timings::readback`, and the named spans of
`Timings::phases` — and **it runs on the real adapter without a window**, which is the correction
`doc/environment.md` now carries.

What belongs here is not the numbers (the example prints them) but two shapes that cost this project
rounds of misreading, both found in the five-hundred-and-fifty-second session (ADR 0387):

- **A count beside a duration will be read as its denominator, whether or not it is one.** The frame
  line printed *resource* uploads next to `transfer`, and the two are unrelated: the frame that
  hands over 58 029 resources moves fewer bytes than the frame that hands over 40. The fix is not a
  faster phase, it is printing the quantity the duration is actually about — and the number had been
  crossing the boundary, unread, since the instrument was built.
- **A phase one side measures and the other drops gets attributed to something else.** `elsewhere`
  was documented here as the acquire, the present and the readback; measured, the first two are
  three hundredths of one per cent of it and the third was a phase this tree was not carrying at all.
  Its real contents are host time inside the library's own `render` call — one span it measures and
  discards, one it never times.

**And the row that decides where every remaining lever is**: on the owner's own adapter, `execute` —
the graphics device's own timestamps — is **0.07 %** of a zoom frame of that document. A viewer whose
slow frame is 99.9 % host thread has no lever on the device at all.

**And `bytes` has its streams now** (ADR 1992): the `crossed:` line divides it into the line lane's
instances, the quads and rectangles, the coverage sheet, the atlas rows, the compute lane's records
and arena growth, the winding lane and the paint made resident — and names apart the compute lane's
`device-only` buffers, which the budget charges and no host write fills, so they are not read as a
transfer. The `lanes:` line beside it says which marks made each stream. On the owner's drawing the
line lane is the step's stream almost alone, and it does not grow with the magnification, where the
sheet does; on a page of photographs the step's stream is the finer level of each image, sent once.
**A replay of an unchanged view sends none of its instances** (ADR 1993): the streams stay on the
device beside the retained encode, so what a replay still sends is what its view decided.
**The window's trace says the same per frame** (ADR 2009): `FrameCost::streams` carries the split, and
each frame line that sent anything ends in `| sent …` under the `crossed:` line's names. **What a
step sends is a function of the view through the host's cull** (ADR 2008): in the window the line
lane's admitted set moves by a quarter at a 1.25× step on the owner's drawing, which is why the op
list is built once only after the line lane maps and culls on the device (`doc/todo/75` items 2–3).
**That mapping, built, saved the step's transfer and lost more in the walk** (ADR 2022): the witness's
1.25× step sent no line byte and its transfer fell from 29–47 ms to 1–2, while `encode: recording` rose
60–80 ms in most processes with the same instruction count, and the window's step, writing every line
the view no longer culls, rose by 100 ms — so it is not in the tree, and `zoom_frame`'s
`ZOOM_FRAME_DUMP` is what compares two builds' frames byte by byte when it comes back. **The walk's
rise was false sharing on its own stack** (ADR 2036): the line makers read the `line_at` closure's
captured slice and the view out of the walk's frame on every line, and the build's frame put a slot the
walk writes on every line beside them — about forty cycles a line, by where the stack stood, which is
why a duration could not attribute it and the processor's own counters, sampled per instruction, did.
**Both are in the tree with the op list built once** (ADR 2056): a walk with no encode of the scene
before it still culls, so a page's first frame in a window sends what the window shows; a walk that
culled no line — the fit a page opens at — keeps its lines as runs, and every later view of the page
walks only the commands outside them, sending no line byte and reading the stream already on the
device. `zoom_frame`'s `lanes:` line ends in `lines kept`, the instances a step took in runs.

### 3e. What a whole *frame* costs, stage by stage, and the lane that decides the answer

**A zoom step is not the frame a person meets most often**, and until session 1211 nothing here
measured the one that is. `crates/render-raster/examples/frame_budget.rs` does —
`tools/state.sh frame` runs it — and it reports three rows per page: the page **turned to**
(interpreted, then drawn on a device that has already drawn another document's page), the same
frame asked for again, and the page placed at **twice the magnification**. Three page classes,
because the answer is a different stage for each: a dense text page, a page of §8.7.4.5.7 patch
meshes, and a page that is one five-megapixel photograph.

Two things about the instrument are worth more than the numbers it prints, and both were mistakes
this round made before it made the measurement (ADR 1260):

- **A page turn and a zoom step are drawn by two different rasterisers of raster's.** `lane_for`
  gives a moved view `Coverage::Compute` and everything else the lane its magnification picks,
  which below 10× is `Coverage::Cpu`. A budget for one taken on the other is a budget for a
  configuration nobody runs — `doc/todo/47`'s own correction, in the other direction.
- **Interpretation must be timed against the font cache a page turn has.** `viewer-core` keeps one
  `FontCache` per open document; an instrument that builds a fresh one per page measures §9.6's
  font loading as though every page paid it. On ISO 32000-2's page 101 that is 12.45 ms against
  **1.37**, in the stage the question was about.

**The figures, re-taken on 2026-10-06** on the machine `doc/checks/launch-path.toml` names (Ryzen
AI 9 HX 370, the 890M through RADV), into a 1 600 × 1 000 window, minimum of three runs of five
rounds each on a device of its own, each round on cores kept busy for 30 ms just before it (ADR
1577), pinned to the performance cores, load average 1.8–2.2, on an export of the tree with ADRs
1567 and 1577 — milliseconds, and the share is of one 120 Hz refresh (8.333 ms). `budget` excludes the readback, which this example pays
and a window does not. `warm` is a few per cent of the refresh on every page and is left out.
**`crates/render-raster/tests/turn_path.rs` holds every `turn`, `seventh` and `step` row to a band in
`doc/checks/turn-path.toml`**, by this method (`tests/support/frame_cost.rs` is the one copy of it),
in `tools/batch.sh gates`; a row that moves moves its band there with its reason:

| page | row | budget | interp | scene | encode | transfer | elsewhere | execute | taken |
|---|---|---|---|---|---|---|---|---|---|
| ISO 32000-2 p101, text, 3 007 commands | turn | 7.81 (94%) | 1.49 | 0.45 | **4.83** | 0.26 | 0.45 | 0.33 | 2026-10-06, ADR 1577 |
| | seventh | 7.76 (93%) | 1.40 | 0.36 | 5.07 | 0.07 | 0.47 | 0.38 | 2026-10-07, ADR 1607 |
| | step | 1.70 (20%) | — | — | 0.23 | 0.11 | 1.25 | 0.11 | 2026-10-06, ADR 1577 |
| `personwithdog.pdf` p1, patch meshes | turn | 9.25 (111%) | 3.68 | 1.75 | 1.36 | 0.50 | 1.75 | 0.21 | 2026-10-06, ADR 1577 |
| | seventh | 9.63 (116%) | 3.79 | 1.81 | 1.35 | 0.34 | 2.13 | 0.21 | 2026-10-07, ADR 1607 |
| | step | 10.29 (123%) | — | **3.28** | 4.68 | 0.52 | 1.54 | 0.27 | 2026-10-06, ADR 1577 |
| `issue12841_reduced.pdf` p1, one 5 280 × 3 792 photograph | turn | 31.50 (378%) | **28.13** | 0.02 | 0.01 | 2.01 | 1.16 | 0.17 | 2026-10-06, ADR 1577 |
| | seventh | 32.87 (394%) | 29.20 | 0.01 | 0.01 | 2.17 | 1.25 | 0.23 | 2026-10-07, ADR 1607 |
| | step | 3.02 (36%) | — | 0.00 | 0.01 | 1.27 | **1.55** | 0.19 | 2026-10-06, ADR 1577 |
| `22060_A1_01_Plans.pdf` p1, four photographs under soft masks, 72 placements | turn | 51.41 (617%) | **34.99** | 0.20 | 4.75 | 8.02 | 3.08 | 0.37 | 2026-10-06, ADR 1577 |
| | seventh | 51.00 (612%) | 35.74 | 0.14 | 4.09 | 7.64 | 3.03 | 0.36 | 2026-10-07, ADR 1607 |
| | step | 14.57 (175%) | — | — | 6.41 | **6.61** | 1.15 | 0.39 | 2026-10-06, ADR 1577 |
| `issue13931.pdf` p1, one photograph under a `/Matte`'d mask | turn | 22.38 (269%) | **17.07** | 0.05 | 0.42 | 3.94 | 0.82 | 0.07 | 2026-10-06, ADR 1577 |
| | seventh | 22.34 (268%) | 16.61 | 0.04 | 0.40 | 4.29 | 0.85 | 0.14 | 2026-10-07, ADR 1607 |
| | step | 6.25 (75%) | — | — | 0.06 | **4.98** | 1.07 | 0.13 | 2026-10-06, ADR 1577 |
| `images.pdf` p1 | turn | 34.80 (418%) | **25.74** | 0.04 | 1.12 | 6.13 | 1.05 | 0.72 | 2026-10-06, ADR 1577 |
| | seventh | 33.72 (405%) | 25.94 | 0.02 | 1.02 | 4.64 | 1.21 | 0.90 | 2026-10-07, ADR 1607 |
| | step | 9.70 (116%) | — | — | 3.33 | **4.64** | 0.66 | 1.06 | 2026-10-06, ADR 1577 |
| `issue14415.pdf` p1, strokes, 959 commands | turn | 15.95 (191%) | 2.43 | 0.61 | **11.06** | 0.89 | 0.84 | 0.12 | 2026-10-06, ADR 1577 |
| | seventh | 16.03 (192%) | 2.55 | 0.57 | 10.98 | 0.74 | 0.97 | 0.23 | 2026-10-07, ADR 1607 |
| | step | 7.86 (94%) | — | — | **6.18** | 0.22 | 1.31 | 0.15 | 2026-10-06, ADR 1577 |
| `issue19802.pdf` p1, 1 032 commands | turn | 6.18 (74%) | 0.64 | 0.20 | **4.30** | 0.22 | 0.45 | 0.37 | 2026-10-06, ADR 1577 |
| | seventh | 5.94 (71%) | 0.57 | 0.14 | 4.45 | 0.04 | 0.36 | 0.38 | 2026-10-07, ADR 1607 |
| | step | 1.44 (17%) | — | — | 0.08 | 0.16 | 1.06 | 0.14 | 2026-10-06, ADR 1577 |
| `ContentStreamNoCycleType3insideType3.pdf`, stroked Type 3 in a tiling | turn | 10.47 (126%) | 0.48 | 0.18 | **8.94** | 0.30 | 0.46 | 0.11 | 2026-10-06, ADR 1577 |
| | seventh | 9.92 (119%) | 0.54 | 0.17 | 8.61 | 0.08 | 0.40 | 0.12 | 2026-10-07, ADR 1607 |
| | step | 11.19 (134%) | — | — | **10.43** | 0.09 | 0.47 | 0.21 | 2026-10-06, ADR 1577 |
| `bug1743245.pdf` p1, tight bends | turn | 37.95 (455%) | 3.38 | 0.44 | **33.25** | 0.34 | 0.41 | 0.12 | 2026-10-06, ADR 1577 |
| | seventh | 39.78 (477%) | 3.60 | 0.36 | 35.12 | 0.09 | 0.47 | 0.13 | 2026-10-07, ADR 1607 |
| | step | 34.96 (420%) | — | — | **34.12** | 0.12 | 0.48 | 0.24 | 2026-10-06, ADR 1577 |
| `bug1721218_reduced.pdf` p1, a four-component group of 3 518 clipped shadings, drawn as two frames | turn | 141.00 (1692%) | 59.88 | **77.97** | 1.36 | 0.45 | 1.06 | 0.28 | 2026-10-07, ADR 1644 |
| | seventh | 140.97 (1692%) | 59.07 | 78.71 | 1.39 | 0.50 | 0.91 | 0.41 | 2026-10-07, ADR 1644 |
| | step | 81.61 (979%) | — | **78.07** | 1.52 | 0.27 | 0.69 | 1.06 | 2026-10-07, ADR 1631 |

**The `seventh` rows are the turn on a device that has lived** (ADR 1607): the same page, lane and
interpretation drawn as the seventh frame of one device, after five page turns through the warm-up
document and back to its first page, where every other row is drawn on a device made for its round
(trap 116). Taken on 2026-10-07 in one sitting, three runs of five rounds a page, pinned, warm
cores, load 3.8–6.0, beside the same sitting's fresh-device turns. On eight pages the two ranges
overlap — `bug1721218_reduced.pdf` 158.65–161.14 against 160.93–161.45. On three the seventh frame
is quicker, by its `transfer` and `elsewhere`: `images.pdf` 33.72–34.00 against 35.27–35.47 (transfer
4.59–4.66 against 5.85–6.27), `issue19802.pdf` 5.94–5.99 against 6.06–6.31, the Type 3 page
9.92–10.23 against 10.38–10.75 — what a device made for the round pays on its second frame for
first uses its seventh does not. The text page is the one whose quickest run is slower, 7.76–7.98
against 6.85–7.99, its `encode` 5.07–5.36 against 3.83–4.51: a long-lived device's glyph atlas already holds
another document's glyphs, which this table does not divide further. Growing `wgpu`'s pool of command
encoders ahead of the frames was measured on both kinds of device and is not built (ADR 1606).

**`issue19802.pdf`'s step was re-measured on 2026-10-26 after ADR 2388**, one `--clock --nice 0` hold
interleaving HEAD's export, the change's and ecb6bea0's six times, pinned, load 2.7–4.6: since ADR 2355
the compute lane's first frame — this table's warm-up — was sized by its own count, so the page outgrew
that capacity at 1× and again at 2×, and the step ran whole twice, which its phase list does not show
(trap 271). With the old guess kept as the first frame's floor the step reads 1.71–1.89 ms against
HEAD's 2.74–3.28 and the tree before ADR 2355's 1.70–1.76, and no byte moved on six arms. Those figures
are the Radeon's faster clock: with nothing else on the device it holds the row at its lowest, 600 MHz
(`pp_dpm_sclk`), and the step reads about 5 ms on every tree, so a step figure is read beside the clock.

**`images.pdf`'s and `issue13931.pdf`'s interpretations were re-measured on 2026-10-26 after ADR
2348**, one clock hold interleaving HEAD's export with the change's, pinned, load 2.5–2.9: an
eight-bit device image under the default `/Decode` is copied four pixels a step rather than looked
up a channel at a time, and a row its `/Matte`'d mask leaves wholly transparent is written as the
matte's one pixel without its samples read. `frame_budget`'s turn read 33.25–34.77 ms against HEAD's
36.54–38.31 on `images.pdf` and 19.15–20.84 against 21.86–22.65 on `issue13931.pdf`, all of it in
`interp`; callgrind puts the two interpretations at 612.1 → 432.7 M and 692.5 → 457.7 M
instructions. The display lists' digests are unchanged, and no byte moved on six arms. What is left of `bug1721218_reduced.pdf`'s
content read once a plane is priced at about 155 M for some 12.7 MB held against ADR 0365's window,
and not built (ADR 2349).

**The plan's `ICCBased` conversion and the photograph page's decoder were split on 2026-10-26 after
ADR 2348.** The memo's 17 instructions a pixel were 12 for a pixel equal to the one before it and
about 48 for a hit; `convert_three` now tests that run a block of eight pixels at a time and keeps
the converted pixel's word in the memo, 455.4 → 193.4 M instructions on `22060_A1_01_Plans.pdf` and
249.5 → 206.4 M on `issue19971.pdf`, the display lists' digests unchanged (ADR 2364). The turn gate
does not see it on the plan, whose conversions run beside its eight frames' decodes. On
`issue12841_reduced.pdf` the decoder's entropy decoding is 56 % of the interpretation, the inverse
DCT 14 %, colour conversion 13 % and upsampling 3 %; three constructions in the owner's fork are
priced at about 211 M on the plan and left to it (ADR 2365).

**`bug1721218_reduced.pdf`'s and `personwithdog.pdf`'s interpretations were re-measured on
2026-10-26 after ADR 2332**, one clock hold interleaving HEAD's export with the change's, pinned,
load 1.2–2.2: a paint inside a four-component group asks its space for the alpha rather than
converting the colour to RGB for it — on that page a second type 4 tint transform for every ramp
sample — and a sample or a mesh value that starts on a byte is read as bytes rather than a bit at a
time. `frame_budget`'s turn read 128.06–130.88 ms against HEAD's 132.40–132.77, its `interp`
48.76–49.85 against 52.39–53.69, and the step, which interprets nothing, did not move; callgrind puts
the interpreting thread at 965.6 → 869.9 M instructions. The mesh page's interpretation is 105.6 →
24.8 M, and its turn in the gate read 9.38 → 6.97 ms. No byte moved on six arms. What is left of the
group page's interpretation is its 2.8 MB of content read once on each process plane, about 435 M of
the 870 M (ADR 2332 section 5).

**`bug1721218_reduced.pdf`'s turn and seventh rows were re-taken on 2026-10-07 after ADR 1644**,
three runs of five rounds interleaved with three of the tree before it, pinned, load 1.3 (the tree
before read turn 144.00–145.37, seventh 142.16–143.74, step 81.75–83.33): a shading's functions are
parsed once an interpretation rather than once a build under each conversion, 41 parses a run where
it made 137, and no byte moved on six arms. Per interleaved pair the turn was 1.9 to 3.5 ms quicker,
its `interp` 2.5 to 3.8, and the seventh frame 0.8 to 2.8; the step, which interprets nothing, read
81.87–82.51 and keeps its row. Callgrind puts the turn's interpretation at 1 357.6 → 1 258.9 M
instructions. Its black run, 486.6 M of that, stays: the black list is not a function of the
chromatic one (ADR 1645), and deriving it from colour inputs carried beside each mark would tax the
smallest launch rows over 0.1% and inherit each knockout construction from the chromatic plane
(ADR 1656).

**`bug1721218_reduced.pdf`'s three rows were re-taken on 2026-10-07 after ADRs 1630 and 1631**,
eight runs of five rounds interleaved against exports of the tree before them and of ADR 1630 alone,
pinned, load 1.0–3.2 (the tree before read turn 151.68–153.85, seventh 150.66–152.01, step
83.05–84.49): a composite's backdrop is copied out of its accumulator by a transfer rather than a
pass, on layer textures whose two copy usages cost nothing measurable on RADV (ADR 1630), and a
composite waits past the next child where their rectangles stand apart and the frame's priced peak
holds both (ADR 1631) — 114 passes a turn where it recorded 193, and no byte moved. Read per
interleaved pair (trap 121), every run of the change was quicker than the one beside it: the turn
by 0.57 to 3.49 ms, the seventh frame by 0.49 to 4.78, the step by 0.67 to 2.67; the transfers
alone took the turn 0.29 to 2.44 ms quicker in every pair. `zoom_frame`'s 1× frame reads 75.1–77.5
ms against 77.6–79.5 and the CPU backend's 47.6, 1.58× from 1.63×, and its step 73.8–75.1 against
75.4–77.7 and 56.9, 1.30× from 1.33×.

**`bug1721218_reduced.pdf`'s three rows were re-taken on 2026-10-07 after ADR 1618**, three runs
of five rounds interleaved against an export of the tree before it, pinned, load 2.0–2.6 (that build
read turn 153.10–154.33, seventh 152.04–153.14, step 84.81–85.59): a child's composite is drawn in
the pass of the marks after it, an accumulator whose first op is a child is cleared by that
composite's pass, and a frame's end timestamp is written by its last pass — 193 passes a turn where
it recorded 222, every flat page's frame one pass where it was two, and no byte moved. Every run of
the change read quicker than the one beside it, by 0.6 to 1.4 ms, in `scene`. **In one sitting the
seventh frame is the quicker of the two**, by its first uses (151.16–152.37 against 151.86–153.06):
the table's two rows that stood 7 ms apart were taken in two sittings, and what is left of the page's walk ranks
the same on either device (ADR 1619). `zoom_frame`'s 1× frame reads 78.6–80.4 ms against the CPU
backend's 47.2, 1.67×, and its step 76.3–77.8 against 56.4, 1.36× — HEAD read the same in that
sitting, so neither ratio moved for the change.

**`bug1721218_reduced.pdf`'s rows were re-taken on 2026-10-07 after ADRs 1594 and 1595**, three runs
of five rounds interleaved against exports of the tree before them and of ADR 1594 alone (load
1.2–1.8; the tree before read turn 153.07–153.51 and step 84.38–85.35, ADR 1594 alone 151.68–153.34
and 83.02–84.38): a run of shading quads is one instanced draw, each instance reading its numbers at
its index in a window of the pass's buffer — 237 draws a group render where its shading quads alone
were 3 583, `finish` 0.74–0.78 ms a render after the first where it was 1.42–1.46 — and the black
frame is walked and submitted while the device draws the chromatic one, its wait 1.3–2.2 ms → 0.37–0.44.
The turn is 1.5 ms quicker; the step does not move, because each row is drawn on a device of its own
and an overlapped frame needs a command encoder wgpu's pool does not have yet, sixteen Vulkan command
buffers allocated at once, about 3 ms in RADV (ADR 1595 section 3). On one device's eighth frame of
`zoom_frame`'s pair the step reads 72.0–72.6 ms against 75.0–75.9 for the tree before, and a fresh
device's first frame pays one such encoder on any tree — the 4.3 ms of `finish` ADR 1583 left
unattributed (ADR 1594 section 4). Its 1× frame on a fresh device reads 79.5–80.0 ms against the CPU
backend's 47.3–47.4, 1.68×, and its step 76.3–78.9 against 55.3–57.2, 1.38×, where they were.

**`bug1721218_reduced.pdf`'s rows were re-taken on 2026-10-06 after ADR 1582**, three runs of five
rounds interleaved against an export of the tree before it (load 0.4–0.6; that build read turn
157.86–160.31, `scene` 87.30–90.83, and step 84.37–85.75): the disc each of its 3 256 exact meets a
frame puts under a clip of 3 014 dots is measured from the two convex polygons on the frame's
helpers, where the bands' construction spent 45 000 instructions a pixel. The turn's `scene` is 5 ms
quicker; the step moves inside its runs' spread. Its 1× frame on `zoom_frame`'s GPU lane reads
79.5–80.8 ms against HEAD's 81.3–83.3 interleaved and the CPU backend's 47.3–47.7: 1.68×, and its
1.25× step 1.37×. A step's remaining host costs — `CommandEncoder::finish` 2.9 ms over its three
renders, the poll 3.0, the readbacks 1.5 — are its draws and its device, and are priced in ADR 1583.

**Warm cores move the light rows and not the heavy ones** (ADR 1577): the mesh page's turn reads
9.25 where cold cores after a second's idle read 11.2 to 11.7 on alternate runs of the gate, and in
the gate's interleaved runs the text and Type 3 pages read a few per cent quicker and every heavy
row moved within 5% either way. **And
`bug1721218_reduced.pdf`'s turn is 2 to 4 ms quicker** (161.26 → 159.23, its `scene` 89.52 →
86.62): the first sight of its group samples 132 ramps, 67 for the chromatic frame and 65 for the
black, and they are now made beside each other on the frame's threads by a cursor and a byte
rounding without a library call (ADR 1567); its step draws on ramps already made and does not move.
Its 1× frame on `zoom_frame`'s GPU lane is 81.5–83.9 ms against HEAD's 85.2–88.8 interleaved, the
CPU backend 47.5–48.5 in the same sitting: 1.72×, and its 1.25× step 1.38×.

**`bug1721218_reduced.pdf`'s rows before that were taken on 2026-10-06 after ADR 1555** (three
runs, load 2.0), and `turn_path`'s own children read the tree before it beside it: turn 191–203 → 167–172 and
step 118–126 → 87–90, all of it in `scene`, which on this page is raster's walk of 3 518
residue-clipped shadings and each render's pass — the exact meets made beside the walk (ADR 1541),
and each pass's shading quads reading one buffer of their numbers at their own offsets rather than
a buffer and a bind group each (ADR 1555). Its `scene` is two frames of one four-component group
(ADRs 1471, 1529). `personwithdog.pdf`'s rows were re-taken the same evening: on a quiet machine
they are where ADR 1513 put them, and a turn past its band's top is the processor's clock — after
a second's idle on a quiet machine, or with the cores it is not pinned to busy (ADR 1556).

The tree without ADR 1513 read, in the same sitting: the photograph's turn 69.40 (interp 65.24),
the Type 3 page's 12.24 (encode 10.84); every other row inside its runs' spread. **What took three
rows away from their recorded figures, bisected by commit and by hunk (ADR 1513)**: the
photograph's 32 → 76 ms was ADR 1495's decline of a scan with no `EOI`, which the restart plan never
needed and no longer makes; `issue14415.pdf`'s 11.1 → 16 is ADR 1443's two chords a flat piece
(16.1 → 11.6 with that one line taken out, a cost ADR 1443 priced at +50% and ADR 1455 re-measured
and kept); and the Type 3 page's 6.0 → 12.4 is the same two chords (about 4.5 ms) and ADR 1467's
exact meet of each glyph with its residue clip, whose mark edges were built on the walk's thread
(3.6 ms) and are now built by the fan-out's jobs (1.1 ms back). The other two are costs paid for
§10.7.4's area and are kept. `issue13931.pdf`'s rows were re-taken the same way after ADR 1519
(load 3.4), whose inversion writes the mask's opacity and leaves the multiplication's pass out:
interleaved process by process against the tree without it, the turn read 23.55 → 21.73 at the
minimum and 24.3 → 22.4 at the median, all of it in `interp`.

**The text page's turn is not two modes of the tree, but the processor's clock** (ADR 1519). Pinned
and quiet (load 0.4–1.8), eight processes each way interleaved: 7.6 to 9.9 ms as measured, 7.4 to
8.5 with a 30 ms spin on the pinned cores just before the turn, 8.8 to 10.8 with 1.5 s of idle
before it, and 11.9 to 13.9 on one core, where the encode does not fan out. What moves is the
fan-out's work per glyph, up to twice from round to round inside one process; the addresses
(randomisation off), the allocator's trimming and the cores the threads land on do not move it.
The band spans the spread.

**How the rows before these were taken**, from 2026-09-29: the text and `issue19802.pdf` rows were re-taken that day after ADR 1409, against a build of
the tree before it in the same sitting: minimum of three runs of five rounds, pinned, load 1.9–2.1.
The `issue14415.pdf` row was re-taken on 2026-09-30 after ADR 1431, minimum of three runs of
five rounds in one sitting, pinned, load 2.2–2.4. The Type 3 row was re-taken on 2026-10-01 after
ADR 1445, the same way against the tree before it (load 5.2–6.4; that build read 11.48 and 11.65):
each glyph's stroke is expanded once for all its placements in the tiling, where it was expanded
and tiled at each; p101 and `issue14415.pdf` did not move beyond the runs' spread.
The four image rows were re-taken on 2026-10-01 after ADR 1481, three runs of five rounds against
the tree before it in the same sitting (load 1.5–2.0; that build read 51.38 (36.16) on the plan,
37.87 (32.73) on `issue13931.pdf`, 34.90 (28.70) on `images.pdf` and 37.66 on the photograph): a
soft mask is held one byte a sample, a `/Matte`'s frame decodes beside its mask and is inverted
where it lies, and a frame with no restart interval, decoded with nothing else of its page beside
it, is cut at the rows an entropy pass finds. Unpinned the same day, `issue13931.pdf` 39.78 →
25.74, `images.pdf` 35.85 → 31.51, the plan 50.32 → 50.02. The four image pages' step rows and the
photograph's turn were re-taken on 2026-10-01 after ADR 1493, three runs of five rounds interleaved
page by page against the tree before it in the same sitting (load 3.0–3.4; that build read 13.72
(10.81) on the photograph's step and 46.28 (13.27) on its turn, 24.44 (15.68) on the plan's step,
9.14 (7.81) on `issue13931.pdf`'s and 11.52 (7.28) on `images.pdf`'s): an image's texture is
filled only where the frame samples it, a reduction made for those cells alone with its rows
premultiplied on the threads that made them, and a translucent band read off premultiplied column
sums. The photograph's step uploads 6.5 MB where it uploaded the whole 80. The rest are the
re-baseline's.

**A repaint of what is on the screen always fits**; **a page turn onto a page whose outlines the
device has not seen fits on two of the ten** — the expensive end of that gesture, where
`launch_path`'s `turn_ms` inside one already-drawn document is the cheap end; and
**`execute` — the device's own passes — is a few per cent of every row**, which is ADR 0387's 0.07%
on one page found again across every class. A frame that misses the refresh is a host thread,
every time.

**Where each page's turn goes is a different stage, and each has its ADR.** On text and on stroked
artwork it is raster's `encode`: ADR 1375's tiling of a tight bend and ADR 1389's fill set are the
cost (ADR 1395 has the per-commit table; ADR 1421 prices the tiling against its off arm), ADR 1395
takes a clipped mark and a stroke off the walk's thread, and ADR 1409 lets a repeated glyph, a rectangle and a compute tile queue behind the
marks before them, so a text page's glyphs and a zoom step's strokes are divided too; and ADR 1505
lets each of the fan-out's threads claim the next job rather than take a share fixed by weight in
advance, the first placement of a shared expansion before the placements that read it. What is
left is the walk and the commit, which are ordered by construction, and the stroke construction's
own cost. On the mesh page the scene walk divides `MeshRaster`'s rows across rayon's pool — byte-
identical by construction, since a mesh is point-sampled, and held to that by a calibrated test
(ADR 1259). On a photograph `interp` is the codec's own Huffman and IDCT: the decoder is asked for
the four-byte raster directly and the `DNL` walk reads a word at a time (ADR 1271, which also says
why the conditional walk that looks obvious is a refusal ISO/IEC 10918-1 does not permit), and a
codestream whose restart intervals begin on MCU rows is decoded in bands beside each other, each
band a codestream of its own (ADR 1433 — 53 of the corpus's 168 baseline frames of a megasample
or more). **The `transfer` of a photograph is not mostly bytes**: the queue moves the 20 MB a turn
draws in about 2 ms, and what the column holds is raster's area-averaging reduction on the host,
divided among the device's threads by rows (ADR 1433), an opaque band of it summed down its
columns once and each cell read off the sums (ADR 1457), a translucent band off premultiplied sums
the same way, and only the cells the window samples (ADR 1493) — so a zoom step's transfer is the
part of the image the window shows, reduced at the new factor. A frame with no restart interval is cut
at the rows one Huffman-only pass finds, each band's first DC re-coded from a prediction of zero —
but only where nothing else of its page is decoding beside it, because the pass is serial and on a
page whose other photographs already fill the pool it was measured a loss (ADRs 1457, 1481). On
`images.pdf` and the plan the
`interp` was this tree's own per-sample unpacking and soft-mask combination rather than a codec,
and both are single passes now (ADR 1433); the combination is a pass over the alpha bytes of the
raster the decode has just made, divided across the pool, the mask decoded beside its image, and
the plan's `ICCBased` conversion, which its memo already answered for 99.97% of its pixels, copies
three bytes where it rounded three floats (ADR 1469). A soft mask is held one byte a sample, the
codec asked for a grey frame's one channel, and a `/Matte`'s frame is decoded beside its mask and
inverted where it lies (ADR 1481). What is left of the plan's `interp` is `zune-jpeg`'s Huffman on
eight frames with no restart interval — four photographs and four `DCTDecode` masks, so all eight of
the pinned cores' threads are busy until the masks end. Dividing the pool among a page's frames and
cutting where a frame's share is two threads or more was built and measured a loss: a frame's bands
cost half again its whole decode in total, so the cut pays only with most of a pool idle (ADR 1505).

**The launch gate's figures** are *The launch path*'s above, re-taken on 2026-10-05 after ADRs 1531
and 1532 moved them. **The raster corpus gate**, pdf.js page one, readback included: 3.9–4.1 s through raster
at 1× (median page 1.34–1.39× the CPU backend) and 19.1–19.6 s at 4× (median 2.2–2.35×), 959 agree
and 2 differ at 1×, 958 and 0 at 4×; `PDFVIEWER_RASTER_SCALE` sets the scale. Its memory at 1× peaks
on `issue19517.pdf` (12 608 × 16 806): 5.15 GiB on 2026-10-01, the three whole-page rasters the
comparison holds, after the structural-similarity map was taken a band at a time where it had held
nine `f32` planes of the page and peaked the walk at 11.31 (ADR 1481).

**And a page of several photographs decodes them beside each other.** A pool task reads the
content stream ahead of the interpreter and starts each image's decode; the `Do` that draws it
takes the raster when it gets there, waiting where the decode is still running, so nothing is
presented earlier and the list is the one the run alone builds (the owner's answer to
`doc/questions/Q121`). On the three witnesses the turn's interpretation fell by between a third
and two thirds; a page of one photograph takes exactly the path it took before, because the first
image is left to the interpreter — this machine's slower core class decodes a photograph half
again as slowly as the faster — and a page whose resources reach fewer than two candidates starts
nothing. The population it helps is small: 39 of the pdf.js corpus's 958 first pages name two
images or more. ADR 1321 has the census, the pinned A/B and the frame rows;
`examples/image_decode_census` is the instrument.

**A device's first frame against its tenth** is `examples/first_frame`, which prints each frame
stage by stage with its page faults and raster's phases. On ISO 32000-2's page 7, medians of eight
interleaved runs on 2026-10-07, frame 1 is 6.70 ms over the steady frame at 596 × 842, 7.74 at
1191 × 1684 and 17.87 at 2382 × 3368. The encode holds 4.1 to 5.8 ms of it: the page's glyphs,
whose coverage the CPU lane makes once into the atlas. The scene holds 0.5 ms and the first
submission's recording and submit about 1. At 4× the readback holds 2.4 ms more. What a warm-up
thread could make for the frame is the atlas texture and the white stand-in, and they are worth 0.10
to 0.18 ms of its upload, so they are made where the first glyph needs them (ADR 1668). The offscreen
lane's host pass — §11.4.7's medium composited over the read-back, premultiplied and back — is
17 ms of *every* 4× frame and 1.2 of a 1× one (`first_frame`'s `host` column), and no window pays
it, because a window's scene draws the medium on the device (ADR 1687). **The encode's fan-out
starts its threads at every drain past the floor**: the text page's turn starts 115 at 24 threads
and 35 at eight, every other row of the table once a frame or never (`frame_budget`'s `threads`
column); a pool of the frame's own, started once, moved that turn's encode by 0.1 to 0.4 ms, mostly
inside its spread and not at all pinned, and is not built (ADR 1686). **A drain whose jobs meet a
residue clip lends those threads to the exact meets its commit records**, so the stroked Type 3 page,
every meet of which is recorded in its one drain's commit, starts 23 a frame at 24 threads and 7
pinned where it started 46 and 14, its rows inside their spreads; `bug1721218_reduced.pdf` keeps its
second set (ADR 1692): its chromatic frame's last 232 meets are recorded by a drain that a group's
layer boundary forces and that stays under the floor, so the frame's own helpers make them. A scope
of the frame that kept the first drain's threads until the walk ends started 30 rather than 37 a
pinned turn and moved no row outside its spread, and is not built (ADR 1704). The photograph's 23
are its reduction's row split, one scope a turn and none a step, the only set on every photograph
page `turn_path` times: starting them is 0.10 ms at eight threads and 0.49 at 24 against 4.4 ms of
one thread's reduction, and capping them at 4, 8 or 12 moved no row (ADR 1704).

## Where this program stands against the others

**Measured on 2026-10-14 against okular, `mutool`, `pdftoppm` and PdfCraft** (upstream `e4028b3c`,
built `--release`), on the owner's witness and on the launch gate's six documents (ADR 1900). HEAD
was `77fa741b`. The witness is `demo_heavy_engineering_A1.pdf` from
<https://github.com/cyfung1031/BergPDF> (`a9f4bac2`, `sample/`), linked from PdfCraft's issue 563.
It is not in the repository. Every window was timed by one instrument, not by its program's own
clock: `xwd -id` photographs every 9–32 ms, and the first picture equal to the settled one is the
figure. `quorra`'s own trace agrees within one picture.

| the witness, s | `quorra` | `quorra-gtk` / `-qt` | okular | PdfCraft | headless |
|---|---|---|---|---|---|
| first frame, owner's display | 2.04–2.26 | 1.72 / 1.70–1.76 | 11.34 | 6.95–8.04 | `quorra-transform` 1.13–1.16, `mutool` 4.71–4.76, `pdfcraft-cli` 5.71–5.75, `pdftoppm` 10.05–10.22 |
| zoom step, owner's display | 0.74 | 0.46 / 0.41 | 11.53 | 2.81–2.96 (Xvfb) | |
| turn into it, owner's display | 1.95 | 1.61 / 1.83 | 4.44 | 1.99 | |

On the six ordinary documents, `quorra`'s first frame on the owner's display is 0.071–0.184 s.
That is the quickest of the five windows on five of the six; okular is 0.231–0.444 s and PdfCraft
0.264–1.402 s. Every program's turn and zoom step there is within one or two refreshes of the
instrument's 20–30 ms floor, except okular's zoom on two documents (0.22–0.42 s) and PdfCraft's
(0.07–0.21 s).

Two figures are still behind, and neither is visible in a window:

- **`pdfcraft-cli` reads small pages faster**, by 2–10 ms, headless. On `WTPDF`, 60 M of 97 M
  instructions are page 1's 350 × 350 `ICCBased` photograph, converted sample by sample in
  `pdf_model::image::convert_three`. PdfCraft builds one 8-bit transform instead.
- **The witness costs `quorra-transform` 1.84–1.86 GiB and 11.5 CPU-seconds**, against `mutool`'s
  278 MiB in 4.7 s. The heap peaks in the draw's planning, at 1 266.5 MiB under massif: the joined
  list's 4.4 M commands and their paths, and the one 84.1 MiB vector of their bounds the list keeps,
  which the strip planner borrows rather than copies (ADR 1940); the inflated stream is let go
  segment by segment as it is read, and the frame is under one percent (ADRs 1915 §3, 1924). Taken by `wait4` with the huge pages off on twenty-four threads, the peak is
  1 574–1 635 MiB, and on four 1 439–1 442 MiB (ADR 1924).

What is left on the witness's first frame is the drawer. The page is interpreted at 0.77–0.95 s,
and one thread then draws it for 1.24–1.27 s more. ADR 1888 measured the pooled draw at 0.49–0.52 s.
**After that build, ADR 1900 calls performance at diminishing returns**, and names the refactoring
targets a code-improvement batch takes.

**A zoomed window costs what it keeps.** A toolkit window draws a page zoomed past its viewport as
the window shows it (ADR 1930), from the commands that reach the window, and those are named by
their indices into the page's own list rather than copied (`pdf_render::Selection`, ADR 1980): on
the witness at 1200 × 900, a window of 83 % of the page — 98 % of its commands — lands in 495–517 ms
on four threads and 333–381 on twenty-four, 118–270 and 100–130 ms sooner than the copy let it, and
ties the page drawn whole; one of 63 % is ahead of it. **So the toolkit's bound is in commands**:
`viewer_host::oversize` draws a page as its window where the window keeps at most seven eighths of
the page's commands or half its pixels, the share estimated before the draw from a stride of 4 096
commands in 80–580 µs on the toolkit's own thread (`DisplayList::share_reaching`, ADR 1994).
`viewer-host`'s `examples/window_against_whole` is the instrument, and prints each drawing's digest
beside its clock, and each window's commands kept beside the estimate.

## What a soft mask cost, and what naming one constant took off it

**Instrument: `crates/pdf-model/examples/open_one`**, which opens, interprets and rasterises one
document in a process that can be killed, with per-stage timings — plus scratch counters through
`render-cpu` for the round that took the measurement (ADR 0271, not committed).

**Where the two slowest documents of a 65 944-document sample of the web spend their time.** Both
complete; neither reports anything; neither is slow to *parse*:

| | `Document::open` | page one | `interpret` | rasterise | total |
|---|---|---|---|---|---|
| `0423548.pdf` (1843 × 5103) | 6.8 ms | 7.8 ms | 2.10 s | **23.3 s** | 25.4 s |
| `6081357.pdf` (2552 × 1693) | 3.8 ms | 4.5 ms | 0.27 s | **52.3 s** | 52.6 s |

**And inside the raster, in one line.** `build_soft_mask` drew each mask group into a buffer the
size of the *target* and converted all of it — `Pixmap::take_demultiplied` allocating a second
target-sized buffer and dividing by the alpha per pixel, then `SoftMask::values` deriving §11.5.3's
luminosity in floating point per pixel:

| | distinct soft masks | builds | the value pass | pixels | of which wholly transparent |
|---|---|---|---|---|---|
| `0423548.pdf` | 89 | 456 | **22.4 s of 25.4** | 1 686 997 422 | 1 662 342 098 — **98.54%** |
| `6081357.pdf` | **912** | 895 | **51.0 s of 52.6** | 3 866 879 720 | 3 865 478 534 — **99.96%** |

A 4.3-million-pixel page with 912 distinct masks does 912 times the page's own work, and 99.96% of
it derives the same constant: a mask group covers its `/BBox` and the rest of the buffer is the
transparency it was allocated as, for which §11.6.5.1's answer is one number. `SoftMask::outside()`
is that number, computed once. **The two arms of the branch call the same function, so this is
exact rather than approximate** — and no page of the oracle's 1794 or quorra's 957 moved.

**What it is worth**, three samples each, `[profile.release]`, machine otherwise idle:

| document | before | after | |
|---|---|---|---|
| `0423548.pdf` | 25.70 / 25.78 / 25.80 s | **6.61 / 6.70 / 7.26 s** | 3.7× |
| `6081357.pdf` | 53.61 / 53.75 / 53.78 s | **3.72 / 3.92 / 4.02 s** | **13.6×** |

Spreads of 0.10 and 0.17 s before, 0.65 and 0.30 s after; both differences are two orders of
magnitude larger than either.

**And the survey's `slow` count is not how to state that**, which three passes over all 145
archives established: before **2**, after **0**, and a third pass on an idle machine **1** — a
different document, `1284722.pdf`, which takes **11.13 / 11.14 / 11.23 s alone** and crossed the
30 s budget only because the survey rasterises 24 documents at once. A per-document wall-clock
budget measured under a 24-way parallel load is a property of the machine as much as of the file.
Every other line of the survey is identical before and after: 65 944 documents, 1138 incomplete,
173 unopenable, 52 pageless, 45 locked, 23 encrypted, budget refusals 48 / 31 / 4 / 1.

**What is left on those two pages, and it is not this.** `0423548.pdf`'s remaining 6.6 s is 2.1 s of
interpretation and **2.85 s of `initial_backdrop`**, which copies the whole *surface* into a fresh
buffer for each of its 136 groups, 132 of them non-isolated — **4.3 GB** of buffer allocated and
copied where the groups' own bands are **82 MB**, a factor of 52. (The surface is a strip rather
than the whole page here, because the page is drawn in strips; the 4.3 GB is the counter's own
sum rather than 136 × the page.)
`6081357.pdf` allocates 31.6 GB of target-sized group buffers for 487 MB of band. The buffer is
target-sized on purpose (one coordinate system rather than two that have to agree), and taking it
to the group's own band was `doc/todo/40`'s item. **The copying half of it was taken in the
four-hundred-and-ninety-third session** (ADR 0328): the backdrop copy, the mask conversion and the
mask storage are banded — byte-identically, because none of the three is drawing arithmetic — while
the drawing buffers stay target-sized on ADR 0219's argument. The numbers are that ADR's; the chain
half of the item stays in the todo file. **The drawing itself followed in the
eight-hundred-and-fifty-ninth for the one construction where nobody can read most of it** (ADR
0783): a soft mask's group is evaluated only over the rows its consumers' clips can reach, which
took a Tika-corpus page of 3059 one-consumer masks from 41.5 s to 1.5 s, and these two documents
down again to 2.27 s and 1.07 s, at a departure of one level on one pixel of one corpus page —
the ADR carries the A/B and the exactness argument.

**What the four resource bounds cost, over the same 65 944 documents** (ADR 0271, and
`doc/todo/49` has the reasoning). Every one of the 83 documents they refuse was opened with its
bound lifted, one process apiece:

| bound | documents | with the bound lifted |
|---|---|---|
| `MAX_TILES` 4096 (retired by ADR 0810) | 48 | all terminate, 0.06–14.2 s, wanting 4104–895 500 tiles |
| `MAX_OPERATIONS` 4 M | 31 | all terminate, wanting 4.1–53.6 M **lexer tokens**, 0.27–49.9 s |
| `MAX_FORM_DEPTH` 16 | 4 | **all four are cycles**: lifted to 256, all four reach 256 |
| `MAX_STATE_DEPTH` 256 | 1 | wants 337, draws in 0.05 s |

and one number that is a property of the loop rather than of any document: with `MAX_TILES` lifted,
**1 000 000 empty tiles interpret in 889 ms reporting nothing** — 0.89 µs apiece, and `/XStep 0.001`
over a 600-unit fill states 3.6 × 10¹¹ of them, about four days. None of the four bounds moved then;
`MAX_TILES` went in the eight-hundred-and-eighty-second session (ADR 0810), because an empty cell
need not be looped at all, a site the fill cannot reach is not copied, and every other site is a
copy bounded in *commands* — `MAX_TILE_COPIES`, 65 536 a tiling. `7680183.pdf` draws in 2.2 s where
it took 3.3, four fifths of its sites being outside the polygons they hatch; `2760154.pdf`'s
762 930 sites are past that, and are laid as blocks of joined sites (ADR 10202).

**And the second column of that table was in the wrong unit for the whole of the bound's life**
(ADR 0306). `MAX_OPERATIONS` said *operators* and counted lexer tokens, which §7.8.2 makes seven of
for one `c`; the counter now counts operators and the value is unchanged at four million. Measured
in the right unit over 926 680 pages of 65 967 crawled documents, 48 pages pass four million tokens
and **8** pass four million operators — so the row above is a population of *tokens* and a round
re-running it should expect a smaller number. The instrument is
`cargo run --release -p pdf-model --example content_budget_census -- <dir>…`, which counts both in
one pass and prints the largest decoded stream and the largest page `/Contents` total beside them.

## What a document-wide search costs, and what a bound on memory bought

**The instrument is `viewer-core/examples/find_cost`**, which drives `Command::Find`'s pump with no
host at all — nothing rendered, nothing presented — because the first measurement of this feature
measured a host: 19.25 s of which 13 s was `viewer-ui` putting a whole window on the screen per step
(ADR 0250). A needle the document does not contain is the worst case and the only one whose cost is
a property of the document rather than of where the word sits.

**Where a cold search's time goes**, ISO 32000-2's 1023 pages, `--profile gates`, medians of three:
§7.7.3.2's page tree walked from the root by `Pages::get`, once per page, **1.12 s (19.6%)**; the
content stream through `interpret_with`, **4.59 s (80.4%)**; building the index itself,
`Pages::new` × 1023, **2.8 ms**. The readback of the whole document is **2 658 697 bytes**.

**What the readback cache bought**, four-hundred-and-twentieth session, ADR 0256 — medians of seven,
against the same binary with the budget set to zero so the two differ in the cache and nothing else:

| | before | after |
|---|---|---|
| first (cold) sweep, 1024 steps | 5.51 s (5.50 – 5.66) | 5.61 s (5.42 – 5.74) — **unchanged**, inside the spread |
| repeated sweep | 5.45 s (5.37 – 5.50) | **7.27 ms** (6.13 – 8.16) |
| peak RSS, one sweep | 209.6 MB | 211.9 MB |
| peak RSS, two sweeps | 234.0 MB | 211.9 MB |
| readback held | — | 2 658 697 of 4 194 304 bytes, 0 evicted |

The two RSS rows are worth reading together: a cache costs 2.3 MB on a single sweep and *saves* 22
on a second, because the second sweep no longer interprets a thousand pages. The budget is 4 MiB per
open document, `viewer_core::readback::BUDGET`, and `Viewer::readback_cache` is how a person reads
what it holds — `quorra --trace=search` prints it when a search ends.

**And in the window**, `Xvfb` at 1100×1200 with lavapipe, timed from the key press to the line the
search prints, medians of three:

| | `SEARCH_REDRAW` = 16 steps | `SEARCH_PROGRESS` = 100 ms |
|---|---|---|
| first search | 4.94 s | **4.79 s** (4.756 – 4.789) |
| repeated search | 0.51 s | **0.021 s** (0.018 – 0.026) |

A repeated search costing 7.27 ms inside `viewer-core` cost **0.51 s** in the window, and all of the
difference was the progress count: 1024 ÷ 16 = 64 whole windows presented at about 13 ms each to
move a digit. That constant was right when ADR 0250 measured it, because a step then cost 5.7 ms —
**a step count is a proxy for time, calibrated against one step cost**, and when the step cost fell
by three orders of magnitude the proxy stopped tracking what it stood for. It is a clock now, in the
host, where `doc/ui-boundary.md`'s rule 3 permits one.

**What was left of a cold sweep after that, and what took it, is three ADRs and not this
paragraph** — §7.4's filter chain memoised (ADR 0317, −36.5% of a hundred-page sweep), §7.7.3.2's
page tree walked without copying (ADR 0330, −12.1% of the whole), and the key a dictionary lookup
allocated (ADR 0335, **−1.92%**: 37 642 044 068 → 36 920 639 974 instructions, with `malloc` down
19.1% and `free` down 15.7% because `Dictionary::get` stopped building an `Arc<[u8]>` on each of
3 278 302 lookups). All three are callgrind, two binaries from one tree, and all three produce a
byte-identical readback. **What is left is `interpret_with` at 93.5% of the sweep**, which is the
page being read: the only way to make it smaller is to read fewer pages, and both ways of doing
that are refused with numbers in ADRs 0250 and 0260.

## What the object cache does, and what making it `Sync` cost

**Counted rather than guessed, in the four-hundred-and-twenty-fourth session** (ADR 0260), with a
temporary counter build — one `AtomicU64` per call site inside `pdf_syntax::Document`, not in the
tree, because a counter on `Document::get` is a counter on the hottest path in the program. ISO
32000-2, 1023 pages, 101 318 objects:

| | `get` | hits | `load` | `expand` | `resolve` | `get_key` | `decode` |
|---|---|---|---|---|---|---|---|
| a page turn (page 2) | 133 | 80 | 53 | 41 | 3 881 | 813 | 17 |
| a whole cold sweep, per page | **829.3** | **768.9** | 60.4 | 55.8 | 8 710.6 | 4 275.3 | 12.4 |
| the same sweep again, per page | 829.3 | **829.3** | **0** | **0** | 8 708.4 | 4 272.4 | 11.7 |

Three readings, and two of them were not what the tree assumed. **The object cache answers 92.7% of
a cold sweep and 100% of a repeat, and that is worth 5.5% of the wall clock** — 6.15 s against
5.81 s, medians of three — so a sweep's seconds are not in `Document::get`. **`resolve` is called
ten times as often as `get` and mostly touches no cache**, because most objects are not references;
only `get` takes a borrow, which puts the borrow count at about **1 070 a page for 6 ms of work**.
And **`decoded_stream_data` was not memoised at all**: 12 717 calls over one sweep and **11 975 over
the second sweep of the same document**, which is a filter chain re-run. `document.rs`'s module
comment claimed otherwise and was corrected; the section below is what the four-hundred-and-eighty-
second session found when it priced those calls.

**What `RefCell` → `RwLock` cost**, which is what made a `&Document` shareable between threads:

| | `RefCell` | `RwLock` | |
|---|---|---|---|
| `callgrind_interpret`, instructions | 2 208 807 721 | 2 209 269 060 | **+0.021%** |
| `callgrind_open`, instructions | 78 464 732 | 78 357 201 | **−0.14%** |
| `find_cost` cold sweep, medians of seven interleaved | 5.69 s (5.61 – 5.91) | 5.78 s (5.54 – 5.90) | inside the spread |
| launch, `document joined`, twelve samples interleaved | 5.46 ms | 4.95 ms | inside the spread |

The launch's *whole* figure is deliberately not quoted against itself: `EventLoop::new` ran 28 to
55 ms across those twenty-four launches and **which end of that range a run landed on depended on
whether it was the first launch after the X server went idle**, not on the binary — reversing the
order reversed the apparent difference.

## What §7.4's filter chain costs when a document is read end to end

**Counted before anything was built**, four-hundred-and-eighty-second session (ADR 0317), with a
temporary counter build in `Document::decoded_stream_data_reported` — the call sequence keyed by the
address and length of the encoded bytes, so a repeat is a repeat of the same allocation. One sweep
of `interpret_with` over ISO 32000-2's 1023 pages, `--profile gates`:

| | |
|---|---|
| calls, of which filtered | 12 734 / 12 586, over **3 936 distinct streams** |
| calls that decode something already decoded | **8 798** |
| of the sweep's wall clock, inside `decoded_stream_data` | **24.6%** |
| of the sweep's wall clock, decoding *again* | **23.4%** |
| decoded bytes | 877 MB, of which **830 MB is re-inflation of 46 MB** |

Three streams are 3.2 s of the 3.9 — 193 KB inflated 1993 times, 136 KB 1486 times, 96 KB 808 times.
They are the document's font programs, and a font program is decoded once per *use*. **This is the
same measurement `doc/todo/41` took at 0.7% and it is not a contradiction**: that one walked a corpus
one page per document, where nothing can repeat. The counts are deterministic; the two *shares* are
one run's ratio, taken inside the process so both halves meet the same machine — a quieter run of
the same build put them at 29.5% and 28.1%.

**What the memo buys, in instructions**, because the machine carried a load average of 20 to 30 that
session and a wall clock on it is not evidence — seven interleaved samples an arm gave medians of
9.75 s against 6.73 s with ranges of 9 s and 8 s, which is the right direction and no number. Two
binaries from one tree, `DECODED_BUDGET` set to 0 for the off arm, under callgrind:

| | instructions | |
|---|---|---|
| ISO 32000-2, 100 pages, no cache | 4 933 481 135 | |
| ISO 32000-2, 100 pages, 4 MiB | **3 133 405 696** | **−36.5%** |
| the same again | 3 132 945 345 | 0.015% apart |
| `issue6961.pdf`, 2 pages, 276 decodes of which 2 repeat, no cache | 942 918 105 | |
| the same, 4 MiB | **920 371 576** | **−2.4%** |

The readback both arms produce is byte-identical, which is the search path's standing gate. Peak resident over a
full sweep is **213.6 / 214.0 MB with the cache against 211.6 / 209.6 without** — the budget, and
nothing else. A least-recently-used replay of the recorded sequence says what the bound gives up:
1 MiB saves 21.4% of the sweep, 4 MiB saves 23.1%, and an unbounded cache holding the whole 46.6 MB
working set saves 23.4%.

### And the arm where the decode produces nothing, which was left out until ADR 0437

A `FilterRefusal::TooLarge` costs up to `Limits::max_stream_len` of inflation to reach and was
answered again on every read, so a document naming one refused stream from every page paid a
gibibyte per page. The memo keeps the refusal now, under the bound it was reached under. Twenty
pages of one hex-wrapped Bomb B in a form `XObject` — the chain that defeats §7.8.2's window, which
is what the shape had become since ADRs 0427–0430 — one cold `find_cost` sweep, three runs an arm,
alternating:

| | cold sweep, 20 pages |
|---|---|
| without | 5.92 / 6.12 / 5.92 s |
| with | **2.76 / 3.23 / 2.89 ms** |

An ordinary 25-page document is inside the noise either way (47–51 ms against 36–55). What the memo
still declines is a refusal whose *encoded* bytes do not fit the budget, because the entry pins them.

## What a strip costs a scanned page, and why the planner could not see it

**`render-cpu` cuts a target into strips and replays the display list into each**, and
`pdf_render::replay_ratio` bounds that replay by the **rows** a command covers. That is exact for a
fill and blind to `Image::area_averaged`, whose cost is per *source* sample and does not shrink with
the band — so a page of one deep reduction reads as a replay of 1.00 and reduces the same samples
once per strip.

`issue12963.pdf` page 1 — a 2480×3506 `JBIG2Decode` scan on 596×842 — under
`examples/callgrind_rasterise`, two draws, both arms one sitting, pinned to four cores so that the
ratio is legible:

| 4 strips, 2 draws | before | after |
|---|---|---|
| whole program | 3 884 597 422 | **2 248 310 893** |
| `Image::area_averaged` | 2 178 913 072 (56.1%) | **544 728 268** (24.2%) |

Exactly fourfold on the reduction, which is the strip count. Unpinned, the machine grants thirteen
strips and the before arm spends **75.74%** of the whole program in that one closure.

**`examples/strip_spans`**, medians of five interleaved runs an arm on a quiet machine, each figure
already the fastest of five renders — before, the page got *slower* the more strips it was granted:

| strips | 1 | 2 | 4 | 8 | 16 |
|---|---|---|---|---|---|
| before | 17.0 ms | 14.0 | 13.3 | 20.2 | 30.9 |
| after | 14.0 ms | **10.8** | **7.8** | **6.7** | **6.7** |

The one-strip row is the control, where there is one reduction either way; a page with nothing to
share is unmoved too
(`scan-bad.pdf`, one command, one strip: `Image::area_averaged` at 527 379 600 in both arms).
`render_cpu::images` reduces each image once on the thread that plans the strips and holds it on the
rasteriser, on ADR 0297's key, so a host that redraws one page keeps it as well — 957 rasterised
first pages byte-identical. **The memo may not block**: a lock held across `area_averaged` is
re-entered by its own thread, because rayon can steal another strip's job onto the stack that is
waiting inside `par_chunks`. Both blocking forms were written and both deadlocked the corpus gate.
ADR 0731.

## What cross-page parallelism buys, and at what memory

**`pdf-model/examples/parallel_sweep`** reads every page three ways — one thread; N threads over one
`&Document`; N documents opened from the same bytes, one per worker — inside a pool built with
exactly N, because `interpret` bands §8.9.5's colour conversion across
`rayon::current_num_threads()` of its own. All three read the same 2 658 697 bytes at every count.
Medians of three, 12 cores / 24 threads, background load average about 4 (ADR 0260):

| threads | one | shared | per-thread |
|---|---|---|---|
| 1 | 5.97 s | 6.02 s | 6.10 s |
| 4 | 6.01 s | 1.93 s | 1.98 s |
| 8 | 6.08 s | 1.59 s | 1.50 s |
| 24 | 6.11 s | 1.61 s | **1.18 s** |

Repeated on warm caches at 24 threads the order reverses — **shared 1.11 s, per-thread 1.22 s** —
because a cold shared sweep takes 61 836 exclusive locks and a warm one takes none, while the
per-thread arrangement re-opens 24 documents. Peak resident, `VmHWM`, two sweeps each: one thread
**225 MB**, shared **398 MB** at 8 and **625 MB** at 24, per-thread **488 MB** at 8 and **966 MB**
at 24.

So **cross-page parallelism was never blocked by `!Sync`** — N documents in N threads needs nothing
from this crate and is the faster of the two here — and a 4× first-search speedup costs 2.8× to
4.3× the peak memory, against an owner's stated "1 GB is definitely too much". ADR 0260 declines it
for now and says what would change the answer.

### And what a CPU-second is worth under simultaneous multithreading, which the transform suite found out

`pdf-transform render` over pages 1–200 of ISO 32000-2 at 150 dpi, the `gates` profile, one
sitting (session 868, ADR 0801): one thread 8.1 s wall at 7.9 s CPU; twenty-four threads 1.1 s wall
at 19.9 s CPU. The first landing read the ratio as a 2.4× cost to attribute. **Twenty-four
single-threaded processes over disjoint page ranges, sharing nothing, cost 20.6 s of CPU for the
same pages** — so the whole of it is the machine's: twelve cores with two hardware threads each,
at an all-core clock below the single-core boost, make a CPU-second at 24 threads worth less than
half of one at 1. The rule from it: **on this machine, user time across thread counts is not a
measure of work; compare against N separate processes before attributing anything to sharing.**
What *was* this crate's showed only at low thread counts, where a CPU-second is worth what it was:
`map_init` gave every rayon *split* — not every thread — its own `FontCache`, so two threads cost
14.3 s of CPU for 7.9 s of wall clock, no faster than one. One shared cache: 7.9 s CPU, 4.1 s wall.
The table is in `crates/pdf-transform/src/render.rs`'s module comment.

## What the window itself has been measured at

**This was `doc/HANDOVER.md`'s gate table's `window` row**, moved here whole in the three-hundred-and-ninety-fifth rather than deleted with the rest of that table's narrative: it is not a gate — `Xvfb` and `xdotool` are not build dependencies and a test that skipped silently would be worse than none (`doc/environment.md` has the recipe) — but every figure in it was taken by running the program, and the loop it exercises is the one no gate touches.

**Tab draws a focus ring** — `160F-2019.pdf` under `Xvfb`, two presses, the ring round its first widget, captured with `xwd` (ADR 0126's recipe, and `xdotool windowfocus` before `key --window` is what makes the press arrive). page one of ISO 32000-2 drawn in a real window on `Xvfb`, presented in **22.4 ms**, and five arrow keys turn to page 6 presenting in **9.5 to 15.9 ms** with nothing refused — re-run in the three-hundred-and-ninth at 9.6 to 22.7 ms over the same five keys, with the whole launch **125.4 ms** on a machine running the corpus gates beside it (`arguments` 0.016, `chrome fonts` 3.4, `event loop` 28.9, `window` 29.2, `graphics instance` 33.2, `graphics device` 55.0, `document joined` 58.9, first present 125.4). Measured undisturbed in the two-hundred-and-ninety-second, where the whole launch is **98.8 ms** (ADR 0179's timeline, ADR 0185's threads), on `lavapipe` through quorra and so not comparable with a real adapter, where `examples/first_frame` puts the first frame at 18.2 ms and the tenth at 4.1; the shape is what the row is for. **The sidebar opens by itself** — that document states `/PageMode /UseOutlines` — and its title bar reads *ISO 32000-2:2020 (PDF 2.0) including Errata Collection 3* rather than the file name, because it also sets `/DisplayDocTitle` — and since the two-hundred-and-ninety-fourth that string comes from the `dc:title` Table 147 actually names rather than from `/Info /Title`, which on this document happens to say the same thing **Re-run whole in the three-hundred-and-thirty-fifth**: five arrow keys turn ISO 32000-2 to page 6 under `Xvfb`, presenting in **8.7 to 15.6 ms**, with the launch at **98.5 ms** to the first present and the sidebar open on §12.3.3's outline — and the outline's rows carry the placeholder boxes of ADR 0195, which is two features meeting in one screenshot **And a click places the caret and a drag selects inside a value, in the three-hundred-and-eighty-eighth**: the same `160F-2019.pdf` under `Xvfb`, a click at (430, 174) into `A.NOM` and `t y p e d` leaving the caret at **x = 381–383** over rows 169–179; a second click at **x = 368** moves it to **x = 369–371** — the only pixels in the whole frame that changed — and one `x` there sends `SetField { value: "typxed" }`, the letter landing at offset 3 because that is where the click was. A drag from 358 to 382 highlights **x = 357–382** in the selection's own blue (the pixel at x = 370 goes from (216, 226, 237) to (119, 160, 237), and 350 and 390 do not move) and **sends no command at all** — three moves, three presents at 37.1, 27.2 and 25.0 ms, `pointer Dragged` absent from the trace. Ctrl + C says *copied 5 bytes out of the field*, Ctrl + X sends `SetField { value: "d" }` and Ctrl + V puts `typxed` back byte for byte, each one `Edit::SetField` and no new message. And `o` typed at the field reaches the field — `typxeod` — with **zero columns changed left of x = 300**, which is the sidebar not toggling (ADR 0225). | ADR 0126's recipe, session 335 | **And the owner's own report closed in the window, in the three-hundred-and-fortieth**: `doc/PDF20_AN001-BPC.pdf` page 3 under `Xvfb`, twenty presses of `+` to the 6400% clamp and six of `-` back, with §12.3.3's outline panel's ink flat at **19.82, 19.82, 19.89, 19.89, 19.89** — the sidebar that used to be its background rectangle alone above ~2000%, drawn whole at every rung (ADR 0198). **And a person fills in a form field in it, in the three-hundred-and-forty-ninth**: `160F-2019.pdf` under `Xvfb`, a click at (430, 174) landing on the field `A.NOM` — which the program says out loud — then `t y p e d` and one Backspace, with the field's own row reading **23.84, 28.79, 27.55** of 255 and the word *typed* becoming *type* in the picture (ADR 0201). **And it shows a caret, in the three-hundred-and-seventy-first**: the same click into `A.NOM` puts a two-pixel line at **x = 356–357** of the empty field — column ink 2656 and 2361 of a possible 4080 over the sixteen rows the caret spans — `typed` moves it to **381–382**, two `Left` presses to **370–371**, and a Backspace *there* sends `SetField { value: "tyed" }` and leaves it at **364–365**, which is the middle of a value being corrected rather than deleted back to. Escape takes it off the screen (the darkest columns in that band are the glyphs' own, 358, 361, 366 and 375) **and the program is still running**, which it was not before this round. An arrow key sends no command at all and presents in **20.6 and 18.4 ms**; a character costs an edit of 5.1 to 8.5 ms and a render beside it. And the tab key aims the keyboard: one press, no click, and `x` reaches the field `F.1` with the caret at **x = 394–395** (column ink 3702 and 3611) — §12.5.1's ring and §12.7.4.3's caret in one screenshot (ADR 0211). **And it declines an operation on the document's instructions, in the three-hundred-and-seventy-third**: a hand-built form whose author certified it `/P 1` under `Xvfb`, a click at (300, 480) landing on the field `name` and one `t` — and the window prints *this document's author certified it as final (§12.8.2.2's /P 1), so it permits no change at all — filling in a form field was not done*, then *this reader is obeying that; --ignore-restrictions turns it off*. Started again **with that flag**, the same click and `t y p e d` are accepted, `s` writes 1598 bytes, and the update's own bytes carry `typed` above the producer's 1004 unchanged byte for byte with the `/DocMDP` still in them — which is the two halves of ADR 0212 in one host: turning the restriction off is the reader's, and nothing about the file was made to lie.

## What the rendering library's feedback loop has closed

**And a fourth, closed in three rounds from the three-hundred-and-thirty-sixth, which is the
`doc/QUORRA_FEEDBACK.md` loop working twice.** Two symptoms at high magnification — quorra's GPU
coverage lane drawing the **wrong glyph** after a larger frame, and this host's **sidebar** losing
its rows above about 2000% — turned out to be one defect: the winding texture is kept between
frames and grown to the tallest sheet any frame has needed, and what leaked across frames was its
*size*, so a shorter frame's geometry was stretched by `held ÷ sheet` and every tile resolved what
the stretch had put under it. Reported with a two-frame reproduction, **answered upstream at
`52b07f29`**, and verified here the day it was published: every rung of `zoom_ladder`'s descent
equals its ascent, `chrome_ladder`'s one-device pass equals its device-per-rung pass, and §0's
corpus gate is unmoved at **914 / 42 / 1 / 17** — which the feedback document recorded as 913 / 43
for sixteen sessions and the three-hundred-and-eighty-fourth corrected. What this tree owed and now
has is the *instrument*: no gate here rasterised more than one display list, and a window draws
several into one scene.

**And a fifth, which was a request rather than a defect: §12, a backend a caller can name.**
Answered at `2531f447`, which is what `Cargo.lock` pinned from the three-hundred-and-eighty-fourth
session until the four-hundred-and-thirty-eighth moved it to `89d7dd77` for §11.4.4's flag (ADR 0274) — `create_instance_with(backends)` exactly as asked, plus `Device::adapter_names_on`,
which closes the trap the parameter would otherwise have opened, and a decision *not* to read
`WGPU_BACKEND`. `quorra --backend` is what this tree does with it (ADR 0221). The same pull
carries `7cbf6e8`: a `Device` now joins its warm-up thread in `Drop`, because a device dropped
before it was warm could reach `exit()` with a thread still inside `vkCreateGraphicsPipelines`
while Mesa tore the driver down under it — a crash *after* a test suite reports success, which is
the shape nobody attributes. Both ladders and all eight gates were re-run on the new revision and
none moved.

**And a third, closed on the other side of a boundary.** A frame the graphics device refused left
the window blocking a second a present, for ever, and the mechanism was in the rendering library:
the swapchain texture was acquired *before* the frame budget was checked, and `Timeout` was the one
swapchain state that did not ask for a reconfigure. Written up in `doc/QUORRA_FEEDBACK.md` §7 and
**answered at `4aab7e2` in all three shapes it asked for**, including a `Device::invalidate_surface`
for a host that needs to say so itself. Re-measured by restoring this tree's own defect locally and
running the original report's recipe: a refused present costs **6 ms instead of 1.008 s**, nothing
reports `Timeout`, and the drag keeps updating. A page the device refuses for the other reason —
`bug1721218_reduced.pdf`, whose coverage outgrows a 16384 × 16384 scratch image — came back on the
processor in 1.68 s and the window zoomed, scrolled and opened its sidebar afterwards. That page's
rasterisation halved in the three-hundred-and-ninety-ninth (ADR 0236) and the 1.68 s has not been
re-taken; the refusal is quorra's and is unchanged.

### 4. Performance

**One fair comparison exists, and a second Rust renderer was tried and is not one.** Every other
renderer here is C; `hayro` is Rust, forbids unsafe, and rasterises on the CPU single-threaded as
we do. `rasterrocket` is Rust too and fails all three of the other conditions — 335 `unsafe` sites,
CUDA and Vulkan, and no way to start the clock inside its process. ADR 0136, and the summary is
below.

| | 139th | 125th | 119th | 106th | 99th | 73rd | 65th | 58th |
|---|---|---|---|---|---|---|---|---|
| total, ours | **6.91 s** / 863 complete pages | 6.04 / 865 | 7.08 / 864 | 6.99 / 862 | 7.08 / 859 | 6.91 / 858 | 6.20 / 852 | 7.13 / 852 |
| total, `hayro` | 47.89 s | 41.02 | 41.28 | 39.59 | 49.03 | 41.87 | 34.93 | 39.03 |
| **median page** | **2.15×** slower | 2.16 | 2.13 | 2.14 | 2.15 | 2.14 | 2.15 | 2.29 |

**Quote a total against a total taken the same afternoon.** Both totals rose ~15% between the
hundred-and-twenty-fifth session and the hundred-and-thirty-ninth — ours 6.04 → 6.91, `hayro`'s
41.02 → 47.89 — while the median ratio moved 2.16 → 2.15. Two independent programs do not slow
down together; the machine did. **The ratio is the measurement and the totals are the machine**,
which is also why the 6.04 s was never an improvement on the 7.08 s beside it. In aggregate we are 6.9× faster than `hayro` on the complete pages and 14× over every page both
render, because their distribution has a long tail and ours no longer does; the totals and the
median answer different questions and only quoting both is honest. We are faster on 103 of the
863.

**`rasterrocket` compared, in the hundred-and-fifty-fourth session, and the whole of it is ADR
0136.** It is an OCR front-end rather than a viewer, so most of what differs is two programs asked
different questions. Three things survive that:

- **It is slower, and its own shape says why.** Measured over 91 of a 98-document sample through
  `hayro-speed --per-document` joined to its CLI's timings, on the pages where its work clears its
  own 7.35 ms process floor: at 72 dpi **4.52× the median** and 859 ms against our 147; at 150 dpi
  **1.70×** and 1118 ms against our 462. The ratio halves because **our page-one time grows with
  the pixels and theirs does not move at all** — `tracemonkey.pdf` costs it 106.4 ms at 72 dpi and
  106.4 ms at 150, against our 18.6 and 34.6. A viewer is asked for the same page at many
  resolutions, so that is the axis the comparison actually measured.
- **It draws no path fills in this build and says nothing.** `alphatrans.pdf` loses three
  rectangles and a shading; a four-object hand-made document that `pdftoppm` marks 3267 sampled
  pixels of comes back blank. Exit 0 both times. Its golden-image harness has an empty case list,
  which is how 1330 passing tests coexist with that. **This is the strongest external evidence
  this project has that the corpus and the oracle are what make a correctness claim mean
  anything.**
- **It is not going in the oracle**, on four grounds in ADR 0136, three of which are traps already
  in this file: a reference that draws nothing votes for nothing (trap 9), its font module says it
  mirrors poppler's `getFTLoadFlags` exactly so on text it is a fourth vote from a reference we
  have (trap 9 again), and it is not in this repository so a gate on it would skip silently.

**What the comparison names for us is parallel rasterisation, and the first number is in.** Session
153 measured a dense text page spending four to six times as long being drawn as being read; their
fixed per-page cost against our resolution-proportional one says the same thing from outside.
`render-cpu` draws single-threaded, `Band` (ADR 0010) already has the geometry, and rayon is
already here. **The cost of the naive form is measured**: page 101's rasterisation re-measured at
**4 993 M** (session 153's 4 990 M reproduces), of which `CpuRasterizer::draw` is 4 104 M, and
inside it `render_cpu::convert::path` 405 M, `Rect::from_points` 218 M and
`RasterPipelineBlitter::new` 164 M are **787 M — 19% of the render — of per-command work that does
not shrink with the band**, and that a strip replay repeats once per strip a command touches.

**That composition is spent, and the six hundred rounds it took to say so is the lesson rather than
the numbers.** The *total* above has been re-taken in the hundred-and-sixty-second,
-third, -seventy-fifth, -eighty-fifth and -ninety-fifth sessions and again in ADR 0677's table; the
*breakdown* was last taken with it in the hundred-and-sixty-third. Re-run in the
seven-hundred-and-sixty-second (ADR 0687), two of the three items above are gone —
`convert::path` 405 M → 45 M, `RasterPipelineBlitter::new` 164 M → 24.5 M — `Rect::from_points` is
where it was at 227.9 M, and what had taken their place was **`pdf_render::strips::segments` at
373.7 M self and 448.3 M inclusive**, a function no document in this tree had ever named. A total
is what a later round re-takes and a breakdown is not, so **a composition decays faster than the
sum it adds up to**; `doc/habits.md`'s measuring section carries the rule. Retaking it is one
`valgrind --tool=callgrind` over `examples/callgrind_rasterise` and one `callgrind_annotate
--tree=both`, which is a minute — so the ranking above is never a thing to read when it can be
printed.

**And the counter that decides it is written and run: `examples/strip_spans`, ADR 0137.** At eight
strips a command touches **1.01 to 1.13** of them on four pages, so the 19% is multiplied by 1.13
and not by 8 — a **2.5%** penalty, and duplication is not the problem. **Imbalance is, and a prefix
sum removes it.** The worst strip's share of the estimated cost, against a 12.5% ideal:

| page | equal heights | equal cost |
|---|---|---|
| ISO 32000-2 p. 101 | 15.9% | **12.9%** |
| ISO 32000-2 p. 6 | 15.8% | **13.0%** |
| `tracemonkey.pdf` | 22.3% | **12.6%** |
| `bug1721218_reduced.pdf` | **72.0%** | **12.8%** |

Equal heights give the project's worst page a 1.4× ceiling on eight threads; equal cost gives
every page tested within 4% of perfect. **So strips are chosen by cost, and equal heights are not
a simpler first version — they are the version that fails on the page that most needs it.** The
mask worry is settled too: a clip chain touches 1.06 strips of eight on the 3608-chain page, and
the chains that span many are page-wide ones whose masks are band-tall anyway.

**It was then built, and the oracle refused it. ADR 0138.** The driver worked — strips borrowing
disjoint rows of the pixmap, a `MaskCache` each, rayon — and it changed the picture: **four pages
newly contradicted** (`bug1811694`, `dates`, `issue14705`, `issue15597`). The cause was isolated to
one line of geometry. A curve **clipped by a strip's edge is re-parameterised**, so the clipped
curve is not the `f32` control points the unclipped one was, and its edge coverage differs by up to
64 of 255. A probe pins it exactly: split a page where the shape lies wholly inside one piece and
the result is **bit-identical**; split it where the shape crosses and it is not. The same run with
the strip count forced to one — same planner, same skip test, same refactor — is clean at 836
agreeing pages, so **the strips are the cost and not anything else in the change**.

Everything but the planner was reverted, because `CLAUDE.md` forbids shipping a path nobody takes.

**The probe it named was run in the hundred-and-fifty-fifth session, and the parallel rasteriser
ships. ADR 0139.** The answer is a table rather than a yes — filling one shape into a pixmap and
into two pieces of it, an axis-aligned rectangle crossing the cut differs in **0** bytes, an
oblique straight edge in 292–528 (worst 32), a cubic in 2480–2744 (worst 64). So ADR 0138's
proposed rule was **too weak** (a clipped line keeps its geometry and loses its endpoints) and
**too strong** (page 6's page-wide clip is a rectangle, and rectangles survive).
`pdf_render::unsplittable_rows` marks the rows a re-stated segment spans; `strip_boundaries_avoiding`
minimises the worst strip among the rows left, by binary search on that maximum, because ADR
0137's prefix sum snapped to the nearest legal row gives 24.5% against a 12.5% ideal. **Every
oracle verdict, corpus count and text percentage is unchanged**, which is what says the strips are
exact up to ADR 0219's shifted origin, and `with_strips` plus `strip_parallelism.rs` is the standing
guard — over every tracked first page too, in `raster_golden.rs` (ADR 1758).

| page, at the scale a laptop window asks for | serial | split | strips |
|---|---|---|---|
| ISO 32000-2 p. 6 at 2× (1192×1684) | 20.8 ms | **7.9 ms** | 16 |
| ISO 32000-2 p. 101 at 2× | 27.0 ms | **10.9 ms** | 16 |
| `tracemonkey.pdf` at 2× | 33.5 ms | **15.8 ms** | 4 |
| `bug1721218_reduced.pdf` | 105 ms | 105 ms | 1 — no legal cut |

The last row is a **session 155 measurement of a page that halved in the three-hundred-and-ninety-ninth** (ADR 0236); what it still says is the thing it was taken for, that this page grants no legal cut and is therefore drawn serially — which is why its own before/after is quoted as a counter and not as a clock.

**Two things nobody planned were most of the work, and both are traps one level up.** A serial
per-pixel pass bounds a parallel render: `impose_on_medium` was **7.8 ms of a 17 ms page**, all of
it eight integer divisions per transparent pixel, and §11.4.7's isolated page group makes most of a
page transparent — a `[0,0,0,0]` pixel is exactly the medium, so that case is a copy and the pass is
1.7 ms before it is split at all. And a planner on the drawing path is not a planner in an example:
`command_extents` rebuilt every command's clip chain from the leaf, **606 ms** on
`bug1721218_reduced.pdf`, six times that page's whole rasterisation, correct and unmeasured for two
sessions because only an example called it.

**The planner's *other* half was never priced at all, and it was half the critical path** (ADR
0687). `unsplittable_rows` walks every fill's, every clip's and every soft mask's path to name the
rows a cut may not fall on, and on page 101 of ISO 32000-2 that was 76 991 `mark` calls per render,
**448 M inclusive — 8.28% of the page** — with the whole planning prologue at 494 M, 9.13%. Nine of
those ten marks changed nothing: a dense text page is thousands of glyph fills over a few hundred
rows, and once a line of text has marked its own rows every later glyph on it re-marks them.
Skipping a path whose every reachable row is already forbidden — exact, because `Path::bounds` is
the control hull `oblique_spans` reports y ranges of — takes the page down **7.08%**, `tracemonkey`
5.81%, page 6 3.19%.

**Nine per cent of the total understated it, and the arithmetic that says so is worth keeping**:
the prologue is serial and everything under it is not. `examples/strip_spans` says page 101 is
granted eleven strips whose slowest holds 10.6% of the estimated cost, so of the ~258 M a render
costs, the drawing contributes about 233 M × 10.6% ≈ 24.7 M to the critical path — and the planner
was 24.7 M of it. **On this page the plan cost as much as the drawing did.** It is now 5.1 M.
A share of a *total* and a share of a *critical path* are different questions on any parallel path,
and this file had only ever asked the first.

**And ADR 0137's touch ratio was right about four pages and wrong as a property of pages.** The
oracle's first parallel run kept every verdict and went **37.0 s → 59.1 s**; five pages held most of
it and `issue12841_reduced.pdf` is their shape — **two commands, each covering the page**, replayed
sixteen times, 105 ms serial against 166 ms split. `pdf_render::replay_ratio` computes that number
per page and `plan_strips` refuses a division costing more than **1.25** of the list, after which the
oracle is **37.0 s, the serial figure exactly**, at +17% processor time. **This is the first change
in the tree where latency and throughput point in opposite directions**, and `CLAUDE.md` ranks them.

**Interpretation, by callgrind on `examples/callgrind_interpret`**: **2 137.7 M** in session 153, of which
the text layer is 35.8 M (session 133's A/B, below). The six sessions from the hundred-and-thirty-
third cost **140 097 instructions, +0.0065%** — selection, editing, saving and §12.5.6.19's `/H`
are all paths a page render does not take. Session
124 rebuilt `0723cda` in the same sitting and got **2 119 519 869** against the 2 119.5 M session
119 recorded for the same commit — a *repeat*, not a drift. **So the 0.42% "drift floor" this file
used to quote is drift between machines and builds; an A/B in one sitting resolves far below it.**
Four sessions of change cost 3.3 M (+0.16%), of which §11.7.4.4's per-glyph bookkeeping is 1.1 M
(0.05%), measured by stubbing exactly that out.

Per-feature interpretation costs, measured the same way and kept because they are the only honest
scale for "what a feature costs": text rendering modes +0.46%, composite fonts +0.44%,
constructed appearances +0.34%, variable text +0.31%, **the text layer +1.69%** (2 114.8 M →
2 150.7 M, an A/B in one sitting), masking +0.12%, soft masks +0.05%, §14.7's
parent tree **+4.5%** (object streams the drawing path never touches; 885 of 974 documents pay one
dictionary lookup), and §8.4/§8.5's path rules **−0.21%** — collapsing consecutive `m` operators
leaves fewer commands to build than the rules cost to apply.

**Where interpretation goes on the median page** (session 58, the specification's own page):
`zlib_rs::inflate` **28.0%**, `Interpreter::show_text` 6.5%, `Lexer::next_token` 5.1%,
`inflate_table` 4.0%, AGL name lookup 3.2% — the last was ours and avoidable, and a cache took
interpretation 2 013.8 M → 1 989.1 M.

**Re-taken in the seven-hundred-and-sixty-sixth, and the ranking is inverted** (ADR 0694). The
same instrument on the same page: `inflate` **3.11%**, `show_text` **13.83%**, `next_token`
7.69%, `inflate_table` 0.54%, the Adobe Glyph List **6.52%**. The largest item in the profile by
a factor of four is now the fifth, because ADRs 0317, 0365 and 0429 happened to §7.4; the
smallest had doubled, because nothing had happened to §9.10.2's list. **This is the same lesson
`callgrind_rasterise`'s composition taught four rounds earlier** (ADR 0687) and the pair is worth
keeping: the *total* was re-taken in ADR 0677 and this session reproduced it to nine digits
(1 278 428 629 against 1 278 427 485, a tree measured twice), while the breakdown beside it was
seven hundred rounds old. **A total is what a later round re-takes and a breakdown is not.**
Read the absolute figures, not the shares — interpretation of this page is 1 278.4 M against
session 195's 2 184.4 M, so every share above moved for two reasons at once (ADR 0370's rule).

What the retake found is two costs neither the profile's shares nor any document named, both
taken in the same session for **−7.52%** with the display list identical command for command:
§9.3.1's `Tf` resolved and **copied the font dictionary twice** before asking the cache that
answered 273 of its 280 statements on that page; and `agl_by_code`'s laziness was the *table*'s
rather than the *entry*'s, so the first character extracted from a font resolved all 256 of its
codes through the list where the page shows a few dozen — 67 200 `text_for` calls against the
8 850 the page asks for. ADR 0694 has both, and the arm where the second one's own extra cell
loses (+0.22%) is measured there rather than assumed.

**And the question 766 left — whether a font cache can outlive an interpretation — was taken in
the seven-hundred-and-seventieth** (ADR 0710). What repeats is the same font *object* across the
pages of one document — 62.4% of all font loads in the corpus's multi-page documents are re-loads
— so `viewer_core::Open` now holds a `pdf_model::FontCache` beside its document and passes it to
`interpret_with_fonts`; every other caller computes through a fresh cache per call and the answer
is unchanged by construction and by test. The instrument had to be built, because fifty
repetitions of one page *contain* the repetition a cross-page cache removes:
`examples/callgrind_pages` walks distinct pages with both arms in one binary. Twenty distinct
pages of ISO 32000-2 interpret at **−14.86%**, the page-101-fifty-times population `Open::stale`
actually re-interprets at **−31.32%**, and the keep-nothing arm the oracle and gates run in pays
**+0.536%** for the `Send` conversion that made a `LoadedFont` shareable. The budget is 2 MiB of
font program, least-recently-used, both halves derived in `FONT_BUDGET`'s own doc comment with
`examples/font_cache_budget` printing peak resident memory beside each row — and the reason it is
not 4 MiB is the accounting's honesty rather than the arithmetic: above 2 MiB the uncharged
tables beside the programs overtake the charge.

**The decompression item is priced and it is small** (session 128). Over one interpretation of
every corpus page: 6220 inflations of 38.08 MB; among the streams above 4 KB — 722 calls, 35.0 MB,
92% of the bytes — **35 are repeats costing 925 KB, 2.6%**, so a decoded-data cache is worth about
**0.7% of interpretation**, against a real memory cost, a bound to argue for and a liveness
invariant to write down. Below 4 KB the count is worthless: an address freed with one document is
handed to the next. **The benchmark page is not representative** — one 88 KB font program inflated
twice is 58% of *that* page's inflation and 2.6% of the corpus's. **Price an item on the corpus,
not on the page the profiler happens to open.**

**The worst page**, `bug1721218_reduced.pdf`: 144.05 G instructions → 54.05 G when a ramp stopped
carrying 256 stops for a linear function (ADR 0068) → 43.13 G when the built shading was cached per
object (ADR 0069) → **20.03 G** in the three-hundred-and-ninety-ninth session, when a rectangular
fill stopped being drawn wider than its mask can mark (ADR 0236). Twenty renders through
`examples/callgrind_rasterise`, A/B in one sitting: **38 453.3 M → 20 030.7 M**, the page's own PNG
byte-identical and the ink sum of twenty rasters equal to the digit.

**What that page is made of is what nobody had asked for a hundred sessions.** `pdfimages -list`
names no image; the content stream holds **3490 `sh` operators** against 479 `f`, each a whole-page
rectangle under a clip that admits about 24 pixels — §8.7.4.2's Table 76 bounds the operator by the
clipping path and by nothing else, and a rasteriser shades the *path's* spans and multiplies the
mask in afterwards. So 10.4 M pixels were shaded per render to keep 85 608, and
`tiny_skia::pipeline::lowp::gradient` went **15 783.8 M (41.05%) → 578.9 M (2.89%)**. The two
reference pages measure unchanged in the same sitting: ISO 32000-2 page 6 4 004.7 M → 4 007.7 M and
page 101 5 531.7 M → 5 523.1 M. It is not one document's shape: over the corpus's first pages, 49
carry a shading fill and **99.7% of their shaded pixels lie outside the clip**.

**What a *sampled* shading costs, which is a different page and a different lever** (session 529,
ADR 0364). A `ShadingType 1` is the one kind that cannot be reduced to a ramp: since ADR 0339 the
function is evaluated **once per device pixel the domain covers**, so a full-page one at a window
is hundreds of thousands of evaluations and a *page-turn-sized* cost hiding behind a single
display-list command. The project owner's `tmp/pi.pdf` is one — 2580 bytes of type 4 program over a
400×400 page — and it presented in **1079–1202 ms of which 1059–1175 was `scene`**, against
`mutool draw -r 96`'s 15–16 ms. Two things were wrong with it and neither was the grid:

- **A cell allocated three or four times.** The clipped inputs, the operand stack (`inputs.to_vec()`
  per evaluation), the outputs, the group's concatenation, and `copy`'s own `to_vec` — about a
  million heap round trips a frame. Writing into a caller's buffer, with the type 4 program running
  *on* that buffer because §7.10.5 leaves its outputs on the operand stack, is worth **6.1%** of
  `pi.pdf`, **11.9%** of `type4_pi.pdf` and **30.0%** of `function_based_shading.pdf` in
  instructions, and **420 instructions in a billion** on a page with no shading on it.
- **The grid was a serial loop.** Divided across rows, five renders of `pi.pdf` go **1.37 s → 0.19 s**
  and the owner's trace line **1059–1175 ms of `scene` → 105–284**.

**The threshold below which it is not divided is 4096 cells, and it was chosen against the clock
rather than with it.** The division wins in wall clock at every grid size measured, down to 400
cells — but at 400 it costs **5.6× the processor time** for that clock, and re-run on a loaded
machine the 4096-cell arm read 9.1 s serial against 11.9 s divided. A page may hold many small
shadings where the measurement holds one. **`rows_in_parallel` also declines on a rayon worker**,
which is `render-cpu` calling it from inside its own strips: dividing what is already divided asks
a busy pool for a job per strip.

**And the cost `render-cpu` still pays is per *strip*.** It rebuilds the shading's pattern inside
every strip, so a page in sixteen strips resolves the whole grid sixteen times. Invisible on the
path the owner reported — quorra builds the scene once, on one thread — and named in ADR 0364 for
whoever measures that backend next.

**Then session 572 asked why the work was being done at all, and most of it was not work** (ADR
0405). The owner reported that zooming that same `pi.pdf` drops frames; the attribution was a
`callgrind` profile rather than an inference — **94.09%** of the page in `Function::eval_into`,
15 240 instructions per device pixel — and the two obvious levers were eliminated by measurement:
the grid is already divided (781.3 ms serial against 93.5 on 24 threads at load 17, A/B in one
sitting) and the interpreter has no fat left after ADRs 0364 and 0371. What the *program* had was a
constant: the BBP series for π it evaluates per pixel is built entirely from literals.
`fold_constants` computes it once at compile time, and the consequence is not mainly a processor
saving — **9.6%**, 2.591 G instructions to 2.343 G, because the folded instructions are the cheap
ones — but that the program handed to the device no longer contains an operator WGSL 15.7.4.1 gives
an error budget, so quorra evaluates the shading per fragment under its unweakened agreement rule:

| frame | pixels | total | scene | bytes uploaded |
|---|---|---:|---:|---:|
| before, 1× | 400×400 | 24.6 → **19.8** | 21.1 → **0.2** | 640 032 → 32 |
| zoom, 2× | 800×800 | 96.1 → **3.5** | 93.5 → **0.1** | 2 560 032 → 32 |

`examples/zoom_frame`, real Radeon 890M, minima of five rounds, the *after* arm at the higher load
average of the two. **The lesson is the one about which number to quote**: 96.1 → 3.5 ms is a change
of path and 9.6% is the change to the path a still-refused page takes, and adding them together
would describe neither.

What is left, in order, on the halved page: `build_soft_mask` 17.1%, `Mask::intersect_path` 8.3%,
`fill_path_impl` 7.7%, `calloc` 4.5%, `gradient` 2.9%. **The two mask lines are one item**:
`MaskCache::get` is now **41.5%** of the page — 3554 chains built, no eviction and no duplication
worth removing (ADR 0103) — and is its largest cost. [todo 40](todo/40-mask-chain-crop.md) is that
item and the same round re-derived it: worth **42% of that function** rather than most of it
(3551 leaves through 7066 distinct nodes, so the sharing is 1.99 to a leaf), **not blocked on
memory** (the peak is 12.31 MB against `MASK_BUDGET`'s 32, where the file said 27.9), and resting
on a claim ADR 0219 refuted — that a mask value does not depend on which band holds its row.

**A page turn on the largest document was 380 ms and is 9 ms** (session 141, ADR 0124). §12.3.3's
`section_at` resolved every outline item's destination with `Pages::index_of`, which is a *search*
of the page tree — 988 items over 1023 pages, `O(items × pages)`, on the path of an arrow key.
`Pages::indices` gathers the whole map in one walk. Two more walks went with it: `Query::LinkAt`
6.05 ms → 52 µs and `Query::PageGeometry` 3.06 ms → 832 ns, both asked at pointer speed and both
`Pages::get` looking up the page already on the screen. **The gates cannot see any of this** — no
gate turns a page in a viewer and the specification's own PDF is in none of them — and the two
regression tests are *ratios* against a walk the test performs itself.

**And that walk was still being done once per turn, and it is the largest item in a large
document's open** (session 925, ADR 0890). `Pages::indices` resolves every node of §7.7.3's tree;
`Document` is immutable, so the map is a function of the file and the same map every time — held
on `Open` now, it costs one walk for the life of the document instead of one per arrow key, and
`announce_page` builds no `Pages` at all. On ISO 32000-2 that is 0.77 ms off every turn.
**The open still pays it once, and that is where 41% of a 1023-page document's open goes** — more
than §7.5's cross-reference table, which is 37%, and more than §12.3.3's outline, which is 26%.
The three are linear in three different populations: 112 269 cross-reference entries, 1023 pages,
988 outline items. `cargo run --release -p pdf-model --example open_cost -- <file>` prints the
split, step by step, and `tools/state.sh launch` prints the open the gate bands. **The gates could
not see any of this either**, which is the sentence above one round later and is why the example
now measures `announce_page`: it is on the launch path and the example that claims to measure the
launch path did not have it.

**The GPU backend's own question is open and has a plan** (ADR 0128, session 143), **and step 2
of that plan has been executed as a measurement and the answer is no** (ADR 0131, session 146).
Page 6 is 5933 fills of **107 distinct outlines**, and Vello re-flattens all 5933 every frame —
but the outlines are what is shared and the *coverage* is not. `examples/glyph_reuse` counts it:
an exactly-correct coverage cache hits **116 times out of 5933** on that page and **not once** on
`tracemonkey.pdf`, because a glyph's sub-pixel phase is an arbitrary float. The cache pays only
with the phase quantised, which is a positional departure, and **the oracle contradicts a page at
1/8 of a pixel and is clean at 1/16** — measured by applying it. At 1/16 the reuse is 5.0× on
page 6, 1.3× on `tracemonkey.pdf`, worth at most 39% and 11% of those pages' rasterisation before
the cost of a blitter `tiny-skia` does not provide. Refused, with the numbers.

**What the whole of that argument became is a document.** `doc/RENDER_LIBRARY.md` (session 165)
specifies the library this viewer would want from a team writing one: the input model, the API,
the clause-11 obligations an SVG-shaped model cannot express, the failure contract Vello breaks,
and a performance section built on the measurement `doc/gpu.txt` said nobody had taken.
**`examples/frame_split` is that measurement** — fastest of ten offscreen frames on the 890M —
and it reverses the obvious plan. Scene encoding is **1.1 to 1.6 ms and flat across a sixteenfold
range of pixels**, so a retained scene is worth 4% of a frame at 4× and 22% at a thumbnail's size.
What dominates is the per-pixel floor: the same viewport drawn from a list of **one rectangle**
costs 3.48 ms at 596×842, 8.77 at 1191×1684 and 26.73 at 2382×3368, which is **55% to 92% of the
frame before any of the page is drawn**, and most of it scales with bytes at about 1.2 GB/s —
consistent with the readback a windowed host would not pay. Page 6's 5 933 glyph fills cost 2.4 to
3.3 ms on top of that floor and **do not grow with resolution**.

**That changes the case for our own backend rather than removing it.** The atlas was ADR 0128's
headline and a GPU atlas quantises the same phase for the same reuse, so what it buys over Vello
is 1/16-pixel reuse and no more. The other four items — damage rendering, persistent geometry,
progressive rendering, clause 11 conformance — are untouched and are now the whole of the
argument. The rest of the plan stands: stale-frame zoom (perceived latency, host-side, judged
*ugly but acceptable for now* by the owner), a moving window of interpreted pages, then a spike
against Vello and `vello_hybrid`. A whole document cannot be resident: 70 MB of draw records is
affordable, the **4.0 s** to interpret 1023 pages is not, and the startup rule decides it.

**The item that profile found instead was taken the next session and it was the largest single
win this project has had on a text page** (ADR 0132). `calloc` was 18.3% of page 6's
rasterisation, *all* of it under `tiny_skia::Mask::new`, and `glyph_reuse` said why: **303
distinct `ClipId`s of one distinct region.** The producer wraps each of 303 text runs in `q … W n
… Q` with the same rectangle, and `add_clip` gave each an identifier of its own, so both backends
did the per-chain work 303 times. `DisplayList::add_clip` now returns an existing identifier for
an identical region — exact comparison, no tolerance. Rasterisation of the specification's pages
5, 6 and 101: **4.81×, 4.66× and 2.89×**. Interpretation pays +1.22% for hashing every clip. Every
oracle verdict, corpus count and text percentage is unchanged.

**And it dissolved ADR 0127's cliff on the page that motivated it.** Page 6 no longer overflows
Vello's buffers at 1.9008, or at 5.0 — the black page a person reported was, in substantial part,
this tree handing the device 303 layers for one region. The banding stays (Vello's constants are
fixed and another scene can still exceed them) and its witness is now synthetic:
`a_scene_too_large_for_one_pass_is_banded` gives each of page 6's fills a clip nudged so no two
are equal, which is what a producer with per-run rounding emits and what dedup cannot collapse.
**That test failed on its own guard rather than on a pixel**, which is why the change was noticed
at all.

**Rasterisation is now measured too, and on a text page it is the larger half.** Twenty renders
of the specification's own pages through `examples/callgrind_rasterise`: page 6 **3 601 M** and
page 101 **4 990 M** in session 153, against 16 771 M and 14 406 M before the clip deduplication of
session 147. Per page that is ~180 M and ~250 M of rasterisation against ~43 M of interpretation —
**a dense text page spends four to six times as long being drawn as being read**, which is not the
proportion this file's performance section has historically implied.

**Session 162 re-measured both after the strips landed, and the counter says what the clock does
not.** Interpretation is **2 139.4 M**, a repeat of 153's 2 137.7 M. Rasterisation was page 6
4 543 M and page 101 6 691 M — *up* 26% and 34% on the serial 3 598 M and 5 065 M measured in
the same sitting, against a wall clock that halved (ADR 0139's table). Callgrind counts every
thread, so a parallel render's instruction count is the serial one plus the replay and the
planning; the two numbers are measuring different things and both are true. **Quote the clock for
a parallel change and the counter for a serial one**, and say which — a session that reported
only the counter here would report a 34% regression on a change that made the page appear twice
as fast.

**And then the counter said where the overhead was, in one line of `callgrind_annotate
--tree=caller`.** `Path::bounds` was **17.6% of page 101's parallel render**, from 541 300 calls
over twenty renders — 3007 commands × 9 strips × 20 — because the strip driver asks every
command whether it misses the strip and the answer walked forty control points every time. A
`Path` now keeps its own untransformed hull in a `OnceLock` and maps it, which is **exact**
wherever the transform keeps the axes: `a·x + e` is monotone in `x`, so the same control point
attains the same extreme through the same arithmetic. A shear takes the walk.

| | serial | strips, before | strips, after |
|---|---|---|---|
| page 6 | 3 598 M | 4 543 M (+26%) | **4 035 M (+12%)** |
| page 101 | 5 065 M | 6 691 M (+32%) | **5 565 M (+10%)** |

Wall clock at a window's scale went with it: page 6 at 2× is **19.7 → 5.9 ms** and page 101
**33.7 → 10.1**, both 3.3× where ADR 0139 measured 2.6×. Interpretation pays **+0.8%**
(2 139.4 M → 2 156.9 M) for the branch and the `OnceLock`, which is the honest price of the
memo and is written here rather than left out of the comparison.

**Session 175 re-measured all three after ten sessions of change and none of them moved**:
interpretation **2 156.9 M**, the same figure to the digit; rasterisation of the specification's
page 6 **4 031 M** against 163's 4 035 M and page 101 **5 550 M** against 5 565 M. Nine sessions
of panels, extraction, trigger events and a parallel colour conversion cost the drawing path
nothing, which is what the numbers are for — and the one place they *did* move is priced beside
the change that moved it (ADR 0147).

**Session 195 re-measured after the ten from the hundred-and-eighty-sixth, and the total is
+0.41%.** Interpretation **2 184.4 M** against 185's 2 175.5 M; rasterisation of the
specification's page 6 **4 056.6 M** against 4 023.7 M and page 101 **5 566.4 M** against
5 566.0 M — the second is the same figure to four digits after two sessions that changed how
every fill is drawn, which is what says §10.7.4's rule and the tight stroke bound cost the
rasteriser nothing. **The interpretation figure was 2 211.1 M when it was first taken, and the
27 M between the two was one line.** ADR 0157's per-font tally used `BTreeMap::entry`, which
takes the resource name *by value* — an allocation per show string whether or not the font was
already in the map, and a page names three fonts and shows thousands of strings through them.
Stubbing the tally out measured 2 155.7 M, so the counter cost **2.2%**; hoisting it out of the
per-glyph loop and looking up before allocating gave back 27 M of it. **A counter is not free
where its key is a `String`**, and the way to find that out is to remove it and measure rather
than to read the profile.

**Session 185 re-measured after the ten from the hundred-and-seventy-sixth, and interpretation is
the one that moved: 2 156.9 M → 2 175.5 M, +0.86%.** Rasterisation did not — page 6 **4 023.7 M**
and page 101 **5 566.0 M**, both within the repeat noise of 175's figures — which is the right
shape, since nothing in those ten sessions touched the rasteriser. The 18.6 M is three things and
each is priced where it was spent: a type 1 shading's domain is hashed into a clip at every `sh`
and every shading-pattern fill (ADR 0150), a `Tf` now copies its resource name into the text state
so a report can say which font it means (ADR 0152), and every show operation tallies whether a
substituted face drew (ADR 0152). None is on a path a well-formed Latin page takes more than once
per operator, and all three buy a report or a mark that was missing.

**Colour-managing an image in parallel was taken in the hundred-and-seventy-first, and the item
named the wrong loop** (ADR 0147). `image::unpack` is the obvious target and is not the one a
JPEG takes: `zune-jpeg` writes components into the raster and `convert_channels` converts it in
place afterwards, which is where callgrind puts 27.6% of `issue19971.pdf` plus the 26.2% of
`libm` under it. Parallelising `unpack` measured as noise and was reverted; parallelising
`convert_three` **halves the page**, 110 ms → 57 ms of interpretation, at 1 085 M → 1 365 M
instructions. Eight bands rather than one per core: same clock, two thirds of the extra processor
time, because each band allocates a `Conversion` table and one sized to a twenty-fourth of the
image collides no less than one sized to an eighth. The split is exact because the memo is a memo
of a *pure function of one pixel's samples* — which is precisely what ADR 0138's strips were not.

**Where a page turn goes, measured for the first time in the three-hundred-and-ninetieth session
and acted on in the three-hundred-and-ninety-first** (ADRs 0227, 0228). The witness is the project
owner's own `NorthAmerican.30MB.pdf` — 65 pages, 30 MB, a scanned document — driven through 38 page
turns under `Xvfb` on `llvmpipe`, which is **not** the owner's Intel UHD through DX12, so the ratios
are shape and the numbers are this machine's. Sums over 39 frames, three runs of each:

| | before | after |
|---|---|---|
| frame | 1203.4 / 1242.3 / 1225.7 | **1071.6 / 1097.7 / 1074.0** |
| scene | 208.4 / 219.2 / 210.1 | **71.4 / 71.4 / 68.3** |
| device | 994.3 / 1022.4 / 1014.9 | 999.5 / 1025.7 / 1005.0 |
| attend | 92.8 / 94.1 / 94.3 | **10.3 / 12.4 / 10.7** |

**Two findings, and both had the wrong suspect.** The display-list-to-scene walk was bimodal —
a 388-command page cost sixteen times a 3675-command one — and the whole of it was
`Image::area_averaged`, which is paid **per source sample** and is therefore invisible to every
instrument that counts commands. The column bands are computed once per image rather than once per
output cell and the output rows are divided across rayon above a measured floor of 65 536 source
samples: a 2700×3450 image reduced threefold goes **22.4 ms → 2.9**, byte-identical
(`pdf-render/examples/area_bench` asserts it on every size it times). And the accessibility
publication's 2 ms was not §14.7's tree at all — that query is 0.13 to 0.25 ms — but
`App::place_window`, two synchronous X11 round trips for a window position a page turn cannot
change; it is asked at bridge-up, `Moved` and `Resized` now.

**And what a page turn cannot see is a *redraw*, which is the four-hundred-and-sixty-second
session's** (ADR 0297). A page turn draws each page once, so the reduction above was paid once a page
and looked free; a scroll draws the same page again. Same document under `Xvfb` at 1200×1500, an
800×1000 window, two `+` to put the page past the window and then twenty `Down` — twenty redraws of
one page at one scale — with the two release binaries built from the same tree and run alternately,
three runs an arm:

| over 23 frames | before | after |
|---|---|---|
| median frame | 15.2 / 15.0 / 15.0 ms | **4.7 / 4.8 / 4.8 ms** |
| median scene | 8.9 / 8.9 / 8.9 ms | **0.0 / 0.0 / 0.0 ms** |
| sum, scene | 197.9 / 197.3 / 203.6 ms | **16.9 / 15.7 / 16.3 ms** |
| sum, frame | 359.6 / 358.4 / 369.3 ms | **155.3 / 159.4 / 158.9 ms** |
| resource uploads | 23 | **2** |

A scratch build of two `Instant`s attributed the 8.9 ms exactly: `area_averaged` on the page's one
2700×3450 photograph, 8.5 to 9.8 ms, against an `upload_image` of **0.002** and a `transfer` median
of 0.8 — the cost is one pass over the *source* samples on the host and nothing else. It is kept
now, in `render-raster`'s resource cache, keyed by the source's `Arc` identity **and the reduction
factors**, which `pdf_render::Image::reduction` answers without producing the raster. Two uploads
rather than twenty-three is the reduction being produced once per magnification instead of once per
frame. Every gate is unmoved and the 4× coverage lane is byte-identical, refusal for refusal — which
is the run that would show a retained raster crowding the budget, and it shows nothing. **What the
same run says about a claim in this file**: there is one resource refusal at 4× today
(`22060_A1_01_Plans.pdf`), where section 3b records zero; it predates this change by both arms of the
A/B, and it is what a ratcheted count looks like when nothing is ratcheting it. (That one is gone
since the five-hundred-and-thirty-ninth, on the interpreter's side of the boundary — ADR 0374, and
section 3b carries the argument.)
**Something is ratcheting it since the four-hundred-and-seventy-eighth**:
`corpus.rs::REFUSED_BY_THE_DEVICE_AT_FOUR`
holds that lane's refusals to equality by name, which the sentence above is the argument for.

**What is left is quorra's and is reported rather than changed**: `encode` is 45% of a page turn,
is host processor time, and is the only phase of `Device::render` that tracks the scene's size —
**3.86 µs a command plus 3.84 ms** by least squares over 38 frames spanning 388 to 3675 commands.
`doc/QUORRA_FEEDBACK.md` §13 asks for a subdivision of it, an instrument before an optimisation.
The same section retracts something this side printed: the trace's `elsewhere` row subtracts a
timestamp-query duration from a host wall clock, so it is a bound rather than a duration, and the
summary now says so.

**Still open, each priced and each with a file** — the first of the three this list used to
carry, an image *and its sampling intent* to the backends, closed across ADRs 0210, 0321 and
0339 and its file is gone: a clip chain as one crop and one intersect on the
corpus's worst page ([todo 40](todo/40-mask-chain-crop.md)), which the
three-hundred-and-ninety-ninth session unblocked and re-priced rather than took — and whose
*copying* half the four-hundred-and-ninety-third then took byte-identically (ADR 0328), leaving
the chain itself; and a
decoded-stream cache, whose 0.7% was a corpus walked one page a document and which the
population a *reader* is in has since paid for twice over — the bytes in ADR 0317 and the refusals
in ADR 0437 ([todo 41](todo/41-decoded-stream-cache.md)).

Two fixes worth carrying as patterns: unpacking JPEG output cost 6.89 G until two paired
`chunks_exact` iterators took it to 1.25 G — **the safety habits this project enforces everywhere
are expensive in a loop that runs per pixel** — and a mesh's triangles stopping at the device
pixel took `personwithdog.pdf` from 17.3 s to 1.06 s *while* moving every mesh page closer to the
references. (That rule was `Triangle::is_subpixel`, a bound on a *subdivision* that
`pdf_render::MeshRaster` replaced in the forty-third session; the method survived it as dead code
until ADR 0292 removed it, and what it bought is why the sentence stays.)
