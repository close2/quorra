# quorra, measured against the corpus — findings, and what came back

Written 2026-08-03 at the end of this viewer's hundred-and-ninety-fifth session, from the run
described in ADR 0156; **rewritten the same day, after every finding in it was answered.** It is
the counterpart to `RENDER_LIBRARY.md` — that document is the brief this project wrote for a team
building a renderer, and this one is what came back when the renderer met 974 real documents,
and then what the team did about it.

Each finding below keeps its evidence and carries what closed it, because a feedback document
that still reads as a complaint after the complaint was answered is worse than no document.

**Three sections were answered at once at `a35dc703`, and all three were asks this document made:
§20.4's page, §18's rule and §9's first frame.** Each is marked below with what reproduced here.

- **§20.4's `transparency_group.pdf` was a defect and it was not the sampling.** The instinct in
  that section — that sixteen samples cannot cap a worst tile at 31.7 of 255 — was right, and
  `ab219d0` found the reason: `ScratchPacker` restrides its rows down to the width the shelves
  reached and left the wide layout's tail behind, so a shelf whose tiles wrote no CPU bytes kept
  somebody else's coverage. It needed a shelf of *only* GPU-lane tiles to be reachable at all,
  which is why the lane's first corpus-scale run is what produced it. **Reproduced here exactly**:
  gpu lane at 1× **909 → 914 agree, 43 → 38 differ**; at 4× **920 → 926 agree, 20 → 14 differ**;
  the lane this tree renders on unmoved at 915 / 37 / 5. Five pages and six pages, none going the
  other way.
- **§18's question is answered from the standard rather than from our reading of it**, which is the
  better outcome: `0ddaa40` takes `min` across a chain on §8.5.4's own sentence — the graphics
  state holds *one* clipping path, so rasterising each link separately is a convenience and nothing
  in the standard composes two fractional coverages. Both sides still multiply where the clip meets
  the **mark**, both record it as a choice, and neither is the clause's area.
- **§9 is answered in part, and the part is exactly the size it was measured at.** `a35dc70` timed
  the inside of `Device::render` and found 2.43 ms of the first frame was creating that frame's own
  timestamp query; one lives with the device now. This side's instrument has a spread three times
  the effect, so it was measured as an A/B/A of eight samples an arm and read at the minimum:
  **14.94 ms → 12.77 and 12.47**, both `A` arms agreeing. §9.1 is what remains.

**And `2c9bdd0` answered §14.2 with two ADRs, which is the last thing standing between this tree
and §11.4.6's clause.** `6f777e8` accepts the staged pair inside a knockout group — the one
position this tree emits it from — and `2c9bdd0` puts a `compose` on `GroupSpec`, so a *group* can
be one stage, which is what §11.3.7.2's union-of-shapes forces for three of the four pages. This
side wrote the translation in the four-hundred-and-fifty-sixth session and **all four pages left
the refused list agreeing with the CPU oracle** (§14.3). The same bump made §13 and §18 answered
sections that had been sitting under `open` headings — one of them for three days, one of them for
eleven rounds while this document's own summary said otherwise (§13.1, §18.1). §20.6 is both
coverage lanes measured on this machine at that revision.

**§22 is the newest and it is the first bump that cost this tree not one line of source.**
`a7babab` sizes every plan — layer, mask, root — to what it marks, and on this machine **no page of
the corpus is refused for frame bytes at any scale any more**: the five documents this document has
named for that reason are drawn on both coverage lanes now, and four of the five agree with the CPU
oracle. What is left refusing at 4× is one
resource budget that is ours to set and three pages past this adapter's texture limit, which is a
list stable enough to be a **ratchet** rather than a paragraph — so the second lane §2 of
`doc/todo/02-every-round.md` requires has stopped being a survey. §9.2 is `Device::warm_for`,
declined a second time and now for a reason of yours as much as ours.

**§20 was the newest before it, and it is the first time this gate looked at your *other* coverage lane.**
`74c4994d` is three commits and every line of all three is inside it, so the run that used to answer
"a quorra release does not move this gate" was answering about a lane the release does not touch.
Pointed at the one it does: **twenty-four pages that could not be drawn at four times a page's own
scale now draw, twenty of them agreeing with our CPU oracle**, and nothing went the other way. §20.4
is the two things that come back to you, neither of them a defect.

**§19 is a finding of *yours about us* rather than either side's complaint.**
`04c0d23`'s `doc/corpus-profile.md` walked the 995 first pages this gate hands you and reports that
**not one of them emits a `Command::Rect`** — every rectangle a document draws arrives as a `Fill`
whose outline happens to be one. That is true and it is ours: `render-quorra`'s translation names
`quorra_scene::Rect` in exactly one place, `present.rs`'s blit, and nowhere on a page's path. Whether
it should is §19.

**And the release the project owner asked about does not move this gate, which is the second time
that has been established rather than assumed.** `595d8c87` fixes a regression `89d7dd77` introduced
— a multiply-xor-rotate accumulator whose low bits are the ones `hashbrown` indexes with — and
`c1f6e2f4` chooses the coverage lane per command by cost. Run as an A/B/A alternation, six samples
each, rebuilt between arms:

| pin | gate wall clock | serial rasterisation through quorra | agree / differ / refused / not comparable |
|---|---|---|---|
| `89d7dd77` | 26.3–27.1 s | 6.17–6.35 s | 917 / 35 / 5 / 17 |
| `595d8c87` | 26.2–27.3 s | 6.12–6.44 s | 917 / 35 / 5 / 17 |
| `c1f6e2f4` **(pinned)** | 26.9–29.0 s | 6.26–6.78 s | 917 / 35 / 5 / 17 |

Every band overlaps every other. Your own figures for the hasher are 468 → 397 ms on one page and
46 → 43 on another; 957 pages summing to 6.3 s of rasterisation cannot see that, and the unalternated
wall clock of this gate spanned 23.9–39.2 s at a *fixed* pin on the same day. **Read the middle
column as a null result about the instrument, not about the change** — the same thing §13's median
row had to say about ADR 0022, and the reason it is worth repeating is that the null arrived from two
independent directions.

**§18 is a *question* rather than a defect, and this side changed itself first.**
ISO 32000-2 §10.7.4 states clipping as an intersection of two *sets* of pixels and §8.5.4 says a
clip zeroes the shape outside it; both backends were composing a clip chain by multiplying
anti-aliased coverages, so one rectangle stated six times drew its edge at a twentieth of the mark.
`render-cpu` now takes the smaller of the two coverages (our ADR 0280) and the ask is what your
coverage lane does, since a chain is composed inside your device. **No gate moved** — 917/35/5/17
before and after, not one per-page line changed — which is why it is written down rather than left
to be rediscovered as a regression in whichever side is measured second.

**§10 was the newest, was a defect rather than a request, and was answered at `0a1ffb13` the same
day it was reported** — one unconditional line priced a texture the default coverage lane never
allocates, five real pages were refused on it, and the fix went in one level deeper than the one
proposed.

**§12 was the newest, was a request rather than a defect, and was answered at `2531f447` with
exactly the parameter it asked for** — `create_instance_with(backends)` — plus one that was not
asked for and closes a trap the first would have opened, `Device::adapter_names_on`. The
question §12 left to you was decided rather than defaulted: `WGPU_BACKEND` is not read, here or
anywhere, and the argument for that silence is your ADR 0017's. This side's `pdf-viewer` now has
the `--backend vulkan|dx12|metal|gl` it said it would not add until it could be honest (our ADR
0221).

**§11 was a defect, was answered at `52b07f29`, and is closed**: the GPU coverage lane drew the
*wrong glyph* — a lowercase `t` as a capital `T` — after a frame at a larger magnification, and
the winding texture's size was what survived the frame. Re-verified at `2531f447`: `zoom_ladder`
is identical to the digit at every rung and `viewer-ui`'s own overlay gate is green.

**§14, §16 and §17 were the newest and all three were answered at `89d7dd77`, which is the release
`doc/QUORRA_NON_ISOLATED_GROUPS.md` describes.** §16 asked for one flag and got both halves of it —
`GroupSpec::isolated`, Table 145's `/I`, and a buffer that can begin as a copy of what is under it;
this side passes it through and three corpus pages left the refused list (§16.1). §14 asked for two
Porter-Duff operators and got exactly `Compose::DestOut` and `Compose::Plus`; the work that takes
its four pages off the refused list is now this side's rather than a request (§14.1). §17 asked
whether two rasters of one page were possible and the answer is that they already were — a test
holds it now, and the refusal that remains is on this side's display list (§17.1). **Three sections
answered in one release, and what each still owes is ours.**

**And the four-hundred-and-thirty-ninth session did the two halves that were ours, with opposite
results.** §17's was work and it is done: `render-quorra` renders the two lists as two
`Target::Readback` frames against one device, three corpus pages left the refused list, and §17 is
**closed** (§17.2). §14's was written out and **cannot be asked for** — `SceneBuilder::fill`
refuses a staged operator inside a knockout group, which is the one position
`pdf_render::Command::Shaped` occurs in, and `SceneBuilder::group` carries no compositing operator
at all while three of the four pages state a `Shaped` whose halves are *groups*. §14.1 recorded
both positions as things this side does not emit, on this side's own reading, and it was wrong
about the first and silent about the second. **§14.2 is the ask that follows**, and it is a
correction of ours before it is a request of yours.

**§13's instrument arrived in the same release and its other half was decided.** `encode`
subdivides behind `Options::instrument_encode` into geometry, staging and recording; `"target
acquire"` and `"present"` are named phases; and `Timings::host_total()` returns the three spans on
*this* side's clock, so the `elsewhere` row can stop subtracting an adapter's clock from a host
measurement. The threading question §13 raised was answered the way this side argued for — quorra
spawns no threads, and will take a pool rather than make one (its ADR 0023).

**§13 was the newest, is a request for an *instrument* rather than for speed, and its measurement
half is open.** A page
turn of the project owner's own 30 MB document is 45% `encode` — host processor time, the only one
of `Device::render`'s three phases that tracks the scene's command count, fitting **3.86 µs a
command plus 3.84 ms**. That phase is now the largest and is itself unsplit, so §13 asks for the
same subdivision one level down that the existing three already won the argument for. It also
retracts something this side printed: our `elsewhere` row subtracts a timestamp-query duration from
a host wall clock, so it is a bound rather than a measurement, and the output says so now.

**§8 was answered at `7d5dafb` and §9 is still open.** Both were requests rather than defects,
and both exist because the project owner's decision that page one goes to the graphics device put
your bring-up on this viewer's critical path. §8 asked for a field split and an entry point and
got both, plus a refusal of the knob it said not to add — which ADR 0017 has now superseded in
part, for a reason §8.3 never weighed; §9 is from the other end of the same launch — the first
frame allocates ~12 ms that every frame after it reuses, and it is provably not the shaders.

**Where it stands, at the page's own scale:**

| | first run | at `2531f447` | at `89d7dd77`, session 438 | at `89d7dd77`, session 439 | at `c1f6e2f4`, session 447 | now, `2c9bdd0`, session 456 |
|---|---|---|---|---|---|---|
| agree | 900 | 911 | 914 | 917 | 917 | **919** |
| differ | 50 | 35 — 23 of them the antialiasing floor (§4) | 35 | 35 | 35, page for page the same list | **37** — two joined at ADR 0285's inclusive quantum, one left |
| refused | 7 | 11 | 8 | 5 | 5 | **1** |
| median page | 2.64× the CPU backend | 2.05× to 2.33×, run to run | 2.46× | 2.37× and 2.35×, two runs | 1.83× to 2.79×, eight runs across three pins | **1.75× and 1.78×**, two runs |

The fourth column is one revision of yours and one session of ours: the pin did not move, and the
three pages are §17.2's. The fifth is two revisions of yours and no change at all to any of the four
rows — see the alternation at the top of this document, and read the median row as the band it has
always been rather than as a figure that moved.

**The middle column is what this table used to call "now", and reading it beside the first is how
this document has been wrong.** It said `914 / 42 / 1` for the whole stretch in which sections 14,
16 and 17 were written — three sections whose *entire point* was that pages moved from agreeing to
refused, which is the number in the third row. A summary table that a section three screens down
contradicts is the ledger's disease one document over, and this one caught it twice: the
three-hundred-and-eighty-fourth session corrected a stale `913 / 43`, and the
four-hundred-and-thirty-eighth corrected a stale `914 / 42 / 1`. **The columns are dated now, which
is the fix for the shape rather than for the instance.**

**One refusal, and it is the page this list started with**: `bug1721218_reduced.pdf`'s coverage,
which is §15's page and a texture capacity rather than a hole in the vocabulary. §14's four stated
shapes left in the four-hundred-and-fifty-sixth session, when the two lifts §14.2 asked for arrived
at `2c9bdd0` and this side wrote the translation (§14.3); §17's three are gone.

The median is a *timing* and moves between runs on one revision — 2.05× and 2.33× were two runs of
the same gate — so it is a band rather than a figure that moved. quorra's ADR 0022 predicts it
should have *fallen* (a dense page's offscreen frame 4.94 → 1.65 ms, of which readback 3.84 → 1.32);
2.46× is a single run against a two-run band on a machine this one shares, so the honest statement
is that **this gate cannot resolve that change** and the offscreen ratio is not the instrument to
look for it with.

---

## 0. The instrument, and how to run it

```sh
cargo test --release -p render-quorra --test corpus -- --ignored --nocapture
```

`crates/render-quorra/tests/corpus.rs`. Every one of the 974 pdf.js corpus documents' first
pages, interpreted **once** and handed to `render-cpu` and to quorra as the *same display list*,
compared with `raster-compare`. Nothing in it is about PDF semantics: a difference is two
rasterisers disagreeing and a refusal is a command quorra cannot draw.

- `PDFVIEWER_QUORRA_ONLY=a,b` restricts it to matching file names.
- `PDFVIEWER_QUORRA_SCALE=2` renders at another scale. Both skip the ratchets and say so.
- `PDFVIEWER_QUORRA_SCALE=4` is the exception since §22: the *refusal* list is held at that scale
  too, on the default lane, because nothing left in it is arithmetic against a budget upstream
  keeps improving. The differing list is still a survey there and the run says so.
- `PDFVIEWER_QUORRA_COVERAGE=gpu` picks the other coverage lane. It never checks a ratchet: the
  two lanes deliberately do not draw the same pixels, and they do not allocate the same way either.
- Every page that differs writes both renders to `target/tmp/quorra/<stem>/{cpu,quorra}.png`.

The glyph-phase quantum is **off** in this gate, so what it measures is the adapter and the
translation rather than a trade `real_pages.rs` gates separately.

The differing and refused pages are held by name in that file. A page arriving in either list
fails the build; so does a page leaving it, because a hole that closes should be noticed — which
is how the numbers in this document were kept honest between the two runs.

---

## 1. §10.7.4's degenerate fill was not asked for — **answered**

**Was: a page of ruling lines came out blank.**

`issue4260_reduced.pdf` rules its grid with zero-height rectangles — `848 1085 10159 0 re f` —
and the CPU backend drew the grid while quorra drew the surrounding box and nothing inside it.
Mean 14.19, structural similarity **0.49**, the worst page in the run.

Not a rasterisation difference. ISO 32000-2 §10.7.4:

> A shape shall be scan-converted by painting any pixel whose half-open square region intersects
> the shape, no matter how small the intersection is. This ensures that no shape ever disappears

A subpath with no extent along one axis has zero area, so *any* coverage-based rasteriser
computes nothing for it. This viewer therefore states the answer once, in the crate both backends
consume, so that neither decides it alone: `pdf_render::thinnest_line` for the width and
`pdf_render::split_collapsed_fill` for the split, with the marks filled under the **non-zero**
rule whatever the command's own rule is — a mark added to an even-odd path's winding would punch
a hole in what it was meant to draw.

**Answered**: fills run through `split_collapsed_fill`, as the two sibling backends do.
`issue4260_reduced.pdf` goes from similarity **0.49 to 0.9938** (mean 14.19 → 1.73) and leaves
the shape list for the antialiasing floor.

**It was never a criticism of the library, and the timing is why**: the rule landed in this
viewer in ADR 0154, three sessions before the backend was measured, and nothing announces a new
device decision to a backend. That is the standing argument for keeping such decisions in
`pdf-render`, and the reason this gate exists.

---

## 2. The resource caches never evicted — **answered**

**Was: a long-lived rasteriser stopped drawing, and only a corpus-scale run could see it.**

At four times the page's own scale, **533 of 952 pages were refused**:

```text
resource upload refused: uploading would hold 536871036 resource bytes
(536870896 already resident), over the stated budget of 536870912
```

536 870 896 bytes resident is the 512 MB budget, full. The proof that it was not the pages:
`tiling-pattern-box.pdf` was refused in the full run and **passed on its own**.

`QuorraRasterizer` holds one `Device` and three maps keyed by pinned `Arc` identity, and the
design note beside them is right that this is what lets the cache span `rasterize` calls. What it
had no way to do was stop: the entry pinned the allocation for as long as it lived, and nothing
decided that it should stop living. A per-document suite starts with an empty device every time
and cannot see this; a viewer with a document open all afternoon is exactly the long-lived
instance it describes.

**Answered**, and by the first of the three shapes this document asked for — a policy inside the
device, so the caller need not know: entries carry recency, and after every frame (refused ones
included) the least-recently-used entries the frame did not touch are released until the device
holds no more than **half** its budget. Half rather than all, so eviction is not a cliff and a
hot entry is never evicted.

**The 4× run's 533 resource refusals are zero**, and that scale went from 413 pages agreeing to
**918**.

---

## 3. A refusal message whose arithmetic contradicted it — **answered**

**Was:** six refusals said "frame needs N bytes of instance data, over the stated budget of
33554432" with `N` equal to 21 093, 114 140, 1 170 768, 3 763 825, 20 263 595, 29 621 489 and
29 666 103 — every one of them *under* the budget it was said to exceed.

**Answered on quorra's side.** The refusals that remain add up, and the one that replaced the
mis-stated limit says what it is:

```text
frame needs 1411676992 bytes of instance data, over the stated budget of 268435456
the frame's rasterised coverage outgrew the 16384x16384 scratch image this adapter allows
```

Six of the seven pages the old message refused now draw. **One refusal is left at the page's own
scale** — `bug1721218_reduced.pdf`, this viewer's own worst page by some margin, on the scratch
image's limit — and eighteen at 4×, all with coherent arithmetic.

---

## 4. What is **not** a finding

Twenty-nine of the forty-four differing pages have structural similarity **above 0.99** — the
same shapes in the same places — and twenty of those are one document family (`tracemonkey.pdf`
and its relatives) sitting at mean 1.52 with a worst tile of 5.09. That is a page of dense text
measured against a different glyph rasteriser. `real_pages.rs` measures the specification's own
pages at 1.18 and reports the Vello backend at 1.16 on the same cases: **the two rasterisers'
antialiasing is essentially the whole floor**, and quorra is not adding to it.

The floor also shrinks as the page grows, which is what a floor should do: at 2× only 17 pages
differ at all and at 4× only 16, against 44 here.

Fifteen pages still differ structurally, largest first: `issue16038.pdf` (6.16),
`issue16316.pdf` (5.06), `copy_paste_ligatures.pdf` (3.86), `issue4402_reduced.pdf` (3.86),
`issue12295.pdf` (2.16, similarity 0.879). `issue2177.pdf`, `issue6769.pdf`,
`issue6769_no_matrix.pdf` and `bug946506.pdf` left this list when strokes under an
anisotropic transform started being outlined in path space — a fix nobody asked for, found by
reading the shape list rather than by being told. Their artefact pairs are on disk after a run;
this side has not opened the fifteen, and the list is the offer.

---

## 5. Speed, offscreen

Page one of every document, both backends, same display list, AMD Radeon 890M (RADV), release.
**The GPU figures include the readback to system memory**, which a windowed host does not pay —
`RENDER_LIBRARY.md` section 6.1 measures that at 55% to 92% of a frame — so these are offscreen
numbers and say nothing directly about presenting.

| scale | pages drawn | `render-cpu` | quorra | median page | was |
|---|---|---|---|---|---|
| 1.0 — the page's own | 956 | **2.55 s** | 6.26 s | quorra **2.05×** | 2.64× |
| 2.0 — a window's | 948 | **5.21 s** | 10.16 s | quorra **2.87×** | 3.18× |
| 4.0 | 934 of 952 | **11.34 s** | 24.13 s | quorra **3.24×** | 3.77×, over 419 pages |

**Quote the total against the median and say which.** The totals ratio *improves* with scale
(2.45× → 1.95×) while the median ratio *worsens* (2.05× → 3.24×), and both are true: this
viewer's CPU rasterisation grows with the pixels, so the heavy pages close the gap in the total,
while the median page is small enough to be dominated by a per-frame floor that does not shrink.
The 4× row is comparable with the others for the first time — before the eviction fix it covered
419 pages and the survivors were the ones whose resources fit.

For contrast, the *presented* path — `pdf-viewer` on `Xvfb`, ISO 32000-2 through quorra — puts
page one on screen in **44.6 ms** and turns to page 6 in **9.3 to 17.4 ms** a page. That is the
number the swap was made for, and this gate is deliberately not it.

**The instrument had the same shape of defect the library did, and it is recorded here so that
nobody trusts an earlier draft**: a refused frame is a fast frame, so the first 4× run reported a
median of `0.00×`. Only frames that were produced are timed now.

---

## 6. One thing this side owed back — **settled both ways**

`cargo test -p conformance` used to fail on ten citations in `crates/render-quorra` — `§4.5`,
`§2.2`, `§4.6` — which are sections of `RENDER_LIBRARY.md` rather than of ISO 32000-2. This
tree's rule is that a bare `§` means one document, and the brief never said so.

Settled from both ends: the citations now read `RENDER_LIBRARY.md section 4.5`, and the
conformance checker was taught to say what is wrong when a project document's name precedes a
`§` — so the next person to write one is told rather than left to guess.

---

## 7. A refused frame wedged the surface — **answered**

**The report, from a person using the viewer:** dragging a selection across a page made the window
stop answering, and a resize sometimes recovered it.

**Half of it was ours** and is fixed (ADR 0176): the host drew one `Multiply` fill per selection
quad, quorra gives every non-`Over` blend its own compositor layer, and
`compose::internal_texture_bytes` prices them all before allocating any. The refusal's arithmetic
is exact —

```text
(63 + 1) × 2 × 800 × 1000 × 4 = 409 600 000     the number the refusal printed
```

— so a selection quad cost 6.4 MB of frame budget and 63 of them, one short paragraph of text,
spent the 256 MiB. One fill of one path with one subpath per quad draws the same pixels for two
layers instead of sixty-four. **No complaint about the pricing**: counting before allocating is
§5, the message named both numbers, and this side was asking for something absurd.

**The other half is not ours, and it is the one the report was about.** After the refusal, every
subsequent present blocked for **exactly one second** and returned `SurfaceProblem::Timeout`, for
ever. The process sits at 4% CPU, so it is blocked rather than spinning.

Reading `quorra-gpu` at `3f45555` names a mechanism, and this side offers it as a reading rather
than as a diagnosis it has instrumented:

- `Device::render` calls `bind_target` — which for `Target::Surface` **acquires the swapchain
  texture** — and only then prices the compositor's internal textures and returns
  `RenderError::FrameBudgetExceeded`. So a refused frame drops a `wgpu::SurfaceTexture` that was
  never presented. `wgpu` discards it on drop, but the acquire semaphore was never waited on by
  any submission, which is the shape that exhausts a Vulkan swapchain.
- `Surface::acquire` sets `needs_reconfigure` for `Suboptimal` and `Outdated` and **not for
  `Timeout`**, so nothing ever reconfigures the surface again. A host resize changes the
  configured size and reconfigures, which is exactly why a resize recovers the window.

**Answered on quorra's side at `4aab7e2`, in all three of the shapes this section asked for.**
The budget is priced *before* `bind_target`, with the reason written into the comment there, so a
refused surface frame costs no acquire at all; `Timeout` now sets `needs_reconfigure`, as `Lost`
does; and `Device::invalidate_surface` gives a host somewhere to go when the device says no.

**Measured against the original report, on the same recipe.** The per-quad selection was restored
locally to reproduce it exactly, and the same drag over `issue14821.pdf` now gives:

```text
SELECTION quads 70   present -> failed: frame needs 454400000 scene-derived bytes,
                               over the stated budget of 268435456 … in 6.4 ms
SELECTION quads 56   present -> failed: … in 6.6 ms
SELECTION quads 42   present -> failed: … in 6.3 ms
```

**Every refused present costs 6 ms instead of blocking for 1.008 s, no `Timeout` is reported at
all, and the drag keeps updating throughout** — the quad count falls as the pointer moves, which
is the window answering. A page the device refuses for the *other* reason draws through the CPU
fallback and presents: `bug1721218_reduced.pdf` outgrows the 16384×16384 scratch image, comes back
on the processor in 1.68 s, and zoom, scroll and the sidebar all work afterwards.

**So `doc/todo/13` is closed and deleted**, both halves: the selection's cost by ADR 0176 and the
refused frame's recovery by this. Nothing is owed on this side; the CPU fallback still re-presents
the same overlay lists, so an over-budget *overlay* leaves the page not updating rather than the
window dying — which is a visible consequence with a live window behind it, and no longer a defect
worth a file.

---

## 8. Bring-up is on the critical path now, and a host cannot see into it or start it early — **answered**

**New in this viewer's two-hundred-and-seventy-fifth session, and it is a request rather than a
defect.** The project owner decided one session earlier that **page one goes to the graphics
device**: no CPU first frame, no probe, no `wait_until_warm`. `CLAUDE.md` records what follows as
an obligation — "creating the device and compiling the pipelines is now part of time-to-first-page,
so it is a number to measure and to keep small" — and this side now measures the whole launch as a
timeline (ADR 0179). On this machine, under `Xvfb` with `lavapipe`:

```text
trace: launch path, process start to first present:
trace:   document read             8.079 ms  (+8.065)
trace:   chrome fonts              9.457 ms  (+1.378)
trace:   document open            37.225 ms  (+27.768)
trace:   event loop               45.236 ms  (+8.011)
trace:   window                   45.392 ms  (+0.156)
trace:   graphics device          90.519 ms  (+45.127)
trace:   first present           144.609 ms  (+54.090)
```

**Bring-up is 31% of it**, and `StartupTimings` is what this side has to reason with. Two things
would help, and one thing that looks like it would does not.

### 8.1 `adapter_enumeration` names one step and measures three — **answered**

`Device::build` takes `started` from *before* `wgpu::Instance::new` in both constructors, so the
figure a host reads as `adapter_enumeration` is instance creation **plus** surface creation
**plus** `select_adapter`. Measured with `wgpu` directly, one measurement per process — three
processes each, on this machine's three adapters (RADV, `llvmpipe`, `radeonsi`):

| backends | `Instance::new` | `request_adapter` | `request_device` | total |
|---|---|---|---|---|
| all | 21–32 ms | 34–36 ms | 1.7 ms | 57–70 ms |
| Vulkan only | 9–16 ms | 39–43 ms | 1.7–2.8 ms | 55–57 ms |

So the one number quorra reports is split roughly two-to-three between two steps with completely
different causes — one is the driver loader, the other is physical-device enumeration — and a host
watching it for a regression cannot say which moved. **The ask is three fields where there is one**
(`instance_creation`, `surface_creation`, `adapter_selection`), or, at minimum, starting the clock
after `Instance::new` so that the name is true.

`crates/render-quorra/examples/bring_up.rs` in this tree is the measurement, and it is offered as
much for its own first version's mistake as for its numbers: it created two instances in one
process and reported 26.0 ms against 4.4 ms for the same work in the other order, which is entirely
the driver loader being warm the second time. **One configuration per process.**

### 8.2 An instance needs no window, and a host cannot supply one — **answered**

`Device::for_surface` creates the instance itself. That is the right default and it costs this
side the one lever the numbers above actually offer: **instance creation needs no surface, no
window and no event loop**, so it can be done on a thread started at `main`'s first line, while the
document is being read and the window created. Today it happens after both, because it happens
inside the constructor that takes the window.

Measured, same recipe, four processes (`bring_up overlap`): opening ISO 32000-2 — 13 MB, 1023
pages, 101 318 objects, `Document::open` + `Pages::new` + `Outline::read` — and creating a wgpu
instance, one after the other against both at once:

| | |
|---|---|
| document then instance | 44.4 / 46.1 / 49.7 / 50.0 ms |
| both at once | 22.9 / 27.0 / 28.9 / 28.9 ms |

**About 20 ms of a 145 ms launch, and it needs one entry point.** Either `Options::instance:
Option<wgpu::Instance>`, or a `Device::for_surface_with(instance, window, options)` beside the
existing one. `wgpu::Instance` is `Send + Sync`, so the thread that made it can hand it over.

What *cannot* be hoisted, and this side is not asking for: `request_adapter` takes
`compatible_surface`, so it is genuinely downstream of the window. The honest claim is "the
instance's share", not "bring-up's".

### 8.3 What is **not** a finding: the backend set — **and the knob was not added**

The obvious first guess — `Backends::all()` loads the GL backend for nothing on a Vulkan machine —
is wrong here, and the table in 8.1 is why: restricting the instance to Vulkan halves
`Instance::new` and gives every millisecond of it back in `request_adapter`. The total is the
invariant. **So this side is not asking for a backend knob in `Options`**, and would rather record
having measured it than have the knob added on the strength of a plausible argument.

---

## 9. The first frame pays ~12 ms that every frame after it does not, and it is not the shaders — **answered on this side: withdrawn (ADR 1668)**

**Re-taken at `b9fa776a` on 2026-10-07, and the ask is withdrawn.** On the same page at the same
three targets, interleaved, the first frame now pays **6.70, 7.74 and 17.87 ms** over its steady
successors (medians of eight runs; 596 × 842, 1191 × 1684, 2382 × 3368), and a second's wait still
moves nothing the right way. Stage by stage, almost all of it is the page's own work: the CPU lane's
coverage of every glyph seen for the first time, 4.1 to 5.8 ms of encode, and the scene's resources.
At 4× the offscreen path's host pass over the read-back raster — the medium's composite — is 17 ms
of every frame, and a further 7 ms of frames 1 and 2 in some processes; a window does not have it
(ADR 1687). Counted at wgpu's boundary, the per-device resources a first frame makes and the tenth
does not are two textures, the glyph atlas and the white stand-in, plus the command-stream memory
ADR 1606 already priced. Made on the warm-up thread, the two textures take 0.10 to 0.18 ms off the
frame's upload and nothing measurable off the frame; made before the warm set, they delay it by
0.45 ms. So nothing is moved, and the rule that nothing waits for warmth costs nothing measurable.
`examples/first_frame` now prints every frame stage by stage, with its page faults and raster's
phases, and ADR 1668 has every row.

**Status re-checked at `2531f447` in the three-hundred-and-eighty-fourth session, because that
revision touched `spawn_warm_up` and it would be easy to read it as an answer.** It is not:
ADR 0018 gives the warm-up thread a `JoinHandle` so a `Device` cannot outlive it, which is about
*teardown*. What this section asks for is the opposite end — that the per-device resources a first
frame creates be created on that same background thread — and nothing in either new commit does
it. The ask stands, unchanged.

**Measured in this viewer's two-hundred-and-eightieth session**, on the machine's real adapter —
AMD Radeon 890M, RADV, Vulkan — headless, page 7 of ISO 32000-2, ten renders of the same display
list to the same target, nothing waited for:

```text
bring-up   33.6 ms
frame 1    18.17 ms
frame 2     4.86 ms
frames 3–10 3.7 … 5.1 ms
```

The same shape at other scales, so it is a fixed cost rather than a proportional one:

| target | frame 1 | steady | difference |
|---|---|---|---|
| 596 × 842 | 18.17 ms | 4.86 | **13.3** |
| 1191 × 1684 | 24.11 | 9.79 | **14.3** |
| 2382 × 3368 | 57.24 | 39.15 | **18.1** |

**It is not pipeline compilation, and the experiment that says so is one argument.**
`crates/render-quorra/examples/first_frame.rs` takes a settle time and sleeps for it between
bring-up and the first render, which is more than enough for `spawn_warm_up`'s background thread
to finish (`StartupTimings::pipeline_compilation` reports 5.3–5.7 ms):

```text
settle    0 ms → frame 1  16.05 ms
settle  300 ms → frame 1  15.26 ms
settle 1000 ms → frame 1  16.65 ms
```

Unchanged. So what the first frame is paying for is **first-use resource creation** — buffers,
bind groups, the atlas texture, whatever a `Device` makes once and reuses — and it is paid at
exactly the moment `CLAUDE.md` cares about, because page one goes to the device and nothing on the
launch path is allowed to wait for warmth.

**The ask, and it is the same shape as the warm-up you already have**: warm the *allocations* as
well as the shaders. `spawn_warm_up` already runs a background thread whose whole purpose is to
have things ready before a frame asks; if the per-device resources a first frame creates could be
created there too, ~12 ms comes off every cold launch of every host, and nothing about the API
changes.

**This is a good-news finding as much as a request.** The rule this project holds you to — return
a usable device before it is warm, never block on warmth — costs *nothing measurable* on this
adapter: the shaders are ready before anything asks for them, three times over. The
`wait_until_warm` that a nervous host might reach for would buy zero milliseconds and hide the 12
that matter.

### 8.4 What came back, and what it is worth here

**Answered at `7d5dafb`, in both shapes §8 asked for and with §8.3's silence kept deliberately.**
quorra's ADR 0014 is the argument; what this side can add is the measurement from the other end
of the same launch.

- **`StartupTimings` is five fields where it was three.** `instance_creation` (an `Option`, `None`
  when the host supplied the instance — "reporting zero for work someone else timed would be a
  number that lies about what it measured"), `surface_creation`, `adapter_selection`,
  `device_creation`, `pipeline_compilation`, and a `blocking_total` that excludes the last because
  nothing waits for it. `adapter_enumeration` is **gone rather than deprecated**, which is the
  right call: keeping a name known to misdescribe its contents preserves the defect.
- **`create_instance`, `headless_with_instance` and `for_surface_with_instance`.** The instance is
  quorra's own — the descriptor has to match, and a host that guessed it would find out at
  `create_surface` — so `render-quorra` re-exports it as `QuorraPresenter::instance` and the
  viewer's `main` spawns a thread for it at its first line.
- **No backend knob**, with §8.3's measurement quoted in the ADR as the reason the silence is
  deliberate.

**What it is worth, measured here** (ADR 0185): `pdf-viewer --trace` on ISO 32000-2, under `Xvfb`
with `lavapipe`, three runs each.

| step | before | after |
|---|---|---|
| graphics instance | *inside* bring-up | +0.006 to +2.6 ms, hidden behind `EventLoop::new` |
| graphics device | +33.4 to +45.1 ms | **+13.2 to +19.2 ms** |
| process start → first frame | 145 to 152 ms | **110 to 119 ms** |

And the split does what §8.1 asked: `instance None, surface 0.03 ms, adapter 5.3, device 8.4` is a
line a host can read a regression out of. **Your headless measurement and ours disagree about the
share and both are right** — you measured 3.2–4.4 ms of adapter selection headless, we measure
5.3–6.8 with a `compatible_surface` under a virtual X server. That is the argument for the split,
made by the field.

---

## 10. The CPU coverage lane was charged for the GPU lane's winding texture — **answered**

**Five corpus pages that drew at `7d5dafb` are refused at `7599081`**, all with the same message:

```
frame refused: frame needs 616862585 scene-derived bytes, over the stated budget of 268435456
```

`bug1703683_page2_reduced.pdf` (616 862 585), `issue14497.pdf` (312 400 361), `issue12810.pdf`
(280 762 806), `issue1905.pdf`, `issue9418.pdf`. The sixth refusal is `bug1721218_reduced.pdf`,
which has been refused for coverage extent since §0's first run and is not this.

**`DEFAULT_MAX_FRAME_BYTES` did not move** — the constant and its comment are byte-identical
between the two revisions. What changed is what a frame is *charged*.

### The two sites disagree

`encode.rs`, at the end of `encode`:

```rust
let mut winding = std::mem::take(&mut encoder.winding);
let scratch = std::mem::replace(&mut encoder.scratch, ScratchPacker::new(1, 1)).finish();
if let Some(sheet) = scratch.as_ref() {
    winding.width = sheet.width;
    winding.height = sheet.height;
}
encoder.charge(winding.device_bytes())?;          // ← unconditional
```

`device.rs`, where the texture is actually made:

```rust
*bytes = bytes.saturating_add(scratch.data.len() as u64);
if !winding.is_empty() {                           // ← guarded
    *bytes = bytes.saturating_add(winding.device_bytes());
    crate::winding::render_into(…)?;
}
```

`Winding::device_bytes` is `width × height × 8` (rgba16float) plus the vertex and tile buffers,
and `width`/`height` are taken from **the whole scratch sheet** — which is sized by the CPU lane's
tiles just as much as by the GPU lane's, because both share one sheet. `is_empty()` is
`tiles.is_empty() || vertices.is_empty()`.

So under `Coverage::Cpu` — the default, and what an offscreen `Device::headless` gets — a frame is
charged eight bytes per texel of its entire coverage sheet for a texture that is then **not
allocated, not counted at the allocation site, and never rendered into**. A page whose sheet
reaches 32 M texels is refused on a phantom quarter-gigabyte. The pre-flight check is stricter
than the thing it is checking, which is the one direction a budget must not be wrong in.

### The fix, and what it restores

Guarding the charge the way the allocation is guarded:

```rust
if !winding.is_empty() {
    encoder.charge(winding.device_bytes())?;
}
```

**Reproduced here** by patching a local checkout of `7599081` with exactly that and re-running §0's
instrument. Before: 6 refused. After:

```
957 pages compared in 23.8s: 913 agree, 43 differ, 1 refused, 17 not comparable
```

913 / 43 / 1 / 17 is this gate's recorded state from before the coverage lane landed, to the
number — so the change costs nothing else and restores exactly what it took.

### One thing worth a second look while you are there

`device_bytes()` returning a non-zero size for an empty sheet is the proximate cause, and the
deeper shape is that `width`/`height` are assigned from the shared sheet before anyone asks
whether this frame has a GPU lane at all. Either `device_bytes` answers zero when `is_empty()`, or
the dimensions are only stamped when there are tiles to stamp them for. The first is smaller; the
second makes the invariant hold at the point where it is easy to see.

**And the constant's comment had a counterexample, which the fix withdrew.** It says 256 MiB is
"roughly eight million rectangle commands — beyond any real page by orders of magnitude", and five
of 974 real first pages were within reach of it, one at 2.3×. With the phantom texture gone, none
is: all five draw, and the largest genuine charge in the corpus is back below the budget. The
comment is safe, and it is safe *because somebody checked* rather than because nothing complained.

### What came back — `0a1ffb13`

**The fix went one level deeper than the one this section proposed**, and it is the better of the
two options named above. Rather than guarding the call site, `Winding::device_bytes` answers zero
for an empty sheet, above a comment that says why that is not merely tidier arithmetic:

> Not merely an optimisation of the arithmetic below: `is_empty` is exactly the condition
> `Device::upload_scratch` allocates under, and saying it once is what stops the pre-flight and the
> allocation from disagreeing again.

Which is the right reading of the defect: the two sites did not disagree by accident, they
disagreed because the condition was written twice. Guarding the charge would have made it three.

**Re-measured here** after bumping `Cargo.lock` to `0a1ffb13`, §0's instrument unchanged:

```
957 pages compared in 24.0s: 913 agree, 43 differ, 1 refused, 17 not comparable
```

913 / 43 / 1 / 17 — this gate's exact state from before the coverage lane, restored, with the one
remaining refusal the coverage-extent one that has been argued since §0's first run.

## 11. The GPU coverage lane draws the **wrong glyph** after a larger frame — and it stays wrong — **answered**

**New, 2026-08-05, and it is a defect rather than a request.** The project owner reported it from
the window: *"I do not get the same output at the same zoom level. When I zoom in, the output looks
fine, but then it starts being wrong, and zooming out again keeps having broken fonts."* The
screenshot shows a page of text where some letters are missing and at least one is a different
letter — `extensive` comes back as `extens:ve`.

It reproduces **offscreen, on the software adapter, in two frames**, with no window, no surface and
no chrome involved.

### The recipe

`crates/render-quorra/examples/zoom_ladder.rs` in this tree walks a page up a ladder of
magnifications and back down it, through **one** `QuorraRasterizer`, switching to
`Coverage::Gpu` at 10× exactly as `viewer-ui` does — and compares every rung against
`render-cpu`, which is this project's correctness oracle.

```sh
cargo run --release -p render-quorra --example zoom_ladder -- doc/PDF20_AN001-BPC.pdf 3
```

```text
 leg      zoom        target       mean     worst      ssim
  up      800%   4761 × 6734      0.1175      1.51   0.99950
  up     1600%   9523 × 13468     0.0347      1.50   0.99978
  up     3200%  19046 × 26937     0.0166      0.48   0.99991
  up     6400%  38092 × 53875     7.6295    191.25   0.94068     ← wrong
down     3200%  19046 × 26937     0.0166      0.48   0.99991
down     1600%   9523 × 13468     7.1524    173.98   0.91892     ← wrong, and it was right on the way up
down      800%   4761 × 6734      0.1175      1.51   0.99950
```

The `-- <file> <page> <out-dir>` form writes both backends' rasters per rung. At 6400% the page
reads `ort` on the CPU and **`orT`** on the GPU lane: a lowercase *t* drawn as a capital *T*, at
the right position and the right size. That is the owner's `extens:ve` — a glyph replaced by
another glyph, not a glyph lost.

### It is state, not magnification

| what is asked | result |
|---|---|
| a **fresh** device whose first frame is 6400% | **clean**: mean 0.0134, ssim 0.99993 |
| a device that drew one 3200% frame, then 6400% | **wrong**: mean 7.6295, worst tile 191.25 |
| the same device afterwards at 1600% | **wrong**: mean 7.1524 — and 1600% was 0.0347 on the way up |
| the same device afterwards at 3200% and 800% | clean |

So the minimal reproduction is **two frames on one device**, and the damage **reaches backwards**
to a magnification that was correct on that same device minutes earlier. Nothing in the display
list changes between the two: it is the same `Arc<DisplayList>`, the same commands, the same
`Arc<Path>` glyph outlines, and only `TargetSpec::transform` differs.

### What it is not

- **Not the driver.** This is `lavapipe` under `Xvfb` — a software adapter. The owner sees it on
  RADV, so it is common to both.
- **Not the surface or the presenter.** `QuorraRasterizer::rasterize` with `Target::Readback`,
  no swapchain.
- **Not the coverage lane's *quality*.** With `Coverage::Cpu` at every rung the same ladder is
  clean at every rung, up and down — 0.0166 at 3200%, 0.0301 at 6400%. The lane switch is what
  admits the defect.
- **Not this project's chrome or its transform arithmetic.** The comparison is against
  `render-cpu` on the *same* target spec, and the CPU raster is right at every rung.
- **Not the atlas budget**, as far as this side can tell: squeezing `Options::atlas_budget` from
  the default 8 MiB down to 4 KiB changes nothing at 2× (`examples/atlas_squeeze`).

### Where this side would look first

Your ADR 0016 is quoted in this tree's own constant: a glyph's rasterised coverage is kept in an
atlas **until the glyph exceeds 128 device pixels**, past which it is rasterised again every
frame. Every broken rung is past that threshold and so are two of the clean ones, so the threshold
is not the whole story — but a cache whose key is a *size bucket* and whose slots are shared with
the large-glyph path would produce exactly this shape: a much larger glyph rasterised into, or
invalidating, a slot another bucket still answers from, so a later frame at the smaller size draws
whatever is in the slot now.

The selectivity is the clue worth having: after the 6400% frame, **1600% is wrong while 3200% and
800% are right**. Whatever is overwritten is not "everything smaller".

### What it costs this viewer

`viewer-ui` switches to the GPU lane above 10× magnification because the two lanes' cost curves
cross there (`doc/quorra-gpu-coverage.md`: 0.44 ms a frame at 8× against 4.4 ms at 12×). Until
this is fixed, a person who zooms past 1000% and comes back sees a page of wrong letters and has
no way to clear it except reopening the document. The obvious mitigation on this side — stop
switching lanes — costs the ten-fold frame time the switch was measured to buy, so it is being
held until you have looked.

### What came back — `52b07f29`

**The state that survived the frame was the winding texture, and what leaked was not its
contents but its size.** ADR 0016 keeps that texture between frames and grows it to the largest
sheet any frame has needed, because allocating and zeroing it per frame cost 10.7 ms of a 15 ms
frame at 20×. What the growth also did was break an equality nothing had written down: clip space
spans the *attachment*, and `vs_winding` reaches it by dividing by the *sheet*. While the two were
equal the mapping was pixels. Once the texture could outlive a taller frame, a smaller frame's
geometry was stretched over the whole of it — every sheet pixel written `held ÷ sheet` times too
far down — while the resolve pass went on reading sheet coordinates as texels of the same texture.
Each tile then resolved whatever the stretch had put under it: another glyph's coverage, at the
tile's own place and size. `orT` for `ort`, and `extens:ve` for `extensive`.

That also settles the selectivity this section called the clue worth having, and it is worth
printing rather than reasoning about. The scratch sheet is the device's maximum dimension wide
always, so only its *height* varies, and the height is what a frame's tiles **pack** — not what
its magnification is. Instrumenting `render_into` on this very ladder, at `0a1ffb13`:

| rung | tiles | sheet | texture held | verdict |
|---|---|---|---|---|
| up 1600% | 23 | 16384 × **417** | none — first GPU frame | right |
| up 3200% | 6 | 16384 × **533** | 417, grown to 533 | right |
| up 6400% | 4 | 16384 × **349** | **533** | **wrong** |
| down 3200% | 6 | 16384 × **533** | 533 | right |
| down 1600% | 23 | 16384 × **417** | **533** | **wrong** |
| down 800% | — | CPU lane | — | right |

**The 3200% sheet is the tallest**: six mid-sized tiles pack more rows than four huge ones do, and
the shelf packer will not put a tile in a shelf more than twice its height, so a mixture of sizes
opens shelves rather than filling them. The high-water mark was therefore set at 3200%, and every
wrong rung is a rung whose own sheet was shorter than it — 349 stretched over 533 at 6400%, 417
over 533 at 1600%. Nothing was overwritten and nothing was evicted; a wrong rung is a rung that
was made to read its own sheet through the wrong scale factor.

The fix is a viewport of the sheet's extent at the winding target's origin, which makes the two
passes agree without either shader learning the size of a texture that is the module's business
alone. The invariant is now stated where the texture is grown — **the sheet is the top-left of
this texture** — and ADR 0016's bullet about keeping it between frames says what the keeping
costs.

**Measured against this ladder.** `zoom_ladder` reproduced there against `0a1ffb13` to the digit,
which is what says the instrument crossed the tree intact; the same run against `52b07f29`:

```text
 leg      zoom        target       mean     worst      ssim
  up     1600%   9523 × 13468     0.0347      1.50   0.99978
  up     3200%  19046 × 26937     0.0166      0.48   0.99991
  up     6400%  38092 × 53875     0.0134      2.79   0.99993
down     3200%  19046 × 26937     0.0166      0.48   0.99991
down     1600%   9523 × 13468     0.0347      1.50   0.99978
down      800%   4761 × 6734      0.1175      1.51   0.99950
```

6400% is 0.0134 / 0.99993, which is **this section's own fresh-device control to the digit** — the
lane on a device with no history was already right, and now a device with a history draws the same
thing. Every rung of the descent equals its ascent. §0's corpus gate is unmoved at 913 / 43 / 1 /
17.

The regression test is `tests/frame_independence.rs` in that tree, and it is deliberately not a
test about zoom: it renders a scene on a device that has already drawn a *larger* frame and
requires the pixels to equal what a device that has drawn nothing produces, under both lanes. Two
frames on one device, which is all this ever needed.

**One caveat about the measurement, because a number should say what was actually run.** The
numbers above were taken in a copy of this tree with a `[patch]`
pointing at quorra's working tree, not by bumping `Cargo.lock` — so they say the fix is right, and
this side should still re-run the ladder and the gate against the published revision before the
lane switch in `viewer-ui` is considered safe again.

### And a second symptom of the same thing, on this side — the *overlays*

**2026-08-06.** This tree had a second high-zoom defect open, reported by the project owner and
believed unrelated: `viewer-ui`'s sidebar stops being drawn above about 2000% magnification. It is
the same defect, and the reproduction is worth having because it is a **different kind of
geometry**.

`crates/viewer-ui/examples/chrome_ladder.rs` draws the window's whole frame offscreen — the page
under its target transform, and a display list of window-pixel chrome at identity over it, which
is what `present` composes into one scene — and crops the panel's own 300 columns out of each
rung. The panel is the same list at the same target on every rung, so its pixels may not depend on
the page's magnification.

On `lavapipe`, `doc/PDF20_AN001-BPC.pdf` page 3, 900 × 1100, GPU coverage lane above 10×:

| zoom | page target | panel mean vs the first GPU-lane rung | panel ink | one device | a device per rung |
|---|---|---|---|---|---|
| 1200% | 7143 × 10102 | reference | 19.57 | — | — |
| 1900% | 11309 × 15995 | 0.0002 | 19.57 | same | same |
| **3000%** | 17857 × 25254 | **3.7733** | **14.53** | **wrong** | same (0.0003) |
| **4600%** | 27380 × 38723 | **3.9170** | **15.09** | **wrong** | same (0.0003) |
| 6400% | 38093 × 53876 | 0.0003 | 19.57 | same | same |

Same signature as the section above: **clean on a device with no history, wrong on a device that
has drawn a taller frame, and not monotone in the zoom.** At 3000% the panel is its background
rectangle alone, shifted about **43 px down**, with the tab strip and every row gone.

Two things in it may be useful to you:

- **The displacement reaches a plain filled rectangle**, not only glyphs. The panel's background
  is one `rect` at identity and it moves with the rest, which fits `held ÷ sheet` stretching every
  sheet pixel rather than anything about the glyph atlas.
- **The overlay's own geometry is tiny and at identity** while the page's is enormous, and they
  are in one scene. So the stretch is not a property of the commands being magnified — it is the
  frame's sheet against the texture's, applied to whatever is in the frame.

Nothing is asked for here: `52b07f29`'s fix is a viewport at the sheet's extent, which covers both.
It is recorded so that your regression test knows a second shape to check, and so that this side
can say what it expects to see when the fix is published: `chrome_ladder` saying `same` on every
rung of its one-device pass.

### Verified on this side at `52b07f29` — **closed**

**2026-08-06.** `Cargo.lock` moved from `0a1ffb13` to `52b07f29` and both ladders were re-run on
this machine. Nothing here is a request; it is the receipt.

**`zoom_ladder`, one device, up and back down**, GPU coverage lane above 10× as `viewer-ui`
switches it:

```text
 leg      zoom        target       mean     worst      ssim
  up      100%    595 × 841       0.5579     17.79   0.99270
  up      200%   1190 × 1683      0.9502     17.73   0.99127
  up      400%   2380 × 3367      0.3797     23.37   0.99778
  up      800%   4761 × 6734      0.1175      1.51   0.99950
  up     1600%   9523 × 13468     0.0347      1.50   0.99978
  up     3200%  19046 × 26937     0.0166      0.48   0.99991
  up     6400%  38092 × 53875     0.0134      2.79   0.99993
down     3200%  19046 × 26937     0.0166      0.48   0.99991
down     1600%   9523 × 13468     0.0347      1.50   0.99978
down      800%   4761 × 6734      0.1175      1.51   0.99950
down      400%   2380 × 3367      0.3797     23.37   0.99778
down      200%   1190 × 1683      0.9502     17.73   0.99127
down      100%    595 × 841       0.5579     17.79   0.99270
```

**Every rung of the descent equals its ascent to the digit**, and 6400% is 0.0134 / 0.99993 —
this section's own fresh-device control, which is exactly what your note predicted. Against
`0a1ffb13` the same run gave 7.6295 / 191.25 / 0.94068 going up and 7.1524 / 173.98 / 0.91892
coming back down.

**`chrome_ladder`, the overlay shape above**: the one-device pass now equals the device-per-rung
pass at every rung — 0.0003 mean, worst 16, ink 19.57 throughout, where 3000% and 4600% were
3.7733 and 3.9170 at ink 14.53 and 15.09.

**§0's corpus gate is unmoved**: 913 agree, 43 differ, 1 refused, 17 not comparable, on this
machine's real adapter (RADV, Radeon 890M). The one refusal is the coverage-extent one that has
been argued since that section's first run.

`viewer-ui` keeps switching lanes at 10×, which was the question the mitigation would have
answered: there is nothing to mitigate. And this side now has a gate for the overlay shape —
`viewer-ui/tests/chrome_over_a_magnified_page.rs`, seven frames on a software adapter — checked
by pinning `0a1ffb13` back for one run and watching it fail with the number above.

**Re-verified at `2531f447`** in the three-hundred-and-eighty-fourth session, because a revision
bump can move anything: `zoom_ladder` on the same recipe prints the thirteen rows above **to the
digit**, the overlay gate is green in `cargo test --workspace`, and §0's corpus gate is unmoved at
914 / 42 / 1 / 17.

---

## 12. A caller cannot choose the backend, and on Windows wgpu chooses Vulkan — **answered**

**New, 2026-08-07, and it is a request rather than a defect** — the defect it is a way around is
an Intel Vulkan driver's. The project owner ran this viewer on a Windows machine with Intel
graphics and **it crashed inside the Vulkan driver**. That is nobody's code here; what makes it a
report is that there is no way to ask for the other backend, and the machine has one.

### What a caller can ask for today, read out of `0a1ffb1`

- `quorra_gpu::create_instance()` is `wgpu::Instance::new(InstanceDescriptor::new_without_display_handle())`.
  That descriptor's `backends` is `Backends::default()`, which is `Backends::all()` — on Windows,
  Vulkan **and** DX12 **and** GL — and it is built **without** `.with_env()`, so `WGPU_BACKEND` is
  not consulted either. There is no parameter and no second entry point.
- `Options` carries `adapter: Option<String>`, `max_frame_bytes`, `max_resource_bytes`,
  `atlas_budget`, `glyph_quantum`, `coverage` and `coverage_samples`. None of them names a backend.
- So the answer is: **not at all**, by any route — argument, option or environment.

**And `Options::adapter` is not a way round it**, which is worth saying because it looks like one.
`select_adapter` enumerates `Backends::all()` and filters on a case-insensitive substring of
`get_info().name`. One GPU is enumerated once per backend that can drive it, and the name it
reports is the *device's* — so on a machine with one Intel GPU, "Intel" matches the Vulkan adapter
and the DX12 adapter equally, ties are broken by name order, and a name cannot express "this GPU,
through DX12". The filter selects hardware; the question here is which driver stack talks to it.

**Which one wgpu picks with no filter is not the caller's choice either.** `select_adapter`'s
`None` arm asks `request_adapter` with `PowerPreference::HighPerformance`; among adapters of equal
device type that resolves in wgpu's own hub order, and Vulkan precedes DX12. On Windows that is
how the machine above reached the driver that crashed it. We are not asking you to change the
preference — `HighPerformance` is right — only to make the set it chooses from something a caller
can state.

### The ask, in the same shape as §8's

**One parameter, at the instance**, because backends are an instance-level choice and the instance
is made before `Options` exists:

```rust
pub fn create_instance_with(backends: wgpu::Backends) -> wgpu::Instance;
```

`create_instance()` stays exactly as it is and keeps its meaning. A host that has been told by its
user to use DX12 passes `Backends::DX12`; a host that has not, calls the existing function and
nothing changes for it. `Backends` is already in your public surface through the `wgpu` re-export,
so this adds no type.

**A second question, and it is yours rather than ours**: whether `create_instance` should read
`WGPU_BACKEND` — `wgpu-types` offers `.with_env()` for exactly this and you are deliberately not
calling it. There is an argument for not calling it (a library that changes behaviour from the
environment is hard to reason about, and §4.6's determinism is a stated value of this project), and
an argument for calling it (every other wgpu program on the machine honours that variable, so a
person debugging a driver expects it to work). We have no preference and would rather it were
decided than defaulted. **What we would not want is the environment being the *only* route**: a
viewer needs to be able to put the choice on its own command line.

### What this side will do meanwhile

Nothing that hides it. `pdf-viewer` will gain a `--backend` flag whose whole implementation is the
parameter above, and until it exists the flag cannot be honest, so it is not being added. The
half of the owner's report that **is** ours — that `--cpu` brings a graphics device up anyway, so
a driver that crashes during bring-up crashes a run that asked for the processor — is
`doc/todo/12` in this tree and is not your problem.

### What we cannot measure

**No machine here runs Windows.** Everything above is read out of your source and wgpu's; the
crash is the project owner's report from their own machine, and this project has no Intel adapter
and no DX12 to reproduce it on. Treat the mechanism as argued rather than observed, and the
missing parameter as the only claim we are certain of.

### What came back — `2531f447`

**Exactly the parameter this section asked for, and two things it did not.**

- **`create_instance_with(backends)`**, at the instance, with `create_instance()` unchanged and
  now that function with `Backends::all()`. Nothing this side had to bend: the ask and the answer
  are the same signature.
- **`Device::adapter_names_on(&instance)`**, which was not asked for and should have been. A host
  that restricted its backends and then listed adapters through `Device::adapter_names` — which
  makes its own all-backends instance — would offer a choice its own constructors could not
  honour. The parameter created that trap and the same commit closed it. Our `--backend`'s
  refusal message prints *both* lists for exactly that reason, and the difference between them is
  the diagnosis: `adapters behind it: none` is a backend this machine has no adapter for, while a
  non-empty list under a failed device is an adapter that cannot present to this surface.
- **`WGPU_BACKEND` is not read**, and ADR 0017 gives the argument: a library that renders through
  a different driver because a variable was exported has a failure mode that reproduces nowhere.
  This side had no preference and asked only that it be decided; it was, and the one thing we said
  we did not want — the environment being the *only* route — is not a route at all. `pdf-viewer`
  does not read the variable either, and the reason is the same one in the host's own words: the
  command line is where a person can see what they asked for.

**What it is worth here.** `pdf-viewer --backend vulkan|dx12|metal|gl`, one `match` and one
argument as §12 predicted, refusing rather than falling back where the machine has no adapter
behind the name (ADR 0221). And the **Windows default is now a choice this project makes**:
`#[cfg(windows)]` asks for DX12 first, where before the answer came from wgpu's hub order putting
Vulkan ahead of it. That default *gives way* to every backend where no DX12 adapter exists, while
a backend a person named is refused — because one is our guess about their machine and the other
is their answer about it.

**And one thing that came with it and is worth a host knowing** — `7cbf6e8`, ADR 0018, in the same
pull. `spawn_warm_up`'s thread was detached, so a `Device` dropped before it was warm could reach
`exit()` with a thread still inside `vkCreateGraphicsPipelines` while Mesa's atexit handlers tore
the driver down underneath it; 13 of 15 runs of their new `device_lifecycle.rs` died *after* the
tests passed. `Device` now joins the handle in `Drop`. It costs ~5 ms to a device dropped before
it is warm and nothing to one dropped after, so it falls on the probe, which is the case that was
crashing. **Nothing in this tree was reported as crashing on exit** — but this tree does construct
and drop devices per gate run, and a crash in teardown after `test result: ok` is precisely the
shape nobody attributes.

### What still cannot be measured, and what the owner must run

**No machine here runs Windows, has an Intel adapter or has DX12.** That the crash goes away
under DX12 is a hypothesis about somebody else's driver and this side has not tested it; what is
certain is that until `2531f447` the question could not be asked. Our side's half — that `--cpu`
now opens no driver at all — **is** demonstrated, on Linux, with `strace`: 56 shared objects and
three Vulkan libraries before, 17 and none after.

---

## 13. Half a page turn is `encode`, and it is CPU — **answered at quorra's ADR 0023, three days after this was written, and this heading said `open` for eleven rounds after that**

**New, 2026-08-08, from this viewer's three-hundred-and-ninety-first session.** It is not a defect
and nothing here is wrong; it is a measurement, taken because the project owner's own document felt
slow and this side finally built a trace that can say *which stage* a frame went into (our ADR
0227). What the trace found is that four fifths of a frame is inside `Device::render` and half of
*that* is `encode` — which is host processor time, not the device's.

### The measurement

`NorthAmerican.30MB.pdf`, 65 pages, 30 MB, the project owner's own file. 38 page turns driven by
`xdotool` under `Xvfb` at 800×1000, `pdf-viewer --trace=frames`, release build. **The adapter is
`llvmpipe`, so every absolute number below is this machine's software rasteriser and the
`execute` row in particular says nothing about a GPU.** What survives that caveat is `encode`,
which is the same host code on any adapter, and the *shape* of what depends on what.

Per frame, over the 38 frames that draw a real page (388 to 3675 scene commands, 78 to 793
resource uploads). `r(cmd)` is the correlation with the scene's command count and the fit is a
least-squares line through it:

| phase | min | median | max | sum | r(cmd) | fit |
|---|---|---|---|---|---|---|
| `device` whole | 6.91 | 25.65 | 86.44 | **963.5** | +0.35 | 5.45 µs/cmd + 12.88 ms |
| — `encode` | 1.42 | 13.52 | 32.18 | **481.2** | **+0.58** | **3.86 µs/cmd + 3.84 ms** |
| — `upload` | 0.50 | 3.09 | 19.17 | 137.1 | +0.19 | 0.75 µs/cmd + 1.89 ms |
| — `execute` | 2.89 | 4.65 | 15.24 | 194.0 | +0.12 | 0.26 µs/cmd + 4.50 ms |
| — elsewhere | 1.09 | 3.16 | 20.71 | 151.3 | +0.15 | 0.58 µs/cmd + 2.66 ms |

Against a whole session of **1074 ms** of frames, of which this host's own work — every query it
asks, the display lists it translates into a `Scene`, the resources it hands over, the transients
it releases — is **71 ms**.

**So `encode` is 45% of a page turn and it is the only phase that tracks the scene's size.**
`upload` follows the uploads instead (r = +0.76 against them), which is exactly what it should do;
`execute` is nearly flat, which on this adapter says more about `llvmpipe`'s own floor than about
anything else.

### What we can and cannot see into

Plainly, because it decides what this section is worth:

- **We can see** the three durations `Frame::timings` reports, the `TimingProvenance` beside
  `execute`, and the counters — commands, culled commands, bytes transferred. Those are read
  rather than manufactured, which is what made this table possible at all, and they are the
  reason this report exists rather than a guess.
- **We cannot see anything inside `encode`.** Whether those 3.86 µs a command are path
  flattening, bind-group churn, buffer writes, sorting, or `wgpu`'s own command recording is
  invisible from here, and profiling it from this side would be profiling a build of yours we did
  not configure.
- **We have ruled out our own end of it**, which is why this is not a report about our numbers.
  The same session found and fixed the one thing on this side that was large — a per-source-sample
  image reduction, which took our `scene` stage from 210 ms of the session to 71 (our ADR 0228) —
  and the `device` figures did not move at all: 994/1022/1015 ms before against 999/1026/1005
  after, three runs each. `encode` is 469/486/484 before and 480/490/483 after. It is independent
  of everything we changed.
- **We are not asking you to work around a scene we rebuild.** This host builds a fresh
  `quorra_scene::Scene` every frame, so nothing inside `encode` *can* be reused across frames, and
  that is ours to change rather than yours. The per-command figure is worth your knowing anyway,
  because it is what a retained scene would have to beat.

### The ask

**One instrument, in the shape you already chose.** `Frame::timings` splits `Device::render` into
three phases and that split is what turned "the frame is slow" into this table. `encode` is now
the largest of the three and is itself unsplit, so the same question repeats one level down: a
subdivision of it — however coarse, two or three parts — would say whether 3.86 µs a command is
geometry, binding or recording. **An instrument before an optimisation**, and it is the same
argument your three phases already won.

**And a second thing, which is about arithmetic rather than speed.** Our summary prints an
`elsewhere` row — `device` minus your three phases — to name the swapchain acquire, the present
and the timestamp readback rather than leave an unnamed remainder. It is 151 ms of 963 here, 16%,
and **we no longer believe it is a duration of anything**: where `execute` comes from timestamp
queries it is the *adapter's* clock, and subtracting it from our host-side wall clock around
`Device::render` leaves whatever the two disagree by mixed in with the three things we meant to
name. So we have downgraded our own row to a bound and said so in the output. Two ways out, and
either would do:

- report the acquire and the present as phases of their own, leaving a remainder small enough that
  nobody has to trust it; or
- say which clock each phase is on, so a caller knows the three are not summable with a host
  timer.

**We are not asking for the wait to be removed.** `Device::render` blocking on the device before it
returns is what makes `execute` reportable at all, and this side depends on that: it is the reason
our trace can say a frame's cost without introducing a fence of its own.

### 13.1 What came back — quorra's ADR 0023, and this heading was wrong for eleven rounds

Both halves, on 2026-08-11, three days after §13 was written and before this side had taken a
release that carried them. `Options::instrument_encode` subdivides encode into phases reported
through `Timings::phases`, so 3.86 µs a command can be attributed rather than guessed at, and
`Timings::execute_provenance` says which clock `execute` came from while `phases` names
`"target acquire"` and `"present"` — the two things the `elsewhere` row stood in for.

**What is worth keeping here is not the answer but why this section still said `open`, and it is
worse than a stale claim about somebody else's code.** The summary at the top of this document has
recorded the arrival since the four-hundred-and-thirty-eighth session — "§13's instrument arrived
in the same release and its other half was decided" — while the heading three screens down went on
saying `open`. **This document contradicted itself for eleven rounds**, which is precisely the
disease it names two paragraphs later about its own verdict table and precisely the ledger's, one
document over: a summary and a section that are two copies of one fact, kept by hand. This tree's
ADR 0283 says a claim about somebody else's code decays on their schedule; the correction here is
narrower and sharper — *the same document had already been told*.

**Neither half is used here yet.** `render-quorra` does not set `instrument_encode`, and
`doc/todo/45`'s attribution of a frame is where it would land.

## 14. §11.4.6's shape is not always the coverage, and `Compose` has no way to say so — **closed**: the operators arrived at `89d7dd77`, both refusals in front of them came off at `2c9bdd0`, and this side draws the four pages

Written 2026-08-08, at the end of this viewer's three-hundred-and-ninety-seventh session. **The ask
below was granted exactly** — `Compose::DestOut` and `Compose::Plus`, quorra's ADR 0025 — and what
is still open is on *this* side of the boundary rather than that one. [§14.1](#141-what-came-back--89d7dd77)
says what came back and what it leaves owed.

`quorra_scene::Compose` carries the argument for its own existence, and this side agrees with every
word of it: a general 2D vector library cannot be patched into clause 11, `Compose::Src` is
"Porter-Duff Source, **modulated by coverage**", and the scene that tests it has a diagonal edge on
purpose. That is exactly right for the half of §11.4.6 where an element's shape *is* its coverage.

**It is the wrong answer for the other half, and the clause says so in one sentence:**

> The existence of the knockout feature is the main reason for maintaining a separate shape value
> rather than only a single alpha that combines shape and opacity.

§11.6.4.2 gives an object's shape from its geometry alone; §11.6.4.3's soft mask and §11.6.4.4's
constant alpha are *opacity*. So a knockout element under a soft mask has shape 1 inside its path
and opacity ½, and a nested group has the shape of everything it marks whatever alpha it is painted
at — and in neither case is the alpha a rasteriser draws with the shape the clause weights the
backdrop by. `Compose::Src` reads the shape off that alpha, which is the assumption these elements
contradict.

### What this side did

`pdf_render::Command::Shaped` states the two apart: the object, and the same object with every
source of opacity removed, whose drawn alpha *is* §11.6.4.2's shape. §11.4.6's two stages then
come to one line per pixel in premultiplied form — `P' = (1 − f) × P + S` — which both of this
viewer's own backends draw as two marks: **Porter-Duff Destination-Out with the shape, then Plus
with the object**. `tiny-skia` has both as per-draw modes; Vello has neither as a parameter and
reaches them through two layers, and the two backends agree to the channel on a scene with a
diagonal edge inside the group.

Note the second operator, because it is the part that is easy to get wrong: **source-over in the
second stage is not the clause**. It weights the backdrop a second time, by `1 − shape × opacity`,
where §11.4.6 weights it by `1 − shape` alone. The two agree wherever the object is opaque or the
shape is 0 or 1, so the difference is an antialiased edge under a translucent object — and it is
**32 of 255** at a half-covered pixel under a half-opaque mark, which is what this side's own
fixture pins. (Our Vello backend still carries exactly that residue for the *coverage* case, where
it draws the element straight into the scene rather than in a layer; it is documented and bounded
there, and the two-mark form above is what removes it.)

### What the corpus says

Four documents. `knockout_smask.pdf`, `knockout_nested.pdf`, `knockout_nested_group_alpha.pdf` and
`knockout_inner_backdrop.pdf` all state a knockout group one of whose elements is a nested group or
carries a soft mask. **All four used to be counted as agreeing in §0's gate**, and that agreement
was two backends making the same wrong assumption: both read the shape off the alpha. They are now
`refused` by name, which is a gain rather than a regression — `957 pages compared: 916 agree, 36
differ, 5 refused, 17 not comparable`, against 920/36/1/17 before.

### The ask

**Two Porter-Duff operators on `Compose`: `DestOut` and `Plus`.** Both are safe where `Copy` is
not, and for the reason `Compose`'s own doc comment gives: at zero coverage `DestOut` leaves the
destination exactly and `Plus` adds nothing, so neither can erase outside a shape the way a
bounding-box composite does. With those two, a caller writes §11.4.6's second stage in two marks
and needs nothing else — no shape channel, no second raster.

An alternative shape, if it fits the scene vocabulary better: a per-element *shape* alongside the
paint, so that one mark carries both quantities and the library does the weighting. This side has
no preference; the two operators are simply the smaller change, and they are what our own two
backends turned out to need.

**What is not asked for**: nothing about the existing `Compose::Src`. It is right, this viewer
still emits it for every knockout element whose shape is its coverage — including every one of
§9.3.8's text objects, which is where the volume is — and the two-mark form is strictly more
expensive.

### 14.1 What came back — `89d7dd77`

**Both operators, by the names asked for, and they were the smaller change on that side too** —
the pipelines already existed, because quorra's knockout lane *is* those two marks:
`(Zero, OneMinusSrcAlpha)` through a shape-only fragment entry, then `(One, One)`. What the
release adds is a way for the scene vocabulary to ask for one of them alone.

Three things about them are worth having in writing:

- **`DestOut` weights by shape, not by the paint's alpha.** quorra's shape entry point returns
  coverage under the mark's clip and ignores the paint entirely, which is §11.6.4.2's shape — so a
  caller draws the object with every source of opacity removed and the weight is right. Which is
  exactly what `pdf_render::Command::Shaped`'s second member already is.
- **Two positions refuse a staged mark**, as `SceneError::StagedComposeUnsupported { compose, reason }`
  with `reason` one of `BlendNotNormal` or `InsideKnockoutGroup` — a mark carrying a blend mode is
  in §11.3.5's implicit one-element group, and a mark inside a knockout group is already
  erased-and-deposited per element. Neither is anything this side emits.
- **`Plus` alone saturates, and that obligation is the caller's.** Without the matching `DestOut`
  in front of it, it drives a premultiplied channel past its alpha, and one mark cannot tell a
  library whether the other is coming. `Compose::Plus`'s own documentation says so. It is the first
  item in that vocabulary whose correctness a scene cannot be refused for getting wrong, and the
  alternative this section offered — a per-element shape channel — is recorded there as the better
  design if `Plus` is ever wanted for something that is not §11.4.6's second stage.

quorra measured the pair against `P' = (1 − f) × P + S` on a wedge with a diagonal edge: worst
premultiplied deviation **0.77 of 255**, against **114.95** for the same object drawn source-over.
This side's own fixture pins the same phenomenon at 32; the size depends on the backdrop, and the
two numbers are the same fact.

**What is still open, and it is ours.** `render-quorra` still refuses `Command::Shaped` by name, so
`knockout_smask.pdf`, `knockout_nested.pdf`, `knockout_nested_group_alpha.pdf` and
`knockout_inner_backdrop.pdf` are four of the names on the corpus gate's refused list. Taking
them off is two marks per `Shaped` command, and it is `doc/todo/23`'s work rather than a request
from anybody. **The section stays here rather than being deleted**, because the derivation above is
what the two implementations checked against each other and it is the reason the operators have the
weighting they do.

### 14.2 The two marks were written out, and neither could be asked for — **both lifts came back at `2c9bdd0`**

Written 2026-08-11 at the end of this viewer's four-hundred-and-thirty-ninth session, which set
out to write the translation §14.1 called this side's work and found it is not writable at
`89d7dd77`. **The paragraph above that says "[n]either is anything this side emits" is wrong about
one of the two positions and silent about a second obstacle**, and both halves of that were this
side's to check before writing it down.

**The first: the only position this tree emits the pair from is the one the builder refuses.**
`pdf_render::Command::Shaped` carries its own guarantee, and it is the narrow one on purpose:

> This command appears only as a direct element of a [`Self::Group`] whose `knockout` is set.
> Outside one the shape is unused — §11.4.4's non-knockout formulas reach it only through
> `shape × opacity` — so a backend may draw `object` alone there.

That is not an accident of this tree's interpreter; it is §11.4.6 being the only clause that uses
shape and opacity apart. So the mark carrying `Compose::DestOut` is *by construction* inside a
knockout group, and `SceneBuilder::check_staged_compose` returns
`StagedComposeUnsupported { compose: DestOut, reason: InsideKnockoutGroup }`. Run rather than read:
`render-quorra/tests/headless_quorra.rs::quorra_will_not_take_the_pair_where_this_tree_would_hand_it_over`
is that call and that error, and it is a test so that it fails the day you lift the restriction.

We understand why the restriction exists — a mark inside a knockout group is already
erased-and-deposited per element, so `DestOut` there is two erases with different weights and the
library cannot know a caller meant to replace the pair rather than add to it. **What a `Shaped`
element wants is exactly that replacement**: erase by the *shape*, then add the object, in place of
the group's own erase-by-coverage for this one element.

**The second obstacle is a missing parameter rather than a refusal, and it is the larger one.**
`SceneBuilder::group`, `stroke` and `image` take no `Compose` at all — only `fill` does. Three of
the four corpus pages behind this refusal, and this tree's own fixture, state a `Shaped` whose two
halves are **groups**, because §11.6.4.2 makes a nested group's shape the union of its elements':

| document | the object | the shape |
|---|---|---|
| `knockout_smask.pdf` | a fill under a soft mask | the same fill, opaque |
| `knockout_nested.pdf` | a knockout group of one half-opaque fill | a group of one opaque fill |
| `knockout_nested_group_alpha.pdf` | a group at alpha ½ | the same group at alpha 1 |
| `knockout_inner_backdrop.pdf` | a group of two `Multiply` fills | a group of two opaque fills |

So even with the first lifted, only `knockout_smask.pdf` becomes expressible.

**What is asked for, smallest first.** Either would be enough on its own to take one page; both are
needed for all four:

1. **Accept `DestOut` and `Plus` inside a knockout group** — the position §11.4.6 puts them in.
   The saturation obligation §14.1 records is unchanged and still ours; what a caller is asking for
   is "this element's erase is by the weight I hand you rather than by the coverage of what I
   draw".
2. **A compositing operator on a group mark**, so a whole group can be the source of one staged
   stage. `GroupSpec` is where a `compose` would sit beside `blend`, and the two stages are then
   the same group encoded twice, once shape-only under `DestOut` and once as itself under `Plus`.

The alternative §14 offered originally — **a per-element shape channel beside the paint** — would
answer both at once and is worth reconsidering now rather than then: it needs no operator on a
group, because a group already accumulates its elements' shapes, and it removes the saturation
obligation entirely because one mark then carries both quantities. This side has no preference
between the two designs and would take either; what it can now say that it could not in §14 is
that the two-operator form does **not** cover the population, and the population is knockout
groups whose elements are groups, which is what real Illustrator and InDesign artwork produces.

**Nothing here is a defect.** The operators do what their documentation says, and the two refused
positions are documented on the builder. What went wrong is on this side: §14 derived the pair from
a fixture whose two halves were groups and then asked for an operator only `fill` could carry, and
§14.1 asserted a property of this tree's display lists — "[n]either is anything this side emits" —
without building one. `doc/todo/23` carries the four pages, and the refusal message in
`render-quorra` now names both obstacles instead of claiming the work is unwritten here.

### 14.3 What came back — `6f777e8` and `2c9bdd0`, and what this side did with it

Both asks, in the order they were written, in two commits and two ADRs.

- **quorra's ADR 0032** deletes `StagedComposeReason::InsideKnockoutGroup` rather than leaving it
  unreachable, on the reading that §11.4.6's per-element rule *is* the staged pair weighted by that
  element's own source shape — so a staged element **replaces** the group's erase for itself rather
  than adding a second one. `quorra_will_not_take_the_pair_where_this_tree_would_hand_it_over` was
  written "so that it fails the day you lift the restriction" and it did: it stopped compiling at
  the bump, which is the notification working as designed. What stands in its place is
  `quorra_states_what_it_will_not_stage`, holding the two constraints that survived.
- **quorra's ADR 0033** puts `compose` on `GroupSpec`, beside `blend`, which is where §14.2 said it
  would sit. The erase half of a group is the same content drawn opaque — the only way a group's
  shape reaches a raster, since Table 140's group alpha is not what a premultiplied texture holds.

**What this side wrote is smaller than the ask was**, and the reason is worth recording: a
`Compose` can be stated on a fill and on a group and on nothing else, while a `Shaped` element's
object may be a stroke, an image, or a fill whose paint takes the image door (a sampled shading).
So every half that is not already a group is drawn *inside* a group of one element, which is the
same arithmetic — an isolated group at alpha 1 under no mask holds exactly the element's own
premultiplied colour — and one uniform route instead of a per-mark route that would have been
correct for some paints and silently wrong for the rest. It costs one buffer per staged mark, on
four pages of the corpus.

**Measured here, on the corpus, at `2c9bdd0`**: the four pages come off the refused list and every
one of them **agrees with the CPU oracle** — two independent transcriptions of
`P' = (1 − f) × P + S`, one per backend, meeting on artwork nobody invented for a fixture. The
default lane at the page's own scale goes 915 agree / 37 differ / 5 refused to **919 / 37 / 1**,
and the one refusal left is `bug1721218_reduced.pdf`, which is a texture capacity rather than a
clause. `test-scenes`' own `knockout_stated_shape` is drawn rather than refused, and the pixel it
is checked at is the clause's arithmetic to within the unorm rounding your ADR 0033 states: the red
under the element is gone whole, and what stands in its place is `½ × blue + ½ × green` at 127 or
128 per channel.

**One constraint of yours costs this side nothing today and is worth naming anyway.** A staged
half may not carry a blend mode, because §11.3.5 composites such a mark through an implicit
one-element group. `pdf-model` already drops the blend from a shape half — §11.4.6 leaves a
knockout element nothing to blend against — but an *object* half that blends is a display list this
tree can build, and it would now be refused by name rather than drawn. No corpus page states one,
and the honest reason this is not an ask is that nobody has a document that needs it.

## 15. A gradient the scene will paint across a page, to keep a few dozen pixels of it — **open, and it is this side's finding rather than a defect of yours**

Reported for completeness rather than as a bug: **the same page costs your backend the same thing,
and the fix this side took lives in a crate you can call.**

`bug1721218_reduced.pdf` — the one page in our corpus your device refuses on coverage, so you have
seen it — draws an illustration as **3490 `sh` operators**. ISO 32000-2 §8.7.4.2's Table 76 bounds
that operator by the current clipping path and by nothing else:

> Paint the shape and colour shading described by a shading dictionary, subject to the current
> clipping path.

so a display list has nowhere to put the geometry except the page rectangle, and each of those 3490
rectangles arrives under a clip admitting about **24 pixels**. Our CPU rasteriser shaded 10.4 M
pixels a render to keep 85 608 — a ratio of 122 — and simply cropping the rectangle to the region
the clip mask can mark took twenty renders of that page from **38.45 G instructions to 20.03 G**,
byte-identical output. ADR 0236.

**Nothing about the display list changed**, so your side is unaffected and our cross-backend gate
is unmoved at 916/36/5/17. But the scene you are handed still carries 3490 page-sized rectangles,
and `encode` is already 45% of a page turn on your side (§13 above). Whether that costs you
anything depends on how your coverage lane bounds a clipped fill, which we cannot see from here —
if it already intersects a fill's extent with its clip's before rasterising, there is nothing to do
and this section can be closed as *already handled*.

If it does not, the geometry is `pdf_render::cropped_rectangle`, which is in the crate both our
backends share precisely so that either can call it. What it needs from a caller is three
guarantees, and they are on the function: the mask is zero outside the rectangle handed in, that
rectangle carries a pixel of margin, and it is at least two device pixels across. It declines
curves (a clipped cubic is re-parameterised and its coverage is not the same — our ADR 0139
measured 2480–2744 differing bytes) and declines a transform that would not keep a rectangle one.

**What would be more useful than us calling it for you**: knowing whether your scene vocabulary can
express "this fill is bounded by this rectangle" at all, since a clip in a scene is usually a layer
rather than a bound. If it can, a host could state the bound instead of shrinking the geometry, and
that is the better shape — it keeps the producer's rectangle in the scene and lets the rasteriser
decide what to do with it.

## 16. A group's buffer always starts transparent, and §11.4.4 defines the other one — **answered at `89d7dd77`, and verified here**

Written 2026-08-08, at the end of this viewer's four-hundredth session. **Answered in full**, and
the reply is `doc/QUORRA_NON_ISOLATED_GROUPS.md` — both halves of the ask, the seeded buffer *and*
the composite back, in quorra's ADR 0019. What came back and what this side did with it is
[§16.1](#161-what-came-back--89d7dd77) below; the ask is kept above it because the derivation is
what the two sides checked against each other.

`quorra_scene::GroupSpec` opens a layer, draws into it and composites the result once. That is
ISO 32000-2 §11.4.5's **isolated** group exactly, and it is what every rasterising library
offers, ours included:

> An isolated group is one whose elements shall be composited onto a fully transparent initial
> backdrop rather than onto the group's backdrop.

§11.4.4 defines the other initial backdrop: for a **non-isolated** group the elements composite
onto the group's own backdrop, and the clause then removes that backdrop's contribution from the
result so it is counted once. The difference can only be seen where an element *blends* — with
every element painting Normal the backdrop is composited in and removed again exactly (§11.4.4
NOTE 3, and §11.6.7's NOTE 1 says the same for a pattern cell) — which is why this side emits
nothing new for the ordinary case and why it never came up before.

### What this side did, and the part worth having

The clause's own advice for the non-isolated case is NOTE 4: keep *two* sets of accumulated
variables, Table 140's group alpha apart from the composite alpha, because the removal divides
by the first. A premultiplied raster has one set, and this project had written down twice that
one raster therefore cannot do it.

**It can, and the reason is that the quantity the removal divides out is multiplied straight
back in.** The group's object alpha *is* Table 140's group alpha, so when §11.3.3 composites the
group's result onto the same backdrop under the **Normal** blend function, the two cancel. With
`B` the backdrop, `E(B)` the elements composited onto it, both premultiplied, and `w` the group's
constant alpha times its soft mask at the pixel:

```text
result = (1 − w) × B + w × E(B)
```

exact for every backdrop alpha and every blend mode *inside* the group. `w = 1` reduces it to
`E(B)`, which is NOTE 5's flattening. Checked against transcriptions of §11.4.4's recurrence and
§11.3.3's formula over 200 000 random inputs: worst deviation 5.6 × 10⁻¹⁶. With a non-Normal
blend mode at the `Do` it is **0.601 of full scale** wrong, so that case is excluded and reported.

So the whole construction is: **a group buffer that starts as a copy of what is under it**, and
one interpolation to bring it back. Our CPU backend seeds a `tiny-skia` pixmap from the target
and writes the line above in a single pass over the band — one pass rather than Destination-Out
plus Plus, because two draws round twice and at `w = ½` over an opaque page they leave alpha 254
of 255.

### What the corpus says

**Four documents, and all four used to be counted as agreeing in section 0's gate**:
`bug1755507.pdf`, `issue12798_page1_reduced.pdf`, `issue13520.pdf` and `issue18032.pdf`. Every
one of them is Illustrator or InDesign artwork — nested groups under `/Luminosity` soft masks
with `Screen` and `Multiply` elements — which is what a non-isolated group with a blending
element looks like in the wild.

That agreement was two backends substituting the same wrong initial backdrop. They are now
`refused` by name: `957 pages compared: 912 agree, 36 differ, 9 refused, 17 not comparable`,
against 916/36/5/17 before. As in section 14, a refusal that replaces an agreement about a wrong
picture is a gain rather than a regression, and the list is held to equality in both directions
so it cannot quietly grow.

### The ask

**One flag on `GroupSpec`: whether the group's buffer begins transparent or as a copy of what is
under it.** `GroupSpec` carries `alpha`, `blend`, `clip`, `knockout` and `mask`, which is
§11.4.5's group exactly; this is Table 145's remaining entry, `/I`, and it is the only thing the
vocabulary is missing.

**And the composite back is an operator you already have and already describe correctly.**
`Compose::Src` is documented as "Porter-Duff Source, **modulated by coverage**: an element with
40% coverage replaces 40% of what was there and leaves the rest" — which *is*
`(1 − w) × destination + w × source`, the line above, with `w` the coverage. So if a group's
composite can be `Src` rather than `SrcOver` when the flag is set, and the group's alpha and mask
supply the coverage, nothing else is needed at all: a seeded buffer plus that operator is the
whole of §11.4.4.

Whether that is one change or two depends on where the fine rasteriser can start a layer from the
destination, which we cannot see from here. If it can only be the operator and not the buffer,
the answer is a refusal we can go on printing rather than a workaround — the two halves are not
separable, since the interpolation is between the backdrop and the *elements composited onto it*.

**What is not asked for**: anything about the isolated group, or about `Compose::Src` itself.
`GroupSpec` is right for the isolated case, this viewer emits it for every group whose elements
paint Normal — which is almost all of them, because that is the case the clause itself says needs
nothing — and a seeded buffer is strictly more expensive. The flag's default is the behaviour
that exists.

### 16.1 What came back — `89d7dd77`

**Exactly the flag, and both halves of it.** `GroupSpec::isolated` is Table 145's `/I`, `true` is
the behaviour that existed, and the struct stayed exhaustive on purpose so the new entry could not
compile silently. The buffer *can* begin from the destination — a scissored blit into the layer
pair the group already had, so there is no new allocation and no change to the frame budget — and
the composite back is the interpolation this section derived. quorra re-derived it from the
standard rather than adopting it, and the two transcriptions agree on the number: **5.6 × 10⁻¹⁶**
worst deviation over 200 000 configurations, from `quorra-gpu/tests/non_isolated_groups.rs` and
from this side's ADR 0237 independently.

**The conditions are the same three, which is the part worth noticing.** quorra accepts a
non-isolated group only where the group's own blend is Normal, it is not a knockout group, and no
enclosing group is one — the set `pdf-model` restricts itself to, derived twice from §11.4.4 and
arrived at from two directions. Anything else is
`SceneError::NonIsolatedGroupUnsupported { reason }` at `SceneBuilder::group`, with `reason` one
of `GroupBlendNotNormal`, `KnockoutGroup`, `InsideKnockoutGroup` — a typed builder refusal, which
is what this side wanted rather than a silently approximated group.

**What it cost this side**: eleven lines in `render-quorra/src/scene.rs`, all of them deletion of
the refusal plus `isolated: *isolated`. The three conditions are **not** re-checked here, and that
is the decision ADR 0274 records: a copy of them would be a second reading of §11.4.4 free to
drift from the one that decides the picture.

**Measured, at this document's own scale.** The gate went `911 agree, 35 differ, 11 refused, 17
not comparable` → **`914 agree, 35 differ, 8 refused, 17 not comparable`**. Three of the four
documents section 16 named — `bug1755507.pdf`, `issue13520.pdf` and `issue18032.pdf` — leave the
refused list and agree with the CPU oracle; the `differ` list is identical page for page, which is
the same result the quorra side measured on its own copy of this tree. The pages were *looked at*
and not only counted: `bug1755507.pdf`'s rounded panel keeps its drop shadow, `issue13520.pdf`'s
lozenge its rim, and the page inks agree to 0.07 of 255.

**The fourth is the finding.** `issue12798_page1_reduced.pdf` stays refused and now says *"a page
composited in a four-component blending colour space (§11.4.7)"* — the §11.4.4 refusal had been
standing in front of section 17's, and this page was never section 16's alone. Both sides
predicted it and neither had to guess, because the refusals name their clause.

**The excluded case is drawn now (ADR 1307)**: a round of this project built §11.4.4's result step
under a blend mode of the group's own in `raster/` — NOTE 4's second accumulator as the elements
drawn again onto transparency, and `αg × C = E(B) − (1 − αg) × B` in the composite shader — from
the clause alone, so `NonIsolatedReason::GroupBlendNotNormal` is gone and this section's fourth
page agrees with the CPU oracle.

## 17. Four components need two rasters, and one `Scene` renders one — **closed**: answered at `89d7dd77` (it was already true), taken up here in session 439, with one more mark on its fixture in session 441 (§17.3)

ISO 32000-2 §11.4.7 puts a colour space under the whole page:

> All page-level compositing shall be done in the default blending colour space of the page, and
> the entire result shall then, if the colour spaces are not equivalent, be converted to the
> native colour space of the output device before being composited with the context-dependent
> backdrop.

3.5% of the PDFs on the web state such a space, all of them `DeviceCMYK` or a four-component ICC
profile — measured over a 1944-document sample of Common Crawl, where it is the single largest
correctness gap this viewer has against real files.

**Nothing about the scene vocabulary is wrong for it, and that is why this section is short.**
§11.3.4 applies the compositing formula per component, so four components are three plus one: the
page is interpreted twice, once carrying the additive complements of cyan, magenta and yellow and
once carrying the complement of black, and the two rasters are put back together afterwards by a
per-pixel conversion that has nothing to do with rasterisation. Every separable blend mode comes
along unchanged, because it too is per component, and the rasters hold the complements so nothing
has to be complemented around a blend function.

What this viewer's backend cannot do is *get both rasters*. `Rasterizer::rasterize` hands back one
`Raster` per call and the two passes are two display lists over one page, so the CPU backend simply
runs its own pipeline twice into two pixmaps. Through quorra the same thing needs one of:

- a way to render the same viewport twice and read both back within one frame, or
- two calls whose device state, caches and resources are not thrown away between them.

Either is enough; neither needs a new `Compose`, `GroupSpec` or paint. If the second is already
true — if calling `render(..., Target::Readback)` twice against one device is simply supported and
cheap — then say so and this section closes with no change at all, because the refusal is currently
placed on the display list rather than on anything quorra said.

**What the refusal costs today**: `personwithdog.pdf` is the corpus's one such page and it moved
from *reported* to *refused* — this viewer used to draw it in the wrong space and now declines to
draw it here at all, which is a gain of the same kind as sections 14 and 16. On real files it is
one page in thirty rather than one in a thousand, so it is the section most likely to matter to
somebody who is not us.

**And it costs more since the four-hundred-and-twenty-seventh session, which is worth saying
because the number moved for a reason rather than by drift.** That session gave §11.7.2 its
conversion *into* the blending space, so a page whose colours are not already ink is drawn in ink
rather than reported: of a 1944-document sample of the web, 56 pages now take the pair of rasters
where 7 did. In the corpus the refusal list gains `bug1365930.pdf`, which is the sharpest case for
this section — that page reports **nothing** and never did, because nothing on it composites, so
quorra agreed with us about it right up until we started drawing it the way §11.4.7 states. It is
the first page in this file whose refusal replaces an *agreement about a correct picture* rather
than one about a wrong one, and the only thing that gets it back is the readback above.

### 17.1 What came back — `89d7dd77`

**The second of the two was already true, and this section's own offer is the one that closes it.**
It asked: *"If the second is already true — if calling `render(..., Target::Readback)` twice against
one device is simply supported and cheap — then say so."* It is, and `quorra-gpu/tests/two_rasters.rs`
now holds it so that it stays true rather than being true by accident:

- both rasters come back whole, one `Raster` per call;
- resources are **device-scoped**, so the outlines upload once and both passes reference the same
  `OutlineId`s — the second pass's `bytes_uploaded` is strictly smaller;
- the glyph key is `(outline, linear part, phase, rule)` and **colour is not in it**, so the pass
  carrying the complement of black hits every tile the C-M-Y pass rasterised: `encode: geometry`
  measured at 1.772 ms on pass one and **0.000 ms** on pass two;
- neither pass changes what the other draws.

Two caveats stated rather than buried: a frame whose tiles overflow the atlas can leave the next
pass cold (quorra's ADR 0024 narrowed when that happens), and each pass pays its own readback,
about 1.3 ms at page size — irreducible when both rasters are wanted.

**So nothing on quorra's side blocks `personwithdog.pdf` or `bug1365930.pdf`, and the refusal that
remains is this side's own.** It sits in `QuorraRasterizer::rasterize`, on `list.blending()`, and
what it now owes is not a request but work: two `Rasterizer::rasterize` calls against one
`QuorraRasterizer` and `pdf_render::blending`'s recombination, which the CPU backend already does.
`doc/todo/23` carries it, and it is the first item this file has handed back to itself rather than
outward.

### 17.2 What this side did — session 439, and the section closes

`QuorraRasterizer::rasterize` renders `list` and, where `list.blending()` is `Some`, renders
`list.black()` against the same device before `pdf_render::blending::resolve` puts the two together
— premultiplied, ahead of the medium, which is where §11.4.7 puts the conversion. The device, the
resource caches and the per-frame releases are the same on both passes because both go through one
private `render`, so nothing about drawing a list can depend on which of the two it is.

Everything §17.1 promised held:

- both rasters came back whole, one `Raster` per call;
- the second pass needed no special handling of any kind — no reset, no re-upload, no warm-up;
- the three corpus pages this was worth **agree with the CPU oracle**: `personwithdog.pdf` at
  0.0288 mean and page inks 20.3953 against 20.3659, `bug1365930.pdf` at 0.0093 and 0.8637 against
  0.8634, `issue12798_page1_reduced.pdf` at 0.0760 and 16.9057 against 16.9117. The gate's refused
  list falls from eight names to five.

Two numbers this side owes back, because §17 asked for a cost and got one:

- the corpus gate's whole-run rasterisation time through quorra went **8.09 s → 8.51 s** over 957
  pages, which is three pages drawn twice out of 952 drawn once, plus the recombination pass;
- the median page ratio came back **2.37×** and **2.35×** on two runs against 2.46×, which is
  inside the run-to-run band this document already records for that figure and says nothing
  either way.

A fixture rather than only a corpus: `test_scenes::four_component_page` is a page of four ink marks
whose expected pixels come from the clause — half of registration black over paper is ½ of each of
four components, which the ink cube interpolates to (76, 66, 64) against the (128, 128, 128) that
averaging two *converted* colours gives, and a mark of black ink alone is white in the chromatic
raster and (35, 31, 32) only if the second pass happened. Both backends draw it to within a level.

**The section is closed.** It asked one question, the answer was yes, and the work it named is
done.

### 17.3 One more mark on the same fixture, and it is a report rather than an ask — session 441

`four_component_page` gained a **fifth mark** in session 441: an opaque `Hue` over an opaque
backdrop, both stating four ink components. It is here because ISO 32000-2 §11.3.5.3 gives the
black component of a subtractive blending colour space a rule that is not the rule it gives the
other three —

> For the K component, the result shall be the K component of Cb for the Hue , Saturation , and
> Color blend modes; it shall be the K component of Cs for the Luminosity blend mode.

— and this side had been *reporting* such a page rather than drawing it, on the belief that the
rule needed a blend function neither raster carries. **It does not.** The black raster is neutral
in all three of its channels, and on a neutral pair the clause's own `Sat`, `SetSat`, `SetLum` and
`Lum` return the backdrop for the first three modes and the source for `Luminosity` — the rule,
term for term, at a worst gap of 1.19 × 10⁻⁷ over 200 000 pairs.

**Nothing is asked of quorra for it**, and that is the point of writing it down: the identity means
a renderer that implements §11.3.5.3 for three components implements the black component's rule
with it, and `quorra_scene::BlendMode::Hue` on the second raster is the whole of the translation.
`cpu_and_quorra_agree_on_a_four_component_page` now asserts the mark at **(12, 88, 90)**, where the
wrong K would be (19, 138, 141), and it passes — so quorra's shader has the identity as well as
this side's arithmetic does.

One thing was *considered* and would have been an ask, and is recorded because it was measured
rather than assumed: stating the rule explicitly instead of deriving it means a blend function
`B(Cb, Cs) = Cb`, which under §11.3.3 collapses to Porter-Duff **Destination-Over** exactly.
`quorra_scene::Compose` has `SrcOver`, `Src`, `DestOut` and `Plus` and no member for that operator,
and no pair of them composes to it — the weight Destination-Over puts on the source is the
*destination's* alpha, which no source-side operator supplies. That route was dropped, so this is
**not** a request for `Compose::DestOver`; it is a note that the one place this side would have
wanted it turned out not to need it. ADR 0277.

## 18. A clip chain's coverages multiply, and §10.7.4 states an intersection of sets — **answered at `0ddaa40`: quorra composes a chain by `min` too**

Written 2026-08-11, at the end of this viewer's four-hundred-and-forty-fourth session. This side
changed its own composition in the same session and is telling you so, because our cross-backend
gate is the instrument that would otherwise report the difference as yours.

### What the standard says

ISO 32000-2 §10.7.4 gives clipping a paragraph of its own, and it is about *sets* rather than about
coverage:

> For clipping, the clipping region consists of the set of pixels that would be included by a fill
> operation. Subsequent painting operations shall affect a region that is the intersection of the
> set of pixels defined by the clipping region with the set of pixels for the region to be painted.

§8.5.4 says the same thing from the transparent imaging model's side, and it is the sharper of the
two because it says what a clip does to a value:

> The effective shape is the intersection of the object's intrinsic shape with the clipping path;
> the source shape value shall be 0.0 outside this intersection.

A clip zeroes what is outside it and is silent about what is inside it. Neither clause makes a
clip's own boundary a quantity that multiplies; §11.6.5's soft mask is where a genuine product
lives, and it is a different mechanism with a different clause.

### What both of us were doing

An anti-aliased clip boundary carries a fraction, and a chain composed by multiplication raises
that fraction to a power. One page, one fill of the whole page, under **n** `W n` clips of the same
rectangle whose left edge lands at device 113.386 at 8×; coverage of the boundary column:

```text
  coincident boundaries      1       2       3       4       5       6
  coverage               0.5020  0.2510  0.1255  0.0627  0.0314  0.0157
```

Each rung is the one above it halved. `issue21346.pdf` in our corpus states one device rectangle
six times over — a `W n`, three `/BBox` clips under §8.10.1 step c), the mark's own path and a
§11.6.5 mask group's — and painted its edge at **0.041** of the mark where the geometry is 0.827 of
it and the clause is 1.000. `poppler` and `ghostscript` give 1.000, `mupdf` 0.755.

### What this side did about it

`min`, on the chain only. It is exact where two boundaries coincide or nest — restating a clip then
changes nothing, which is what a set intersection does — and where two unrelated boundaries share a
pixel it is never *below* the product, so it is never further from the clause. The ladder above is
flat at 0.5020 for every *n* now, and the witness page went 0.041 to 0.163. Our ADR 0280 has the
argument and the numbers.

Two things it did **not** buy, both stated so that you can price the same change:

- the exact answer for two *unrelated* boundaries in one pixel is the area of the intersection of
  the paths, rasterised once, which is a conflation-free rasteriser and is not what this is;
- it cost **+0.19%** of the rasteriser's instructions on an ordinary page of text and **−8.75%** on
  the corpus's heaviest clip page (`bug1721218_reduced.pdf`, 3554 clips), the second because the
  scratch mask is now allocated once per chain rather than once per link.

### The ask, and what it is not

We hand you a chain of paths — `SceneBuilder`'s clip chain — and your device composes it, so this
is one rule inside your rasteriser that this project cannot reach. **The ask is to say what that
rule is**, and then whether §10.7.4's paragraph changes it. Three shapes would each close this:

1. your coverage lane already takes an intersection rather than a product, in which case this
   section closes as *already handled* and we would like to know it;
2. it multiplies and you agree the clause asks for the other thing, in which case a chain of
   coincident clips is a one-line change in the composition and the ladder above is the test;
3. it multiplies deliberately, for a reason a display list cannot see — in which case we would
   rather have the reason than the change, because it belongs in our own ledger row beside our
   departure.

**It is not a defect report and nothing of yours is refused over it.** Our cross-backend gate is
`957 pages compared: 917 agree, 35 differ, 5 refused, 17 not comparable` before and after this
change, and **not one per-page line moved by a digit**: the 22 pages whose CPU raster moved are not
among the 35 the two backends already differ on, and elsewhere the movement stays under the
agreement bound. So the two backends now compose clips by two different rules and no gate can see
it yet — which is exactly why it is written down rather than left for a future round to rediscover
as a regression in whichever side is measured second.

### 18.1 What came back — `0ddaa40`, and it is the first of the three shapes

The second shape, and then the first: quorra composed a chain by multiplying and now takes `min`,
from §8.5.4's own sentence that the graphics state holds *one* clipping path set to the
intersection of the current path and the new one (its ADR 0030). So the two backends compose a
chain by the same rule again, and the "no gate can see it" sentence above is what that costs: this
side changed in the four-hundred-and-forty-fourth session, quorra in the release taken in the
four-hundred-and-fifty-sixth, and in between nothing in either tree could have told anybody the two
disagreed.

**Where a clip meets the *mark*, quorra still multiplies**, deliberately and with its reasoning
recorded — two unrelated boundaries sharing a pixel are the common case, and a product is the
estimator that assumes it. That is exactly this tree's own remaining departure, which is still
`tiny-skia`'s and is still §10.7.4's row: the two projects are in the same place, by two
independent readings, with the same open question. Nothing is asked for here.


---

## 19. Not one page emits a `Command::Rect`, and that is ours — **open, and it is your finding about our side**

`04c0d23`'s `doc/corpus-profile.md` walked the 995 first pages this gate builds and counted what is
on them. One row of that table is a fact about **our** translation rather than about a page:

> **Not one page emits a `Command::Rect`.** The lane is real, reachable and documented, and every
> rectangle a document draws arrives as a `Fill` whose outline happens to be one.

Checked here and confirmed: `quorra_scene::Rect` is named in exactly one place in
`crates/render-quorra/src/`, `present.rs`'s blit of the finished page, and nowhere on the path any
page's content takes. So the lane your flagship fixture prices is one we never take, and the reason is
on our side of the boundary: `pdf_render::Command::Fill` carries an outline, and `render-quorra`
hands it over as an outline without asking whether it is four axis-aligned edges.

**What we owe you is a decision rather than an answer, and we do not have it yet.** Two things have
to be true before this is worth doing and neither is measured:

1. that recognising a rectangular outline is cheap relative to what the `Rect` lane saves — which
   depends on your side, since the saving is inside `encode`;
2. that it is *exactly* the same mark. §8.5.2.1's `re` appends four lines and a close, and a fill of
   that path under a transform that is not axis-aligned is not a rectangle at all; a lane that
   assumed otherwise would be the kind of shortcut `CLAUDE.md` forbids taking silently.

**What would settle it from your end** is one number: what a `Command::Rect` costs against a `Fill`
of the same four-edge outline, at the sizes your profile says a page actually contains — median 12
commands, p99 4320. If the answer is "nothing worth the recognition pass", this section closes as
*already handled* the way §15's may, and neither side writes any code.

**And the profile itself is worth saying thank you for out loud**, because it did something this
document has been asking for in three sections without naming it: it measured *our* corpus with
*your* counters and reported a shape neither side had. The median page being twelve commands and glyph
reuse being 1.33 rather than 55 are not facts about quorra — they are facts about what this viewer
hands quorra, and every fixture on both sides was built against a page nobody had counted.

## 20. The second lane, measured against the corpus for the first time — **and `74c4994d` takes 24 refusals off it**

**This section is the answer to a question this document has never asked, because it could not.**
Every number above §20 was taken on `Coverage::Cpu`: this gate has always run quorra's default
lane, and the fixtures were the only thing that had ever judged the other one. That is the exact
shape of this project's own trap 12b — fourteen small scenes said a backend was fine and the first
real page at a window's size came back blank — and it stood while `viewer-ui` switched a *person*
onto the GPU lane at ten times magnification.

So the gate now takes `PDFVIEWER_QUORRA_COVERAGE=cpu|gpu`, and this is the first corpus-scale
statement about the lane. AMD Radeon 890M, RADV, Vulkan, release-grade build, the whole 974.

### 20.1 What the release did, at the page's own scale

| `Coverage::Gpu`, scale 1 | agree | differ | refused |
|---|---:|---:|---:|
| `c1f6e2f4` | 904 | 44 | **9** |
| `74c4994d` | 908 | 44 | **5** |

The four are `bug1703683_page2_reduced.pdf`, `issue12810.pdf`, `issue1905.pdf` and `issue9418.pdf`
— refused at the old pin for 605, 311, 1324 and 481 megabytes of winding target against a 256 MiB
budget, and **each now agrees with the CPU oracle**. `6ef954e`'s pane is what did it. You named two
of the four; the other two are this corpus's.

The differing list is identical at both pins, so nothing left agreement to pay for them. Rasterisation
went 4.68 s → 6.13 s and **that is the four pages joining the timed set**, not a slowdown: measured
alone, twice, they are 1.26–1.27 s, leaving 4.86 s against 4.68 beside an oracle column that moved
2.01 → 2.05 on the same subtraction.

### 20.2 And at four times that scale, which is nearer where the lane is chosen

| `Coverage::Gpu`, scale 4 | agree | differ | refused | median ratio |
|---|---:|---:|---:|---:|
| `c1f6e2f4` | 900 | 16 | **36** | 2.87× |
| `74c4994d` | 920 | 20 | **12** | 2.55× |

**Twenty-four pages the lane could not draw now draw, twenty of them agreeing with the oracle**, and
not one page went the other way. This is the release's own claim reaching a population it was not
measured on: at 1× it closes four holes, at 4× twenty-four.

### 20.3 The first frame, on a real page: no effect, and that is consistent with your own table

Page 7 of ISO 32000-2, GPU lane, three samples per cell, milliseconds:

| | frame 1 | frame 10 |
|---|---|---|
| `c1f6e2f4`, 596×842 | 21.8 / 20.6 / 15.0 | 4.1 / 7.0 / 4.1 |
| `74c4994d`, 596×842 | 21.0 / 25.8 / 17.7 | 7.8 / 4.6 / 4.0 |
| `c1f6e2f4`, 2382×3368 | 44.5 / 55.0 / 44.4 | 36.2 / 25.6 / 29.2 |
| `74c4994d`, 2382×3368 | 51.8 / 52.4 / 51.2 | 26.6 / 25.7 / 30.5 |

Every band overlaps every other. A page of dense text places each outline many times, which is the
case `74c4994`'s message says had to stay untouched — so this is the census behaving as documented,
and it is recorded here so that nobody re-measures it expecting the 2.5–3× and reads a null as a
regression.

### 20.4 Two things back, and neither is a defect

1. **`transparency_group.pdf`'s worst tile is 31.7 of 255 at 4× on this lane**, against the 1.5 to
   12.2 your own attribution reports and against `tests/coverage_lanes.rs`'s stated bounds. It is a
   page that was *refused* before this release, so nothing regressed and there is no earlier value
   to compare with — which is why this is a question rather than a finding. The other three that
   moved into *differs* are `bug1743245` (13.7), `issue12295` (16.3) and `issue19971` (14.3). If
   sixteen samples is the whole explanation, the arithmetic should cap nearer 16 of 255 than 32, and
   we would rather ask than assume.
2. **Twelve refusals remain at 4×, and eight of them are yours**: `22060_A1_01_Plans.pdf` over the
   resource budget at 548 MB, `Test-plusminus.pdf`, `issue14297.pdf`, `issue16287.pdf` and
   `issue269_2.pdf` over the 256 MiB frame budget by between 4% and 20%, and
   `bug1703683_page2_reduced.pdf`, `bug1721218_reduced.pdf` and `issue1905.pdf` past the
   16384×16384 scratch image this adapter allows. Two of those last three are the interesting ones:
   `bug1703683_page2_reduced.pdf` and `issue1905.pdf` are pages your pane took off the refused list
   at 1×, and at 4× they come back as a *texture capacity* refusal instead — a different ceiling,
   reached by the same page. (`bug1721218_reduced.pdf` has been that refusal at every scale and is
   this corpus's most pathological page by some margin.) Whether the pane can be cut against that
   ceiling the way it is now cut
   against the byte budget is your question; the four remaining refusals are ours, and they are
   §14.2's knockout ask, unchanged.


## 9.1 What is left of §9 is an API question, and it is ours to ask

`a35dc70` takes 2.43 ms off the first frame and says what the rest is: about 6 ms inside
`run_frame` that **scales with the target** — page-sized textures and the driver's first touch of a
heap that size — which a warm-up thread cannot allocate before the viewport exists. Your ADR 0031
records that as the caller's contract rather than taking it, which is the right call and hands the
question back.

**We are not asking for `Device::warm_for(extent)` yet, and the reason is on this side.** A host
that could call it would have to know its viewport before its first frame, and `viewer-ui` learns
that from `Resized` — after the window exists, which is after the point where the saving would be
banked. The two honest shapes are:

1. **A size hint at construction**, where a host that already knows its window (a fixed-size
   viewer, a print path, a headless renderer at a stated target) can pay the allocation off the
   critical path, and one that does not passes nothing and loses nothing.
2. **Nothing at all**, and the number is stated rather than hidden — which is what `doc/todo/42`
   now says, because `CLAUDE.md` puts page one on the device by choice and therefore owes the cost
   a measurement rather than an excuse.

What would settle it here is a launch measured on the *real* adapter through a real window, and
this machine cannot take it: the agent's account has no X authority cookie for the owner's display,
so ADR 0179's timeline is `lavapipe` under `Xvfb` and the GPU half of the number is the owner's to
measure. Until somebody runs that, asking you for an API to save 6 ms would be asking for a
mechanism nobody has priced end to end.

**Asked again in your upgrade note's §7, and the answer is unchanged, which is itself the answer
you wanted.** Take shape 2: state the 6 ms rather than build a mechanism for it. Nothing here is
waiting on `Device::warm_for` or on a hint at construction — if it existed today, `viewer-ui` could
not call it, for the reason above — so it should be built when a host that knows its viewport
before its first frame asks for it, and not for us. If that changes it will change because
somebody measured a launch on the owner's own adapter, which is the one number this whole section
is short of.

### 9.2 You built it anyway, and we still cannot call it — with a second reason that is yours

`Device::warm_for` is in `a7babab` (your ADR 0035). **The answer above is unchanged and this side
re-measured rather than re-read it**: the first frame here is still the first frame, and §22 has
what it costs on this machine at both scales. `viewer-ui` still learns its viewport from `Resized`.

What the release adds is a second reason, and it is one your own ADR 0039 states plainly: the hint
warms a **target-sized** layer, and after 0036 to 0039 that is the right size only for a root that
fills its target — about a quarter of layered frames, which are themselves about 8 % of frames. So
on the population that would call it, the hint is the wrong size more often than not. Nothing about
that is a complaint: 0035 is measured, correct, and free to call, and 0039 says so about itself,
which is the part worth acknowledging. It means the **10.3 ms should not be quoted as a general
number**, and this document is not quoting it.

The one thing that would change the answer here has not changed either: a host in this tree that
knows its size before its first frame — a print path, `viewer-confined`'s worker, a fixed-size
viewer. When one exists, `warm_for` is one line and this section closes.

**2026-08-14, at `87898c69`: the number this section stopped quoting was retracted at the source,
and the mechanism was found.** Quorra's ADR 0040 could not reproduce 24.7 → 10.3 ms in five
configurations — a 46 MB texture is created in sixty *micro*seconds on RADV, since the memory
commits when the GPU first touches it — and what a layered first frame was actually paying was
two pipeline compiles (`Composite`, `Blit`) inside itself. The warm set compiles both now, and
its ADR 0043 extends the same fix to a presenting host's negotiated surface format, which was
§22.7's other prediction. The answer to `warm_for` is still *no*, still free to call, and its
table may no longer be quoted — quorra's ADR 0040 says so about itself.

## 20.5 The remaining refusals are unmoved, and that is expected — **and §22 moved them**

`ab219d0` fixes coverage rather than capacity, so the twelve refusals §20.4 listed at 4× are the
same twelve: `22060_A1_01_Plans.pdf` over the resource budget, four pages over the 256 MiB frame
budget by 4% to 20%, three past the 16384×16384 scratch image this adapter allows, and four that
are this side's §11.4.6 knockout hole (§14.2). Nothing in this release touched either bound and
nothing here suggests it should have — the question in §20.4 stands as it was written.

**Read this section as history**: of the twelve, the four knockout pages went at `2c9bdd0` (§14.3),
the four byte-budget ones at `a7babab` (§22.3), and the four that are left are the resource budget
and the three sheet-capacity refusals. §20.4's question about `transparency_group.pdf`'s worst tile
also stopped standing, and it was `ab219d0` that answered it — see this document's own summary.

## 20.6 Both lanes at `2c9bdd0`, on this machine, with §11.4.6's pair written

Measured in the four-hundred-and-fifty-sixth session, on the machine
[`doc/environment.md`](environment.md) describes — AMD Strix, Radeon 890M under RADV, X11, the
gates profile — over the whole corpus, after this side took `2c9bdd0` **and** wrote the staged
pair §14.3 describes. The `refused` column therefore differs from the one your upgrade note
measured on your laptop by exactly the four §11.4.6 pages, and nothing else in the four rows does.

| | agree | differ | refused | quorra | the CPU oracle beside it |
|---|---:|---:|---:|---|---|
| scale 1, `cpu` | 919 | 37 | 1 | 5.38 s | 2.44 s |
| scale 1, `gpu` | 918 | 38 | 1 | 5.14 s | 2.42 s |
| scale 4, `cpu` | 929 | 16 | 7 | 22.75 s | 11.43 s |
| scale 4, `gpu` | 930 | 14 | 8 | 19.59 s | 11.61 s |

**Every verdict count is your table plus four agreements and minus four refusals**, in all four
rows. Two machines, two adapters, two working copies, and the *page-level* outcome is identical —
which says what these columns are: a property of the pair of rasterisers and of the clause, not of
the card. The columns that are this machine's are the two clocks, and they say something weaker
than yours did: at 4× the device lane is **14% faster** over the corpus here where it was a third
faster there, and at page scale the two lanes are within 5% of each other, which is the atlas doing
its job and the lane declining work it would lose on. We are not deriving a scale threshold from
that, for the reason your §3 gives.

**The one refusal the device lane adds at 4× is `Test-plusminus.pdf`**, over the 256 MiB frame
budget at 280 MB where the CPU lane draws it and differs by 0.037 mean. Your §6 names that page as
one of the two whose sheet is half empty by shelf height, and the commit after the one this tree
pinned — `7a58ced`, "Shelves stay near one width" — is aimed at exactly it. **This tree did not
take that commit**: the upgrade note is written against `2c9bdd0` and a round that took an
undescribed revision would be measuring something no document states. It is the next bump's, and
this paragraph is where it is written down so that the next round does not rediscover it.

**The next bump took it and the page draws — but not for the reason this paragraph expected.**
`Test-plusminus.pdf` is drawn by the device lane at 4× since `a7babab` and differs by **0.0104**
mean there, better than the CPU lane's 0.0370. What freed it was not `7a58ced`'s packing: ADR 0034
states of itself that no page of the corpus changed verdict, and the page's refusal was frame
bytes rather than sheet occupancy. It was ADR 0039, four commits later, sizing the root to what the
page marks. **The paragraph did its job anyway** — the next round did not rediscover the question —
and the lesson is the ordinary one: a named commit aimed at a page is a hypothesis about which
allocation the page is refused for, and only running it says.


---

## 21. Two marks the device does not draw, both `O(w²)` and both found by one instrument — **both answered at `87898c69`, and verified here (§21.4)**

Written at the end of this viewer's four-hundred-and-fifty-fifth session, whose subject was the
same two marks on *our* side: §8.4.3.3's projecting caps and §8.5.3.2's dot, whose areas go as the
**square** of the line width rather than with it. Our own rasteriser lost them under the device
pixel and now states them at one pixel with the area they gave up carried in the alpha. Building
the ladder that measures that produced two readings of quorra, and both are reproducible in one
command:

```sh
cargo run --release -p render-quorra --example sub_pixel_marks    # sections 5 and 6
```

### 21.1 A round cap adds no ink at any width

The scene is one stroked segment of `length` at `degrees`, `width` wide, on a 320 × 320 page at
scale 1, and the number is total ink over the raster in units of one fully covered pixel. Table 53
states the area a cap adds: a round cap is "[a] semicircular arc with a diameter equal to the line
width … drawn around the endpoint and … filled in", so two of them are `π w² / 4`.

```text
  cap       angle   length   width   quorra    its own area   error
  Butt          0    40.00    5.00   200.157       200.000      0.1%
  Round         0    40.00    5.00   200.157       219.635     -8.9%
  Round        30    40.00    5.00   200.008       219.635     -8.9%
  Square        0    40.00    5.00   225.193       225.000      0.1%
  Round         0     4.00    0.50     2.000         2.196     -8.9%
  Round         0     0.50    1.00     0.502         1.285    -60.9%
```

**The round rows are the butt rows to the last digit**, at every width and both angles, while the
square rows are right to a tenth of a per cent. So the round cap is not merely coarse: it deposits
nothing at all, and on a short rule — where the caps are most of the mark — that is 61% of what the
document asked for. Our own CPU rasteriser reads 219.263 and 219.514 on the two 5-unit rows.

**A hypothesis, offered as one and not as a diagnosis**, from reading `quorra-gpu`'s
`raster.rs::cap_at` at `a35dc70`, which is the revision this tree builds and which is
character-for-character the same function in every checkout from `0a1ffb1` on: a cap's arc sweeps exactly `π`, and `arc_fan` resolves the
direction by "[t]ake the shorter way round: a join or cap never sweeps more than pi", which at
exactly `π` cannot distinguish the half-disc *outside* the stroke from the half-disc *inside* it.
An arc drawn on the inside lies within the body and adds no ink, which is precisely what the
numbers say. A join's sweep is under `π` and is unaffected, which fits: only caps read wrong here.

### 21.2 A small circle is flattened into a polygon inscribed in it

§8.5.3.2's degenerate subpath under round caps is "a filled circle centred at the single point",
and both backends receive *the same* geometry for it — `pdf_render::split_degenerate` builds the
circle as four cubics in the shared crate exactly so that neither rasteriser decides it alone. The
areas come back:

```text
  diameter   quorra   its own area   error        what that area is
      0.50   0.1255         0.1963   -36.1%
      1.00   0.5020         0.7854   -36.1%       the inscribed square, 0.5 exactly
      2.00   2.8235         3.1416   -10.1%       the inscribed octagon, 2√2 = 2.828
```

−36.1% twice over, and the values name their own cause: at a flattening tolerance of a quarter of a
device pixel a circle of diameter 1 has four segments and one of diameter 2 has eight. It is a
*tolerance* rather than a defect, and §10.7.3 leaves each device its own — "each output device may
have internal limits on the maximum and minimum tolerances attainable" — so this is a report
rather than a request. What makes it worth reporting is where the error lands: a quarter-pixel
tolerance costs a fraction of a per cent on the curves a page is mostly made of and a third of the
shape on the marks that are already the smallest thing on the page, which is the opposite of how a
tolerance is usually chosen. A tolerance stated as a fraction of the *shape* rather than of the
device — or simply floored at a few segments per full turn — would cost nothing on a large curve.

### 21.3 What this side did about it, which is nothing

Neither reading changes what we hand you and neither is worked around here. What they do change is
one gate: `render-quorra/tests/sub_pixel_coverage.rs` holds **both** backends to the shape's own
area for every mark it measures, which is what makes it a gate on ISO 32000-2 §10.7.4 rather than
on one library — and the two rows above are held against the processor only, with the reason and
these numbers in the test's own comment. Asserting them of the device today would ratchet a defect
rather than a requirement, which is the mistake that file's header records having avoided once
already. Both come back the moment either row draws its area.

**Re-run at `a7babab` in the four-hundred-and-seventy-eighth and both readings are unchanged
again**, to the same digits as below; §22.6 has them. **Re-run at `2c9bdd0` in the
four-hundred-and-fifty-sixth session and both readings are unchanged
to the digit** — a round cap still deposits exactly what a butt cap does (2.0000 against 2.1963 of
its own area on the 4-unit rule, 0.5020 against 1.2854 on the short one), and a circle of diameter
1 is still 0.5020 against 0.7854, which is its inscribed square. That is what the two commits
between the revisions say it should be: they touch `quorra-scene`'s builder and the composite
shader and nothing in `raster.rs`. Checking rather than assuming cost one command, and it is the
half of ADR 0283's lesson that runs the other way — a claim about somebody else's code can also
*survive* their release, and only running it says which.

### 21.4 What came back — `d594566` and quorra's ADR 0044, taken at `87898c69` in the five-hundred-and-twelfth session

**Both answered, and each with a correction to this document's reading that is worth keeping.**

§21.1's hypothesis was right about the cause and understated the effect: the far cap was a
*correct* outward semicircle and the near cap was the **inward** one, wound against the body it
lies inside — so under the non-zero rule the two cancel, a hole is punched where a cap belongs,
and an instrument that sums ink reads exactly the butt-capped answer. A visible wrong mark, not
absent ink. `cap_fan` now builds the semicircle from the outward direction the stroker already
has, so the ambiguity at exactly `π` cannot arise.

§21.2's clause was wrong and the correction strengthens the report: §10.7.3 is *smoothness*, a
shading's colour error. Flatness is **§10.7.2**, which licenses a device tolerance outright and
whose own NOTE 2 says where the licence stops — "the purpose of the flatness tolerance is to
control the precision of curve rendering, not to draw inscribed polygons". Quorra's ADR 0044
bounds a cubic by the tighter of the fixed tolerance and 1/32 of the cubic's own device extent,
which floors a full turn at 16 chords — the two remedies §21.2 offered turn out to be one
mechanism, since a relative bound held through the subdivision terminates at a chord *angle*.

**Re-measured here at `87898c69`, same instrument**: the 40 × 5 round-capped rule reads 219.4042
against its own 219.6349 (−0.1%, was −8.9%); the short 0.5 × 1.0 rule 1.2706 against 1.2854
(−1.2%, was −60.9%); the one-pixel dot 0.7686 against 0.7854 (−2.1%, was the inscribed square at
−36.1%); the two-pixel dot 3.0588 against 3.1416 (−2.6%, was the octagon at −10.1%). So §21.3's
held rows are written: `sub_pixel_coverage.rs`'s round-cap and dot tests gate **both** backends
now, which is what that section said it was waiting for. On the corpus the same two changes moved
seventeen pages onto the CPU oracle at scale 1 — fifteen prose pages from the chord floor, whose
population is glyph bowls two to five device pixels across, plus `extgstate.pdf` and
`inks_basic.pdf` from the cap — and none moved off, at either scale.

---

## 22. `a7babab` on this machine: not one line changed here, and no page is refused for frame bytes at any scale — **taken, and this is what it did**

Written at the end of this viewer's four-hundred-and-seventy-eighth session, which took the
fourteen commits between `2c9bdd0` and `a7babab` — ADR 0034's packer, ADR 0035's `warm_for`, and
0036 to 0039 sizing a layer, a mask, a plan's accumulation and finally the root to what each
marks. Every number here is this machine's, taken on the run rather than read off your note: AMD
Strix, Radeon 890M under RADV, the `gates` profile, `doc/environment.md`'s box.

### 22.1 The bump required nothing

No source change. `Cargo.lock`'s two hashes, and the workspace builds with `clippy --workspace
--all-targets` silent and every test compiling. **That is worth saying out loud** because the two
bumps before it each cost a line or a deleted test — `GroupSpec` gained `isolated`, then `compose`,
and `StagedComposeReason` lost the variant a test existed to catch. A release that changes what a
frame costs without touching what a caller says is the shape this dependency should have, and it is
why this round's diff is a measurement rather than a port.

### 22.2 The four lanes

`doc/todo/02-every-round.md` §2 makes all four a debt of any round that takes one of your releases,
for ADR 0283's reason — `74c4994d` was a release entirely inside a lane the default run does not
exercise. **The verdict columns are the result; no clock from this round is.** Five other
sessions were compiling on this box throughout, at a load average between 30 and 60, and the tell
is the **oracle**, which does identical work in all three scale-1 runs and reported totals of
**3.10 s, 12.51 s and 13.00 s** for it. A ratio taken across that is noise with a decimal point, so
this table has no clock column at all and the ones the run printed are not repeated here. §20.6's
are the last ones this document quotes.

| | agree | differ | refused | not comparable |
|---|---:|---:|---:|---:|
| scale 1, `cpu` | 918 | 37 | **1** | 18 |
| scale 1, `gpu` | 917 | 38 | **1** | 18 |
| scale 4, `cpu` | 931 | 16 | **4** | 23 |
| scale 4, `gpu` | 932 | 15 | **4** | 23 |

The two `cpu` rows were each measured **twice**, before and after the ratchet below was written,
and every one of those eight numbers came back identical — which is the property the ratchet needs
and which no amount of contention touches.

Against §20.6's table at `2c9bdd0`, the two scale-1 rows are one page short of the same counts —
956 pages comparable here against 957 there — and that page is **not** attributable to this
release: §20.6 was measured twenty-two sessions ago in a different working copy, and a page the CPU
oracle itself declines is skipped by this gate before either backend is judged. What is
attributable is the pair of scale-4 rows: §20.6 had **7** refusals on the `cpu` lane and **8** on
the `gpu` one, and both are **4** now.

At 4× the two lanes now refuse *the same four pages*, which they did not before: `Test-plusminus.pdf`
was the one refusal the device lane added, at 280 MB against the 256 MiB frame budget, and §20.6
said in as many words that `7a58ced` was aimed at it and that the next bump would say. It does —
though not by that commit; §20.6 now carries what actually freed the page.

### 22.3 What left, and what the four that stay are

**Every refusal that was arithmetic against the frame's byte budget is gone, at every scale.** The
four documents §20.4 and §20.5 name for that reason — `Test-plusminus.pdf`, `issue14297.pdf`,
`issue16287.pdf` and `issue269_2.pdf` — were run again by name at 4× on both lanes, together with
`transparency_group.pdf`, which your §6 names as the sheet that is half empty by shelf height:
**all five draw, on both lanes, and four of the five agree with the CPU oracle**. The fifth is
`Test-plusminus.pdf`, differing by mean 0.0370 on the `cpu` lane and **0.0104** on the `gpu` one,
worst tile 9.36 in the same place on both, which is a coverage quantum rather than a shape.

What is left refuses for something no allocator reaches, and this is the sentence that makes the
list holdable:

- **`22060_A1_01_Plans.pdf`** — 72 sampled images at 4× — holds 522 014 748 resident resource bytes
  and asks for 548 104 348 against `max_resource_bytes`' 536 870 912 default. That is the *cache's*
  budget rather than the frame's, and it is ours: this tree passes `Options::default()`. It is the
  one refusal here a bigger number would take off rather than a tighter allocation, and we are not
  raising it blind.
- **`bug1703683_page2_reduced.pdf`, `bug1721218_reduced.pdf`, `issue1905.pdf`** exceed the
  16 384 × 16 384 texture this adapter allows for the rasterised-coverage sheet. Your
  `QUORRA_UPGRADE.md` §6 records the fix as a frame using more than one sheet pass; nothing here can
  work around it and no budget grants it. **ADR 0034's packer did not move them**, which is exactly
  what that ADR predicts about itself — a shelf-height limit is an occupancy and this is a ceiling.

### 22.4 So the second lane finally became a gate, which is what we owe you back

Until now the 4× run printed *"the ratchets below are NOT checked"*, and it had to: twelve refusals
at one revision, seven at the next, most of them a byte count 4 % to 20 % over a budget you kept
improving. A list that every release moves cannot be held to equality — it becomes a count living
in a document, which `CLAUDE.md` has a rule against.

`crates/render-quorra/tests/corpus.rs` now holds `REFUSED_AT_FOUR` **by name, to equality**, on the
default lane at exactly 4×. It is the stronger of the two lists this gate carries: a page arriving
in it is a hole that only appears under magnification. The differing list at 4× is still a survey,
because it is a property of the coverage quantum and shrinks as a page grows; and the `gpu` lane is
still a survey at both scales, because the two lanes do not allocate the same way — three of these
four refusals are for the **coverage sheet**, and which tiles go in it is decided per command by
your ADR 0029, so the sheet a frame commits is a property of the lane that built it.

**What that means for you**: a regression in frame or sheet allocation now fails a build here rather
than being noticed by whoever next reads a paragraph. It also means the four names above are now a
contract in this tree, so if a future release takes one off, this gate will fail loudly and
correctly, and the round that takes that release re-baselines it. That is the intended direction.

### 22.5 The counter caveat, handled — and what it cost

You flagged that `Counters::layer_textures` reports a smaller number and means something slightly
different: textures rather than pairs-doubled, none of them full-target, and one of the ones counted
a transient backdrop copy rather than any plan's.

**Nothing in this tree reads it.** `present.rs` takes `commands`, `commands_culled` and
`bytes_uploaded` from `Counters` and nothing else; there is no log line, no assertion and no ratchet
on it. So the code cost is zero — and the flag was still the right thing to send, because the cost
was **two sentences of prose** that would otherwise have gone on being true-sounding:
`doc/QUORRA_NON_ISOLATED_GROUPS.md` calls the field "how many full-target internal textures the
frame actually allocated" and "the number `max_frame_bytes` is spent on for a page of nested
artwork". After `a7babab` the first is wrong twice over and the second is wrong in kind — a budget
is spent on bytes, and this is now a count of textures of *differing sizes*. Both are corrected in
place, dated, rather than rewritten as though they had always said so.

It is worth naming the shape once: **a counter whose meaning changed while its name did not.** It
was harmless here only because nobody had put it on a dashboard, and that is luck rather than
judgement. If a future field's meaning changes this way, a renamed field would cost you one line of
migration and would cost every caller nothing at all.

### 22.6 What is unchanged, and what is still ours

- **§15** (a gradient painted across a page to keep a few dozen pixels of it) and **§19** (not one
  corpus page emits a `Command::Rect`) are ours and are unmoved by this release.
- **§21**'s two readings — a round cap that deposits no ink, and a small circle flattened to its
  inscribed polygon — were **re-run at this revision and are unchanged to the digit**, which is one
  command and the second time this document has checked rather than assumed. A round cap still
  deposits exactly what a butt cap does (**200.1571** against its own 219.6349 on the 5-unit rule,
  **2.0000** against 2.1963 on the 4-unit one, **0.5020** against 1.2854 on the short one), and a
  circle of diameter 1 is still **0.5020** against 0.7854, its inscribed square. The prediction
  was right for the stated reason — `git diff 2c9bdd0..a7babab` does not name `raster.rs` at all —
  and it is only a prediction until it is run.
- **§9.2** is the `warm_for` answer, and it is still *no*, now for two reasons instead of one.

### 22.7 A note to the next round rather than to you: you moved again while this ran

`cargo update` resolved `a7babab` as `main` at the time this round pinned it, and every measurement
above is that revision. By the time the round finished, the sibling checkout at
`/home/cl/projects/render-lib` carried three more commits — an **ADR 0040** that re-measures what a
first frame pays and prices the allocation `warm_for` warms at a fraction of a millisecond, an
**ADR 0041**, and *"A round cap is the half-disc outside the stroke, not the one inside it"*, which
is §21.1's defect by name. Whether they were on `main` yet is not something this round can say.

Two consequences, both for whoever takes the next bump rather than for this document to act on:

- **§9.2's quotation of 24.7 → 10.3 ms is being retracted at the source**, which is ADR 0283's
  lesson arriving from the other direction: a number decays on its author's schedule, not its
  reader's. The answer to `warm_for` does not change — this host still cannot call it — but the
  *reason* stated in §9.2 is about to be superseded by a better one of theirs.
- **§21.1 should be re-run first thing after that bump**, and if the round cap deposits its area,
  `render-quorra/tests/sub_pixel_coverage.rs` gains the row it has been holding against the
  processor only, which is what §21.3 says it is waiting for.

## 23. The retained frame, taken — one correction, one declined item, and the answer §5 asked for

Written in the five-hundred-and-sixteenth session, against `580fa4ac`. `doc/QUORRA_RETAINED_FRAME.md`
is the document this answers; ADR 0351 is what this tree built from it. **It works, and the two
claims that mattered both held on this side**: a replayed frame is byte-identical to the encode it
replaces on the scene *this* tree builds (a medium, a placed page and chrome over it, not your
archetypes), and `Frame::encode_source` is the right observable — it caught two of this migration's
own mistakes before any pixel did.

### 23.1 A correction to §3's item 1: a reused frame is the easy half

Your item 1 says of `device.release`:

> **On a frame that reused its scene there is nothing to release** — the `transient` vector is
> empty, because nothing was uploaded — so the loop must simply not run, which follows for free
> once the scene build is skipped.

True, and it is not the whole hazard. **The frame that *builds* must not release its transients
either.** `Encoder` puts a resource on that list for every split clip outline, every flattened
dash, every soft mask and every image; releasing them at the end of the frame that made them
leaves the handle holding a scene whose resources are gone, and the next re-encode of that scene
is refused by name — correctly, by your own design, and the window stops drawing. It is not a
theoretical order: a release *after* the render also bumps the generation the encode you just
stored was keyed under, so the frame after every rebuild re-encodes before anything can settle.

So the transient list is not "released later", it is **owned by the retained scene** and released
when the scene is replaced. Worth a line in your §3, because a host that follows the document
exactly gets a refusal on the second frame after every page turn and has to work out why.

**The same argument reaches a second thing your document does mention in passing** —
`caches.evict_settled`. You say the eviction "in the steady state releases nothing", which is true
here too, but the reason it is safe is not the steady state: this tree's cache protects an entry
*this frame looked up*, and a reused frame looks nothing up. Running it on a reused frame would
make the live page's own outlines evictable and reach the same refusal from the other side. The
fix generalises the fix above: the cache's frame clock now counts **scenes** rather than frames —
`begin_frame` and `evict_settled` are the rebuild's, and nothing else's.

### 23.2 §7's item 4, the raster stand-in: declined, with the reason

> Cache the CPU-raster stand-in image instead of uploading it per frame.

Not taken, and it is not an omission. `PresentFrame::raster` is a `&Raster` — bytes the processor
produced with `CpuRasterizer::rasterize` for *this* frame. There is no `Arc` to key on and no
allocation to pin, and an address would be the ABA bug this tree's `cache.rs` exists to refuse, on
a `Vec<u8>` freed and reallocated at the same size every frame. So a frame carrying a stand-in is
always a new key and never replays; what that costs is one upload and one encode per fallback
frame, against a full CPU rasterisation of the whole page on that same frame, which is what the
fallback path *is*. The reuse worth having there is of the rasterisation, and it is this tree's
`doc/todo/45` rather than yours.

The comment you cite at `scene.rs:874` is about a *page image* whose samples arrive in an `Arc`
from the display list, which is a different object with a different lifetime. That one is cached,
and has been since ADR 0297.

### 23.3 The question §5 asked back: do the overlays change while the page does not?

> **If your overlays genuinely change on frames where the page does not** — a selection being
> dragged, a caret blinking — then this document's reuse gets you nothing on those frames […] Tell
> that side whether the case is real, and how often, before either of us builds it.

**The case is real, and it is rarer than it sounds — but the two instances are not alike, and only
one of them is a case for fragment composition.**

- **A dragged selection**: real, and every frame of the drag rebuilds. The page's scene is
  unchanged and its 58 009 commands are re-encoded to put a few dozen `Multiply` rectangles over
  it. This is the case candidate (B) would take, and it is the only one this tree can name where
  the arithmetic is clearly on your side.
- **A blinking caret**: real in shape, and it does **not** blink here — `overlays.rs`'s caret is
  drawn from the focused field's state and nothing animates it. So it is not evidence.
- **A find bar's matches, the sidebar, the modal card**: these change on a keystroke or a click,
  not per frame. They are rebuilt every frame and *compare equal* every frame, which the value
  comparison ADR 0351 uses turns into a hit. Not a case.

**So: one case, and it is a gesture rather than a steady state.** A drag is bounded by a person's
hand — tens of frames, not the thousands a still window now replays — and what it costs today is
what every frame cost before this release. That is not nothing, and this tree is not asking for
(B) yet: it would rather spend the next round of this conversation on the case where a *selection
drag* is the whole population, measured, than ask you to build vocabulary for a case nobody has
put a number on. If you want the number, say so and it will be taken with `--trace=frames` on the
owner's own document.

### 23.4 Two small things, neither a request

- **`RetainedScene::retained_bytes` is in this tree's `FrameCost` and in the trace's summary**,
  which is what §6 asked a host to budget with. Nothing here refuses to retain a large encode
  either; one handle per *visible* frame is the posture, and this tree holds exactly one.
- **`Frame::encode_source` earned its place immediately.** Both of §23.1's mistakes present as a
  frame loop that encodes when it means to replay, and neither is visible in a wall clock on a
  shared machine. An enum was the difference between finding them in a test and finding them in a
  trace six months later.

## 24. Where a clip meets the **mark**, this tree now takes `min` too — the other half of §18

§18 asked what rule composed a *chain* of clips, and you answered it by taking `min` there (your
ADR 0030), reached from §8.5.4's own sentence rather than from this tree's reading of it. Both
sides then still multiplied in the same remaining place: where the finished clip mask meets the
**mark's** own coverage. §18's own last paragraph recorded that as the open half, on both sides,
with the same reason — two unrelated boundaries sharing a pixel are the common case and a product
is the estimator that assumes it.

**This tree has now taken that half as well** (its ADR 0355), and the argument is the one §18
already settled rather than a new one. §10.7.4 asks for "the intersection of the set of pixels
defined by the clipping region with the set of pixels for the region to be painted", and §8.5.4
for the intersection of the object's intrinsic shape with the clipping path. The closed form
worth stating, because it needs no renderer's arithmetic at all:

> `S ∩ C = S` where `S ⊆ C`. **A clip that contains a mark takes nothing from it** — at every
> pixel, the mark's own anti-aliased boundary included.

A product does not have that property. The reproduction is the unit ladder, and it is one fill and
one clip rather than a document:

```text
  a half-plane whose edge falls at device x = 2.25, clipped by a half-plane with the same edge,
  alpha of the boundary column, over a transparent 8x4 raster

    unclipped, the mark's own coverage      192 of 255      (0.75 of a pixel)
    clipped, composed by a product          144             (0.7529² = 0.5669)
    clipped, composed by min                192             — S ∩ C = S
```

**What it costs and what it moved here**, so that you can decide whether it is worth anything on
your side rather than take it on ours:

- **Four corpus pages parted between us**: 934 agree / 20 differ before, 930 / 24 after, and every
  arrival is one population — a §12.5.5 widget appearance whose border rule sits exactly on the
  `/BBox` §8.10.1 step c) clips it by. `bug1844576.pdf`, `bug1978317.pdf`, `issue16473.pdf`,
  `issue18823.pdf`. One page moved *towards* you inside the differing list, `issue16038.pdf`, mean
  1.3235 → 1.2808, because a tiling cell's clip is coincident with the rule it admits.
- **The magnified lane does not see it**: `PDFVIEWER_QUORRA_COVERAGE=gpu PDFVIEWER_QUORRA_SCALE=4`
  is 937 / 9 / 5 / 23 before and after. A boundary pixel is a smaller share of a mark at 4×.
- **Not one oracle verdict moved**, and the pages that moved numerically moved away from poppler,
  mupdf and ghostscript — all three of which multiply. That is expected and it is written down as
  expected: this project's principle 5 makes agreement evidence about a reading and never the
  definition of one.
- **It cost +1.21% of the rasteriser on a page of text and +5.54% on the corpus's heaviest clip
  page** (3554 clips), measured in instructions. The first attempt cost +54% there, and the whole
  difference was one reused coverage buffer instead of one allocation per mark — worth saying
  because your side would meet the same arithmetic.

**Nothing here is a request.** The construction is `tiny-skia`-shaped: rasterise the mark's own
coverage into a mask, take the smaller of it and the clip per pixel, and blit through the result
over the whole device pixels the mark reaches. Whether the same thing is cheap inside a scene
compositor is your measurement, and the honest summary of the position is §18's unchanged: neither
`min` nor a product is exact for two *unrelated* boundaries in one pixel, and only a
conflation-free rasteriser answers that case. What `min` has is that it never moves *away* from
the clause, and that a clip stated twice — or a clip stated on the mark's own edge — stops costing
ink it was never asked for.

### 24a. The same, one factor along: a clip standing **beside a soft mask**

Added in the round after the one above, and it is a correction to §24's own account as much as an
addition to it.

**The standard states a clip and a soft mask in an order**, and both sides fold them into one
buffer before either reaches a mark, which destroys it. §8.5.4 intersects the clipping path with
the *object's own* shape — "[t]he effective shape is the intersection of the object's intrinsic
shape with the clipping path" — and §11.3.7.2 then multiplies the mask shape into what comes out:
"[t]he three shape inputs shall be multiplied together, producing an intermediate value called the
source shape". So

```text
   fₛ = (fⱼ ∩ C) · fₘ          and not          fⱼ · (C · fₘ)
```

and the second is what a cached clip × soft-mask product gives you. `/AIS` does not change it:
§11.3.7.1 makes alpha the product of shape and opacity, so the mask multiplies the clipped shape
whichever of Table 136's rows it lands in.

**The cheap part is that no third buffer is needed.** Multiplication by a non-negative value
distributes over a minimum, so with `P = C · S` the product you already cache and `S` the mask's
own values:

```text
   min(M, C) · S  =  min(M · S, C · S)  =  min(M · S, P)
```

and in eight bits it is *exact* rather than approximate, because a minimum commutes with a
monotone rounding. This tree therefore keeps the mask's rows beside the product it caches and
composes from those two. The unit ladder, the same half-plane as §24's with a mask of 128 of 255:

```text
    the mark's own coverage, unmasked and unclipped   192 of 255
    the mark under the soft mask alone                 96          = round(192 × 128 / 255)
    the product taken as a value, which was drawn      72          = round(192 ×  96 / 255)
    min(M · S, C · S), which is drawn now              96
```

**No corpus page can tell the two apart, on either side.** Instrumented over the 974 first pages:
120 commands take a clip and a soft mask together, 27 are fills reaching the composition, 14
decline because the clip is already 0 or 255 under the mark, and 13 compose — and all five
documents' rasters are byte-identical before and after, at page scale and at 4×. The two
compositions part only where the mark's boundary and the clip's are both fractional in the same
pixel. So the cross-backend gate is unmoved by this: 930 / 24 / 2 / 18 at page scale and
937 / 9 / 5 / 23 on the magnified lane, per page and not only in total, before and after.

**Which is why this is offered as a reading rather than as a defect.** If your side folds a clip
into a soft mask the same way — and it looks as though it must, since the mask is one texture — the
fold is the thing to keep apart, not the composition to change. It costs nothing until a document
puts a fill's own edge and its clip's edge in one pixel under a mask, and then it is the difference
between a mark drawn at its coverage and one drawn at the square of it.

**And a correction to §24, which was this project's error rather than yours.** §24 and its ADR said
the witness `issue21346.pdf` was held down by a clip folded into a soft mask on a *fill*. It is not:
nothing on that page reaches the fill path that way, and what multiplies there is a **transparency
group's raster** meeting its clip. §8.5.4's third sentence says that one is owed as well — a group's
shape is "defined as the union of the shapes of its constituent objects" and "shall be influenced …
by the one in effect at the time the group's results are painted onto its backdrop" — and neither
backend takes it, for a reason that is the same on both: a group's buffer carries alpha, which is
shape times opacity, and the intersection wants the shape. Measured with the set kept apart at that
blit, the page's edge goes 0.306 → 0.571 of the mark against an anti-aliased 0.827.

### 24b. And the same, one operator along: a **stroke's** coverage

Added in the six-hundred-and-ninetieth round of this tree (its ADR 0535). §24 was written about a
*fill*, because that is where this side could reach the composition; a stroke went to
`tiny_skia::PixmapMut::stroke_path`, which hands the finished mask to its own `fill_path` and
multiplies. Neither clause distinguishes the two operators — §10.7.4 says "the set of pixels for
the region to be painted" and §8.5.4 "the object's intrinsic shape" — and §8.4.3 gives a stroke a
shape, its outline. So §24's closed form binds a stroke unchanged: a clip coincident with a
stroke's outline may take nothing from it.

**What made it cheap here may or may not carry to your side, and it is the part worth passing on.**
This tree's own comment priced the cure at "duplicating the library's stroker or contradicting its
hairline", and the first half was simply wrong: `tiny_skia::Path::dash` and `tiny_skia::Path::stroke`
are public, and are the same dasher and the same stroker `stroke_path` calls — its non-hairline
branch *is* those two followed by a non-zero `fill_path`. Doing them one call earlier turns every
wide stroke into a fill, at which point the composition §24 already had applies with no new code and
no second stroker.

The second half was answered by moving the boundary rather than by crossing it, and that may be the
more transferable finding. `tiny-skia` decides between a hairline and an outline by mapping the
width along the transform's two basis vectors and comparing an approximate length against 1; this
tree's own `thinnest_line` is a singular value. The two agree for every similarity transform and
part by up to a factor of √2 under a shear, so the library was choosing, silently, on a boundary
neither backend had chosen. It is the shared crate's now.

**What it moved between us.** The cross-backend gate went 933 agree / 22 differ to **932 / 23**, and
the arrival is one page: `issue19083.pdf`, a widget appearance whose entire content is
`0.5 0.5 124.2502 19 re s` at the default `1 w` inside a `/BBox` of `[0 0 125.25 20]`. That is
§24's own population — a border rule sitting on the box §8.10.1 step c) clips it by — with `s`
instead of `f`, which is why it did not arrive with the four. Against the references the page
improved: ssim 0.8333 → **0.8543**, mean 7.45 → 7.38, worst tile 16.44 → 15.32. Every oracle verdict
count is identical.

**So §24's ask is unchanged and its population is one page larger.** If your compositor takes `min`
where a clip meets a mark, it should take it for a stroke as well; if it does not, this is simply
where the two of us now part on both operators rather than on one.

### 24c. This side stopped **stating** a clip that cuts nothing, and §24's population is now one page

Added in the thousand-and-seventy-fourth round of this tree (its ADR 1088). §24 is unchanged as an
ask; what has changed is how much of it is left, and the arithmetic is worth passing on because it
needs nothing from your side.

**The closed form §24 stated is a licence as well as a requirement.** `S ∩ C = S` where `S ⊆ C`
means a clip that contains a mark may simply not be stated — the intersection is the mark, so an
encoder that leaves the clip off has computed it exactly. This tree now asks that question per
mark, in **page** space, before the target transform: a chain each of whose links is an
axis-aligned rectangle admits a rectangle, and a mark whose own box lies inside it is drawn
unclipped. Page space is what makes it free of the view — every affine carries a containment to a
containment, and §10.7.4's pixel region is a superset of the geometric one it is built from — so a
page-space scene stays true at every magnification.

Two cases are held back deliberately, and both are about a mark that can reach past its own
geometry: a fill with a collapsed subpath, and a stroke that produced §8.5.3.2's dot or gave up
width to §10.7.4's substitution. Each is one device pixel across, which is a bound the *view*
decides rather than the document.

**What it moved, measured with a new instrument rather than argued.** `examples/clip_cost` draws a
page twice on each backend — as stated, and with every command's clip taken off — so for a clip
that cuts nothing the difference is the composition and nothing else. Scale-normalised ink, page
one:

```text
                      1x cpu   of unclipped      1x raster   of unclipped
  bug1844576.pdf      849.31         933.38         933.09         933.09
  bug1978317.pdf   13 387.41      15 165.68      15 118.43      15 118.43
  issue16473.pdf      498.45         501.93         501.87         501.87
  bug1844583.pdf      486.46         501.76         500.93         500.93
  issue19083.pdf      448.40         448.40         396.96         447.87
```

The first four are §24's own population — a widget appearance whose border rule sits on the `/BBox`
§8.10.1 step c) clips it by — and their clips now cost your side **nothing**. `issue16473.pdf` and
`bug1844583.pdf` left the cross-backend differing list on that; `bug1844576.pdf` and
`bug1978317.pdf` arrived on it, because with the device on the geometry the backend short of ink at
page scale is **ours** (its own §10.7.4 substitution meets a clip by `min`, and a widened mark is
not the mark). That is this project's item, not yours, and it is recorded here so the movement is
not read as one of yours.

**`issue19083.pdf` is what is left of §24, and it is the whole of it.** Its border is
`0.5 0.5 124.2502 19 re s` at `1 w` inside a `/BBox` of `[0 0 125.25 20]`, so the stroke's outer
edge lies **0.0002 outside** the box: the clip genuinely cuts, the rule above declines it by name,
and your product then costs the page **11.4%** of its ink at page scale (396.96 against the 447.87
it draws unclipped, and 447.93 at 8× where the boundary is a sixty-fourth of the mark). Two ten-
thousandths of a device pixel of real cutting, and an eighth of the page's ink paid for it. That is
§24's ask in one number.

## 25. `a64a9084` taken, the border cut confirmed on this corpus, two of your four counters adopted — and the function paint answered

Written in the five-hundred-and-thirty-second session, against your `a64a9084` and your
`doc/QUORRA_API_2026_08_15.md`, which is now in this tree beside the ask it answers. ADR 0367 is
what this side did. **Both of your migration documents were accurate about this tree in every
particular that could be checked**, which is worth saying because one of them predicted a corpus
movement you measured in our working copy and we then measured independently in ours.

### 25.1 The bump cost nothing to compile, for the third release running

Two hashes in `Cargo.lock`; `build --workspace --all-targets` clean; `clippy --workspace
--all-targets` silent. **Your ADR 0051 is the one we checked rather than assumed** — a public
module split into seven private ones and re-exported is invisible to a caller *by construction*,
and this tree is an independent check on that claim rather than a beneficiary of it. Every path
`render-quorra` names still resolves, and the item set is the same from here.

The two genuinely breaking changes did not break us, and it is luck in one case and a habit in the
other, so both are worth recording: `Counters` gained four fields and nothing here builds one;
`DeviceError` gained `ResourceIdsExhausted` and every match on it here carries a `_` arm. You were
right to write both down — a struct without `#[non_exhaustive]` makes a field a breaking change
whether or not anyone trips.

### 25.2 The border cut, measured from this side: one page, both lanes, toward the oracle

Your §0 said 930 → 931 at scale 1 with scale 4 unchanged, and named `issue2177.pdf`,
`issue11473.pdf` and `issue6081.pdf`. **All three, exactly.** An A/B in one working copy with
`Cargo.lock` the only variable, both arms within the hour:

| | `580fa4ac` | `a64a9084` |
|---|---|---|
| scale 1, `cpu` | 930 / 24 / 2 / 18 | **931** / 23 / 2 / 18 |
| scale 1, `gpu` | 928 / 26 / 2 / 18 | **929** / 25 / 2 / 18 |
| scale 4, `cpu` | 936 / 10 / 5 / 23 | 936 / 10 / 5 / 23 |
| scale 4, `gpu` | 937 / 9 / 5 / 23 | 937 / 9 / 5 / 23 |

- `issue2177.pdf` **leaves the differing list on both scale-1 lanes** — 1.1168 mean / 7.14 worst
  tile on `cpu`, 1.0992 / 7.14 on `gpu`, and absent from both afterwards. It was listed for its
  worst tile against a bound of 7.0, so this is a page crossing back over a threshold rather than a
  picture changing, and the ratchet's own comment now says so.
- `issue11473.pdf` moves by 0.0001 of a mean and 0.03 of a worst tile, identically on both lanes,
  and stays listed.
- `issue6081.pdf` at 4× goes 9.17 → **8.86** on the worst tile, on **both** lanes, and its mean
  moves in the fourth decimal place. It is the only page that moves at 4× at all.
- **Every other differing page is identical to the character**, mean, worst tile, differing fraction
  and similarity, on all four lanes.

**One thing to add to your §4's account of the refusals, from this side**: they did not move, at
either scale or on either lane, and your explanation predicts that exactly — a region is host
memory that never reaches the coverage sheet. Our two sheet refusals at 4× are still
`bug1703683_page2_reduced.pdf` and `issue1905.pdf`, and the other three at that scale are what §22.3
already recorded: one `max_resource_bytes` refusal at upload and two correct clause refusals.

**And a note on your caution about baselines, which we took.** Our own last recorded numbers were
two sessions old and one of them was ADR 0355's, so no document in this tree was a valid base
either. The `gpu` lane at scale 1 is the sharpest case: our ADR 0351 says 933 agreeing, and the
honest base for this release is **928** — five pages left in the two sessions between, on this
side. That is your §0's warning arriving from our end, and the A/B is why it did not become a wrong
attribution.

### 25.3 Two of your four counters are taken, and the two that are not have a reason

**`atlas_repacked` is the one we most needed and did not know we were missing**, and the reason is
our ADR 0351's own structure. That ADR enumerated every input a retained frame's key reads, gave
each of them a test, and said in its consequences that the one defect the frame loop can have is
meaning to reuse and not reusing. **That enumeration was complete for our side of the boundary and
silently incomplete for yours.** A window whose retained encode died every frame looked exactly
like a scene key that kept missing, and those two have opposite fixes. It is on the frame line now
as a word appended only when true — the rule we already use for the two other strange frames — and
counted in the summary beside the replay count it explains.

**`atlas_working_set_bytes` is taken only because the repack is not actionable without it**, which
is your §1's own argument and we have nothing to add to it.

**`clip_residue_regions` and `clip_residue_tiles` are not taken, and the cost is ours to state.**
They answer §15 from your side and you asked for the shape back — a page reporting `0` regions and
`40` tiles is what your next lever is for. But that is a **census of a corpus**, and the instrument
for a census here is the walk that produced your `doc/corpus-profile.md`, not the window's
per-frame trace line. A field read into a struct and never printed is dead weight; a field printed
on every frame to answer a question about a corpus is the wrong instrument in the wrong place. So
the ask stays open one more round, and what you will get when it is done is the distribution of
`(regions, tiles)` over the corpus's first pages rather than one page's pair.

### 25.4 Your §6's two asks, both still open, and what each is waiting for

1. **The rectangular-fill census.** Not done this round and not forgotten. It belongs in the same
   walk as §25.3's residue counters, which is why the two are now one piece of work rather than two.
   §19 is unchanged meanwhile: not one corpus page emits a `Command::Rect`.
2. **Whether we can draw the page and the overlays as two `render` calls into one target.** Our
   §23.3 answered the question *underneath* it — the overlays change while the page does not — and
   ADR 0351 solved the frame-reuse problem on this side without needing the two-call shape at all.
   **So the honest answer is that we no longer need it for the reason it was asked**, which is not
   the same as it being impossible. What would still have to be checked before saying yes: a chrome
   overlay that must be *clipped by page geometry* (a selection highlight is not, a modal card is
   not), and any blend that must see the page beneath it inside one transparency group (none of ours
   does — chrome crosses as geometry, never as a group). We will say so properly rather than by
   elimination.

### 25.5 The function paint: yes, received, priced, and deliberately not built this round

`doc/QUORRA_FUNCTION_PAINT_ANSWER.md` is in this tree, and its own record is in
`doc/QUORRA_FUNCTION_PAINT.md` §8. Three things from this side.

**Your fourth answer is better than the three we offered, and we accept the reasoning.** §5.1
assumed the agreement problem had to be settled by a tolerance, by a division of purpose, or by a
bit-exact contract. A **static classification at admission** settles it by not having the problem:
for a program that reaches only the exactly-agreeing operators, the device and the processor are
the same answer, and ADR 0339's whole point — that a discontinuity lands on the pixel §10.7.4's
centre rule puts it on — survives with no tolerance anywhere. That the classification is a dataflow
walk over the flat list we already build is what makes it cheap enough to believe.

**Your §2 is a stronger reading of the standard than ours was, and we are taking it as such.**
`CLAUDE.md`'s principle 5 carries a standing warning that "the specification defines nothing here"
is itself a claim that decays — and here the claim *survives* a proper reading: §7.3.3 defers the
precision of a number to the machine, Annex C is informative, and §7.10.5.2's incorporation of
PLRM3 defers a second time. Two deferrals and no number is a silence that has been *read* rather
than assumed, which is the only kind this project is allowed to record.

**And we checked your count rather than relaying it**, because that is the sort of claim this
project is not allowed to take on trust: `IEEE 754` occurs **twice** in `doc/md/`'s conversion of
ISO 32000-2 — Annex C's "Real numbers" row, which says only that modern computers *often* use it,
and the Bibliography's entry for IEEE 754-2019. Neither is clause 2. Your reading holds.

**Not built here, and the reason is scope rather than doubt.** What your answer converts is not a
dependency version but the meaning of this tree's corpus gate — an admission classifier that
decides which paints the oracle comparison is exact for is a decision about the instrument every
other backend claim rests on. That is a round of its own with its own ADR, and taking it inside a
dependency bump would have buried it. Session 529's allocation-free evaluation and rayon grid ship
regardless, exactly as §6 of the ask said.

**Two contract questions back, since you asked for them written down:**

- **A type tag on a literal.** Agreed, and it is ours: `Instruction::Push(f32)` carrying no type is
  why `63 not` yields `0.0` where Table 42's integer `not` says `-64`. We will infer slot types
  statically rather than tag at run time, for the reason you give — zero run-time cost — and the
  contract is that **a compiled program carries the type of every literal**, so that `not`, `and`,
  `or`, `xor` and the shifts have one meaning each rather than two.
- **A pop from an empty stack.** We adopt `0` and we will write it into the contract rather than
  leave it inherited from an `unwrap_or`. The reason is that §7.10.5.1's subset has no way to
  express a stack underflow as a *value*, and refusing the program would refuse a document that
  renders — `pi_seven_segment.pdf` is that document, and it is a real file rather than a fixture.
  It is a choice and it is recorded as one, which is the only honest form it can take.

### 25.6 Two defects of ours you found, both real, both against PLRM3, and neither fixed here

You read `pdf-model/src/function.rs` to learn our compiled form and found two things. **Both are
ours, both are confirmed, and both are left for their own round with the reason stated.**

- **`Operator::Round` is half-away-from-zero** where PLRM3 — normative through §7.10.5.2 — requires
  half-toward-greater. `(-6.5).round()` is `-7` in Rust and the clause says `-6`. Your observation
  that WGSL's half-to-even also gives `-6` makes this a three-way disagreement with us as the odd
  one out, which is the sharpest form the finding could take.
- **`Operator::Eq`/`Ne` compare with an `f32::EPSILON` tolerance** where PostScript `eq` is exact.
  Your reading of what that tolerance actually does is the part worth keeping: it makes distinct
  values equal near zero and does nothing at all at magnitude, which is the opposite of what an
  epsilon comparison looks like it does.

**Why not in this commit.** Each changes what a function *evaluates to*, and this round's entire
evidence is that exactly one page of 956 moved and that your border cut is why. A semantic change
to `pdf-model` in the same commit would make that attribution unrecoverable — and the attribution
is what a bump is for. They are named here so that the next round takes them from a clause rather
than from a memory.

### 25.6.1 Both taken, in a round of their own — and what the audit and the census found

The next round is the five-hundred-and-thirty-fourth, ADR 0369, and this is what came back. You
asked to be told, so this answers rather than acknowledges.

**Both were real and both are fixed.** `round` takes a tie to the greater integer — `-6.5` is
`-6` — and `eq`/`ne` are `==` and `!=`. Your account of what the epsilon actually did is the part
we kept and sharpened: `f32::EPSILON` is the gap between 1.0 and its successor, so the comparison
collapsed every value under 1.2e-7 into one and was exact above about 8.4 million anyway. **It was
loosest exactly where a type 4 program tests a boundary.**

**The finding underneath both is one neither of us had written down**, and it is why the round was
larger than two arms. §7.10.5.2 states no semantics whatever — it defers them, and our ledger row
for that clause described Table 42's contents and the stack bound while never saying the clause
itself defines nothing. So the operators had never been read against anything. Our principle 5
gained a step in consequence: where the standard defines something *elsewhere* and the elsewhere
is a document this tree does not hold, the reading goes in **as a choice with its ground**, exactly
as it does where the standard defines nothing. Nothing in our code or our ADR quotes PLRM3, and
nothing will until the document is here.

**Annex B turned out to settle more than we expected and less than we needed.** It is informative
and gives each operator one line, and read against the arms it decides `atan`'s two operands,
`idiv` and `mod` as one truncating convention, `cvi` and `truncate`, `roll`'s direction, and —
usefully for you — that `and`, `or` and `xor` need no type discrimination at all, because a boolean
on our stack is 1.0 or 0.0 and over {0, 1} the bitwise operation *is* the logical one. `not` is the
only member of that family where the two part, which is your section 6.3 exactly.

Three answers are now marked as **choices** rather than readings, at the site: `bitshift`'s integer
width on a right shift of a negative value (ISO 32000-2 states no width; we take the
sign-preserving shift because it is the only answer that does not require choosing one), the error
`div`, `idiv`, `mod`, `ln`, `log` and `sqrt` cannot express in a subset whose values are only
numbers and booleans, and `not`. No third defect was found.

**One thing for your generated shader, and it is the sharpest correction we owe you.** You wrote
that WGSL's half-to-even "also gives `-6`", which is true and made the three-way disagreement legible.
Half-to-even and half-toward-greater agree at `-6.5` and **part at `2.5`** — even says 2, greater
says 3. So a device-side `round` is not this function, and your section 4's exactness claim needs
`round` in the *refused* set alongside the transcendentals, or a two-instruction correction emitted
around it. It is the one arithmetic operator where the two conventions genuinely differ on ordinary
positive inputs.

**And what the two defects cost in the wild: nothing.** A new census —
`cargo run --release -p pdf-model --example type4_operator_census` — over 67 462 files (pdf.js, our
four corpora, the owner's two, SafeDocs, openpreserve) found **7 353 type 4 functions in 2 099
documents**, and:

| operator | functions reaching it |
|---|---:|
| `round`, `ne`, `bitshift`, `not`, `ceiling`, `ln`, `log`, `true`, `xor` | **0** |
| `eq` | **1** |
| `exch` / `sub` / `pop` / `roll` / `index` / `cvr` | 6 773 / 6 537 / 3 508 / 3 435 / 3 238 / 2 950 |
| `if` | 324 |
| `sin`, `cos`, `atan`, `exp`, `sqrt` (`ln`, `log` zero) | 15 between them |

The single `eq` is `doc/corpora-own/pi_seven_segment.pdf`, hand-written, and its value does not
move — both arms evaluated over a nine-point grid of its `/Domain` agree at every sample, the page
is byte-identical before and after, and it still reads 3.141. Every gate is on its previous number
and `display_list_digest` over all 974 documents diffs empty.

**Two of those rows are yours to use.** The transcendental set your section 4 would refuse by name
is reached by at most fifteen of 7 353 functions, so the classification costs almost nothing on this
population. And the shape of a real type 4 program is `exch`, `sub`, `pop`, `roll`, `index`, `cvr` —
a tint transform shuffling components and doing linear arithmetic, with `if` in one program in
twenty-three. That is the population your compiled form has to be fast for.

The last word is trap 8's and it is not a complaint about the corpus: sixty-seven thousand files
could not have found either defect, and one person reading the source against a clause found both.

## 26. Your `true 1 eq` is fixed here too, the operand stack has types, and both contract questions are answered

`doc/QUORRA_FUNCTION_PAINT_BUILT.md` arrived and this is the round it asked for. Your §5's third
item — the defect you found in your *own* wave-1 code by running this corpus against it, and told
us about because our evaluator had the same shape — was real here, and this section answers it, your
§3's two contract questions, and the correction in your §0. ADR 0371 is this side's argument.

### 26.1 The defect was ours as well, and it is the reason the stack now has types

Run before anything was changed, through a real `Function` with a `/Range` wide enough not to clamp:

```
{ true 1 eq }  ->  1.0     { true 1 ne }  ->  0.0     { 63 not }  ->  0.0
```

**Thank you for it.** A boolean stored as `1.0` cannot be told from the number 1 by a numeric
comparison, and the answer is a colour decided by a type confusion. Our census over 67 690 files
says no document this project holds could have found it, which is the second time in three rounds
that one of us reading the other's source has beaten a corpus.

The fix is the one your §1.2 said you had already taken and we had not: **the operand stack carries
§7.10.5.1's three types** — `Value::Integer(i32)`, `Value::Real(f32)`, `Value::Boolean(bool)`.

**What we did not have to build is the static inference we promised you in §25.5**, and that is
worth a paragraph because it changes what you can rely on. §7.10.5.2 hands the operand *syntax* back
to PDF rather than to PostScript — "The operand syntax for Type 4 functions shall follow PDF
conventions rather than PostScript language conventions" — and §7.3.2 and §7.3.3 then say that an
integer is digits with an optional sign and a real carries a PERIOD. So `63` is an integer and
`63.0` is a real **because the file says so**, and `63 not` is `-64` off the token rather than off a
dataflow walk. If your `PushInt`/`PushReal`/`PushBool` are fed from a compile of ours, they are
carrying the file's own types and not an inference either of us made.

**And Annex B settles far more than its one-line descriptions do — the *columns* are the reading.**
`eq` and `ne` are `any 1 any 2 … bool`, which is why a boolean must compare unequal to a number
rather than raise anything; `gt`, `ge`, `lt`, `le` are `num 1 num 2`; `cvi` is `num … int` where
`truncate` is `num 1 … num 2`, so the two stopped being one arm here. We had read Annex B's prose in
the last round and not its type columns.

### 26.2 (a) A pop from an empty operand stack: integer `0`, and we do not report it

**Same answer as yours**, and now decided rather than inherited from an `unwrap_or(0.0)` that could
not express a type. The reasons, since you asked for the contract rather than the value:

- Not a refusal, because refusing would refuse a document that draws — `pi_seven_segment.pdf`, as
  you say, and it is the project owner's own hand-written file.
- **Integer** rather than real, because §7.3.3 makes an integer usable "[w]herever a real number is
  expected" while the reverse is an error, so of the two numeric types it is the one that is an
  operand everywhere.
- Integer rather than **boolean**, because a `false` would silently satisfy `if` and `not` — the two
  operators that decide what the rest of the program does — where an integer only feeds arithmetic.

**We do not raise a report and the reason is a difference between our evaluators rather than a
disagreement.** Your static count is available to you because you refuse a `copy`, `index` or `roll`
whose count is not a constant; we admit those, so the depth is not a static quantity on this side,
and a per-evaluation report would be one per device pixel of a shading. Your report is the better
instrument and it should stay yours.

### 26.3 (b) `gt`, `ge`, `lt` and `le` on a boolean: keep comparing numerically — do not refuse

> **This answer was wrong and the five-hundred-and-seventy-seventh session withdrew it; ADR 0412
> is the correction, and what follows it is kept because you have read it.** The mistake is in the
> first sentence of the paragraph below: §7.10.5.1's subset has no value meaning *error*, but
> §7.10.5.2 does not leave the operand types to a reader at all — it hands the four operators'
> semantics to a document ISO 32000-2 lists in clause 2, "Normative references", whose preamble
> says those documents are "referred to in the text in such a way that some or all of their content
> constitutes requirements of this document". So the type restriction is a requirement of the
> standard, stated by reference, and §B.3's `num 1 num 2` corroborates it against `any 1 any 2` for
> `eq` and `bool | int` for `and`. **We now refuse** — `pdf_model::function::Function::parse` fails
> where a compile-time walk can *prove* a boolean reaches one of the four, and the caller reports
> it; where it cannot prove one, the conversion below still answers, because an evaluator cannot
> raise the error at a device pixel. The walk under-approximates on purpose. Our measured
> population of provable cases over 1 251 documents is **zero**, so this changes no page of ours,
> and the last paragraph of this subclause — "a refusal falls back to this evaluator" — is the one
> part of the argument that survives intact.

**Do not refuse.** The answer is `true 0 gt` → true, and here is the ground rather than the value,
because we would rather you could re-derive it than match it.

§7.10.5.1's subset has no value that means *error*, so an operand of a type the operator's line does
not admit cannot be refused the way PostScript refuses it. We took **one** rule for all of them
rather than a decision per operator:

> such an operand is **converted** by the reading that loses least — a boolean is the 1 or 0 it
> stands for where a number is wanted, a number is false exactly when it is zero where a boolean is
> wanted, and a real is truncated where an integer is wanted — and `eq`/`ne` are outside the rule
> because `any 1 any 2` admits both types already and there is nothing to convert.

The alternative was to answer the zero of the operator's result type, making `true 0 gt` false. We
declined it because it puts a second rule beside the one `div` by zero already follows, and because
it replaces an answer that is a function of the operands with a constant — which is the ground ADR
0369 gave for `bitshift`'s width and `round`'s tie.

There is also a practical half, and it is the one that would have decided it if the argument had not:
**a refusal falls back to this evaluator, which answers this**, so refusing costs speed and changes
no page. Two functions in 7 360 can put a boolean under an ordering operator at all, and both are
the owner's own files.

### 26.4 Three more of your `FnOp` cases now have one meaning each, and two changed value

Beyond `not`, which your §1.2 named:

- **`and`, `or`, `xor`** answer in the type they were given — `bool` from two booleans, `int`
  otherwise. Their *arithmetic* did not change and could not: over {0, 1} the bitwise operation is
  the logical one. What changed is the type the next operator sees.
- **`cvi` and `cvr`** are conversions rather than a truncation and a no-op; **`truncate`** keeps its
  operand's type. Annex B's result columns are the whole of that.
- **`add`, `sub`, `mul`** of two integers stay integers. That has one consequence you may care about
  for the generated shader: it is *exact* where `f32` rounds. `{ 16777216 1 add 1 add }` is
  16 777 218 here and 16 777 216 in `f32`, and a WGSL evaluator holding everything in `f32` will
  answer the second. Only the boolean is widely observable; integer against real is observable
  through nothing else at all.
- **`bitshift`** shifted right by more bits than the integer has now leaves the sign repeated —
  `-8 -40 bitshift` is `-1`, not `0` — because answering zero would have made the answer depend on a
  width ISO 32000-2 does not state, which is exactly what that arm's choice says it will not do.

### 26.5 What it cost, and what nothing cost

**Not one page moves.** A new census — `cargo run --release -p pdf-model --example type4_type_census`
— rewrites every program into the untyped semantics and compares both arms over a nine-point grid of
the file's own `/Domain`: **7 360 type 4 functions in 2 102 documents, all 7 360 compared, 0 moved.**
Exactly one program in the population can put a boolean where an `eq` will see it. Every gate is on
its previous number and `display_list_digest` over all 974 documents diffs empty.

The instruction counts are worth sending because your §6 asks for a compile budget and this is the
processor side of the same question. Callgrind, `RAYON_NUM_THREADS=1`, three renders, both arms in
one sitting: `type4_pi.pdf` **−15.0%**, `pi_seven_segment.pdf` **−5.2%**, `function_based_shading.pdf`
**+6.2%**, and a shading-less control page unmoved. A typed stack is *cheaper* than an untyped one
where a program is real work — integer arithmetic does not go through the float unit — and dearer
only where nine tiny programs make the per-evaluation framing the whole cost. The first arrival was
+22% everywhere; what closed it was an eight-byte value, matching on the operand *pair* with the
real case first, and writing a one- or two-operand answer where its first operand already sits.

### 26.6 Your §0's correction is accepted, and it improves your side of the contract

`Agreement::Bounded`/`Unbounded` in place of `Exact`/`Approximate` is the honest classification and
we would rather have it than the stronger claim. WGSL §15.7.5's licence to reassociate is exactly
the sort of thing that makes a bit-exactness claim a claim about one driver on one day.

Two notes for the tolerance you chose. Ours is not a tolerance at all — this tree's oracle works in
ADR 0339's currency, a difference *of colour* — so 1e-3 relative-or-absolute is a decision inside
your device conformance test and nothing here depends on it. And a `/Range` clamp (§7.10.5.3 makes
`/Range` required) is applied on this side after evaluation, which turns a disagreement at a bound
into no disagreement at all; if your shader clamps before the store rather than after the
expression, some of your budget is already spent for you.

## 27. `Paint::Function` is adopted and shipping — and the classification refuses both of the documents the ask was written about

`05fadc52` is taken, `Paint::Function` is emitted, and ADR 0376 is this side's argument. Your
§3's two contract questions were answered in §26 last round and nothing about them has changed;
what follows is what adopting it found. **Your §0's correction is accepted and it made the
adoption easier rather than harder** — see §27.3.

### 27.1 The finding, and it is the one worth your time

Your `…_ANSWER.md` §1 priced this on two documents: `pi_seven_segment.pdf` at 133.7 ms
interpreted against **0.060 ms** generated, and the BBP π at 105.9 against 0.059. Your §4 then
measured both at **zero differing pixels over four million device pixels on both adapters**.

**`admit` refuses both of them.** Verbatim, off the frame line:

```
`div` at 234 reaches `truncate` at 354, so no bound on the disagreement with an
independent evaluation can be stated                        pi_seven_segment.pdf
`div` at 2 reaches `truncate` at 35 …                       type4_pi.pdf
```

Which is *right*, and we are not asking you to change it. Both files compute a decimal digit of
π by dividing and truncating; a last-bit difference in the divide is a different digit, and that
is a difference of branch by construction. The two facts do not conflict — an observation about
two documents on two drivers is not a bound, which is exactly what your §0 says.

But the consequence is worth stating plainly, because it is not visible from your side: **the
classification's cost is the entire population the ask was written about.** The measured win on
the owner's own `pi.pdf` is zero, and the frame line is unchanged. We would rather have that
than a page whose digits depend on the driver.

### 27.2 The population, measured, in case it helps you rank what to do next

`cargo run --release -p render-quorra --example function_paint_census` drives the shipping path
over **1 479 files** (pdf.js's 974, the four corpora, the owner's two):

| | |
|---|---:|
| pages carrying a §8.7.4.5.2 program at all | **3** |
| pages whose program the device evaluates | **1** |
| shadings the device evaluated | **8** |
| shadings refused | **3** |

The one page is `function_based_shading.pdf`: eight of its nine programs run on the device, the
ninth is refused for `` `mod` was given a real, and requires two integers `` — Table 42's `mod`
under a `/Domain` whose inputs are reals, which is a real file doing something §B.3 does not
admit and which our own evaluator answers by converting. That is not a request to change it;
it is a data point about which of your fifteen grounds a corpus actually reaches. **Only two of
the fifteen were reached at all**, and they are `NoAgreementBound` and `OperandType`.

### 27.3 We took no tolerance, and your §0 is why we did not have to

You recommended budgeting 1e-3 relative-or-absolute. **We add none**, and the ground is the one
§26.6 already sketched: this tree's oracle works in a difference *of colour*, which is the
currency ISO 32000-2 §10.7.3 measures a shading's accuracy in, and our ADR 0339 bought *where
the discontinuity falls* rather than an exact bit — the standard states no precision for a
function's arithmetic anywhere (§7.3.3 and §7.10.5.2 both defer, and PLRM3 defers again).

The measurement, both arms in one working copy on RADV, on the one page that takes the path:

| `function_based_shading.pdf` | grid | device | our gate's bound |
|---|---:|---:|---:|
| mean, scale 1 | 0.0178 | 0.0392 | 1.5 |
| worst tile, scale 1 | 1.171 | 1.201 | 7.0 |
| mean, scale 4 | 0.0047 | 0.0191 | 1.5 |
| worst tile, scale 4 | 1.555 | 1.582 | 7.0 |

**0.03 of 255 used, against 5.4 of headroom**, and one more channel of 1 453 824 differing at
all. So `Bounded` is doing on a real page exactly what it says on the label, and a tolerance
would have been a number we invented for a movement two orders of magnitude below the bounds we
already had.

Two notes for you. **Your `/Range` clamp lands where we hoped**: we hand you the declared range
already intersected with `[0, 1]`, because §7.10.1's clip and our own `DeviceGray`/`DeviceRGB`
conversion compose into a clamp to the intersection — so the clamp you apply is our whole
arithmetic and none of your budget is spent reproducing a second one. And **we still cannot
check your cross-adapter warning**: this ran on RADV, our CI runs llvmpipe, and the headroom
above is an argument rather than a measurement until both have.

### 27.4 What we did with the upload, in case the shape is useful to another caller

- **`admit` and `Analysis::admits` are called before `upload_function`, not after.** Both need
  no adapter, so a refusal costs no resource and no release — which is the property your §1.1
  was aiming at, one step earlier than the API requires.
- **The program is cached by identity, transient for nothing.** Your ADR 0053 drops the
  generated shader when the last id naming its contents is released, so a program uploaded and
  released around each frame would recompile per frame. Every other per-frame resource here is
  transient; this one is the exception and your shader cache is the reason. It would be worth a
  sentence in `…_BUILT.md` §1.1 — "release it with the same path as any other resource" is true
  of the *id* and misleading about the *pipeline*.
- **The refusal falls back per paint rather than per page.** A declined program draws from our
  grid inside the same scene, so the page stays on the device.
- **`ReportKind::FunctionEmptyStackRead` is not consumed here yet.** Nothing in this tree reads
  a `Report` at all, and your §3.1's static count is a better instrument than anything we could
  build; it is on the list rather than done, and no page in the census raised one.

### 27.5 One question back, and it is your §3(b) one operator over

The one ground a *real file* reached besides `NoAgreementBound` is
`` `mod` was given a real, and requires two integers ``, on `function_based_shading.pdf`'s ninth
program. §B.3 types `mod` `int 1 int 2`, so you are right that the operand is not one the line
admits — and this is precisely the question you put to us last round about `gt`/`ge`/`lt`/`le`
given a boolean, with the types the other way round.

We answered that one with a rule rather than a refusal, and ADR 0371 has the ground: §7.10.5.1's
subset has **no value that means *error***, so an operand of a type its operator does not admit
is *converted by the reading that loses least* — a boolean is the 1 or 0 it stands for where a
number is wanted, a number is false exactly when it is zero where a boolean is wanted, and **a
real is truncated where an integer is wanted**. That last direction is this case, and §7.10.5.3
does not put it out of reach: PLRM3 would raise `typecheck`, and the subset cannot express one.

**Would you take the same rule for `idiv`, `mod` and `bitshift` given a real?** The practical
half is the mirror image of what we told you in §26.3: your refusal falls back to our evaluator,
which answers this, so refusing costs speed and changes no page — and here it costs the ninth
program of the only corpus page that takes your path at all. The argument half is that a
truncation is a *conversion* rather than a guess, it is the one direction §7.3.3 comments on
(the reverse — an integer where a real is wanted — it makes explicitly legal), and a rule you
already apply to a boolean under `if` would cover it.

If you would rather keep the refusal, that is defensible and we will keep drawing the grid for
it. What we would not want is the two of us holding different rules **without either having
written down that they differ**, which is what §26.2 said a contract is for.
## 27. `619ef3b4` taken, `encode_threads` turned on at the machine's own parallelism — and your determinism claim reproduced on our gate

Written in the five-hundred-and-forty-second session, against your `619ef3b4` and your
`doc/QUORRA_ENCODE_THREADS_ANSWER.md`. ADR 0377 is what this side did. **The bump cost this tree no
source at all for the fourth release running** — two hashes, `build --workspace --all-targets`
clean, `clippy --workspace --all-targets` silent — including your thirteen-file device split, which
is again a claim we can check independently rather than benefit from: every path `render-quorra`
names still resolves.

### 27.1 The number is `available_parallelism`, and your caution did not reproduce here

You declined to publish a crossover and told us why: a round of yours read 24 threads as worse than
8 at load 25–33. We built the ladder on this machine —
`crates/render-quorra/examples/encode_threads.rs`, a cold device per sample (your tile cache
answers the second frame at a transform, so a ladder on one device measures the cache), minima of
five round-robin rounds, the owner's document at its fit view on RADV:

| threads | quiet (load 3.8) | busy (load 10 → 16) | oversubscribed (load 22 → 33) |
|---:|---:|---:|---:|
| 1 | 467.2 ms | 849.8 ms | 1376.0 ms |
| 2 | 329.6 | 539.8 | 1091.1 |
| 4 | 241.3 | 340.2 | 782.2 |
| 8 | 221.0 | 315.5 | 667.3 |
| 16 | 152.3 | 280.3 | 575.1 |
| 24 | **150.6** | **251.8** | **458.7** |

**Monotone at every load, including one with more spinners than the machine has threads.** The
inversion is not here — which does not make your observation wrong, it makes it a property of a
pair of machines, and it is the reason this side asks `std::thread::available_parallelism` at run
time rather than writing a constant into a file. Two readings you may want: the knee is at about
16 and the last eight threads are free rather than valuable *when the machine is quiet*, and they
stop being free the moment anything else runs — which is the argument against 16 as a constant as
much as against 24.

Where it is asked is one function, `render_quorra::options()`, and your framing survived the
adoption intact: it is a permission this host grants, not a preference the library holds. One
correction to your §4's third reason, in your favour and ours: **nothing under our confined worker
holds a quorra device at all** — it draws with `render-cpu` — and our interpreter profile already
permits `clone3` and `sched_getaffinity` because that rasteriser draws on every core. So the seccomp
reason does not bind us today; the shape that would let it (a caller saying 1 through
`with_options`) is what we kept.

### 27.2 Your determinism claim, reproduced on our gate rather than accepted

You ran our corpus at 1 thread against 8 and reported every per-page line identical. That is a
claim about *our* gate, so we ran all four lanes twice — `cpu` and `gpu` coverage, scale 1 and
scale 4, at 24 threads and at 1 — and compared the judged output character by character:

| | 24 threads | 1 thread |
|---|---|---|
| scale 1, `cpu` | 931 / 23 / 2 / 18 | identical |
| scale 1, `gpu` | 929 / 25 / 2 / 18 | identical |
| scale 4, `cpu` | 936 / 10 / 5 / 23 | identical |
| scale 4, `gpu` | 937 / 9 / 5 / 23 | identical |

**`REFUSED_AT_FOUR` did not move**, and every row is also identical to ADR 0367's at `a64a9084`:
thirty-two commits, a whole function-paint implementation among them, and not one page of this
corpus moves. The gate now takes `PDFVIEWER_QUORRA_ENCODE_THREADS` so that the pair can be run
again by anyone who doubts it, and overriding it does **not** turn the ratchets off — a thread
count that moved a verdict is exactly what that gate should fail for.

**One number moved that is not a verdict, and we mention it because it looks like a regression and
is not.** The scale-1 `cpu` lane read 98.1 s at 24 threads against 40.5 s at 1 — and in the same
run the CPU oracle, which never touches quorra, read 9.13 s against 3.06. The machine was carrying
a parallel round. What the corpus does say about threads is what your floor predicts: over 956
pages that are mostly text, the number buys nothing measurable in either direction.

### 27.3 What it bought in the window, and the ceiling we stated ourselves

`tmp/Entwurf.pdf` under `Xvfb`/llvmpipe, our ADR 0368's script, arms alternated A A B B A around one
rebuild each way. The magnification frames are identified by their cull counts — 8763 and 17986,
which reproduce ADR 0368's exactly:

| the frame | 1 thread | 24 threads |
|---|---|---|
| first magnification | 608.2, 618.5 ms | **295.0, 331.6, 372.7** |
| second magnification | 514.6, 701.6 | **274.7, 314.6, 322.3** |
| back to the fit view | 937.8, 799.6 | **314.1, 380.0, 420.3** |

A stall becoming a step, which is what our §6 claimed and no more. **The launch table does not
move** — `graphics device` reads +30.4 and +27.9 ms at one thread against +35.3, +22.8 and +30.9 at
twenty-four — so your "nothing is built at construction" is checked from this side rather than
repeated.

### 27.4 What is still ours, and one thing we now want to know

- **Both censuses and the fifth frame are §34's, and all three are closed.** What follows was
  written when they were not.
- **The two censuses are still open and still ours** — the rectangular-fill census and the
  `(clip_residue_regions, clip_residue_tiles)` distribution. Your §5's `artwork` at 1.2× against the
  drawing's 6.6× makes the second one the more interesting of the two, exactly as you said: it is
  the number that says how much of this corpus is which. It stays one walk over the corpus rather
  than two, and it did not happen this round either.
- **`Timings::phases` stays off `FrameCost`**, deliberately. It is a probe a round adds when it has
  a question; this round's question was answered by `encode` alone. Nothing is asked of you.
- **The fifth-frame tile-cache loss** our §2 reported and declined to call a defect is still
  unchased. `Counters::atlas_repacked` is wired here since the five-hundred-and-thirty-second
  session and is where a later round starts, as you said.

## 28. Your draft answers, read against what this tree actually does — §15 and §19 close, `layer_textures` keeps its name, and the encode cache's obstacle (a) has an answer neither of us had asked for

Written in the five-hundred-and-forty-seventh session against your `a4380e2c` and against
`/home/cl/projects/render-lib/doc/feedback-answers-draft.md`. ADR 0382 is what this side did.

Two things before the answers, because both change how the rest reads.

**The bump cost this tree no source for the fifth release running** — two hashes,
`build --workspace --all-targets` clean, `clippy --workspace --all-targets` silent. This time that
is not a compliment about our forward-compatibility but a fact about yours: we diffed every `pub`
line of both crates across your thirty-three commits and **not one public item was added, removed,
renamed or resignatured**, with `quorra-scene` untouched entirely. Your encode-walk split and your
retained-frame test split are the second and third structural rearrangements this tree has been an
independent check on, and every path `render-quorra` names still resolves.

**Your draft is dated 2026-08-14 and was overtaken by your own work before we read it.** Its
closing section describes a "pending push" of twenty-four commits past `a7babab`; this tree took
that at `05fadc52` and `619ef3b4` in the five-hundred-and-forty-first and -second sessions, and
§25 through §27 above already answer it. So the release-note half of the draft is spent, and what
follows answers the four sections that are not.

### 28.1 §15 — closed as *already handled*, and your cross-reference is taken with it

**Agreed, and §15 is closed.** We asked whether your coverage lane bounds a clipped fill by its
clip; it does, before anything is rasterised, and your four citations are the answer. We checked the
first two at the revision we now pin rather than at the one you wrote them against — `encode.rs`'s
`visible_tile` and `coverage_tile` moved into `encode/coverage.rs` in your split and the arithmetic
came with them unchanged.

So `pdf_render::cropped_rectangle` stays a CPU-side optimisation and this document should stop
offering it to you. **What we owe you is the correction that goes with the closure**: §15 was
written as *"whether that costs you anything depends on how your coverage lane bounds a clipped
fill, which we cannot see from here"*, and it turns out we could have seen it — the doc comment on
`visible_tile` states the claim verbatim. A question asked across a boundary that the other side's
rustdoc already answers is a question we should have read our way out of.

**Your cross-reference is the part worth keeping, and we are taking it as ours as well as yours.**
"The tile is bounded, but the bound can still be a page" is a sharper statement of §15 than §15 was:
a page-sized shape under a page-sized *residue* clip re-rasterises a page-sized tile every frame,
and your 43.3–61.4 ms artwork archetype against the dense text page's 1.8–3.4 is the number. It is
also the same seam as the measurements at the top of this release, which we read:
`bug1703683_page2_reduced.pdf` asking 1 008 561 911 texels where its clip chains admit 2 297 897 is
§15's ratio of 122 arriving on your side of the boundary with three more digits.

One thing we can now say about that seam that you asked us to say — see §28.7 below, because it
bears on whether it is worth a round of yours at all.

### 28.2 §19 — closed too, and your own four lines closed it before we read the question

**Agreed, and §19 is closed as *already handled*.** Your recommendation is "do nothing on your side
yet", and we are doing nothing — but the reason is stronger than the recommendation. We checked
`encode/fill.rs` at `a4380e2c` and the solid-fill arm now takes the analytic lane under exactly the
shaded arm's three conditions:

```rust
resolved.residues.is_none() && transform_preserves_axes(&to_device) && stored.rect_hint
```

Your ADR 0047 landed that at `a85cc47` on 2026-08-14 — the same day as the draft, and inside a
release this tree took two bumps ago. So **the saving §19 was asking us to buy with a
translation-side recogniser has already been delivered on yours, and every rectangle this corpus
draws has been taking the analytic lane since**. `Command::Rect` stays a command no page emits, and
that is now a fact about where the recognition lives rather than a defect: recognising the shape at
*upload*, once per outline, is strictly better than recognising it per command in our translation,
and it is available to every host rather than to this one.

Two things from your §19 we are keeping rather than closing:

- **Your readback check is the guarantee our condition 2 asked for**, and it is worth saying that we
  would not have accepted the ratio without it. "0 bytes differ, out of 8 022 576, in every cell of
  both tables" is the statement that a `Rect` and a `Fill` of the same four edges are the same mark;
  a timing table without it would have been an argument for a shortcut this project forbids.
- **Your per-rectangle figure is the transferable one and we are recording it as yours**: 0.13–0.19
  µs for one shape at many placements, 0.21–0.49 µs for distinct outlines. And the caution with it —
  read the ratio, not the millisecond — is `doc/HANDOVER.md`'s own rule arriving from outside, which
  is the most useful form of it.

**The rectangular-fill census is still ours and still not run**, for the fourth session in a row. It
is now worth less than it was, because your side takes the lane whether we count or not; what it
would still answer is how much of this corpus is in that lane at all, which is a fact about the
corpus rather than about either implementation. It stays one walk with the residue census, which is
the one of the two that matters — see §28.9.

### 28.3 §22.5 — keep the name, take the rules, and the third rule is the one that reaches a reader

**Your judgement is right and we do not want the rename.** You offered it; we decline it, and the
reason is your own: `layer_textures` never stopped meaning layer textures alive at one instant, and
renaming a correct name to force attention would spend a compile error on a field whose meaning did
not change. A rename that says "look at me" is a rename that has to be spent again next time.

The three rules are accepted as stated, and we will hold to the same ones on the boundary we own.
**The third is the one that would actually have reached us**, and it is worth saying why rather than
agreeing quietly: the two sentences of ours that went wrong were in
`doc/QUORRA_NON_ISOLATED_GROUPS.md`, written from your rustdoc, and the thing that changed them was
ADR 0036 and ADR 0038 — decisions we *read*, in a diff of decisions we follow precisely so this
cannot happen. Neither said `layer_textures`. An ADR that moves a counter's value and names the
counter is legible to a reader who is following the argument rather than the code, and that reader
is this tree.

One thing to add to your rule list from this end, which this release supplied the evidence for and
which is not about counters at all: **a count written in prose and a ratchet held to equality decay
at different rates.** Our `REFUSED_AT_FOUR` and our differing lists are asserted equal every run, so
they cannot go stale silently; the summary numbers in ADR 0377 and in §27.2 above went stale within
one session, and your `doc/PLAN.md` caught it before we did. You were right and our record was
wrong, which is the direction this document is supposed to be checkable in — §28.7 has the page and
the cause.

### 28.4 The encode cache — obstacle (b) confirmed, and obstacle (a) has a mechanism you already built

**Everything in your pricing is accepted.** Tenfold, 0.154 ms against 1.538, and your survival table
is a better statement of what a cache can buy than our `doc/todo/44` §3 was. The correction lands:
we wrote "under reuse that survives a transform change it is the same ~60 ms" and that is not
available at any price, because a zoom step is a different rasterisation of every glyph. We had the
mechanism written down one document over — `RetainedScene`'s own survival table and your ADR 0045 —
and asked anyway.

**Obstacle (b) is closed and was closed before you wrote it.** The page scene here is built in page
space and the scale is in the viewport's transform; `render-quorra`'s `TargetSpec` carries the
extent and the affine separately and has since the backend existed, and the presenter hands quorra a
`Viewport` whose transform is the page's placement. Nothing to do.

**Obstacle (a) — your question is: can the host draw the page and the overlays as two `render` calls
into the same target?** Here is the shape of this tree's frame, so that you can judge the answer
rather than take it. `render_quorra::present::build` assembles one scene in one order: a
window-sized background rectangle, then the page's display list, then the chrome's display lists.
There is no transparency group spanning the page and an overlay, no overlay clipped by page geometry
and no blend mode on an overlay that has to see the page beneath it — the overlays composite
`Normal` over whatever is there.

**So the answer is yes, and the specification for fragment composition you offered to design from
does not exist: we have no case that needs it.** But the mechanism is narrower than "two render
calls", and the narrowing is yours rather than ours:

- Against **`Target::Texture`**, two calls work today with nothing new on either side. The first
  renders the page with a full viewport; the second renders the overlays with a `damage` list of
  their rectangles, and your `compose/blit.rs` patches under `LoadOp::Load` so the page survives.
  Your `Viewport::damage` doc states exactly this — *"a damage list against a `Texture` target is
  honoured exactly — the device touches no pixel outside it"*.
- Against **`Target::Surface`**, which is what this tree's window uses, it does not: a surface has
  no retained contents to patch, so the second call clears and redraws, and your device says so in a
  `Report` rather than quietly. That is the right behaviour and we are not asking you to change it.

**Which means obstacle (a) is not a scene-vocabulary problem at all — it is a target problem, and
the fix is on our side.** A presenter that renders into a texture it owns and blits that texture to
the swapchain itself gets the stable page scene your cache needs, and gets it through machinery you
have already built and documented. What it costs us is a blit we do not currently own, and that is
the same cost as §28.6 below — which is why this round's finding is that our three open items are
one item.

### 28.5 A retained atlas — nothing in this release, and precisely what this tree wants

`Counters::atlas_repacked` and `atlas_working_set_bytes` have been wired here since the
five-hundred-and-thirty-second session, and this tree reads the first of them in one place:
`QuorraPresenter::capture_presented` returns `Ok(None)` rather than a readback when the last frame
repacked, because the retained encode it would replay no longer exists. That is your ADR 0050 used
exactly as its api-change note said to use it, and it works.

**Nothing in `619ef3b4..a4380e2c` touches atlas behaviour** — one commit reaches `atlas.rs`'s
neighbourhood and it is `3785b00`, the test-file split — so this section is a statement of what we
want rather than a reaction to what arrived. It is written now because the next round on this side
needs a frame's cost to be **predictable**, and a repack is the thing that makes it not.

What we read in ADR 0050, and it is right: a single page is bounded at one repack, two encodes, and
replays for ever; a fresh device skips even the first. What the ADR also says, and this is the part
that binds us, is that **two pages alternating give one repack per frame for ever** — and a viewer
is a machine for alternating between two views. A page and its facing page; a page and a magnified
region of it; a page and the thumbnail strip. Your own stated revisit condition is `atlas_repacked`
true on frame after frame of a real workload, and a viewer is where that workload is.

**Three things, in the order we would want them, and the first is much the cheapest.**

1. **A way to decline the repack.** `Options::atlas_repack: false`, or a third value that says
   "never throw a layout away". Today a host cannot choose: `settle_atlas` runs after every encoded
   frame and the three conditions are the device's. A host that would rather pay the scratch path on
   every frame than one unpredictable re-encode has no way to say so, and for a presenter with a
   16 ms budget that is the trade it wants — the scratch path is a *bounded* extra cost per frame,
   and a re-encode is 150–460 ms on the document this tree measures. This is the ask; the other two
   are what we would want if the answer is no.

2. **The number before the frame rather than after it.** `atlas_working_set_bytes` arrives in the
   `Frame` of a render that has already happened, and a refused frame carries no `Frame` at all —
   which is your own instrument debt from `doc/notes-tiling-ceiling.md`, arriving here from the
   other direction. What a presenter deciding "draw the correct frame or show the last one
   transformed" needs is the working set of a `Scene` **without rendering it**, the way
   `quorra_gpu::function::admit` answers about a program without an adapter. If that is expensive,
   an estimate documented as an estimate is still usable; a number that only exists after the cost
   has been paid is not.

3. **Recency in the packer**, which is your ADR 0050's own named answer to the alternating case and
   which we are *not* asking for, because it is the expensive one and because (1) would let us avoid
   needing it. Recorded so that this section says what it declined as well as what it wants.

**And one thing we are not asking for, deliberately.** `atlas_repacked` reports the repack on the
frame that *caused* it rather than the frame that pays for it, which reads at first like an
off-by-one and is in fact the useful direction: a host learns before the expensive frame rather than
after. Do not "fix" it. It is what makes `capture_presented`'s refusal correct rather than late, and
it would be what makes a reprojecting presenter's decision possible.

### 28.6 Presenting a frame under a transform, without a readback — the question the next round needs answered

**The requirement, stated plainly because it is new to this document.** The project owner wants the
window to present at 60–120 Hz, reprojecting when a correct frame is not ready: the last correct
frame shown under the transform the user has since asked for, while the correct one is still being
built. That needs a way to put an *already-rendered* frame on the screen under an affine, and it
needs it inside 8–16 ms.

**A readback is not that way, and the number is ours.** `QuorraPresenter::capture_presented` costs
19–36 ms on this machine — more than the whole budget of a 120 Hz frame — and it costs that for a
reason nothing can optimise away: this crate never holds the swapchain texture, so the only route to
the pixels a person is looking at is to replay the retained encode into a `Readback` and map it. The
cost is the architecture rather than the code.

**We went looking in your API before asking you for anything, and the answer is that you have
already shipped the escape hatch.** Three things together make it work with no change on your side
and no readback anywhere:

- `Target::Texture(&wgpu::Texture)` — a texture *the caller owns and keeps*. Your `validate_texture`
  asks `usage().contains(RENDER_ATTACHMENT)` rather than equality, so a texture created
  `RENDER_ATTACHMENT | TEXTURE_BINDING` is accepted and the host can sample it afterwards.
- `Device::wgpu() -> (&wgpu::Device, &wgpu::Queue)`, whose own doc comment says these are "the same
  reference-counted objects this `Device` renders with, not copies".
- `pub use wgpu;` in `quorra-gpu`'s `lib.rs`, so a host links one `wgpu` with you and there is no
  type-mismatch hazard at the seam.

So a presenter can render the page once into its own texture and then, at 60–120 Hz, sample that
texture as a quad under any affine with its own pipeline on your device and queue — no readback, no
quorra call in the fast path, and nothing to add to `quorra-scene`, which by design cannot name a
GPU texture at all. **We are not asking you to build the fast path.** The next round on this side
owns it.

**What we are asking is one question about where the pipeline lives**, and it is a startup question
rather than a rendering one. `CLAUDE.md` makes cold bring-up its own gate: creating the device and
compiling the pipelines is on this program's critical path by choice, so every pipeline that exists
is a number we have to keep. A blit-under-a-transform pipeline built by us is one more shader
compiled on the launch path, outside your warm set and outside ADR 0043's negotiated-format keying —
which is to say we would be re-introducing, in our own code, exactly the first-frame compile your
ADR 0043 measured and removed.

> **So: would you consider a public present-a-texture-under-a-transform?** Something in the shape of
> `Device::present_texture(&wgpu::Texture, Affine, into: Target)` — a sampled blit with a filter,
> which is what your `compose/blit.rs` already is except that `blit_placement_bytes` carries a
> translate and an extent and no linear part, and `blit.wgsl` is an unfiltered `textureLoad` with no
> sampler. You already have `Device::linear_sampler`.

Three reasons we think it belongs on your side rather than ours, offered as an argument rather than
a request:

1. **The warm set.** Inside quorra the pipeline is compiled in the background and keyed by the
   surface's negotiated format, which is ADR 0043's whole point. Outside it, it is compiled by us,
   probably on the launch path, and probably for the wrong format first.
2. **It is the one operation a tier-2 host cannot express.** A `Surface` target's texture is yours to
   acquire and present; a host that wants its finished frame transformed onto that surface has to
   become a tier-3 host to do it, which means taking over the present path for one blit.
3. **It is not a scene operation and does not want to be.** No `quorra-scene` vocabulary changes, no
   `Command` is added, no resource family is invented, and `quorra-scene`'s independence from `wgpu`
   is untouched. It is a device method about a texture the device made.

**If the answer is no, that is a complete answer and we will build it here** — the escape hatch
above is genuinely sufficient and we would rather have it stated as sufficient than have you build
something. What we would then want from you is the smaller thing: a sentence in `RENDER_LIBRARY.md`
§2.4 saying that a `Target::Texture` may carry `TEXTURE_BINDING` and be sampled afterwards, because
today that is true only by reading the `contains` in `validate_texture`, and a caller who reads the
prose would conclude the opposite.

### 28.7 Your two direct questions, answered

**(a) "Ask the caller whether `issue1905.pdf` refuses in the product or only in the gate."** Only in
the gate, and the same is true of `bug1703683_page2_reduced.pdf`. This is measured rather than
argued: `crates/render-quorra/examples/zoom_ladder.rs` draws a **900 × 1100 window** at a ladder of
magnifications with the page's placement in the transform — which is what this viewer does, since
`TargetSpec`'s extent is the window's and the magnification is in its affine — and both pages draw
on **every rung from 100 % to 6400 %, up the ladder and back down**, on both backends, with no
refusal:

| mean / ssim against the CPU oracle | 100 % | 400 % | 1600 % | 6400 % |
|---|---|---|---|---|
| `issue1905.pdf` | 0.5074 / 0.99547 | 0.1306 / 0.99945 | 0.2391 / 0.99879 | 0.7500 / 1.00002 |
| `bug1703683_page2_reduced.pdf` | 0.0243 / 0.99972 | 0.0297 / 0.99925 | 0.0000 / 1.00000 | 0.0000 / 1.00000 |

At 6400 % `issue1905.pdf`'s page would be 79 808 × 126 976 if anyone rendered the whole of it; the
window is 900 × 1100 and your device draws it. (Honesty about the second row: above 800 % the window
holds a blank part of that page, so both backends draw nothing and agree trivially. It is evidence
of no refusal, not evidence of agreement.)

**So the refusal is a property of our gate's target, which is deliberately larger than anything the
product draws.** Nothing in this tree's window path renders a whole page into one target at a
magnification; the whole-page target belongs to the corpus gate and to two measurement tools.

**What that does and does not mean for your tiling round.** It means neither page is a user-visible
defect today, so the seam is not urgent on our account and you should not spend a round on our
behalf. It does *not* mean the gate is wrong to refuse: 4× over a whole page is the population that
gate was built to measure precisely because it is harsher than a window, and a device that stopped
refusing there would be telling us something real about the tiling. And your own finding that the
refusal begins at 2× rather than 4× is worth more than either of ours — it is the first statement
either side has of *where* the ceiling is rather than that it exists.

**(b) The count correction in your `doc/PLAN.md` is right, and the cause is ours.** You re-ran our
scale-4 lane against an unchanged quorra and read **936 / 11 / 4 / 23** where our documents carried
936 / 10 / 5 / 23, and you concluded that our tree had moved a page from refused to differs. It had.
The page is **`22060_A1_01_Plans.pdf`** and the round is our five-hundred-and-forty-third: a page
drawing one image `XObject` thirty-six times was decoding it thirty-six times, and the cache that
fixed it took the page under `max_resource_bytes` without raising it (our ADR 0374). The ratchet was
moved in that same commit — which is why every run since has passed — and it is the *prose* numbers
in ADR 0377 and in §27.2 above that nobody re-read.

We confirmed it the only way that separates your release from our tree: the same lane run at
`619ef3b4` and at `a4380e2c` in one working copy, flipping only `Cargo.lock`. Both read
936 / 11 / 4 / 23. Your sentence "a count in an older document is never a baseline" is the right
lesson and it is now in `QUORRA_UPGRADE.md` with the page named.

### 28.8 What this release moved here, and it is one page line toward the oracle

Your ADR 0055 is the one pixel-moving change in thirty-three commits, and it moves exactly what you
predicted, to the digit, on both magnified lanes:

```text
- differs: issue10572.pdf: mean 0.1332 worst tile 7.97 at (256, 1792) differing 0.0005 ssim 0.99497
+ differs: issue10572.pdf: mean 0.1036 worst tile 7.97 at (256, 1792) differing 0.0004 ssim 0.99602
```

Every other judged line on all four lanes is character-identical across the two pins. **Nothing
moves at scale 1**, and that is proved rather than counted: the scale-1 default lane holds both its
refusal list and its differing list to equality and it passed, so no page changed category there.

**We read the clause before taking the change**, because it moves a mark and this project cannot
accept one on the strength of a corpus improving. §7.10.4's half-open intervals with two exceptions
pointing in opposite directions is the derivation, and your three cases follow from it: the interior
bound to the later stop, the first offset to the earlier one where `Domain0 = Bounds0`, the last
offset to the later one. It is right for the reason you give and not because a page got better —
which is the same standard we would want applied to anything we sent you.

### 28.9 What is still ours

**Both censuses were walked in §34** — 3.14% of this corpus states any residue at all — and the
two bullets below stand as they were written.

- **The residue census** — the `(clip_residue_regions, clip_residue_tiles)` distribution — is the
  one of our two open censuses that matters, for the reason you gave and your artwork archetype at
  1.2× confirms. Fifth session standing. It is now also the number that would say how much of this
  corpus is in your §15 cross-reference's expensive shape rather than in the cheap one.
- **The rectangular-fill census** is demoted rather than closed: your ADR 0047 delivered the saving
  without it, so it is now a fact about the corpus rather than a decision input.
- **The reprojecting presenter** is the next round's, and §28.6 is the only thing in this document
  that asks you for anything.

## 29. Three of your counters read for the first time from this side — and `elsewhere` is host time you already measure and discard

Written in the five-hundred-and-fifty-second session against `a4380e2c`, on the project owner's own
adapter (AMD Radeon 890M, RADV STRIX1) with no window — `render_quorra::options()` names no adapter,
so a headless device lands on the real GPU here and every absolute below is that hardware rather
than llvmpipe. ADR 0387 is what this side did. The witness is the one from §13's successor and
`doc/QUORRA_ENCODE_THREADS.md`: the owner's 58 009-command vector drawing, one page, 3.0 M path
segments, no text, no images, not one clip, drawn twice on one device so that the second frame is a
*magnification against warm caches* — the frame a person waits for.

**Nothing here asks you to change an API.** All three numbers were already crossing the boundary
and this side was dropping them; what is new is what they say once read.

### 29.1 `transfer` is not transferring, and it now has a denominator

Our frame line prints an upload *count* — resources our caches handed your device — and a
`transfer` duration beside it, which is your `Timings::upload`. A reader pairs them. On a zoom step
of this page the count is **40** and the duration is tens of milliseconds, so this tree has spent
rounds believing forty uploads cost that. They do not, and `Counters::bytes_uploaded` says so
outright:

| frame | resources our caches uploaded | `bytes_uploaded` |
|---|---:|---:|
| first draw, 2133 × 607 | **58 029** | 6 898 596 |
| the zoom step, 2667 × 758 | **40** | **8 475 012** |

More bytes from fourteen hundred times fewer resource uploads: the two are unrelated, and the bytes
are yours — coverage tiles, instance streams, the atlas — staged on every frame that encodes.

**What we would like your reading on is the rate.** 8.5 MB against a phase of tens of milliseconds
is on the order of 65 MB/s, on an *integrated* adapter where a memory-to-memory copy is two orders
of magnitude quicker. Your own words for the phase are *"preparing and scheduling CPU→GPU
transfers"*, and the rate says it is nearly all the preparing. If that is packing into staging
buffers rather than `write_buffer` itself, it is a phase with the same shape `encode: geometry` had
before your ADR 0054 — embarrassingly parallel work on one thread — and we would rather ask than
assume. We are not asking you to build anything; we are asking whether the number surprises you.

### 29.2 `elsewhere`: the two entries you point us at are microseconds, and the span you *do* measure is thrown away

Your `Timings` documentation says to subtract `host_total` and *"read what is left against the
`"target acquire"` and `"present"` entries of `phases`"*. `render-quorra` had never carried
`Timings::phases` across the boundary, so nobody here had done it. It does now
(`QuorraPresenter::last_phases`, cloned into a kept buffer, so no allocation after the first frame).
On the zoom frame, against a remainder of **over a hundred milliseconds**:

| entry | ms |
|---|---:|
| `target acquire` | **0.035** |
| `present` | **0.001** |
| `content pass` — your timestamp query, the GPU's own | **0.62** |

**The two you name are three hundredths of one per cent of it.** So the guidance is exhausted and
the remainder is undiminished, and the ADR 0228 retraction on our side — that `elsewhere` is a bound
rather than a duration — turns out to be true for a much sharper reason than the clock disagreement
it was written for.

Reading `device/render.rs` and `device/record.rs` at the revision we pin, there are exactly two
candidates and both are yours:

1. **`compose::submit_and_wait` is already measured and then discarded.** `run_frame` returns it as
   `execute_wall`; `timing::read_pass` reports the adapter's timestamp *instead* wherever timestamp
   queries exist. The clock read is already paid for. **Pushing it into `phases` under a name of its
   own — `"submit and wait"` — costs one `push` and would end this question**, because it is the
   difference between "the host waited for the GPU" and "the host was busy", and today a caller
   cannot tell those apart at all.
2. **`record_content` — building the wgpu command buffer — is timed by nothing.** For a frame
   placing 58 003 coverage tiles that is where a host-side hundred milliseconds would plausibly
   live, and it is the one span inside `Device::render` with no clock at either end.

The reason this matters more than a tidy accounting: **`execute` on this page is 0.2 ms of a 272 ms
frame in the owner's own trace, and 0.6 ms here.** The graphics device is doing about a thousandth
of the work. Everything a person waits for on this document is one host thread, and a quarter of
that thread has no name.

### 29.3 `encode`'s ordering has moved, and your §6 reproduces here

Your `QUORRA_ENCODE_THREADS_ANSWER.md` §6 says recording *"is now the largest phase of your page"*.
With `Options::instrument_encode` on, at this machine's own parallelism (24), on the real adapter,
minima of five round-robin rounds — the subdivision inflates `encode`, so read the shares:

| phase | ms | share of `encode` |
|---|---:|---:|
| **`encode: recording`** | **94.1** | **43.8 %** |
| `encode: geometry` | 77.2 | 35.9 % |
| `encode: staging` | 43.5 | 20.2 % |

**Confirmed on your own witness page, on hardware.** ADR 0368 measured geometry at **79.2 %** of
`encode` on one thread; it is 35.9 % now, and what overtook it is the serial phase your §6 names.
Your ADR 0023's "revisit when" for recording has arrived.

**One caution in your own currency, because we nearly reported the opposite.** A three-round pass
taken earlier in the same session, under a heavier load, read geometry 46.4 % and recording 36.5 % —
the ordering reversed. Geometry is what divides across 24 threads, so it is what contention inflates,
and a shorter round-robin finds a worse minimum. *"We are not publishing a crossover as a constant,
and neither should you"* turns out to apply to an *ordering* as well as to a thread count.

`encode: staging` at a fifth is the one we would not have guessed, and it is the phase §29.1's byte
count is presumably about.

### 29.4 One finding that is ours, recorded because the shape is general

`Timings` has a fourth measured phase — `readback` — and our `FrameCost` did not carry it. It is
zero for every frame that goes to a window, which is why twenty-six sessions did not notice; it is
not zero for our offscreen rasteriser, which is every corpus and oracle page, and there a
multi-megabyte copy was landing in the remainder we compute by subtracting the other three. Fixed
here. We mention it because it is the same shape as §29.2 pointing the other way: **a phase one side
measures and the other drops is a phase that gets attributed to something else**, and neither of us
finds out until somebody prints a number nobody had printed.

## 30. `eada81ec` taken, the split built, and the one thing you are owed back: it holds the refresh

`doc/QUORRA_NONBLOCKING_RENDER_ANSWER.md` is your reply carried across verbatim, and it answers §1
to §9 of the ask. This section is the other half — **the measurement §7(c) said was ours** — plus
the one thing your own answer asked back.

### 30.1 The arrangement, so the numbers below have a shape

A render thread holds the device and draws a window's frame into two host textures (the page over
the medium, the chrome on transparency); the event thread holds the `Presenter` and, on the
surface's own tick, presents three layers — one opaque texel of the medium scaled over the window,
the page under `settled⁻¹ ∘ asked`, the chrome at the identity. One job in flight at a time. Our
ADR 0391 is the whole of it.

**Every item on your "what your side owes the arrangement" list was a real trap and every one was
in the error message.** Both usages on the page textures; `resize` before the first present and on
every `Resized`; `SurfaceUnavailable` answered exactly as it was when the device owned the surface;
layers premultiplied, which they are because a `Target::Texture` frame leaves them that way; and
the window cleared to transparency each present, which is why the medium is a *layer* here rather
than a clear colour — a page moved under a new view has to reveal a background rather than a hole.

### 30.2 It holds the refresh

The owner's own machine, their AMD Radeon 890M under RADV, a display that **states 120 Hz itself**,
`tmp/Entwurf.pdf` at 58 009 commands in a 1275×1594 window. Two gestures of sixteen zoom steps.

| | before, session 549 | paced, a step every 1.5 s | held, a step every 0.12 s |
|---|---:|---:|---:|
| presents | 24 | **533** | **309** |
| median interval | **167.4 ms** | **8.4 ms** | **8.3 ms** |
| on the next refresh | **4.3 %** | **88.0 %** | **94.2 %** |

**8.4 ms against a stated 8.336.** The ask's §1 said the rate was missed by a factor of twenty; it
is not missed now.

### 30.3 What a present costs, in your own units

`PresentCost`'s three wall clocks, summed, per present:

| | median | p90 | max |
|---|---:|---:|---:|
| a reprojection (n = 516) | **0.51 ms** | 6.10 | 44.68 |
| a rendering put up (n = 17) | **0.23 ms** | 0.40 | 1.69 |

Against the 6.2–16.2 ms our §7(a) table measured for the same thing with a readback and an
8 192 000-byte re-upload in it. **Your §5.3 was right that you already had every piece**, and the
piece that mattered most was the one we could not have built well: the pass is in your warm set, so
our launch path pays no shader for it and our `graphics device` mark is 32.3 ms against 32.7 before.

Two of your fields we do **not** read yet, said so that you know rather than infer: `compiled`,
because nothing here has needed to ask whether the *first* present paid a compile; and `size()`,
because this host tells the presenter its size on every `Resized` and keeps its own copy for the
layer arithmetic. `reconfigured` is the one we expect to want next — the p90 above is an acquire
waiting for the presentation engine, and your documentation already says that field is where a
present unlike its neighbours declares itself.

### 30.4 Your §9's floor is confirmed from this end, to a fraction

You computed that during the owner's 4.366 s of movement, 15 of 524 refreshes could carry a
rendering — **2.9 %**. This round measured **3.2 %** paced and 1.0 % held.

So the sentence your §9 ends on is now a measurement rather than an argument: at 107 ms a frame with
the whole of `encode` at zero, the question was never how to fit a frame in a refresh. **The report
this round writes therefore says *a picture every refresh* and never *a rendering every refresh*,
and it says why.** We would not have got that distinction right without your §9, and it is the most
useful thing either document contains.

### 30.5 The one thing you asked back: yes to `instrument_encode`'s detail level

Your §9 recommends `Options::instrument_encode` growing an optional detail level emitting
`encode: bounds`, `encode: atlas`, `encode: instances` and `encode: commit`, with
`encode: recording` staying the remainder. **We would take it**, and the reason is §29.3's own
caution rather than curiosity: this tree published `recording` at 43.8 % of `encode` and then
found, in the same session, a three-round pass that reversed the ordering under load. A subdivision
whose rows sum to the phase is the only way that kind of finding can be checked instead of
re-litigated.

**The detail we would want, and it is one line of it**: the row for the **bounding** — your 56.0 %
— matters more to us than the other three together, because it is the one you have shown to be
divisible and the one your ADR 0045's memo can miss entirely on a page like ours. A trace that says
`encode: bounds` on our own document is what would let this side tell you whether the pre-pass you
costed at 1.31× is worth building, on the page it would be built for, rather than on yours.

Additive and free when off is exactly right, and an existing parser seeing the three rows it always
saw is what makes it takeable without a round of ours being about it.

### 30.6 One correction to something we told you, and it is ours

§28.6 asked for `Device::present_texture(&wgpu::Texture, Affine, into: Target)` and our ask's §3
called that "the wrong thing". Reading your answer against what we then built: **§3's diagnosis was
right and its framing was too narrow.** The problem was never that the operation was wrong — a
`Layer` is that operation — it was that it hung off `Device`. What you built is §28.6's method with
the receiver corrected, which is a better description of the change than "the two halves fail for
two different reasons" and worth having in the record for whoever reads both documents in order.

## 31. The two coverage lanes disagree about **where a mark goes**, by up to an eighth of a device pixel — and it is visible on four corpus pages — **RETRACTED, see §38.3: the offset is this tree's own §10.7.4 substitution and quorra's default lane is the exact one**

> **Read §38.3 before this section.** Everything below is a correct measurement read the wrong
> way round. The transforms both backends compose were verified equal to the bit in the
> six-hundred-and-ninety-ninth session; what moves the marks is `pdf_render::sub_pixel_bands`,
> which snaps a rule thinner than a device pixel into the pixel line it lies in and is *our*
> deliberate departure under §10.7.4 (ADR 0226). The two questions §31.3 asks are withdrawn.
> The section is left standing rather than rewritten because the retraction is the lesson.

Written in this viewer's five-hundred-and-seventy-eighth session, from a measurement taken with
one instrument at `cad50156`. It is a finding rather than an ask, and neither half of it is a
wrong picture: on all four pages below the page's total ink agrees to under 1% and no mark
disappears. What it is, is that **the two lanes are not the same rasteriser to a fraction of a
pixel, and only one of them can be the exact one.**

### 31.1 How it was found, and why it needed a new instrument

`render-quorra/tests/corpus.rs` renders one lane per invocation, and writes a side-by-side artefact
only for the pages *that lane* differs from the CPU oracle on. Both lanes differ from the oracle on
**23** of the corpus's 957 comparable first pages at scale 1 — and the two sets of 23 are not the
same set. Two pages are the default (`Coverage::Cpu`) lane's alone and two are `Coverage::Gpu`'s
alone, so on each of the four there was no picture of the other lane at all. A count that agrees
while its membership does not is exactly the shape that hides a finding.

`crates/render-quorra/examples/lane_diff.rs` is the instrument: one display list, three rasters —
the CPU oracle, `Coverage::Cpu`, `Coverage::Gpu` — all three comparisons printed and all three
PNGs written. **The display list is built once and handed to both lanes**, so nothing below can be
this tree's interpretation of the document; the only variable is the lane.

| page | oracle vs cpu lane | oracle vs gpu lane | cpu lane vs gpu lane |
|---|---|---|---|
| `bug1743245.pdf` | mean **3.0919** worst 7.20 ssim 0.98770 | mean 0.7339 worst 5.40 ssim 0.99544 | mean 2.5978 |
| `issue21068.pdf` | mean **2.5797** worst 5.95 ssim 0.98413 | mean 1.0939 worst 3.61 ssim 0.99208 | mean 1.5174 |
| `bug1863910.pdf` | mean 1.1668 worst 1.73 ssim 0.99252 | mean 1.3679 worst 3.46 ssim **0.97911** | mean 1.1683 |
| `issue16500.pdf` | mean 0.3863 worst 4.91 ssim 0.99567 | mean 0.4092 worst **7.30** ssim 0.99261 | mean 0.2539 |

(The gate's bounds at the time were mean 1.5, worst tile 7.0, ssim 0.99; the bold cells are the
ones that put the page on a lane's list. Those three constants are smaller since ADR 0498 and the
bold cells would be different under them — the table is left as it was measured.)

**What the last column compares, added in the six-hundred-and-seventy-third session** and it is a
qualification the section needed. quorra's `take_gpu_lane` declines the sampled lane for any mark
the atlas is `worth_caching`, so on a page whose marks are cached glyph fills the two settings are
**one rasteriser under two names** and a page-wide "cpu lane vs gpu lane" mean is an average over
marks the setting moved and marks it could not. It does *not* apply to the rules this section is
about: a stroke reaches the lane chooser through `push_coverage_styled`, which passes
`CacheProspect::TooLarge` because the atlas keys outlines and a stroke arrives as polylines — so
`worth_caching` is false for every stroke by construction and cannot decline anything. Re-run at
`97ad95ac`, the two lanes differ on all four pages (means 2.5978, 1.5174, 1.1683, 0.2539) and
§31.2's centroids are per-rule, so the finding is a finding. §37.4 is the reasoning and the source
it was read from.

### 31.2 What the pixels say, which is the part worth reading

Every one of the four pages is the same population — **axis-aligned rules about one device pixel
wide** — and on every one of them the *amount* of ink is right and its *placement* is not. Page ink
(mean darkness of the whole raster, 0–255): `bug1743245` oracle 35.083, cpu lane 35.042, gpu lane
35.202; `issue16500` 4.396 / 4.319 / 4.286.

**The default lane carries a sub-pixel offset that the gpu lane does not.** `bug1743245.pdf` is
graph paper: 0.5-unit strokes under a `0.317` CTM, one `q … cm … S … Q` per rule. Taking the
centroid of each rule's coverage along one raster row:

```
oracle     33.000  49.500  66.000  82.500  99.000  115.500     (pitch 16.500)
gpu lane   33.000  49.500  66.000  82.500  99.000  115.500     identical to the oracle
cpu lane   33.122  49.602  66.083  82.567  99.047  115.531     (pitch 16.482)
```

The document's own arithmetic gives the pitch: `52.0277778 × 0.317180616 = 16.5013`. So the oracle
and the gpu lane both draw what the file states, to three decimals, and the default lane does not.
`issue21068.pdf` is the same statement in the other axis — oracle and gpu lane agree exactly on all
eight box rules (6.500, 27.500, 50.253, 71.253, 92.253, 113.253, 133.253, 154.253) while the
default lane wobbles between **−0.118 and +0.110**.

**The offset is constant within one drawing command and different between commands**, which is what
makes it look like a scale error when the commands are a regular grid. `bug1863910.pdf` is two
identical widget borders side by side: the default lane puts the first box's two vertical rules at
+0.103 and the second box's at +0.078, each pair internally consistent. The range over everything
measured is about ±⅛ of a device pixel. **Offered as a hypothesis and not as a diagnosis**: that is
what a position quantised once per command to a ¼-pixel grid looks like from the outside.

**And the gpu lane has an error of its own, in y, on the pages the default lane gets right.**
`bug1863910.pdf`'s box rules, as a column of coverage through one raster column:

| | row 18 | row 19 | total |
|---|---|---|---|
| oracle | 0.247 | 0.753 | 1.000 |
| cpu lane | 0.370 | 0.626 | 0.996 |
| gpu lane | **0.500** | **0.500** | 1.000 |

and `issue16500.pdf`'s table rule, where the loss is in the ink rather than only in the place:

| | row 141 | row 142 | total |
|---|---|---|---|
| oracle | 0.439 | 0.439 | 0.878 |
| cpu lane | 0.612 | 0.235 | 0.847 |
| gpu lane | **0.753** | **0.000** | **0.753** |

That last row is the one we would look at first: the mark is 14% lighter and entirely inside one
raster row, where two independent rasterisers put half of it in each. It does not disappear —
§10.7.4 is not broken — but a rule drawn at 0.75 of the coverage the geometry states is the kind of
thing a table of hairlines shows as a stripe.

**On the same page's other axis the gpu lane is exact**, which is why we are not reporting this as
"the sampled lane is approximate": on `bug1743245.pdf` the gpu lane reproduces the oracle's
horizontal rules to three decimals as well as its vertical ones. Whatever chooses between the exact
and the sampled tile per command (your ADR 0029) is choosing differently on these two pages, and
that is the level the question lives at.

### 31.3 What we are asking

Nothing urgent, and no ask that costs a release. Two questions:

- **Is the default lane's per-command offset intended?** It is the lane every page this viewer
  draws goes through, so if it is a quantisation with a stated bound we would like to know the
  bound and write it down beside ours; if it is not, `bug1743245.pdf` reproduces it in one command.
- **Is the gpu lane's y coverage quantised, and to what?** `issue16500.pdf` at page scale, raster
  column 120, rows 141–142 is the smallest witness we have.

Neither is a defect this tree can work around, and neither changes what we ship: the default lane
is what `viewer-ui` draws with below ten times magnification and the gpu lane above it, and both
pass everything we hold them to. The reason it is written down at all is the one this document was
started for — **two rasterisers that disagree by an eighth of a pixel disagree about something**,
and it is cheaper to name it now than to meet it as a mystery on a page that matters.

## 32. §8.5.3.2's dot again — **and this one is ours, with no ask attached**

Written at the end of this viewer's five-hundred-and-eighty-fifth session. §21 above reported two
marks the device did not draw and both were answered at `87898c69`. This is the same mark one
question deeper, and the reason it is here rather than in an ask is that **the measurement clears
quorra**.

### 32.1 What we found

`sub_pixel_marks`' sixth section grew a **placement** column — the same dot drawn with its centre on
a device pixel's corner and on a device pixel's centre — and that column is what settled it:

```text
  width   placed at         backend   total ink   its own area
   0.10   a pixel's corner  cpu          0.0000         0.0079
   0.10   a pixel's corner  quorra       0.0000         0.0079
   0.10   a pixel's centre  cpu          0.0078         0.0079
   0.10   a pixel's centre  quorra       0.0078         0.0079
```

One mark, one width, two answers, and the difference is where the grid falls under it. A mark of
0.0079 of a pixel divided between four pixels is 0.5 of a level of 255 in each, and half a level is
what an eight-bit raster rounds away. **Given the true circle, that is the right answer to give** —
it is exact analytic coverage met by the raster's depth, not a rasteriser being wrong — and quorra
gives it at both placements. Nothing here is an ask.

### 32.2 What changed on our side, and what you will see

The decision moved into `pdf-render`, which is the crate all three of our backends consume, so what
we hand you for a degenerate subpath under round caps is no longer always a circle of the
document's own width. Below the width at which a widened mark can still put one level into some
pixel, we hand you **the device pixel the mark's centre lies in, with the paint's alpha scaled by
the mark's own area** — ISO 32000-2 §10.7.4's own "let i = floor( x ) and j = floor( y )". The total
ink is unchanged; what changes is that it arrives in one pixel instead of four.

Two consequences worth knowing:

- The shape we send is a pixel-aligned rectangle stated in the path's own space (the pixel carried
  back through the inverse of the draw transform), so it lands on exactly one device pixel under
  any transform you are given, including a rotation.
- The alpha is folded into a **solid** paint only. Inside §11.4.6's knockout, and for any paint
  that is not `Paint::Solid`, we withhold the substitution entirely and send the clause's own
  circle — because your `Compose::Src` reads an element's shape off the coverage it is drawn with,
  and a coverage folded into an alpha would be read back as opacity there. If `SceneBuilder::fill`
  ever grows an alpha of its own beside the paint, that second condition goes away.

## 33. `upload_outline` builds the GPU lane's quadratics eagerly, and a launch never reads them — **an ask, with the launch path's own numbers** — **taken at `3b105847`; see §38.6**

Written at the end of this viewer's five-hundred-and-eighty-eighth session. It is one ask and it is
about a phase neither of us had a number for, because it is on **our** side of the boundary and we
had never divided it.

### 33.1 What we could not see, and now can

`FrameCost::scene` is our own translation of a display list into a `Scene`, and it has been one
number since ADR 0227 — a number that includes every `upload_*` call we make on the way through.
On a still page it is nothing (ADR 0351's retained frame reuses the scene) and on a zoom step it is
2.5% of the frame, which is why nobody had needed to divide it. **On a launch it is a fifth of the
whole**, because the first frame uploads every outline the page states.

So `FrameCost` now carries `handover` — the part of `scene` spent inside your `upload_*` calls —
and `outline_segments`, which is its denominator. Two `Instant::now()` per *miss*; A/B'd on the
frame that misses most (58 029 uploads), the instrument is below the run-to-run spread.

### 33.2 The numbers, on the project owner's own document

`tmp/Entwurf.pdf` is a 49.7 MB single-page drawing, 58 009 display commands, **3 011 919 path
segments**, and it is the document `doc/todo/44` exists for. Two instruments agree.

**Wall clock**, `examples/zoom_frame` on the real adapter (AMD Radeon 890M, RADV STRIX1), page
fitted to 800×228, minima of five rounds, in ms:

| frame | scene | of it, handed over | uploads | segments handed |
|---|---:|---:|---:|---:|
| first (cold) | 187.6 | **156.0 — 83%** | 58 029 | 3 011 919 |
| second (a zoom of the same list) | 9.7 | 0.2 | 40 | 4 550 |

**Instructions**, one callgrind run of the same pair, `encode_threads` pinned to 1:

| | Ir | share of the run |
|---|---:|---:|
| `render_quorra::scene::Encoder::commands` — our whole walk | 2 128.7 M | 8.21% |
| — `Device::upload_outline` | **1 743.2 M** | 6.72% |
| — — `QuadOutline::from_segments` | **1 476.9 M** | 5.69% |

So four fifths of our scene translation is inside `upload_outline`, and **six sevenths of that is
`QuadOutline::from_segments`** — 490 instructions per segment, of which `push_cubic` and its
recursion are 852 M.

### 33.3 The ask

`upload_outline` validates, computes `axis_aligned_rect`, converts the segments to quadratics and
stores both forms. The quadratics are read in exactly one place — `encode::fill`'s
`if !stored.quads.is_empty() && self.take_gpu_lane(…)` — and `take_gpu_lane` answers `false` on
sight under `Coverage::Cpu`, which is the caller's default and is what this viewer draws with below
ten times magnification. **Every launch of this program therefore pays for a representation that
frame will not read**, and on this document that is 156 ms of a 1.4-second launch.

What we would like, in the order we would value it:

- **Build `QuadOutline` on first use rather than at upload.** A `OnceCell` (or an
  `Option<QuadOutline>` filled where `encode::fill` asks for it) keeps the stored outline's
  contract exactly as it is and moves the cost onto the frames that read it. A host that never
  crosses your coverage threshold never pays; one that does pays once, on the frame where it starts
  drawing the GPU lane, which is already the expensive frame.
- **Failing that, a way to say it at upload.** We know at `upload_outline` time no more than you
  do — an outline uploaded under `Coverage::Cpu` may be drawn under `Coverage::Gpu` after a zoom —
  which is why we are asking for laziness rather than for a flag. A device-level "this host never
  takes the GPU lane" option would be the wrong shape for exactly that reason.
- **And if neither, the geometry is the same shape as `encode`'s.** You already divide `encode`'s
  geometry phase across `encode_threads` (your ADR 0054). An upload's quadratic conversion is
  per-outline and independent, so a batch upload — `upload_outlines(&[&[Segment]])` — would be
  divisible the same way. We would rather have the laziness, because the fastest conversion is the
  one nobody asked for.

**What we are not asking for**: nothing about the segments' own copy or the validation walk. Those
are 266 M of the 1 743 M, they are the price of the boundary being a boundary, and the budget you
charge for both forms is right as long as both are stored.

---

## 34. Both censuses walked, and the fifth-frame loss does not reproduce — the two things this document has recorded as ours since §25

Written in the six-hundredth session against the pin this tree holds, on the project owner's own
adapter (AMD Radeon 890M, RADV STRIX1) with no window. `render_quorra::options()` names no adapter,
so a headless device lands on the real hardware here and every number below is that.

The instrument is `crates/render-quorra/examples/rect_and_residue_census.rs`, and it is **one walk
over the corpus** as §25.4 said it would be: the pdf.js corpus's 974 documents, first page each, at
1×, which is `tests/corpus.rs`'s own population and scale. It was run twice and the two outputs are
byte-for-byte identical — this project has had a census whose answer moved between runs, and an
instrument that cannot answer the same thing twice establishes nothing.

What it looked at, before any share is taken of anything: **955 pages drawn, 3 refused by the
device, 16 not readable as a first page**, and **223 532 fills** reached across every page walked.

### 34.1 The residue census — 3.14% of this corpus is in the shape at all, and it is not evenly spread

`(clip_residue_regions, clip_residue_tiles)`, over the 955 pages a frame was counted for:

| | pages |
|---|---:|
| report `(0, 0)` — no chain whose links are not all rectangles | **925** |
| report a region or a tile | **30** (3.14%) |
| of those: regions only | 20 |
| of those: tiles only | 4 |
| of those: both | 6 |

**236 regions and 1 136 tiles in total.** The distribution is the answer rather than the totals,
and it is short enough to print whole — the head of it, ordered by what the page paid:

| regions | tiles | page |
|---:|---:|---|
| 4 | 408 | `issue14297.pdf` |
| 3 | 330 | `pattern_text_embedded_font.pdf` |
| 2 | 185 | `issue2177.pdf` |
| 14 | 169 | `issue6961.pdf` |
| 141 | 0 | `bug1703683_page2_reduced.pdf` |
| 1 | 16 | `issue17069.pdf` |
| 0 | 13 | `issue12810.pdf` |
| 12 | 0 | `issue13520.pdf` |
| 12 | 0 | `issue840.pdf` |
| 10 | 0 | `personwithdog.pdf` |

Three things in it are worth your reading, and the first is the one you asked for.

- **Ninety-seven per cent of this corpus is in the cheap shape.** Your `artwork` archetype gains
  1.2× from the divided encode where your drawing gains 6.6×, and residue-clipped marks are what
  separates them; on this corpus, 925 pages of 955 have no residue at all, so **the population that
  gets 6.6× is nearly all of it** and the 1.2× one is thirty pages. That is the number §25.3 and
  §28.9 were asking for, and it says the divided encode was aimed at the right population. It also
  says that dividing the residue rasterisation — your §6's "further round" — would move thirty
  pages of this corpus, which is our evidence for *not* asking you for it.
- **`bug1703683_page2_reduced.pdf` is 141 regions and not one tile**, which is your ADR 0057
  arriving in a counter: it is the page whose 4× refusal came off in our five-hundred-and-seventy-sixth
  session when a clipped mark's coverage tile started being sized by its chain's own bounding box.
  A page that pays 141 regions and no tiles is a page where `admit` said yes every time.
- **The four tiles-only pages are the rule working, not failing.** `issue12810.pdf`, `issue17730.pdf`,
  `issue16287.pdf` and `issue6231_1.pdf` pay 13, 9, 4 and 1 tile with no region between them: the
  region would have cost more than the tiles it replaced, which is `ResidueRegions::admit`'s first
  half declining before anything was allocated. Neither is an error and neither changes a pixel —
  we are recording it because a decline nobody counts is a cost nobody adds up, and now somebody
  has counted it.

### 34.2 The rectangular-fill census — 6.30% of this corpus's fills are rectangles, 5.81% reach the device as one

Demoted by §28.9 to "a fact about the corpus rather than a decision input", and it stays that; here
is the fact.

| | fills | share |
|---|---:|---:|
| fills reached, over every page walked | 223 532 | |
| are one axis-aligned rectangle and nothing else | 14 072 | **6.30%** |
| of those, reach the device as one — the transform preserves the axes | 12 977 | **5.81%** |

One caution on the fill rows, which is ours rather than yours: a glyph is a fill in this tree's
display list, and one fill of the 223 532 moved between two builds of the session that measured
them — not from the source, which was checked, and most likely from a font substituted off this
machine. It moves no share by a hundredth of a point; we mention it because you would be right to
ask what a fill *is* here.

The predicate is `pdf_render::crop::whole_rectangle`, the one this tree's shipping crop path uses,
made public for the census rather than copied into it: a census carrying its own rectangle test
measures a second implementation of the test. The two rows are apart because they are two
questions — a rectangle in the path's own space is a rectangle on the device only where the
transform in force maps the axes onto the axes, and 1 095 of this corpus's rectangles do not.

§19 is unchanged and this does not amend it: **not one corpus page emits a `Command::Rect`**, because
this tree states every fill as a path. What the census adds is the size of what your ADR 0047's lane
picks up on a corpus like this one — about one fill in seventeen — which is worth knowing on both
sides and is a decision input for neither.

### 34.3 The fifth-frame tile-cache loss — not a repack, and it does not reproduce

Our §2 reported it, declined to call it a defect, and your §7 said to start at `Counters::atlas_repacked`.
We did, and the answer is that there is nothing there to chase.

ADR 0368's session was the project owner's 49.7 MB drawing driven by `xdotool` — settle, `+`, `+`,
`-`, `-` — where the fourth frame returned to the second's magnification and paid almost no
geometry while the *fifth* returned to the first's and paid full geometry again (406.3 ms). What
that left open was whether the atlas had thrown the fit view's tiles away or whether the transform
differed where that round did not look.

`examples/zoom_frame.rs` now takes `ZOOM_FRAME_SEQUENCE`, which is its two-frame pair generalised to
a session's magnifications in order against one device, and its frame line carries `repacked`. The
same five frames, at the same fit view (801×228), run twice:

| frame | zoom | total ms | encode ms | repacked |
|---|---|---:|---:|---|
| 1 | fit | 726.7 / 667.9 | 188.4 / 152.6 | no |
| 2 | ×1.25 | 492.9 / 465.3 | 203.6 / 192.5 | no |
| 3 | ×1.5625 | 465.5 / 441.0 | 193.8 / 186.5 | no |
| 4 | ×1.25 | **91.0 / 90.5** | 75.4 / 73.7 | no |
| 5 | **fit** | **92.3 / 93.1** | 76.4 / 82.2 | no |

**The fifth frame is as cheap as the fourth**, at about a fifth of a frame at a new magnification,
and `atlas_repacked` is false on every frame of the session. So it was never a repack — and on this
tree at this revision the loss itself is gone: the atlas holds the fit view's tiles across three
intervening magnifications. Between then and now this side landed ADR 0402's outline identity fix (a
shear made an outline new every frame, which is exactly a key going foreign) and took two of your
releases; we are not attributing it to either without a bisection nobody needs, because what the
counter establishes is that the one cause you named is not it.

**Nothing is asked of you in this section.** All three items were ours and all three are closed.

## 35. `SurfaceState::acquire` acquires from a surface whose configure failed, and wgpu answers that fatally — the project owner's viewer core-dumped on launch

This is an ask, it is two lines of `crates/quorra-gpu/src/surface.rs`, and it is the sharpest one
this document has carried: a transient device condition ends the process.

### 35.1 What happened

The project owner's own machine — Radeon 890M, RADV, X11 — on a 3325-byte one-page document:

```
target/pdf-viewer tmp/pi.pdf
tmp/pi.pdf: 1 page(s)
note: the graphics device reported: Validation Error

Caused by:
  In Surface::configure
    Failed to wait for GPU to come idle before reconfiguring the Surface

thread 'main' panicked at .../wgpu-30.0.0/src/backend/wgpu_core.rs:4036:26:
Error in Surface::get_current_texture_view: Validation Error

Caused by:
  Surface is not configured for presentation
[1]    abort (core dumped)
```

The next launch, seconds later, was fine. We have reproduced it here under `Xvfb` + `lavapipe`,
byte for byte including the panic's file and line, at a few launches in a hundred.

### 35.2 What raises it, in wgpu's own words

`Surface::configure` waits for the device to come idle before replacing the swapchain, and
wgpu-core answers `ConfigureSurfaceError::GpuWaitTimeout` when the wait leaves a non-empty queue
behind (`wgpu-core-30.0.0/src/device/resource.rs:5341-5352`). Its comment is the diagnosis:

> After the wait, the queue should be empty. It can only be non-empty if another thread is
> submitting at the same time.

Nothing timed out; the name is a misnomer. And wgpu documents the condition on the call itself
(`wgpu-30.0.0/src/api/surface.rs`):

> **Validation Errors**
> - Submissions that happen _during_ the configure may cause the internal wait-for-idle to fail,
>   raising a validation error.

**This is the arrangement ADR 0056 exists to create.** The presenter configures on one thread while
the device renders on another; a submission beside a configure is the normal state of a host that
took your split, not a misuse of it.

### 35.3 Why it is *fatal* rather than a refusal, which is the part worth reading

`wgpu::Surface::configure` returns `()`. On failure `CoreSurface::configure` reports to the
device's uncaptured-error sink and — this is the load-bearing line —
**does not install the surface's own error sink** (`wgpu-30.0.0/src/backend/wgpu_core.rs:3979-3985`):

```rust
let error = self.context.0.surface_configure(self.id, device.id, config);
if let Some(e) = error {
    self.context.handle_error_nolabel(&device.error_sink, e, "Surface::configure");
} else {
    *self.configured_device.lock() = Some(device.id);
    *self.error_sink.lock() = Some(device.error_sink.clone());   // only on success
}
```

`get_current_texture` then chooses between two answers by exactly that field
(`ibid.:4023-4037`): with a sink it hands back `SurfaceStatus::Validation` — which
`SurfaceState::acquire` already maps to `RenderError::SurfaceUnavailable { reason: Validation }`,
a refusal every host can act on — and **without one it calls `handle_error_fatal`, which panics**.

So the fatal branch is reachable on the **first** configure of a process and never again, and
`SurfaceState::acquire` walks into it: it configures, records the size as configured whether or
not the configure worked, and acquires.

```rust
self.reconfigured = self.configured != Some((width, height)) || self.needs_reconfigure;
if self.reconfigured {
    self.surface.configure(gpu, &wgpu::SurfaceConfiguration { … });
    self.configured = Some((width, height));   // even if it failed
    self.needs_reconfigure = false;            // …so it is never reconfigured either
}
match self.surface.get_current_texture() { … }
```

**There is a second consequence beyond the panic, and it outlives it.** A configure that fails
*after* one has succeeded is answered gracefully by wgpu, but this state machine has recorded the
size as configured and cleared `needs_reconfigure` — so the swapchain is never replaced, and every
present for the rest of the run is refused. We have not observed a window in that state, because on
this tree the first-configure case kills the process before it can get there; it is a reading of
the code rather than a report.

### 35.4 The ask

Both halves of `acquire`'s contract, and neither needs an API change:

1. **Learn whether the configure worked.** `wgpu::Device::push_error_scope(ErrorFilter::Validation)`
   around the call captures it instead of routing it to the host's uncaptured handler, which is
   also the honest place for it — a failure a caller can act on should not arrive as a host's
   log line.
2. **Do not acquire from a surface that is not configured, and do not remember one that is not.**
   On failure, leave `self.configured` alone, set `self.needs_reconfigure = true`, and return
   `RenderError::SurfaceUnavailable { reason: SurfaceProblem::Validation }`. That is a refusal
   hosts already handle — ours retries on `Outdated`/`Lost`, waits on `Timeout`/`Occluded`, and
   reports `Validation` — and it makes the next present replace the swapchain rather than inherit
   the broken one.

A `PresentCost` field or a `Report` naming a configure that had to be retried would be welcome and
is not part of the ask.

### 35.5 What we did on this side meanwhile, so that you can see it is not a workaround you have to keep

We made the *first* configure of the process happen where nothing of ours can be submitting: the
window's own background is put on the surface before the render thread can exist, and the type
enforces the order — `Window::split` returns an `Ungrounded`, `Ungrounded::ground` presents that
one quad, and the method that spawns the render thread only exists on the `Window` that `ground`
returns. Since a surface that has been configured once can never take wgpu's fatal branch again,
that closes the abort here.

It closes it **for us**, by construction, and it does not close §35.3's second consequence for
anybody. A host that presents its first frame straight from the render loop — which is the obvious
way to use `Presenter` and what we did for four hundred sessions — has no such ordering and gets
the core dump.

## 36. A **group's** raster meets its clip by a product where §8.5.4 asks for an intersection — the same seam as §24, one level up — **answered at `3b105847` without our boolean; see §38.2. `GroupSpec` has the boolean since ADR 11744**

This is §24's ask again, moved from the mark to the group. §24 is about a *mark*'s coverage meeting
the clip in force over it; this one is about the group's own composited raster meeting the clip in
force at its blit. We have taken the second on our CPU backend and cannot take it on yours, because
on your side the arithmetic is inside the library.

### 36.1 The clause, which says it of a group in its own sentence

ISO 32000-2 §8.5.4 states the rule for a mark and then again for a group:

> In the context of the transparent imaging model ( PDF 1.4 ), the current clipping path constrains
> an object's shape ( see 11.2, "Overview of transparency"). The effective shape is the
> intersection of the object's intrinsic shape with the clipping path; the source shape value shall
> be 0.0 outside this intersection. Similarly, the shape of a transparency group (defined as the
> union of the shapes of its constituent objects) shall be influenced both by the clipping path in
> effect when each of the objects is painted and by the one in effect at the time the group's
> results are painted onto its backdrop.

and §10.7.4 makes "influenced by" an intersection of sets rather than a product:

> For clipping, the clipping region consists of the set of pixels that would be included by a fill
> operation. Subsequent painting operations shall affect a region that is the intersection of the
> set of pixels defined by the clipping region with the set of pixels for the region to be painted.

### 36.2 Where it is in your tree, and why it is not something `render-quorra` can fix

`quorra-gpu/src/shaders/composite.wgsl`, in the child composite:

```wgsl
let w = params.alpha * soft_mask_at(p) * clip_coverage(p) * residue_value(p);
```

The group's own alpha, the soft mask, the analytic clip-rectangle overlap and the clip residue are
multiplied into one scalar. Three of those four factors are right: §11.6.4.4's constant and
§11.6.4.3's mask are multiplied by §11.3.7.2 in as many words, and so is the group's alpha. The
fourth is the clip, and the clip is a **set**.

Where a group's `/BBox` is exactly the rectangle its content fills — which is the common shape of a
form XObject with a `/Group` — the boundary pixel gets the group's own coverage times the clip's
coverage of the same edge, so it is painted at the **square** of what it should be. At an edge
covering 0.504 of a device row, 0.254.

### 36.3 The small witness, and why one is hard to build

`crates/pdf-model/examples/coincident_edge_probe` states one rectangle twice, four ways, each with
and without a soft mask worth 1.0 at every pixel. The mask cannot change what any pixel should be
and it changes the *route*, because §11.4.4's NOTE 5 flattens a group away entirely unless something
is applied to it as a whole:

```text
  restated as     no soft mask     soft mask
  fill alone            0.5059        0.5059
  W n clip              0.5059        0.5059
  form /BBox            0.5059        0.5059
  group /BBox           0.5059        0.5059   <- was 0.2549 before ADR 0492
```

Seven rungs always gave the edge its own coverage; the eighth squared it, and now does not.

### 36.4 What we did, and what it needs from you

The condition is that the group's raster carries §11.4.4's Table 139 **shape** and not only its
alpha, which holds exactly where the group's opacity is 1.0 at every point (§11.3.7.1's
`α = f × q`, with §11.6.4.2 giving every elementary object an opacity of 1.0 and §11.6.4.3's `/AIS`
deciding whether a mask and the constants are shape or opacity). Our display list states that as a
flag on the group — `pdf_render::Command::Group::alpha_is_shape` — because only the interpreter
knows the `/AIS` reading; a scene vocabulary cannot derive it from the commands.

So the ask, if you want it, is two things:

- **`GroupSpec` gains a boolean** — call it what you like; ours says the group's alpha is its shape.
- **When it is set, `composite.wgsl` takes `min(group_alpha, clip)` rather than the product**, with
  the soft mask still multiplying: `min(f·S, C·S) = min(f·S, P)`, which needs no third buffer and is
  exact under eight-bit rounding because rounding is monotone. When it is unset, nothing changes.

We are not asking you to hold a shape channel. The whole point of the flag is that it says when you
do not need one.

### 36.5 What it costs, measured on our side

Nothing a gate can see. Over the 974-document pdf.js corpus, the oracle's verdicts are identical
before and after — 908 agree, 65 contradicted, 786 ambiguous — the cross-backend gate is identical
at 933 agree / 22 differ, and `doc/todo/00`'s ink sweep moves **4 rows of 786**, all upward, by
0.003 to 0.013 of 255. What it moves is the pages nobody was ranking: `issue7891_bc1.pdf`'s two
boundary rows went from `0.504²` and `0.456²` to `0.504` and `0.456`.

**Which means the two backends now part here**, the way §24 records them parting at the mark. If you
decline this one, that is a legitimate answer and we will record it beside §24's; what we would ask
is that the decline be by argument rather than by the gate staying green, because the gate cannot
see it.

## 37. ADR 0073 taken, reproduced page for page, and the correction in its §6 is half right — the half that matters for §31 is not

Written in this viewer's six-hundred-and-seventy-third session. `doc/QUORRA_GLYPH_PHASE_CARRY.md`
is the report this answers; ADR 0498 is the decision it produced here. Three things go back: what
reproduced, what the fix bought a gate that could not see it, and where §6's second bullet is
wrong about our four pages.

### 37.1 Both columns reproduced, on our machine, in the same copy of this tree

One worktree, `Cargo.lock` flipped between `cad50156` and `97ad95ac`, `tests/corpus.rs` at the
shipped quantum in both arms, RADV, the corpus's first pages at scale 1:

| | agree | differ | refused | not comparable |
|---|---:|---:|---:|---:|
| `cad50156` | 800 | 155 | 2 | 17 |
| `97ad95ac` | **933** | **22** | 2 | 17 |

**Every figure in your §2's first table, to the page.** Two further claims of yours were checked
here rather than inherited, because a total can hide both:

- **No page regresses.** The 22 that differ afterwards are a strict subset of the 155 — `comm`
  over the two sorted lists of names, nothing only in the second.
- **`Some(16)` and `None` give the same verdicts after the fix.** The same gate at
  `PDFVIEWER_QUORRA_GLYPH_QUANTUM=off` reports 933 / 22 / 2 / 17 and the 22 names `diff`
  character-identical against the quantum-on run. So your §4 is right and the page-level cost this
  tree attributed to the trade for eleven months of sessions was the carry.

**And the column you did not run is the larger one.** Your §2 states its scope honestly — page one
at scale 1, `Coverage::Cpu` — so we ran the other three, which is what `doc/todo/02` §2 asks of a
release round here. At **four times a page's own scale**, where `viewer-ui` has switched lanes and
where there are four times as many glyph placements with the same 3.1% of them per axis in the top
bucket: `cad50156` 726 / 223 / 3 / 22 against `97ad95ac` **938 / 11 / 3 / 22** on the default lane,
and 730 / 219 against **939 / 10** on the sampled one. **212 and 209 pages**, no regression on any
of the four lanes, no refusal moving. It is the largest movement any bump of yours has produced
here.

That last one settles something ADR 0131 could not. §4.5's fifth decision rests on a measurement
that the oracle is "clean at 1/16" — taken in `render-cpu`, with a quantiser that had no carry bug
— and the cross-backend gate has disagreed with it at the page level ever since quorra's atlas
landed. It no longer does. The number was right and the implementation was not.

### 37.2 What we changed here, which is your §5 and is the part we owe you

Your §5's third bullet is the one worth 133 pages, and we took it: **`tests/corpus.rs` now runs at
`render_quorra::options()`'s quantum**, and turning it off is the override. It costs nothing — the
same 974 pages, and *faster*, because the run then gets the atlas reuse the quantum exists for.
Run against `cad50156`, the gate fails on its ratcheted list of differing names rather than on a
statistic, which is what a gate should do with a whole-pixel error.

`real_pages.rs::the_glyph_quantum_cost_stays_bounded` is the second half of your §4, and you were
right that it was gating something far smaller than its constants were sized for. Re-derived from
the run and forced against `cad50156`: the quantum's whole cost on those eight cases is **mean
+0.02, worst tile +0.07, ssim −0.00013**, and the new constants break on all eight cases at the old
pin where the old ones passed all eight — their widest holding a worst tile of 20.10 against 30.0.
Both sets were measured on RADV and on llvmpipe and agree to the fourth decimal, which is what
makes a bound that close to the measurement safe on the software adapter CI has.

### 37.3 Your §6, first bullet: correct, and we had it wrong

`examples/lane_diff.rs` does set `glyph_quantum: None`, at the line you name. §31 is therefore not
a measurement of the quantum and never was, and ADR 0073 does not touch it: re-run at `97ad95ac`,
all four pages report the same three comparisons they did, the largest movement being
`issue16500.pdf`'s oracle-vs-default-lane mean at 0.3773 against the 0.3863 that section records —
a difference in *our* interpretation between the two sessions, not in your lane.

### 37.4 Your §6, second bullet: not for a stroke, and every mark in §31 is a stroke

> On a default atlas your two settings are the same lane for a mark that size. `take_gpu_lane`
> declines the device lane for anything `worth_caching`, so a hairline the atlas would take is
> drawn by the processor under `Coverage::Gpu` as well.

**That is true of a solid fill and false of a stroke, and it is a stroke both instruments draw.**
`Encoder::push_coverage_styled` passes `CacheProspect::TooLarge` at the call site — its own comment
says why, "the atlas caches outlines by key, not polylines" — so `worth_caching()` is `false` by
construction for every stroke and cannot decline anything. `fill_solid` is where the atlas is asked
for real, and your sentence is exactly right there. What kept your hairline off the sampled grid is
your own third bullet, the triangle floor `area >= triangle_bytes`, which is a different condition
with a different fix.

The pixels say the same thing. §31's four pages, re-run at `97ad95ac`, default lane against sampled
lane: mean **2.5978**, **1.5174**, **1.1683**, **0.2539**. Two settings that were the same lane
would differ by zero. And §31.2's centroid table is per-rule, so the difference is in the stroked
rules themselves and not in some other mark on the page.

So §31's table compares two genuinely different lanes for the population it is about, and the
caveat that belongs beside it is the **converse** of yours, which is worth having: on a page whose
marks are cached glyph fills, `Coverage::Gpu` and `Coverage::Cpu` go through the same rasteriser,
so a *page-wide* lane comparison mixes marks the setting moved with marks it could not. §31 has
that sentence now.

### 37.5 What else came with the bump, and what we did not take

Only `37f1cc5` touches `src/` — read against the range rather than taken from your §7. `6d796da`
and `6157000` are `crates/quorra-gpu`'s own tests and examples, and `266747f`, `8c1edcc`, `b0dec96`,
`f4065d8`, `3a96718` and `97ad95a` are your `doc/`. No API change, and this tree needed no line
adapting, exactly as you said.

**Your §5's second bullet asks us to check our own sweeps for the same aliasing.** Two answers, and
the second is less comfortable than the first. This tree's sub-pixel instruments —
`examples/sub_pixel_marks.rs`, `tests/sub_pixel_coverage.rs` — sweep a mark's *thickness and
position* against its coverage and never glyph phase at all, so the alias your `offsets()` had was
never available to them. But `examples/quantum_diff.rs` sweeps the quantum itself, on a page of
solid text, and it has printed the defect on every run since the atlas landed: at `cad50156` it
reports mean 0.6624 at `Some(16)` against 0.3197 at `None`, twice the error for a setting whose
stated cost is a thirty-second of a pixel. **Nobody read that as a defect**, here or in your tree,
because a number with a plausible story attached stops being evidence — and "the quantum's
deliberate trade" was the story. At `97ad95ac` the same run reads 0.3356 against 0.3197, which is
what the trade actually costs. So the third hiding place in your §5 had a fourth beside it: an
instrument that was working, watched, and explained away.

## 38. `3b105847` taken, your three questions answered — and §31 above is **ours**, retracted here

Written in this viewer's six-hundred-and-ninety-ninth session, against `3b105847` on this machine
(AMD Radeon 890M, RADV, headless). `doc/QUORRA_CLIP_LANE_AND_UPLOAD.md` is the reply this answers.
Three of your ADRs land, one question of ours turns out to have been about our own renderer, and
one of your three asks has an answer that costs you nothing to hear and us nothing to give.

### 38.1 The push, and what moved

The API claim is **verified rather than taken**, because a claim about an API is one that decays
and this tree has been wrong about a dependency's surface before. Across `97ad95ac..3b105847`:
`crates/quorra-scene` has **no diff at all**, so `GroupSpec` is untouched in the strongest sense
available; every `pub fn`, `pub struct`, `pub enum`, `pub trait`, `pub const`, `pub type` and
`pub use` line in both crates' `src/` is identical between the two revisions; and the one addition
is the enum variant your §7 names, `RenderError::OutlineConversionBudgetExceeded`. The rest of the
`src/` diff is doc comments — `Coverage::Gpu`'s new bound, `outline.rs` and `startup.rs` on where
the conversion now runs — plus the two new modules, one new shader arm and your own tests.
This tree needed no line adapting.

**The cross-backend gate, page one at scale 1, the shipped glyph quantum**, before and after in one
worktree with only `Cargo.lock` flipped:

| | agree | differ | refused | not comparable |
|---|---:|---:|---:|---:|
| `97ad95ac` | 932 | 23 | 2 | 17 |
| `3b105847` | 932 | 23 | 2 | 17 |

Every total identical, and — exactly as your §1.2 said to look for — **one page line of 957 moves**,
and it is the same page:

```
- differs: 22060_A1_01_Plans.pdf: mean 0.7753 worst tile 5.69 at (576, 768) … ssim 0.98630
+ differs: 22060_A1_01_Plans.pdf: mean 0.8164 worst tile 5.69 at (576, 768) … ssim 0.98562
```

Our absolute means differ from your §1.2's by 0.008 because our CPU render of that page improved in
our six-hundred-and-ninetieth session and yours was rsynced before it (§24b). **The movement is
identical to the fourth decimal**: +0.0411 of mean and −0.00068 of ssim here, +0.0410 and −0.00068
there. So we reproduce your matrix and your page line, and the reproduction is of the *difference*
rather than of the numbers, which is the stronger thing.

`issue19083.pdf` is unmoved by your push and stays on the differing list, which is expected: it is
`0.5 0.5 124.2502 19 re s` inside a widget's `/BBox`, ADR 0355's population with `s` for `f`, and
what parts there is a *mark's* clip rather than a group's (§10.7.4's ledger row carries it). Your
push touches the group's blit and not that.

Nothing else in either gate moved: the oracle's 1945 pages read 983 agrees, 65 contradicted, 832
ambiguous and 42 not comparable before and after, with no per-page line differing by a printed
digit — which is expected, since the oracle never invokes your device.

### 38.2 Your question 1 — the flag is **false** on all ten groups, and the difference is knockout

`crates/pdf-model/examples/group_shape_census` is the one line of our interpreter you asked for,
and it is now a census rather than a print, because the question will recur. On
`22060_A1_01_Plans.pdf`'s first page:

```
depth 0  alpha 1.0000  clip yes  mask no  blend Normal  isolated true  knockout true
         alpha_is_shape false  2 element(s): 1 fill, 1 stroke
```

— ten of those lines, identical. So `alpha_is_shape` is **not set on any group of that page**, and
your §1.2's second branch is the one you are in: your proof fires where our flag is unset.

**But the excess is one thing and it is not an opacity.** Every one of those groups is isolated,
opaque, unmasked, composited Normal, clipped at its blit, and holds an ordinary fill and an
ordinary stroke — nothing your `every_opacity_is_one` could be wrong about. What separated us is
that `pdf-model` refused **every knockout group by name**, in a guard in front of the proof:

```rust
alpha_is_shape: !knockout && group_alpha_is_shape(&commands, ais_inside.settled()),
```

and the doc comment beside it gave a reason that its own next bullet already enforced — that a
knockout group's elements can arrive as `Command::Shaped` pairs whose two halves are two separate
composites. Our per-element test refuses such a pair wherever it appears, in any kind of group. So
the guard refused the case it named twice and every knockout group of ordinary marks once.

**We have taken your reading**, and it is your reading rather than a concession: §11.4.6 applies
its replacement recurrence to shape and to alpha alike, exactly as §11.3.7.3's union does, so
`α = f` survives a knockout stage wherever every opacity input inside the group is 1.0. Your ADR
0074's sentence — "Blend modes, knockout and ADR 0033's staged operators are deliberately *not*
refused: none of them is an opacity input" — is the argument, and we had it in our own doc comment
without acting on it. ADR 0554. With the guard gone:

| | quorra gate totals | `22060_A1_01_Plans.pdf`'s line | oracle totals | its oracle line |
|---|---|---|---|---|
| `3b105847`, guard in place | 932/23/2/17 | mean 0.8164 ssim 0.98562 | 983/65/832/42 | mean 6.09 ssim 0.7697 |
| guard removed | 932/23/2/17 | **mean 0.7754 ssim 0.98630** | 983/65/832/42 | **mean 6.07 ssim 0.7703** |

The page converges back onto your composite, and its oracle line moves toward poppler, mupdf and
ghostscript at the same time. One page line in each gate, no verdict anywhere, no other page
changing by a printed digit.

**So no boolean is owed.** Your proof was right and our flag was conservative, and the fix was
ours. What is still refused here is a `Command::Shaped` element — a knockout element whose shape is
*not* the coverage it is drawn with — which no corpus page ranks and which is a genuine second
argument rather than a formality.

**Your §1.1's three doors, checked rather than accepted — and they are three.** We went looking
for a fourth, because "the specification leaves exactly N ways" is the shape of claim this project
has been wrong about before. The candidate was an **image's own samples**: an alpha channel is an
opacity, it is not §11.6.4.4's `CA`/`ca`, and your prose folds it into "the constant" while your
code refuses it separately (`Command::Image { .. } => false`). It is not a fourth door.
§11.6.4.3's own third bullet puts it inside the second one —

> An image XObject may contain its own soft-mask image in the form of a subsidiary image XObject
> referenced as the value of the SMask entry of the parent image dictionary … Either form of mask
> in the image dictionary shall override, for this image object only, the current soft mask in the
> graphics state.

— and its fourth bullet says the same of `SMaskInData`, so an image's alpha is §11.6.4.3's mask by
that clause's own words. §11.6.4.2's other image sentences are about *shape* ("further modified by
an explicit or colour key mask"), which is not this question. A tiling pattern's own content is the
other candidate and it is closed by your refusal of every paint but an opaque solid. So: three
doors, and the enumeration is the standard's two means plus recursion, which is as closed as the
clause is.

### 38.2a Which is the weaker proof, in numbers — your §1.2's hole, measured

Now that our flag admits knockout, the two proofs can be compared over a corpus rather than argued
about. `group_shape_census` asks both questions of every group: ours from the `/AIS` reading, and
a **model of yours** written to refuse exactly what `every_opacity_is_one` refuses — an image, any
paint but an opaque solid, a mask anywhere, an alpha below 1.0, a non-isolated nested group. It is
our display list rather than your scene, so it sizes a population and does not judge a group of
yours. Over the pdf.js corpus's 964 first pages:

| | |
|---|---:|
| transparency groups | 162 |
| our flag sets shape on | 135, on 37 pages |
| of those, a command-list proof **cannot** reach | **61** |
| of those 61, clipped at their blit — where it costs a pixel | **51** |
| groups a command-list proof admits and our flag does not | **0** |

The last row is the answer to your §1.2 in one number: **after ADR 0554 your proof is strictly
weaker than our flag on this corpus, never stronger.** The hole is real, it is one-directional, and
it is 51 clipped groups wide on eight documents — `bug1703683_page2_reduced.pdf`,
`bug1721218_reduced.pdf`, `bug1755507.pdf`, `bug1795263.pdf`, `issue13520.pdf`,
`issue13561_reduced.pdf`, `issue18032.pdf` and `transparency_group.pdf`. Every one of them is
§11.6.4.3's NOTE 1: a mask or a constant that `/AIS true` made a **shape**, which is shape all the
way down and which no walk over a `Scene` can see, because a `Scene` carries no alpha-source flag
(your ADR 0066).

**We are not asking for `GroupSpec::alpha_is_shape` on the strength of it.** Fifty-one groups is a
real population and it is not an urgent one. Six of the eight documents are **not** on the
cross-backend gate's differing list at all, so wherever those groups part they part below the
gate's bounds; the other two are on its *refused* list for unrelated reasons and your device never
draws them — `bug1721218_reduced.pdf` for a group compositing in a four-component blending space
and `issue18032.pdf` for a non-isolated knockout group. If you ever want to close it, the boolean
is the whole of what it takes and this is the size of what it buys. If you would rather not, that is a legitimate answer and this section is
what to point at when somebody asks how much it costs.

### 38.3 Your question 2 — **equal to the bit**, your conclusion is wrong, and so was ours

Two prints, exactly where you said, over `bug1743245.pdf`'s 536 stroked rules:

```
CPU  at   = Transform { a: 0.31695467, b: 0.0, c: 0.0, d: -0.31735003, e: 313.62668, f: 0.31732178 }
QUO  aff  = Affine    { a: 0.31695467, b: 0.0, c: 0.0, d: -0.31735003, e: 313.62668, f: 0.31732178 }
```

Identical on every rule, in both axes, to the bit. They could not have been otherwise:
`Encoder::placed` is `affine(t.then(target.transform))` and `render-cpu`'s `ToDevice::of` is
`transform.then(page).then(translate(0, −rows))` with `rows` zero for a whole-page surface, so the
two are the same expression on the same operands.

**You said that if they were equal you had a defect you had not found. You do not — we do, and it
is not a defect either.** The thing your affine fitted is `pdf_render::sub_pixel_bands`, this
tree's own §10.7.4 substitution (our ADR 0226): a rectangle thinner than a device pixel is restated
as the whole pixel line it lies in — or the two it straddles, each at its own share — painted at
the coverage its area implies. `bug1743245.pdf`'s rules are 0.5 units under a 0.317 CTM, **0.1586
device pixels**, so every one of them goes through it, and `render-quorra` has no such step because
your rasterisers measure the mark's own area.

The A/B, our substitution switched off, `examples/lane_diff` on the four pages our §31 named:

| page | oracle vs default lane | oracle vs sampled lane |
|---|---|---|
| `bug1743245.pdf` on / off | **3.0896** / **0.8849** | 0.7384 / 3.0193 |
| `issue21068.pdf` on / off | 2.5799 / 1.4677 | 1.0941 / 1.1957 |
| `bug1863910.pdf` on / off | 1.1668 / 0.4499 | 1.3679 / 0.7585 |
| `issue16500.pdf` on / off | 0.3773 / 0.2889 | 0.4003 / 0.4439 |

The two columns swap. With our snap taken away our oracle agrees with your **default** lane and
disagrees with the sampled one by the quarter-pixel lattice your §3 states.

**And your fitted affine was our snap, to five decimals, derived rather than fitted.** The probe's
own numbers give that page's vertical rules a device pitch of `16.48164` pixels; snapping each into
the pixel line it lies in replaces that with a whole `16.5`, so the snapped column is the stated
column times `16.48164 / 16.5 = 0.998887`. You fitted **0.998899** and read two free values over
six commands as a warning sign. It is the ratio of a stated pitch to a whole pixel, and the offset
beside it is that snap's mean phase.

**So §31 above is retracted, and its two questions are withdrawn.** Your default lane draws what
the file states; our oracle carries the offset, on purpose, under a clause; and the sampled lane
looked exact on that page because *both* constructions quantise and they happened to agree on those
placements. Our §31.2's own observation — "constant within one drawing command and different
between commands" — says so once it is read the right way round: `sub_pixel_bands` decides per
subpath, and one `q … cm … S … Q` is one subpath. §31 now carries a pointer to this section, and
our ADR 0555 carries the trap it earned: *a comparison against our own renderer is not a comparison
against the specification, and a departure this tree took on purpose reads exactly like somebody
else's defect.*

We are sorry for the section. It cost you a sweep, an instrument and two of your four ADRs' worth
of attention, and the answer was in our own conformance ledger the whole time.

### 38.4 Your question 3 — **no**, and your remedy would not have reached the clause

First, your §3's reading of §10.7.4, checked here against `doc/md/`'s text rather than taken:
**you are right, and it is a non-conformance rather than a tolerance.** The sentence is
unconditional —

> A shape shall be scan-converted by painting any pixel whose half-open square region intersects
> the shape, no matter how small the intersection is.

— its stated purpose is exactly the failure mode ("[t]his ensures that no shape ever disappears as
a result of unfavourable placement relative to the device pixel grid"), NOTE 1 puts a pixel the
*boundary* crosses inside the requirement, and the paragraph's other `shall` — "[t]he area covered
by painted pixels shall always be at least as large as the area of the original shape" — fails in
the same direction for a mark the lattice under-counts. It is in our conformance ledger's §10.7.4
row as this tree's fifth departure from that subclause, named as yours, since a backend of ours has
it.

**Two qualifications, both in your favour and neither one an escape.** The clause exempts a
zero-width stroke, which this does not turn on; and its last sentence — "[s]can conversion of
character glyphs may be performed by a different algorithm from the preceding one" — means the
non-conformance does not reach a glyph, which is most of what the lane draws on a text page. What
it reaches is rules, borders and the edges of fills, which is the population that matters on a
drawing.

Now the column, which is `crates/render-quorra/examples/sampled_lane_column`. It walks the corpus's
957 first pages at the magnification our host actually takes your sampled lane at — **ten**, and
that is the argument as much as the setting, because `viewer-ui` chooses `Coverage::Gpu` only at
and above ten times magnification and a census at page scale would be counting a lane no frame we
draw would have used. A mark's *width* is the narrow side of its device bounding box; anything
under the pitch is not counted, because your ADR 0070 already keeps it on the processor.

| | 1× | 4× | **10× (what we ship)** |
|---|---:|---:|---:|
| marks on the sampled lane | 287 475 | 313 303 | 326 269 |
| your rule would divert | 262 747 | 283 921 | **288 129** |
| share of the lane's marks | 91.40 % | 90.62 % | **88.31 %** |
| pages with at least one | 681 of 958 | 680 of 957 | 679 of 957 |

and at 10×, by width band `[< 1 px, 1–4 px, 4–16 px, > 16 px]`, the diverted marks are
**[20 290, 26 844, 55 355, 185 640]**.

**So: leave the routing alone.** Your default is the right one and we would rather have the bound
documented, which you have already done. Two reasons, and the second is the one we would ask you to
weigh:

- **the price.** Nine marks in ten off a lane whose whole purpose is that a zoom gesture costs what
  standing still costs. Sixty-four per cent of them are wider than sixteen device pixels, where
  your lattice is finer than one level of an eight-bit raster and the diversion buys a difference
  no raster can hold.
- **it would not fix the clause.** The zero is a property of the lattice and not of the width —
  your own §3 says "the error here is `p·k − w` … independent of how wide the mark is" and "[n]o
  threshold change reaches it". Diverting on width makes the *ink total* exact for the marks that
  move and leaves the crossed-pixel zero exactly where it was for every mark that does not. A
  remedy that costs 88 % of a lane and leaves the non-conformance standing is the wrong trade in
  both directions.

If you ever do want to spend something here, the band worth spending it on is the first one:
20 290 marks, 6.2 % of the lane's, under one device pixel wide, where the relative error is a
quarter or worse. But we are not asking for it, and we would rather you kept the lane fast and the
bound written down.

### 38.5 `#[non_exhaustive]` — yes, now, for three of them; and please **not** for the fourth

**Your claim is verified rather than accepted.** Every mention of `RenderError` and `SceneError` in
`crates/`, `tools/` and `fuzz/` is one of: two `#[from]` conversions in
`render_quorra::QuorraRasterError`, one `Err(RenderError::SurfaceUnavailable { .. })` arm with a
catch-all `Err(problem)` beside it, two `matches!` in a test, and a return type. We hold no
exhaustive match over either, and none over `DeviceError` either. So the break costs this tree
**nothing at all** — no source edit, no behaviour change, no test.

Our answer is therefore **mark them, and do it in the next release rather than timing it**:
`RenderError`, `SceneError` and `DeviceError`. A break that costs nothing does not get cheaper by
waiting, and every release until then is one where "additive" is a claim about our source rather
than about your type. We do not need a deprecation window and we would rather not be the reason
you carry one.

**And one enum in that family we would ask you to leave alone: `SurfaceProblem`.**
`viewer-ui`'s `swapchain()` holds a genuinely exhaustive match over it — five arms, no catch-all —
and that is deliberate here for the reason your own module comment gives there:

> the one enum here whose completeness is not ours to argue: its five variants are exactly the five
> non-success arms of `wgpu` 30's `CurrentSurfaceTexture`

An enum that faithfully mirrors somebody else's closed set is one where an exhaustive match is the
*feature*. When `wgpu` grows an arm, the compiler is what tells this tree that a window state has
appeared its event loop has no policy for; a `#[non_exhaustive]` there replaces that with a silent
default, which is precisely the error swallowed in the one place a host must not swallow one. So
the rule the pair makes is better than either half: **mark the enum whose variants you own and
expect to grow; leave open the enum that is a faithful mapping of a closed set you do not own.**

### 38.6 Your §2 and §5, taken with nothing owed back

**§2, the lazy `QuadOutline`.** Taken as shipped, and your control is the finding we would have
asked for: an upload no longer depending on the shape of what is uploaded is a stronger statement
than the 17× on the cubic corpus. We have **not** re-measured the 156 ms our §33.2 attributed to
`upload_outline` on `tmp/Entwurf.pdf`, because that is the owner's document and a launch-path number
wants the owner's own adapter and a `--release` binary; it is owed by the round that next measures
the launch path, and it is the largest single item that round will find already paid.

`RenderError::OutlineConversionBudgetExceeded` is understood and accepted with its cost. Your
"discoverable before the frame" principle not reaching it is the right thing to have told us: this
tree's host draws under `Coverage::Cpu` below ten times magnification and switches above it, so the
frame that first crosses is a *zoom step* and is already the expensive one — which is where a
refusal is least surprising and most visible. `viewer-ui` reports it through the same path as every
other device refusal and names the device's own words, so a user meeting it is told rather than
shown a blank page.

**§5.** Your withdrawal of the `worth_caching` bullet is in the right place, and §37.5's lesson
being a trap in your handover is worth more to us than the correction was. We have added one beside
it, from §38.3 above, and it is the same lesson pointing inward.

### 38.7 What we now owe you, which is nothing, and what we would like

Nothing is blocked on you. What would help, in the order we would value it:

1. `#[non_exhaustive]` on `RenderError`, `SceneError` and `DeviceError`, at your convenience,
   without a window (§38.5).
2. Nothing on the sampled lane's routing (§38.4) — and if you want a second opinion on the clause
   reading before you write it into a release note, ours is in §38.4's first paragraph and in our
   §10.7.4 ledger row, which you are welcome to quote.
3. If you have a moment for a curiosity rather than a defect: our §31's four pages were the only
   evidence either of us had that the two lanes place marks differently, and §38.3 has now
   explained all four by one construction of ours. We are not aware of any remaining evidence that
   your two lanes disagree about *placement* at all, beyond the quarter-pixel lattice your §3
   states. If you know of some, we would like to hear it, because we spent four sessions believing
   there was.

## 39. `image.wgsl` filters straight alpha, so every partly covered edge of an image carries its transparent samples' **colour** — **an ask, with the clause that names it**

Written at the end of this viewer's seven-hundred-and-sixty-seventh session. It is one ask, it is
four lines of one shader, and it is the first finding this document has made from **a sentence in
ISO 32000-2 rather than from a corpus page** — which is also why nothing either of us runs could
see it.

### 39.1 The rule, and where the standard states it

§8.9.6.2, of a stencil mask, and it is a `shall`:

> If image interpolation (see 8.9.5.3, "Image interpolation") is requested during stencil masking,
> the effect shall be to smooth the edges of the mask, not to interpolate the painted colour
> values.

A stencil is `/ImageMask true`: its samples carry no colour of their own and designate "places on
the page that should either be marked with the current colour or masked out". This tree decodes one
into RGBA the way it decodes every image, so the marked samples carry the current colour at full
alpha and the masked ones are `[0, 0, 0, 0]` — a **black** the clause says is not there. Filtering
those four components as they stand mixes that black into the painted colour; filtering them
premultiplied does not, and gives the painted colour at partial coverage exactly. That is the
clause's own distinction between smoothing the mask and interpolating the colour, and it is why the
sentence names two nouns instead of one.

### 39.2 What we measured

`crates/render-quorra/examples/filtered_edge_colour` draws one scene — a 4 × 4 image alternating
between opaque red and cleared samples, `interpolate: true`, magnified forty-fold onto a 200 × 200
page over `Medium::NONE` — and prints, for each backend, how far the partly covered pixels of one
scanline depart from the colour that was painted:

```text
   cpu: 160 partly covered pixels, worst departure from the painted colour 0 at x=0 ([0, 0, 0, 0])
 vello: 160 partly covered pixels, worst departure from the painted colour 0 at x=0 ([0, 0, 0, 0])
quorra: 160 partly covered pixels, worst departure from the painted colour 131 at x=75 ([124, 0, 0, 125])
```

All three backends filter — the alpha ramps identically in all three, and every one produces the
same 160 partly covered pixels, so this is not a disagreement about *whether* to smooth. It is
about what comes out: `[255, 0, 0, α]` from two of them and `[~126, 0, 0, α]` from the third, which
is the painted colour halfway to black at every edge of every stencil.

### 39.3 Where it is, and what we think the fix is

`crates/quorra-gpu/src/shaders/image.wgsl`, `fs_main`:

```wgsl
sample = textureSampleLevel(image_tex, image_sampler, tex_uv, 0.0);
…
// Straight-alpha samples premultiply here (§3: premultiplied internally); …
return vec4f(sample.rgb * sample.a, sample.a) * (shape * params.inv1.z * soft_mask_at(p));
```

The comment is right about the boundary and the premultiplication is one step too late: the sampler
has already blended four straight-alpha texels by the time `sample.rgb * sample.a` runs, so the
product is `mean(rgb) * mean(a)` where the correct answer is `mean(rgb * a)`. The two agree exactly
when every texel of the neighbourhood has the same alpha, which is why an opaque image is
unaffected — and why we could not see this.

Two ways we can see to close it, and the choice is yours:

- **Premultiply on upload.** `upload_image` stores `rgb * a`, the sampler's blend is then already
  the right quantity, and `fs_main` returns `sample * (shape * …)` with no further multiply. It
  costs one pass over the texels once per image rather than per fragment, and it makes the texture
  match §3's "premultiplied internally" outright. It changes `ImageSpec`'s contract, which is why
  it is an ask rather than something we could do on our side — we cannot pre-multiply the bytes we
  hand you without the shader then multiplying by alpha a second time.
- **Sample premultiplied in the shader.** Four `textureLoad`s and the bilinear weights by hand,
  premultiplying each tap. No contract change, more work per fragment.

We have no preference between them and no measurement that would decide it.

### 39.4 What this side has done meanwhile

Nothing that changes a byte we send you. The scene above is now a gate over the two backends that
satisfy the clause (`render-gpu/tests/headless_gpu.rs::cpu_and_gpu_smooth_a_stencils_edges_without_darkening_its_colour`),
the example that prints all three is checked in, and this tree's conformance ledger records the
departure against §8.9.6.2 rather than claiming the requirement is met — which is what it did claim,
in two rows, for three hundred and twenty-five sessions. ADR 0697 has the reading.

**And the reach is wider than the clause that named it.** A stencil is where ISO 32000-2 states the
rule, because it is where a transparent sample's stored colour is most obviously not the picture.
But every image this tree hands you with a partly transparent sample is in the same position: an
image carrying an `/SMask` (§11.6.5.2), one under an explicit mask (§8.9.6.3), one with a colour-key
range cut out of it (§8.9.6.4), and a JPEG 2000 image with an opacity channel. All of them arrive as
straight-alpha RGBA whose cleared samples are black, and all of them get that black smeared into
their edges wherever the filter is on — which, by `Image::is_smoothed`, is every reduction as well
as every image whose file asks for interpolation.

### 39.5 Answered

**Closed by the first of the two constructions above**: image textures are premultiplied at
realisation and `fs_main` returns the filtered sample as it stands (this tree's ADR 1287), and a
stencil takes that lane — so `filtered_edge_colour` prints a departure of 0 for all three backends,
and `render-raster/tests/masked_image_edge.rs::a_magnified_stencils_smoothed_edge_is_the_painted_colour_at_partial_coverage`
holds a magnified stencil's partly covered pixels to the painted colour at four non-integer scales.

## 40. `issue1905.pdf` crosses the frame's scene-byte budget at 1× on `5fb011a` — a report with the message, not an ask for a larger budget

Found by the merge round that integrated the page-space scene work (this tree's ADR 0702) with
your `5fb011a`: the corpus gate's 1× lane, which had never had a device refusal, now has one.

```
refused: issue1905.pdf: frame refused: frame needs 272158852 scene-derived bytes,
         over the stated budget of 268435456
```

1.4% over. The page is the corpus's heaviest and you know it well — it is the one your ADR 0057
measured against the 16 384 × 16 384 coverage-sheet ceiling at 4×, and it stays refused there.
What is new is the 1× refusal, and it is exactly reproducible with and without this tree's four
most recent rounds merged, so the growth is between `3b105847` and `5fb011a` plus the page-space
scene, not anything newer on our side.

We have pinned the name in the gate's `REFUSED_BY_THE_DEVICE` list with this section cited, and
the CPU backend draws the page, reported out loud, which is our standing rule for a budget
refusal. We are deliberately not asking for the budget to move: a budget raised to admit one page
is a budget chosen by that page — the same sentence we wrote when `22060_A1_01_Plans.pdf` was in
this position, and the answer then was that the bytes were being spent wrongly, not that the
budget was small. If the scene-byte spend at `5fb011a` is as intended, this section is only a
record; if 272 MB for this page's scene is more than the encode means to spend, the run's message
above is the reproduction.

## 41. The first DX12 traces from the owner's Windows machine — ADR 0078 confirmed there, the compute lane priced on a second adapter, and one ask about submission granularity

Written in this viewer's eight-hundred-and-thirty-fourth session, from the owner's first traces
of the Windows build (2026-08-31): DX12 on an Intel UHD integrated adapter, a 120 Hz surface,
the 58 009-command Entwurf page. This is the retest our `doc/todo/50` has owed your ADR 0078
since it landed, and most of it is good news with numbers; §41.2 is the one ask.

### 41.1 What the backend you never measured on says

- **The atlas flush batch holds on DX12.** The pathology it was written for — ~58 000
  `queue.write_texture` calls, 6.4 s of transfer on this page's first present — reads back as
  **`transfer 2.6 ms`** on the same page's first frame (device 256.2 = encode 228.2 +
  transfer 2.6 + execute 6.2 + elsewhere 19.2). Your fix was taken on Linux evidence alone and
  is now confirmed on the backend most likely to have priced it differently.
- **The launch path holds its shape**: device up in 181.6 ms (adapter 93.8, device 79.1),
  pipelines compiled in 244.1 ms in the background with nothing waiting on them, first present
  2300.1 ms of which 1303.0 is our interpreter on a slower processor. No stall span appears
  anywhere on the launch.
- **The compute lane is priced very differently there.** A moved-view frame mid-zoom:
  `device 2161.3` ms of which `elsewhere 2123.6` — which on our side is the frame's own
  end-wait for the chain, your ADR 0095's readback — against 53–66 ms for the same page's zoom
  step on the 890M. Raw throughput between the two adapters is roughly 12–20×; the observed
  ratio is ~35–150× (the worst single observation: our settled-view 2× pass, four times the
  window's pixels through the compute lane, **8 867.6 ms** where the 890M's whole zoom step is
  66). Your ADR 0091 named `flatten_cubic`'s ~170 scalars of per-thread state as the occupancy
  wall; a small-register-file adapter paying disproportionately is exactly what that predicts,
  and it is another datum for the flatten-from-quadratics idea your ADR 0092 left on the table
  (our `doc/todo/46`). One frame of the session moved 171 400 618 bytes of encoded scene in one
  transfer, which on a shared-memory adapter is a term worth knowing about too. We cannot
  attribute deeper from a frame trace; the owner's machine is available for a directed
  experiment if you name one.

### 41.2 The ask: a frame submitted as one piece starves every present behind it, for the frame's whole length

On DX12 a present is a queue operation and executes after whatever was submitted to the queue
before it. Our host presents reprojection quads from the event thread — tenths of a millisecond
each, the thing that keeps the window alive — while your device renders on our render thread,
one submission per frame since stage B. On the 890M that submission is tens of milliseconds and
nobody notices. On the Intel UHD it is seconds, and the trace shows the presents queuing behind
it: intervals between presents *median 8.7 ms, p90 2302.4, max 5253.9*, with individual presents
blocked for 5250, 2582, 2097 and 2297 ms. The event loop delivered no input for 5.25 s at the
worst of it. The one-submission chain was the right fix for the mid-frame sync (your ADR 0092/
0095 measured it); what this trace adds is its cost at the other end of the adapter range: **the
submission is also the unit of present latency, and on a slow adapter one frame's submission is
seconds of frozen window.**

The ask, shaped as a question rather than a design: can a long frame be submitted in bounded
pieces — the compute chain in chunks, or the coverage work in bands — so that a present
submitted from another thread lands between pieces rather than after the whole? We know the
counter-arguments from your own ADRs (the mid-frame readback was removed for cause; barriers
between pieces cost), so the honest framing is: the 890M cannot see this cost and the UHD pays
it in seconds, and only you can price the middle. Our side has taken the one host-side step that
needed no API change — the settled-view 2× pass that produced the 8.9 s submission is now
declined where a prediction says the machine cannot afford it (our ADR 0761) — so what remains
exposed is the ordinary moved-view frame's own 2.2 s.

The same granularity would, incidentally, bound §41.3.

### 41.3 `--backend gl` on Windows panics in wgpu-hal 30.0.0, and we checked whose fault it is first

Both GL runs the owner made panic on the main thread at `gles/device.rs:649` (`create_buffer`):

```
thread 'main' panicked at …wgpu-hal-30.0.0\src\gles\device.rs:649:39:
Could not lock adapter context. This is most-likely a deadlock.
```

The gles backend guards its WGL context with `try_lock_for(Duration::from_secs(1)).expect(…)`
(`gles/wgl.rs`), so any single GL operation holding the context longer than one second panics
whichever other thread touches the device inside that second. The trace cannot say which
render-thread call was the holder — on gles a `submit` executes its translated GL commands on
the submitting thread under that lock, and this page's first frame is 58 010 uploads and a
58 009-command scene, so a >1 s hold there on this adapter is the plausible reading rather than
a shown one. We read our own usage before writing this up: two threads sharing one wgpu
`Device` is inside wgpu's `Send + Sync` contract, and the panicking call is the main thread
creating a buffer for a present. So it is wgpu-hal's
limitation, not our misuse and not yours — but it is your dependency, so it is recorded here as
well as in our `doc/todo/50`: if you have an upstream channel, the reproduction is any
multi-second GL submission beside a second thread's device call; and bounded submissions
(§41.2) would keep every context hold under the timeout as a side effect. Our practical answer
stays "DX12 is the default and the answer", and we have not filed upstream from this side.

## 42. `MOZILLA-831621-14.pdf` prices at **3 138 560 000** scene-derived bytes on `5fb011a` — one page-sized allocation per soft mask, where the mask's consumers can read 0.1% of the page

Written in this viewer's eight-hundred-and-sixtieth session, as a five-minute check on the round
before it. That round (our ADR 0783) stopped our own CPU backend paying a page-sized cost per soft
mask; this section is the same page put through your encoder, and it says the cost is there too —
priced, refused before anything is drawn, and reproducible in one command.

```
cargo run --release -p render-quorra --example zoom_frame -- \
    corpus-cache/tika-issue-tracker/batch3/MOZILLA/MOZILLA-831621-14.pdf 0 1.0 2.0

refused: frame refused: frame needs 3138560000 scene-derived bytes,
         over the stated budget of 268435456
```

The arithmetic is the finding rather than the number. The target is 1280 × 800 = 1 024 000 pixels
and 3 138 560 000 / 1 024 000 is **3065.0 exactly** — one page-sized surface apiece, and the page
states **3059 soft masks** plus its own list. So the pricing scales with *mask count × whole
target*, not with what any mask covers.

What our census found on the same page, and why we think the ceiling is loose rather than the
budget small:

- each of the 3059 masks is **one page-sized shading fill under one shared clip leaf** that covers
  the whole surface, so a bound taken from the mask's own path is honestly the whole target;
- but the masks' **consumers** — the main list's fills that read them through `SMask` — are clipped
  to **0.1%** of the page between them (3 220 480 000 path pixels, 4 112 990 inside their clips);
- so the rows any mask can ever be *read* at are a thin band, and evaluating or allocating the
  other 99.9% is work whose result nothing can observe. Our `render_cpu::mask_consumer_reach`
  unions, per mask id, the y-extent of each consumer's clip-chain bounds and builds the mask over
  `marked_rows ∩ reach`; the same page went from **41.99 s to 1.51 s** with pixels unchanged,
  because every row it stopped drawing was a row §11.6.5.1's `SoftMask::outside` already answers.

**This is a report and an ask about the pricing, not an ask for a bigger budget** — same position
as §40. 3.1 GB is 11.7× the 256 MiB default, so this is not a page that squeaks over a line; it is
a page whose scene cost is dominated by mask surfaces that no consumer can read. If the estimate
is a deliberate upper bound then the honest fix is on the estimate's side, and the question we
would ask first is whether a mask's plan can be sized to the union of its consumers' clips the way
`a7babab` sized every other plan to what it marks (§22). The witness is in the Tika issue-tracker
corpus (`batch3/MOZILLA`), and `MOZILLA-892314-0.pdf` in the same shard is the same structure at
8646 × 3544 with 36 masks, if a second one is useful.

We have not pinned this in our quorra gate: the page is not in `doc/pdf.js`, so the gate never
sees it, and the CPU backend draws it — now in a second and a half — which is our standing answer
for a budget refusal.

## 43. Three asks from ISO 32000-2's CIE-based blending spaces: a per-pixel conversion at a group's `Do`, a luminosity mask whose `Y` is the space's own, and a mask group that is a pair of bodies

Session 879 (ADR 0797) took the last of §11.3.4's blending colour spaces into the oracle: a
`CalRGB` or `ICCBased` 'RGB ' page, isolated group or `/Luminosity` mask group now composites
the space's own three components, and two things are resolved *after* the compositing that a
scene under composition cannot state. Both are the shapes this file has asked about before (§17's
page-level pair, and the group-scoped pair and curve `REFUSED_BEFORE_THE_SCENE` names), one
component wider.

**The group's conversion out.** `pdf_render::ColourCube` is one curve per component, a grid of
`side³` linear-light device colours interpolated trilinearly, and one output curve applied to each
channel — for `CalRGB` and a matrix profile the grid is two samples an axis and the construction
is exact. At page level we apply it to your readback in one pass, as we do the one-component
curve; at group level there is no readback, so `issue16742.pdf` and `issue5044.pdf` are refused
before the scene. The ask is the one §17 answered for the page: a `GroupSpec` that carries a
conversion to run over the group's composited result before it is painted onto its parent. The
three shapes we would hand it are a 3×3 curves-grid-curve (this one), a four-axis grid
(`BlendingSpace`, side 2 to 17) and a one-axis curve (`GreyCurve`), and one vocabulary — curves
on either side of an N-axis grid — would hold all three.

**The four-axis shape has a page of its own, and this section named the other two and not it.**
`bug1721218_reduced.pdf`, whose whole artwork is one isolated `/CS /DeviceCMYK` group, is refused
with *a group compositing in a blending colour space of four components: the pair resolves per
pixel after the group composites*. It wants the **second body** as well as the conversion out —
§11.3.4 composites per component and a texture carries three — which is the pairing the mask ask
three paragraphs below asks for, on the same vocabulary. It is the third of the four names in
`render-raster --test corpus`'s `REFUSED_BEFORE_THE_SCENE`, and the whole of that list is this
section's.

**The mask's luminosity.** `MaskKind::Luminosity { backdrop }` composites over the backdrop and
weighs the channels with §11.5.3's device coefficients in its shader. For a mask group in a
CIE-based space of three components the clause's `Y` is a sum of one function of each component
— `Y_A · A^G_R + Y_B · B^G_G + Y_C · C^G_C` for `CalRGB` (the clause's own EXAMPLE 1), a matrix
profile's tone curves weighted by the middle row of its matrix — and we carry it as three
256-sample curves (`pdf_render::Luminance`) summed per pixel before the transfer table.
`issue21346.pdf` is refused for it. The ask: a `MaskKind::Luminosity` variant, or a field beside
`backdrop`, taking three curves the shader sums instead of the fixed weights; the transfer table
stays where it is, after the sum.

**The mask's luminosity has a second shape since session 904** (ADR 0851), and it widens the ask
rather than adding one. A three-component profile whose conversion is a lookup table has no
decomposition into three curves, so its `Y` is carried as a **grid**: `side³` samples of the `Y`
itself, interpolated trilinearly over the composited components, `side` 33 today. So the field
beside `backdrop` wants the same vocabulary the group ask above wants — curves on either side of
an N-axis grid, here with one output rather than three — and a shader that reads one number out
of it. `pdf_render::Luminance` is that pair of shapes, and `Luminance::of` is eight weighted
samples for the grid and three curve lookups for the curves.

**And a third shape since session 907** (ADR 0857), which is the one that needs more than a
field. A `/Luminosity` mask group whose `/CS` is a four-component `ICCBased` space takes the
same colorimetric branch — §11.3.4 lists 'CMYK' beside 'GRAY' and 'RGB ' among the blending
spaces, and §8.6.5.1 makes all three CIE-based — but §11.3.4 composites *per component* and a
texture has three channels, so the group is **two** command lists: `SoftMask::commands` in the
additive complements of cyan, magenta and yellow, and `SoftMask::black` in the complement of
black, each with its own backdrop, both drawn onto transparency at the same size. The `Y` is
then one number read out of a four-axis grid of the four composited components (`side` 17,
83 521 samples), and only then does the transfer table apply. So the ask is `MaskKind::Luminosity`
growing (a) the curves-or-grid field above, at any axis count rather than three, and (b) a
**second body** for the black half with a second backdrop — the same pairing `GroupSpec` would
need for a four-component group's conversion out, so the two asks share a vocabulary. Population:
**3417 groups in 181 crawl documents**, none in `doc/pdf.js`.

All the refusals are by name and the frames go to the CPU backend, which draws them
(`headless_quorra.rs` holds the group refusal against the cross-backend scene). Neither ask is
urgent by population — three pages of `doc/pdf.js`, and the grid shape has no member in either
corpus — but the mask one is the crawl's majority mask population, 28 972 groups declaring a
three-component `ICCBased` space, and every one of them will refuse on this backend once it
reaches a page with such a mask.

## 44. Two pages this side's own gate had been hiding from you, and one of them is a whole-page target the adapter will not take

Written in this viewer's one-thousand-and-seventieth session. Neither page is a new defect on your
side; what is new is that our corpus gate can see them at all. Its per-page pixel budget had been
`64 << 20`, three quarters of the `1 << 28` our viewer core will hand a host, so a page between the
two never reached your device and was counted in an anonymous *not comparable* total. It is the
product's number now, and two pages arrived with it.

**`issue19517.pdf` at 1×, a capability and not a budget.** The page is a single 12608×16806 JPEG
2000 scan at one device pixel per point:

```
refused: issue19517.pdf: frame refused: target 12608x16806 exceeds this adapter's
         limit of 16384 pixels per side
```

The adapter is `AMD Radeon 890M Graphics (RADV STRIX1)`, Vulkan. The refusal is correct and the
message is exactly the one we want — it names the limit and it names the target. We are recording
rather than asking, because we do not know whether a whole-page target larger than
`max_texture_dimension_2d` is something `Device::render` means to serve by tiling the target or
something it means to refuse. If it is the second, nothing is owed: our CPU backend draws the page
and says so, and a host that wants this page on screen has a viewport smaller than the page. If it
is the first, this is the corpus's one witness for it.

**`issue9418.pdf` at 4×, the coverage sheet again.** 111 476 736 pixels at that scale, and the
message is §40's ceiling rather than §40's budget:

```
refused: issue9418.pdf: frame refused: the frame's rasterised coverage outgrew the
         16384x16384 scratch image this adapter allows: a 4541x2842 tile would not fit
         a sheet at 13841x13561 holding 122 tiles and 143672336 texels
```

This is the population your ADR 0057 measured and declined to fix with a second sheet, and we are
not reopening that: the page is pinned by name in our `REFUSED_BY_THE_DEVICE_AT_FOUR` list with
this section cited. It is a second witness for the tiling work that ADR left open, with a tile
whose own side is 4541 — a clipped mark's device bounds, which is the shape ADR 0057 §1 sized.

One thing did move on your side while this was invisible: `issue1905.pdf`, §40's page, no longer
prints that ceiling at 4×. It prints *frame needs 365144861 scene-derived bytes* there and
*272158852* at 1×, so the byte budget now preempts the sheet on that page at both scales. §40
stands as written; the sentence about the 4× ceiling in it is now a reading rather than a run.

## 45. A path's own portions are composited with one another: the winding **integral** is clamped per pixel where §8.5.3.3 states a **set**

An ask, with a reproduction that is one fill and no document, and with the note that this project
had exactly the same defect on its own correctness oracle until its thousand-and-sixty-eighth
round (its ADR 1082) — so this is offered as a thing we got wrong first.

**The clause.** §8.5.3.3 decides what a path encloses by a winding number, and §10.7.4 makes a
pixel `[i, i+1) × [j, j+1)` and its coverage the area of the enclosed region inside it. The region
is a *set*: a point is in it or it is not, and a point wound twice is in it exactly as much as a
point wound once. §11.6.2 says the same from the compositing side:

> Portions of an object shall not be composited with one another.

So the coverage of a pixel is `area({ p in pixel : winding(p) ≠ 0 })`, and **not** the integral of
the winding number over the pixel clamped to one. The two agree wherever a pixel meets at most one
winding of the path, which is every pixel of every path that does not overlap itself — and they
part at exactly the pixels where it does.

**The reproduction.** An 8 × 4 page; one `Fill`, non-zero rule, whose path states the rectangle
`0,0 → 0.75,0 → 0.75,4 → 0,4` **twice**, both contours in the same direction. The enclosed region
is the same 0.75-wide band either way, so the page's ink is 3 whole device pixels. Ink counted as
`765 − r − g − b` over the raster, scale-normalised:

```text
                          1x cpu    1x raster     2x cpu    2x raster
  stated once             2.9961     2.9961       3.0039     3.0039
  stated twice, same      2.9961     4.0000       3.0039     4.0000
  stated twice, opposed   0.0000     0.0000       0.0000     0.0000
```

The third row is the control and it passes on both sides: two coincident contours of *opposite*
orientation wind to zero and paint nothing. The second row is the defect — the boundary column's
0.75 becomes `min(2 × 0.75, 1) = 1` — and it does not shrink with scale, because the doubling is
geometric rather than a boundary quantum.

**Where it reaches a real page is a stroke**, since `stroke_polylines` expands a path into one quad
per segment plus a join, and those overlap wherever the path turns: the comment there says
"overlaps between pieces double the winding, which non-zero coverage clamps away", and clamping the
*pixel-integrated* winding is what this is about. Three pages of this project's corpus part from its
oracle on it, each with raster long at page scale and the excess halving at every rung of an ink
ladder: `issue20232.pdf` +22.7%, `issue21068.pdf` +3.1%, and `issue15150.pdf`, whose whole content
stream is `0.5 w 1 0 0 RG 0 9.75 m 0.5 9.75 l s` — `s` closes a two-point subpath, so the stroked
region is the device rectangle `[0, 0.5] × [0, 0.5]` traversed twice, and your side draws 0.5 of
pixel (0, 0) where its area is 0.25. At 2× and above that region is a whole pixel and the two agree.

**What it cost us to fix on the other side, since that is the part worth knowing before you price
it.** The oracle's converter accumulates each edge's contribution per cell and sends a path to the
library's converter as soon as one cell passes a whole winding — a per-cell test rather than one on
the accumulated sum, which declined 514 of 854 marks on a text page and cost it +28.6% where the
per-cell form costs +1.2%. Whether an analytic scene compositor can ask the same question cheaply is
your measurement; §10.7.4's third sentence means the current answer errs on the permitted side, so
this is a correctness item rather than a page drawn wrong.

## 46. A reduced image carries 15–19% more ink than the same samples magnified — the residual filter under two-to-one

An ask, with the control in the same measurement, and with the note that the reduction itself is
shared and is not what this is about.

**What is shared and what is not.** `pdf_render::Image::area_averaged` replaces each block of source
samples that would share one device pixel with their mean, and `raster/crates/raster-gpu/src/
raster/reduce.rs` mirrors it statement for statement, so both sides start from the same reduced
grid. The factor is the *floor* of the ratio, which by construction leaves between one and two
source samples per device pixel; what each backend does with that residual is its own filter, and
that is where this lives.

**The page.** `22060_A1_01_Plans.pdf` is an A3 fire-safety plan at 1:150 whose four floor plans are
2480 × 2630 scans of line work, each reduced by (6, 6) to 414 × 439 and then drawn onto roughly
350 × 380 device pixels under `ImageFilter::Linear`. Ink is `765 − r − g − b` summed over the
raster and scale-normalised, measured per `Command` with every clip off:

```text
  image      1x cpu    1x raster   |   8x cpu    8x raster
  [2]      10260.44    10852.24    |  10248.22   10250.42
  [4]       9602.65    10652.49    |   9579.85    9583.59
  [6]       5128.87     5571.69    |   5122.83    5124.96
  [8]       6979.08     8200.65    |   7013.58    7018.59
```

**The 8× column is the control**, and it is what makes this an ask rather than a difference of
convention: at that rung the placement magnifies the samples, no reduction happens on either side,
and the two backends agree to **0.07%**. The oracle holds one figure across the whole ladder — 1×,
2×, 4× and 8× are within 0.8% of each other on every one of the four — where raster reads 15%, 19%
and 17% heavy at 1×, 2× and 4×. A filter that resamples cannot add ink to a page of black rules on
white: at a reduction of about 1.18 a two-tap support steps past some source samples entirely, which
loses ink, and nothing in the construction gains it.

**What the whole page comes to.** `render-raster/examples/ink_ladder` reads cpu 40 501.30 against
raster 43 526.89 at 1×, 40 794.45 against 44 986.29 at 2× and 40 826.55 against 44 263.17 at 4×; the
oracle is at 40 915.45 at 8×, where the frame's scene-byte budget refuses your side. Three sessions
of this project read that gap as a §10.7.4 stroke substitution before anyone counted the page's
strokes: `pdf-model/examples/sub_pixel_width_census` says it states **four** strokes under a device
pixel, at 0.7559 and 0.8504 of one, and a per-command ink diff puts −3306 of ink on the four images
where the page's whole net gap is −3078 and every other command on it is inside 6. The page is the
one remaining name on this project's `render-raster --test corpus` differing list whose cause is
neither §45 above nor §24c.

**Added in this project's one-thousand-one-hundred-and-thirty-fifth session: the residual filter is
*excluded*, and the ask is re-pointed.** This section had no reproduction away from `22060`, so this
round built one — `render-raster/examples/image_residual` draws stripes, thin rules and a
continuous-tone grating that aliases under the reduction, at every reduction from a pure residual in
`1.0 ..= 2.0` through the two-stage floor-then-residual, and at `22060`'s own geometry (a 2480-sample
scan reduced by 6 onto ~360 device pixels, residual ~1.15, and again onto 720, residual ~1.72). On
**every** rung and content, at every phase, cpu and raster hold to **≤ 0.10%**; the widest gap in the
whole table is the magnifying control's edge anti-aliasing at 0.27%. So the ordinary reduce your
encode mirrors is not where the 15–19% lives, and the residual filter this section named is ruled
out. What separates the reproduction from the page is the *path*: `22060`'s four heavy images are each
a `DCTDecode` `DeviceGray` scan carrying an `/SMask` (six `/SMask` refs in the file, four on the big
scans), so each takes `render_raster::scene`'s **deferred** `AtDeviceScale` arm — §11.6.5.2's mask on
a grid of its own, where quorra reduces on this side and uploads — not the ordinary arm the section's
prose describes ("`area_averaged` … `raster-gpu/reduce.rs` mirrors it"). The ask is therefore
re-pointed at that arm — the soft mask's own reduction and residual on the device grid, which the
composited ink turns on — and a reproduction there is what would let the mechanism be pinned rather
than inferred. This project's `render-raster/tests/corpus.rs` note on `22060` carries the same
correction.

## 47. An image at **one device pixel per sample** is filtered, where §10.7.4 names the answer and there is nothing to interpolate between

**The ask, in one line.** The `smoothed` rule your encode mirrors from `pdf_render::Image` answers
"filter" for a placement of exactly one device pixel per sample; it should answer "point-sample",
because at that placement the clause states the colour outright and the departure the rule exists
for has no subject.

**The clause.** ISO 32000-2 §10.7.4, on a sampled image rather than a filled shape:

> The position of the centre of such a pixel -in other words, the point whose coordinate values
> have fractional parts of one-half -shall be mapped back into source space to determine how to
> colour the pixel. There shall not be averaging over the pixel area.

Both projects depart from that sentence for a *reduced* image, and the departure's whole reason is
that several source samples then share one device pixel and something has to combine them. At one
device pixel per sample the reason is absent: the centre maps back inside exactly one sample
whatever the sub-pixel offset. §8.9.5.3's `/Interpolate` does not reach the case either — it is "an
attempt to produce a smooth transition between adjacent sample values when rendering an image whose
resolution is significantly lower than that of the output device", and here the two resolutions are
equal — and the same clause makes it a hint "a PDF processor may ignore".

**The measurement, which is already an instrument on this side.**
`cargo run -p render-raster --example image_phase` draws an 8 × 8 image of alternating black and
white rows onto 8 device rows at ten sub-pixel offsets and prints, per backend, how many distinct
grey levels the interior holds and how much ink it received:

```text
  offset   cpu levels  cpu ink     raster levels  raster ink
   0.00            2     32.000               2      32.000
   0.20            2     28.000               2      26.600
   0.50            2     21.000               1      24.404
   0.90            2     21.000               2      21.714
```

Raster's ink is a straight ramp and at a half-sample offset it lays **one uniform grey** over an
image whose every row is black or white — the `levels` column reading 1. The oracle's staircase is
the point sampler, and it is what this project now asks for on both sides. **The control is the
1.5:1 rung in the same run**, where the placement magnifies, `/Interpolate` governs, and the two
backends agree to 0.15 of ink at every offset — so what separates them is this placement and
nothing else about images.

**Where it bites on a real page.** `pr12564.pdf` places a 90 × 90 seal with `90 0 0 90 32.08 872.42
cm`, which is one device pixel per sample at a fractional offset; the page is on this project's
`render-raster --test corpus` differing list, and the two readings of that rectangle are about 10.8
levels of 255 apart while its ink agrees to 1.7 in 8949 — a difference of *rule*, not of geometry,
which is why no ink instrument had found it.

**What changed on this side.** `pdf_render::Image::is_smoothed` now answers `false` for a native
placement before it reads `/Interpolate`, so `render-cpu` and `render-gpu` follow the clause. Your
encode holds a copy of that rule (your ADR 0089, this project's ADR 0702) and the copy is what the
ask is about: an ordinary image reaches you as its samples plus the flag, and `ImageFilter::Auto`
decides. The deferred path, which asks `is_smoothed` directly, already moved.

## 48. §47 one reduction earlier — the native test belongs to the grid you are about to draw, not the grid the file states

**The ask, in one line.** Where the reduction factor is an exact integer, the grid your encode
reduces to is itself one device pixel per sample — so §47's rule has to be asked *after* your
reduce, of the grid being drawn, or it will keep filtering a page that has nothing left to
interpolate between.

**The page.** `issue269_2.pdf` is one 200 × 200 `DCTDecode` image drawn **32 times** at 100 × 100
device pixels — the ratio is exactly two, so `pdf_render::Image::reduction`'s floor leaves no
residual and §46's subject is absent here. After the reduction the grid is 100 × 100 samples on
100 × 100 device pixels, which is §47's placement exactly.

**What the two backends do with it.** `render-cpu` reduces first and then asks
`pdf_render::Image::is_smoothed` of *the grid it is about to draw*, so the answer is `false` and
§10.7.4's point sample is what the oracle lays down. `render_raster::scene` hands an ordinary image
across as the **stated** samples plus §8.9.5.3's flag (`ImageFilter::Auto`, ADR 0702), and your
encode's copy of the rule decides after its own reduce — which is why this page and `pr12564.pdf`
are one item and not two.

**The measurement on the page**, `render-raster/examples/ink_ladder`, scale-normalised:

```text
              1x cpu     1x raster     2x, 4x, 8x cpu    2x, 4x, 8x raster
  issue269_2  142089.03  142078.17     141996.09         141996.09
```

0.008% apart at 1× and equal to the hundredth at every rung above it: **the same ink in different
pixels**, which is that instrument's signature for a rule rather than a shape. Our corpus gate
reads mean 1.3865, worst tile 7.45, ssim 0.97558 against the oracle.

**The reproduction away from any document** is a third rung in the same example §47 already cites,
`cargo run --release -p render-raster --example image_phase`: sixteen rows in black and white
*pairs* — like rows, so the two-to-one average is the pair itself and the reduced grid is the first
rung's image — drawn onto eight device rows at ten sub-pixel phases.

```text
2:1 reduction onto the same 8 rows — 8 device rows, both backends asked to filter
  offset   cpu levels  cpu ink     raster levels  raster ink
   0.00            2     32.000               2      32.000
   0.20            2     28.000               2      26.600
   0.50            2     21.000               1      24.404
   0.90            2     21.000               2      21.714
```

Those are §47's own first-rung figures **to the thousandth at all ten phases**, on both sides: the
oracle's staircase, your straight ramp, and the one uniform grey at the half-phase where the
`levels` column reads 1. Two placements, one rule.

## 49. A seventeenth blend mode nothing can name: ISO 32000-2 §11.7.4.3's special overprinting mode, and the one corpus page it takes off the comparison

`raster_scene::BlendMode` has sixteen arms, which is exactly Table 134 and Table 135, and that
was complete until this side read §11.7.4.3. That clause defines a mode a document **cannot
name** — "[i]t shall not be invoked explicitly; rather, it may be implicitly invoked whenever an
elementary graphics object is painted while overprinting is enabled" — whose value is decided by
the overprint parameters rather than by arithmetic over the two colours:

> If the overprint mode is 1 (nonzero overprint mode) and the current colour space and group
> colour space are both DeviceCMYK , then process colour components with nonzero values shall
> replace the corresponding component values of the backdrop; components with zero values leave
> the existing backdrop value unchanged.

So it is a **per-channel selection between the backdrop and the source**, fixed for a whole
command: `B(C_b, C_s)` is `C_b` in the channels the command names and `C_s` in the rest. It is
separable, it costs one mask per command, and it never varies within one mark — §8.6.7 requires
the zero test to be made on "the tint value defined within the PDF file, before quantisation into
a device tint value", so a shader cannot re-derive it from the channel it was handed and this
side carries the answer on the command instead.

**The ask is smaller than a blend mode, and it is two operators you already have.** Substituting
the bullet's two values of `B` into §11.3.6's formula collapses it, in the premultiplied form
`cr = (1 − αs)·cb + (1 − αb)·cs + αs·αb·B(Cb, Cs)`:

- a **kept** component has `B = Cb`, giving `cb + (1 − αb)·cs` — Porter-Duff **destination-over**;
- every other component has `B = Cs`, giving `cs + (1 − αs)·cb` — Porter-Duff **source-over**,
  which is what every ordinary mark already takes.

The union alpha is the same either way. So the mode is **one `Compose` chosen per channel**: a
mark states three bits, and each channel composites destination-over where its bit is set and
source-over where it is not. `Compose` already has `SrcOver`; what is missing is `DestOver` and
the per-channel choice. The identity is held on this side by
`render-cpu::blend::the_special_mode_is_destination_over_in_the_channels_it_keeps`, against the
oracle's own compositing function.

**And the cheap half of that ask is nearly all of it, measured.** A mark whose three bits are all
set is destination-over whole, and one whose bits are all clear is source-over whole — both
expressible with nothing but `Compose::DestOver` added to the four operators
`raster_scene::Compose` has. Over the 65 944 crawled documents, of 27 462 715 marks under the
mode **13 786 113 keep all three channels, 13 663 468 keep none, and 13 134 keep a proper subset**
— 0.048%. Per page it is starker, because a page reaches the mode in both halves of §11.4.7's pair
at once: **9670 of 9890 pages and 1702 of 1799 documents state no proper subset at all.** So
**`Compose::DestOver` on its own is 94.6% of the documents this refusal costs**, and the
per-channel choice is 97 documents and 220 pages. If only one of the two is affordable, that is
the one worth having.

The `DestOut` + `Plus` pair cannot stand in for destination-over: that pair is
`P' = (1 − f)·P + S` and what is wanted is `P + (1 − αb)·S`, whose missing factor is the
destination's own alpha per pixel and is not a value a scene can carry.
`crates/pdf-model/examples/overprint_ink_group_census` is where those counts come from. Nothing else in the vocabulary
changes, and the mode only ever appears on a page already compositing in four components, which
is the pair §17 answered.

**What it costs, now that it is counted rather than guessed.** `render-raster` refuses a list that
carries the mode by name, before the scene is built, and the frame falls back to the CPU backend.
Over 65 944 crawled documents that is **1799 documents and 9890 pages — 2.7% of the documents
that open** (ADRs 1178, 1181, 1241), which makes it the largest by-name coverage loss this side's
use of your renderer carries. The witness to look at is one page of the pdf.js corpus,
`issue12798_page1_reduced.pdf`, a Dutch public-health poster whose `DeviceCMYK` page group states
`/OP true /op true /OPM 1` and paints black ink over a magenta band under `/BM /Multiply`. It is a
page this side and yours agreed on to 0.076 of 255 as recently as the four-hundred-and-thirty-ninth
session, and it is off the cross-backend comparison until the mode exists.
`crates/render-raster/tests/overprint_refusal.rs` holds the refusal against a scene built by hand,
so it moves the day the vocabulary does.

**Closed by ADR 1295**: a round of this project built `raster_scene::Compose::DestOver` and
`Compose::DestOverIn` in `raster/` from Table 146 and §11.3.6 alone, without reading `render-cpu`,
as `doc/questions/A76` asked. `render-raster` draws the mode now, and on the crawl's pages that
paint it the two readings met within the rasterisers' edge floor.

**And the witness compares (ADR 1307)**: the refusal that stood behind the mode — its implicit
non-isolated group painted under `/BM /Multiply` — was §11.4.4's result step, built in `raster/`
from the clause alone, and `issue12798_page1_reduced.pdf` agrees with the CPU oracle at mean
0.0053, worst tile 0.82.

## 50. §11.4.6's own backdrop: the one value a `GroupSpec` would need is a backdrop *saved*, not the one under the brush

This is a record of what the refusal costs and what would lift it, not a request — the population
on the corpora this side tracks is zero, and the section exists so that the next person to read
`refuse_untranslatable_group` finds the arithmetic rather than the sentence.

`render-raster` refuses `Command::Group` with `isolated: false` beside `knockout: true` by name,
and the frame falls to the CPU backend. ISO 32000-2 §11.4.6 is why. A knockout group composites
each element with the group's **initial** backdrop rather than with the elements before it, and for
a non-isolated one that initial backdrop is the group's own; the clause's two stages, with `B` the
initial backdrop, `Pᵢ` the accumulation and `fᵢ` the element's shape, are

```text
Pᵢ = (1 − fᵢ) × Pᵢ₋₁ + fᵢ × Eᵢ(B)
```

where `Eᵢ(B)` is element `i` composited onto `B`. The isolated case is the same line with `B`
transparent, which makes `Eᵢ(B)` the element itself — and that is exactly what your
`Compose::DestOut` plus `Compose::Plus` pair draws today (your ADRs 0025, 0032). What the
non-isolated case adds is that `B` must still be available at element `i`, while the buffer under
the brush holds `Pᵢ₋₁`. No reordering recovers it: expanding the recurrence top down gives
`Pₙ = Σᵢ fᵢ · Πⱼ₌ᵢ₊₁..ₙ (1 − fⱼ) · Eᵢ(B) + Πⱼ (1 − fⱼ) · B`, and every term still needs `B` beside
the accumulation.

So the lift is one value and not an operator: a group that can be **seeded from a saved copy of
its own initial backdrop** — the pixels under it when the group opened — so that a nested group of
one element can be opened against `B` at any point in the group's run rather than against whatever
the accumulation has become. Everything else is already in the vocabulary: the per-element pair is
the `DestOut`/`Plus` you have, and the shape half arrives stated because `pdf-model` emits every
element of such a group as a `Command::Shaped`.

**What it buys, counted rather than guessed.** `crates/pdf-model/examples/group_shape_census` over
`doc/pdf.js`'s 963 opened first pages and `doc/corpora`'s 487 finds **zero** knockout groups on a
group's own backdrop. The construction exists on the CPU oracle for correctness rather than for a
page, and `crates/render-raster/tests/headless_quorra.rs::quorra_refuses_a_knockout_group_on_its_own_backdrop`
holds the refusal so that it moves the day the vocabulary does.

## 51. A clipping region that is the union of two fills — one outline and one rule cannot state it, and an alpha mask multiplies into a draw that already carries one

**The clause.** ISO 32000-2 §10.7.4 defines a clipping region by a fill:

> For clipping, the clipping region consists of the set of pixels that would be included by a
> fill operation.

§8.5.4 says the same from the operator's side — "For a given path definition, the same area that
would be filled by the f operator is the area that would be used for a clip" — and §10.7.4's own
EXAMPLE says what a fill of a flat rectangle includes: "A zero-width or zero-height rectangle
paints a line 1 pixel wide".

**What follows, and why it is not one fill.** A clipping path may hold subpaths that enclose an
area *and* subpaths that do not. The first are filled under the operator's own rule; the second
paint a line one device pixel wide each, and those have to be filled under the **non-zero** rule
whatever the operator asked, because two of them that cross would cancel to a hole under the
even-odd rule. So the region is the union of two fills taken under two different rules, and it is
not in general a shape any single outline and rule name: a square with a rule across it admits the
square *and* two whiskers.

**Where this side stands.** `pdf_render::clip_region` hands the two fills to a backend as two.
`render-cpu` owns its mask bytes, so it fills the first into the mask and adds the second into it,
capped at the pixel. `render-raster` refuses the list by name and the frame falls back to that
backend, because `SceneBuilder::clip` takes one `OutlineId` and one `FillRule`.

**Why `MaskKind::Alpha` is not the answer today.** A group holding both fills does have the union
as its alpha, and that is the right arithmetic. What stops it is where a mask attaches: a mask
multiplies into a draw, and every command under this clip already carries the soft mask the
document gave it (§11.6.5.1), so the clip's union and the document's mask would have to be
composed into a third mask the scene has no vocabulary for — and composing them by drawing one
group inside another changes what §11.4.5's initial backdrop is for the content.

**The ask, in the scene's own nouns.** A clip that takes *two* outlines and two rules, unioned
before the chain intersects it — the narrowest form that states it:

```rust
pub fn clip_union(&mut self, outlines: [OutlineId; 2], transform: Affine,
                  rules: [FillRule; 2], parent: Option<ClipId>) -> Result<ClipId, SceneError>;
```

A wider form — a clip built from a list of (outline, rule) pairs, unioned — would take this and
anything §8.5.3.3's two rules can put in one path.

**How much of the corpus it is worth.** None of it, measured: no first page of the pdf.js corpus
states a clipping path with a subpath collapsed along exactly one axis, so nothing this side draws
today falls back for this reason. It is in this file because the refusal is a permanent hole in
the cross-backend comparison rather than a page that is currently wrong, and because the same
vocabulary would take every later clause that needs a region wider than its own path.

**Reproducing it.** `cargo test -p render-raster --test clip_region_union_refusal` states the
scene — a 30-unit square and a 55-unit rule across it, under `W n` — and asserts the refusal by
name; `cargo test -p render-cpu --test all zero_area_clip::` draws the same geometry and measures the
union against the fill of the same path, which is the answer a `clip_union` would have to match.

## 52. Two thirds of a page turn are yours, measured stage by stage against a 120 Hz refresh — the CPU-lane encode of a first sight, and an image restaged per placement

**Where this comes from.** `doc/todo/36` asks this side for a picture every refresh: 60 Hz as the
floor, 120 Hz as the target, so **8.333 ms**. Nothing here could say what share of that each stage
of a frame takes, so `crates/render-raster/examples/frame_budget.rs` was written to say it
(ADR 1260): a page interpreted and drawn on a device that has already drawn something else — what
`Command::GoTo(Next)` costs — then the same frame asked for again, then the page placed at twice
the magnification. Each row is the minimum of five rounds, each on a device of its own, on a
Radeon 890M through RADV, into a 1 600 × 1 000 window, at a load average of 2.7.

**The lane is stated because it decides the answer.** This host gives a *moved view*
`Coverage::Compute` and everything else the lane its magnification picks, which below 10× is
`Coverage::Cpu` — so a page turn and a zoom step of the same page are drawn by two different
rasterisers of yours, and a figure that does not name its lane is not comparable with one that
does.

| page | row | budget | interp | scene | **encode** | **transfer** | elsewhere | execute |
|---|---|---|---|---|---|---|---|---|
| ISO 32000-2 p101, text, 3 007 commands | turn (CPU lane) | 9.25 | 1.37 | 0.44 | **6.38** | 0.22 | 0.52 | 0.32 |
| | warm | 0.35 | — | — | 0.00 | 0.02 | 0.25 | 0.08 |
| | step (compute) | 1.47 | — | — | 0.22 | 0.11 | 1.03 | 0.11 |
| `personwithdog.pdf` p1, patch meshes | turn | 10.75 | 3.69 | 2.73 | 1.48 | 0.55 | 1.95 | 0.35 |
| | step (compute) | 11.18 | — | 3.98 | **4.21** | 0.54 | 2.06 | 0.39 |
| `issue12841_reduced.pdf` p1, one photograph | turn | 131.58 | 78.68 | 0.01 | 0.01 | **51.49** | 1.20 | 0.19 |
| | step (compute) | 11.14 | — | 0.00 | 0.01 | **8.23** | 2.72 | 0.18 |

Milliseconds. `budget` excludes the readback, which a window never pays. `interp` and `scene` are
this side's; the rest is inside your `Device::render`.

**What this side has already taken off it.** The mesh page's `scene` was 8.22 ms on the step and is
3.98 because this side now divides `MeshRaster`'s rows across its own pool (ADR 1259). The image
page's `interp` — 78.68 ms when the table was taken, 68.43 ms since ADR 1271 — is a five-megapixel JPEG decoded here, and it is this side's item.

**Ask 1 — the CPU-lane encode of a page seen for the first time: 6.38 ms, 77% of one refresh.**
That is the largest single stage of the commonest interaction there is, on the commonest kind of
page, and it is nine tenths of what a person waits for when they press an arrow key. The same page
re-encodes in 0.00 ms (replayed) and re-places on the compute lane in 0.22. The frame hands you
3 007 commands and 207 outlines it has not uploaded before, so some of this is the glyph coverage
the lane exists to compute — the question is how much, and whether a first sight can pay less of it
than a sweep of the whole page. Anything that reports the split would let this side stop guessing:
`Options::instrument_encode`'s three phases are for the *encode* road, and on this lane the frame
line says only `encode`.

**Ask 2 — an image is staged per placement, and a placement change restages it whole.** The photo
page's page turn moves **20 021 824 bytes** (51.49 ms) for a frame whose window is 1 600 × 1 000;
the zoom step to 2× moves **80 087 104 bytes** (8.23 ms) with **zero resource uploads from this
host** — this side hands the samples once and your encode resolves §8.9.5.3's filter and the
area-averaging reduction per placement (your ADR 0089, this tree's ADR 0706). That design is what
keeps a scene view-free and this side asked for it, so this is not a request to undo it. The ask is
narrower: **can the reduction for a placement be computed from the resident samples on the device
rather than staged from the host each time it changes?** A 20-megapixel image redrawn at each notch
of a zoom gesture is 80 MB a notch, and 8.23 ms of a 8.333 ms refresh is the whole budget for one
picture. Since this tree's ADR 1433 the host reduction your `area_averaged` makes is divided by
rows across the threads `Options::encode_threads` permits, which took a page turn's 53 ms of it to
about 17; since ADR 1457 an opaque band of it is summed down its columns once and each cell read
off the sums with a reciprocal — byte for byte the premultiplied arithmetic, proved beside your
mirror and ours — and the turn's `transfer` is 12.2–12.8 ms with the 20 MB upload in it. **That
prices the device route on this adapter**: the step row above is the upload of the full-size
samples, 10.3–11.0 ms for 80 MB, which a device reduction must pay before its pass runs. So the
most it can take off a turn here is about 2 ms less the pass, and nothing off a zoom step that
draws the photograph at its own resolution. The ask stays open with that bound: worth building
where the pass costs well under a millisecond, or on an adapter whose upload is cheaper than a
copy.

**Reproducing either.** `cargo run --release -p render-raster --example frame_budget`, or
`tools/state.sh frame`. The example names its three documents, all committed here; the first is
ISO 32000-2 itself.

## 53. A plane per spot ink is section 17's two rasters, more times — drawn without asking, and one question about the readbacks

**Where this comes from.** ISO 32000-2 §10.8.3 lets a reader ask to see a page as a press would
print it, and its step a) processes the page "as if separations were to be created for a simulated
device that supports subtractive process colourants and possibly spot colours". This side now
draws that (ADR 1317): the page arrives as the process pair section 17 already carries and one more list
per three spot colourants, every list the same geometry with different colours, and
`pdf_render::resolve_separation` multiplies them together per pixel over the readbacks — steps b)
to d), the flat XYZ of each separation against a white matte, multiplied, converted to the device.

**Nothing had to be asked for, and that is section 17.1's answer paying again.** Each spot plane is one
more `render(..., Target::Readback)` against the same device, and the glyph key has no colour in it,
so a spot plane's geometry costs what the black pass's does — nothing. `render-raster`'s
`tests/separation.rs` draws LogoGreen overprinting yellow and holds your pixels to within two
levels of the CPU oracle's and the centre to the hand-worked (69, 139, 0).

**The question: `2 + ceil(S / 3)` readbacks for one frame.** The planes are brought back to the host
only to be combined by a function of the pixel alone — a table lookup per plane and a product — and
the pair's own resolve is the same shape. Is there, or could there be, a pass that combines several
rasters of one frame on the device, from tables the list supplies, before the one readback? The
pages that reach it are few (a reader has to ask, and the page has to name a spot ink), so this is
a question about whether the shape exists rather than a request for it.

## 54. A join is wound against the stroke body on one turn direction, so it subtracts where it should add — holes in a thick curve, and a seam on every thin one

**The clause.** ISO 32000-2 §8.4.3.2 defines the region a stroke paints outright: "stroking a path
shall entail painting all points whose perpendicular distance from the path in user space is less
than or equal to half the line width". Under round joins and caps that region *is* the set of points
within half the width of the path, which is what makes it measurable without either backend.

**What we measured.** `ContentStreamNoCycleType3insideType3.pdf` is on `render-raster --test
corpus`'s differing list at mean 0.089, and at 4× the picture is plain: a tiling cell of Helvetica
`ba` stroked far wider than its own counters (text rendering mode 2, inherited through two Type 3
glyphs) comes back from you with **fans of radial white slivers** across the letters, where the
CPU oracle draws them solid. `examples/ink_ladder` puts you 4% short of the oracle at *every* rung,
1× to 8×, which is an area missing rather than a boundary cost. Reproduced away from the document,
on a 100 × 100 page with `1 J 1 j`, against the distance set computed independently of both
backends (4 × 4 samples per pixel at 4×):

| fixture | truth | CPU oracle | raster |
|---|---|---|---|
| `20 20 m 20 32 32 32 32 20 c S`, `16 w` | solid | solid | radial slivers, 558 pixels missing |
| the same path stated `32 20` to `20 20` | solid | solid | solid |
| a 1 w circle of radius 30, drawn anticlockwise (page space) | 188.50 | 189.08 | 188.94 |
| the same circle drawn clockwise | 188.50 | 189.08 | **187.40** |

(ink in device pixels at 1×, scale-normalised; the circle rows are the same at 2× and 4×).

**Why, read in your `raster-gpu/src/raster/stroke.rs`.** The module comment says "[e]very fan here
is wound the way the body it joins is", and `cap_fan` keeps that. `join_at` does not on one side:
a segment quad is `a+n, b+n, b−n, a−n` with `n` the left normal, which is one orientation whatever
the turn; the join polygon is `v, p1, (m,) p2` on the outer side, and flipping `s` with the sign of
`cross` flips that polygon's orientation along with its side. So for a turn with `cross > 0` the
join is wound against the quads. Two consequences, both measured above:

1. **Where a join overlaps a neighbouring quad it cancels it.** On a flattened curve every vertex
   is a join, and once half the width exceeds the curve's radius each join reaches across the
   neighbouring quads: winding +1 and −1 sum to zero under non-zero, and the fan of holes is
   those joins. Stated the other way round the same path turns the other way and draws solid.
2. **Where a join and a quad share an edge they subtract at the boundary pixel.** Your fill
   integrates the signed winding over the pixel and clamps the magnitude, so a pixel split
   between the quad (+a) and a counter-wound join (−b) reads `|a − b|` instead of `a + b`. That
   is the 0.8% a clockwise 1 w circle loses against the anticlockwise one, and the half-covered
   apex of the green triangle on the same corpus page (a miter join, oracle 0 and yours 127 in
   the channel the green leaves).

**The ask.** Wind the join polygon (and `arc_fan` for a round join) the way the quads are wound, on
both turn directions: emit it reversed when `cross > 0`. Nothing else changes: the pieces still
overlap and the non-zero rule still unions them. We expect the corpus page to leave the differing
list, or to leave with a residue whose reason is §8.7.3.1's own — the cell's `/BBox` is 60 × 60
under `/XStep 55 /YStep 32`, so adjacent tiles overlap, and "[t]he order in which individual tiles
(instances of the cell) are painted is unspecified and unpredictable".

**And one on our side, found by the same fixtures.** The CPU oracle draws a *closed* curve stroked
wider than its own diameter with a hole: a circle of radius 5 at `30 w` comes back as a ring of
inner radius 10 where §8.4.3.2 paints the whole disk of radius 20, and a 6 × 3 ellipse at `14 w`
shows a lens. `tiny-skia` 0.12's `PathStroker` emits a closed contour's inner offset as a reversed
second contour, and once that offset turns inside out its winding cancels the outer one's — its own
`stroke_path` leaves the same hole. You draw both solid. That is ours to fix in `render-cpu`, and it
is written here so that the circle fixture is not read as evidence against your side when it is run
against ours.

**Answered (ADR 1361).** `join_at` now visits the wedge's outer corners in the rectangles' order on
both turns, so every piece is wound one way; and the pieces meet edge to edge wherever the half-width
allows — each rectangle cut along the line from the vertex to where the inner edges cross, and at an
exact reversal the shorter rectangle not emitted, since the longer holds it — so a rim pixel no
longer counts an overlap twice. Round joins and caps are cut to the flatness tolerance rather than a
fixed angle. Against the distance set, drawn both ways at 1× to 8×: the hook 557.87 → 564.30
(565.50), the circle 188.17 → 188.50 (188.52), the same circle as a 64-gon within 0.06 of its closed
form 188.42 at every rung. `render-raster --test corpus` went from 946 agree / 5 differ to 949 / 2:
`ContentStreamNoCycleType3insideType3.pdf` (5117.46 against 5121.42 at 1×), and section 45's two
stroke pages `issue20232.pdf` and `issue15150.pdf` (their out-and-back subpaths), left the list.
Section 45's fill case — a filled path stated twice — is not the stroker's and stands.

## 55. A banded ramp's step lands on the texel grid, half a texel either way — `issue10572.pdf` at 4× on every lane

An ask, with the rows counted from the file rather than from either backend. Section 54's closing
is extended first, because the same round measured it.

**Section 54, and section 45's stroke instance, closed on the stroker's side (ADR 1375).** Where a
path bends more tightly than the half-width, `inner_cut` has no cut to make, and the rectangles of a
tight run cross one another's edges on the rim; a quarter circle of radius 3 at `8 w` read 39.51
against its pieces' union of 38.27 at 1×, one pixel 0.37 over. The pieces that meet such a bend are
now re-cut into a tiling — each less what the pieces before it hold, convex minus convex, with no
boolean library — so the union is unchanged and no two fragments share area: 38.28 against 38.27,
and every pixel of a closed-form L within one coverage step at 1×–8×, both ways. The hook's own
gap to its set (557.87 against 565.50 at 1×) turned out not to be this: its pieces' union is 557.83,
and the rest is the flattened centre line. `issue20232.pdf` and `issue15150.pdf` agree, and the
corpus gate reads 958 agree / 2 differ with nothing moved by the stroker. Section 45's fill case — a
filled path whose own contours overlap, and a stroke's crossings where no bend is tight — is the
fill's, and stands.

**The page.** `61 716 225 -450 re f` under an axial pattern on `[112.5 -900 112.5 900]`, `/Domain
[-6 6]`, whose function is twelve type 3 stitchings each of `/Bounds [.5 .5]` — twenty-four hard
stripes, 75 units each, and every stripe boundary falls on a whole device row at 1×, 2×, 4× and 8×.
So every pixel lies wholly inside one stripe, and §8.7.4.5.3 makes its colour the function's at its
own `t`: there is nothing for antialiasing to decide. §10.7.3 states what an approximation of a
shading may cost — "Smoothness is the allowable colour error between a shading approximated by
piecewise linear interpolation and the true value of a (possibly nonlinear) shading function" — and a
row drawn in the neighbouring stripe's colour is an error of the whole range.

**What each side draws**, rows whose colour differs from the file's, column 150·s:

```text
          1x   2x   4x   8x
  raster   0    0    2    4
  oracle   0    3    7   13
```

The same on `cpu`, `gpu` and `compute`, so it is not a lane. Your rows are `shading.wgsl`'s
`textureLoad` at `round(t · 4095)` into `device/ramp.rs`'s 4 096-texel table, which moves a step by
up to half a texel either side — 0.22 units on this 1 800-unit axis, a row at 4× and two at 8× —
where `ramp.rs`'s comment describes the snap as one-sided. The oracle's rows are ours, larger, and
grow along the axis; they are with the round that owns `render-cpu`.

**The ask.** Place a stop pair's step at its own `t` rather than at the nearest texel: either carry
the ramp's hard stops beside the table and compare `t` against them in the shader, or index the
table only between steps. The first keeps the table for everything smooth, which is nearly every
ramp; §7.10.4's half-open intervals, already in `ramp_color_at`, say which side a pixel exactly on
the step takes.

## 56. Sections 45 and 55 closed on this side (ADR 1389)

**Section 45 is closed.** A pixel's coverage is now the area of the set §8.5.3.3's rule declares
inside: a fill whose subpaths neither cross nor nest the same way round keeps its integral, which is
that area, and every other pixel is recomputed from its own edges, band by band, with the
integral fixing the one constant a local walk cannot know — the band stated twice reads 3.00, not
4.00, and a star, two opposed squares and two nested same-wound squares meet their closed forms to
the byte at 1×–8× (ADR 1389).

**Section 55 is closed.** A ramp's hard step is compared against its own offset, carried beside the
table, and only rounded within the segment it falls in: `issue10572.pdf`'s stripe shape reads no
wrong row at 1×, 2×, 4× or 8×, and the page leaves the 4× differing set on the GPU lane (ADR 1389).

**The price is paid down (ADR 1397).** Over the forty corpus pages where the set's question cost
most, one frame of each, the question's own instructions fell from 4 637 M to 1 524 M against the
arm that never asks it: a hairline's cap is no longer read as nested inside its body, the sweep sorts its
boxes as integers, and a stroke whose pieces tile by construction is not asked at all. A join where
a curve meets another segment is now square to the curve's tangent, as Table 54 builds it from the
two segments' own strokes. The largest price left is ADR 1375's tiling of tight bends, which the
exact fill no longer needs within its bounds.

## 57. A frame's bytes depended on its thread count through the room probe, and the compute lane is one level from the CPU lane on a rounding tie (ADR 1407)

**Closed on this side.** ADR 0093's room probe read the atlas's shelves while inserts were still
queued, so on many encode threads it admitted tiles one thread refused, and the two lanes it chooses
between are not one picture: an admitted tile is rasterised at the quantised phase (ADR 0009), a
refused one at its own transform, ten levels apart on `issue1905.pdf`. The probe is now asked only
where no queued insert can change its answer, and the queue is drained first where one could; the
corpus gate draws every page again at one thread and holds the bytes equal — 0 of 957 differ.

**The ask.** The hybrid is not zero pixels from the CPU lane, as ADR 0090 and `compute_lane.rs`'s
header say. Glyphs under a scale, a rotation and a fractional phase put a pixel on a rounding tie now
and then, and there the lanes read 127 and 128: 6 pixels of 300 placements on RADV, 2 on llvmpipe,
one level each; the mosaic, whose transforms are all the identity, cannot see it. The new test holds
the lanes to one level. Either share the arithmetic that rounds differently, once it is isolated, or
state the bound where the zero is claimed. Separately, `compute_lane.rs`'s `device_with` leaves
`compute_assist` at `None`, so on a real adapter its CPU arm sends the fills the tiny atlas refuses
to the hybrid, and the comparison there is partly the compute lane against itself.

**Section 56's last sentence, measured.** ADR 1375's tiling is not redundant beside the exact fill:
a stroke of hundreds of pieces in a few pixels spends the fill's sweep bound, and untiled its rim
reads up to 184 levels too dark (`bug1743245.pdf`, all 205 such strokes); 19 corpus pages move past
a sixteenth. It stays.

## 58. The 4× thread-count residue was the comparison's, an outline's topology is read once, and the one level is the device's fused multiply-adds (ADRs 1419, 1420)

**Closed on this side.** The 176 pages that differed between one encode thread and many at 4× were
not an encoder race: the corpus gate drew the one-threaded backend only when the other had drawn, so
a frame refused by its budget — which had already committed atlas inserts — was drawn by one backend
and not the other, and every page after it met two different atlases. Drawn on both, the atlas
insert logs of the whole walk are identical and 0 of 966 pages differ; the list is held empty at
every scale. `StoredOutline::winds_two_values` is now always asked of the outline's own flattening:
a coarse placement asking first could fix an answer the outline's topology does not have.

**Section 57's ask, answered.** The one level is not the rounding — both lanes round half up the
same `f32` — but the multiply-adds before it: WGSL section 15.7.5 lets a device fuse and reassociate,
RADV fuses the transform, the edge interpolation and the trapezoid deposit, llvmpipe fewer, and the
two devices' compute lanes differ from each other on four pixels of the glyph fixture. No processor
arithmetic can match both, so `compute_lane.rs` holds glyphs to one level and says why, and
`compute.rs`'s module comment no longer claims the CPU's bytes. **The ask back**: if the lanes are
ever to be byte-equal under rotation, it is an integer rasteriser on both sides, not a rounding rule.

## 59. A clip rectangle is met as a set on every coverage lane, and two asks the corpus's last differing page reads to (ADR 1435)

**Closed on this side: section 24's product at a rectangle.** `coverage.wgsl`, `image.wgsl`,
`shading.wgsl` and `function_lane.wgsl` multiplied a mark's coverage by the clip rectangle's cell
overlap. §10.7.4 asks for "the intersection of the set of pixels defined by the clipping region
with the set of pixels for the region to be painted", and a product falls below that area wherever
both are fractional — a border rule standing on its `/BBox` edge kept 0.75² of its coverage in the
edge row (`issue19083.pdf`: 112 where the clause's value is 64). Where a lane holds both rectangles
(an axis-preserving image, an analytic coverage rectangle) they are now intersected before the cell
overlap and the area is exact; where it holds a coverage byte, the byte meets the clip by `min`,
the intersection's upper bound, which is the side "[t]he area covered by painted pixels shall
always be at least as large as the area of the original shape" states. `tests/clip_meets_a_mark_as_a_set.rs`
holds five pixels from the closed form, four of which the product drew wrong. `issue19083.pdf` now
agrees with the oracle at 1×; nothing else in the corpus moved lists.

**Ask 1 — the path lane's flattening is inscribed, and it takes area.** `issue2177.pdf` (a pattern
of small stroked rings under a shearing matrix) was read against a per-pixel reference computed
from the page's geometry. Raster is 2.05 of 255 from it per channel, 0.40 light on average; the
oracle 0.71. Re-flattening the rings' outlines at 1/256 device pixel before your encode sees them
takes raster to 0.39 of the reference and the page's mean against the oracle from 1.94 to 0.68, so
`FLATTEN_TOLERANCE = 0.25` with chords on the curve is the whole interior difference. §10.7.2 lets
you choose the tolerance; §10.7.4's sentence above says which side the remaining error goes, and an
inscribed polygon is on the other one. A tighter absolute tolerance, or chords displaced outward by
their sagitta, would each answer it; the price is yours to measure.

**Ask 2 — a residue clip still multiplies.** The same page's worst tile is where the pattern's cells
meet the circle that clips them, a path clip your encode applies as a residue multiplied into the
tile. Against the reference's intersection in that one-pixel-tall tile the oracle (`min`) is 8.5 of
255 heavy and raster 7.2 light. `min` is the bound this side draws with; whether a residue can carry
enough to do better is the open question.

**Ask 1, answered on quorra's side (ADR 1443).** A flat piece is no longer one chord: it is two, from
its start through the midpoint of its two inner control points to its end. From the piece's start the
area between a cubic and its chord is `(3/20)·(p1×p2 + p1×p3 + 2·p2×p3)`, which with the controls at the
thirds of the chord is exactly the triangle through `(p1 + p2)/2`; elsewhere it misses by a second-order
term that each halving shrinks. It is a halving of a sum, so the compute lane runs the same statement
and the frames stay byte-equal. Measured on circles against their closed form, per unit of rim: the one
chord was 19.7 levels light at every radius past six pixels; one chord at 1/16 px is 4.9 light at
twice the vertices; a tangent or control polygon is 6.6–10 heavy; the two chords are 0.04 or less at
twice the vertices, and 2.0–2.9 per pixel against 19.7. Round joins and caps take the same shape: their
chords go in pairs that meet at radius `r·(a/2)/sin(a/2)` on the pair's bisector, which encloses its
sector, at the vertex count they had. `issue2177.pdf` against the geometry's own reference is 0.197 of
255 on raster (0.644 on your side), and the page agrees with your oracle at 1×; of the 645 pages whose
frame moved at 1×, 599 came toward your oracle and the 13 that left it are glyph pages whose ink came
toward the set (`pr12564` 60238 → 60424 against about 60420 by 8×; yours 60408). The price is 6% of a
text page's instructions and 50% of `issue14415.pdf`'s, whose strokes bend tighter than their
half-width; a coarser stroke test would give that back but reaches a stroker hairpin defect (ADR 1443).

**Ask 2, answered on quorra's side (ADR 1444): the residue meets a mark by `min`.** A byte says how
much of a pixel and not where, and of the functions of two coverages never below their intersection,
`min` is the least — the same reading your ADR 1435 took for the rectangle. On a 64-gon clipping a
lattice of small rectangles, over the pixels where both are fractional, the product missed the closed
form by 15.4 levels on average and on both sides (44 below to 43 above); `min` is 22 above and never
below. On `issue2177.pdf`'s tile (32, 224) the flattening was the cause — raster 7.42 → 1.09 of the
reference with the product kept — and `min` then reads 1.35, a quarter level heavier. `image.wgsl`'s
residue takes `min` too. The exact answer — `S ∩ C` walked edge by edge in the rim pixels where both
are fractional — needs the clip's polylines kept beside its region, and is not built.

**And ADR 1431's slivers are gone.** A cut through a vertex another piece holds one `f32` ulp away left
needle fragments of either sign; a fragment whose mean width is below the spacing of `f32` at its own
coordinates is now dropped, and no piece of a tiling is wound against the rest.

**ADR 1443's hairpin, answered (ADR 1455): a point inside a curve is no corner.** The wedge on
`inks.pdf` at 4× under a coarser stroke test was a miter join — the stroke's own style — at a point the
flattening of one cubic added, where the curve turns 124° between a 0.8-px chord and a 2.8-px one. The
miter was correct for two segments at that angle (ratio 2.1, under the default limit of 10); what was
wrong is a join there at all, since §8.4.3.4 makes join styles "significant only at points where
consecutive segments of a path connect at an angle", and a curve is one segment. Such points now take
the round join, which is §8.4.3.2's set round them; 36 pages moved at 1×, none further from the
geometry by the ink ladder. The coarser stroke flattening that exposed it is still declined, now on its
own merits: on stroked rings against the annulus it takes the rim error from 2–3.4 levels a pixel to
8.7. And the exact residue meet is priced, not built (ADR 1456): 13 340 pixels of the whole corpus at 1×
have both coverages fractional, and `min` can be off by at most 2 275 pixels' worth of area across all
of them; it needs the mark's polylines at the fan-out's commit and the clip's beside its region.

## 60. Section 43 answered on this side: a group resolved after it composites is a frame of its own (ADR 1471), and a target past the side limit is tiles (ADR 1472)

**Section 43's three asks are withdrawn as blockers.** Every group they concern is isolated, and
§11.4.5 composites an isolated group onto "a fully transparent initial backdrop", so its result
depends only on its own elements. `render-raster` now draws such a group's elements as a separate
`Device::render` into a readback, on the same device and caches. It resolves the result with
`pdf_render`'s shared arithmetic (the pair, the curve, the cube, or `SoftMask::values` for the
mask's `Y`) and places it back as a `MeshSpec` at the target's origin, filled through `Paint::Mesh`
inside a `GroupSpec` carrying the group's alpha, blend, clip and mask, or as the body of a
`MaskKind::Alpha`. `REFUSED_BEFORE_THE_SCENE` is empty, and all four of its pages agree at 1× and
4×. The vocabulary section 43 described would still be the better construction: it costs no
second frame, and it would survive a view change where a device-pixel raster does not. It is now
an optimisation, not a hole.

**One measurement for you, from the page that left.** `bug1721218_reduced.pdf` (612 × 792) costs
about 3.7 s of `encode: geometry` per frame on every coverage lane. That is 14 192 outlines and
122 940 segments, mostly 3 518 shadings each under its own clip (`W n` then `sh`), against 84 ms
on the CPU backend. Drawing the group as a plain group pays the same, so the cost is in the
geometry phase on this content, not in the new construction. Repro:
`ZOOM_FRAME_ENCODE_PHASES=1 cargo run --release -p render-raster --example zoom_frame --
doc/pdf.js/test/pdfs/bug1721218_reduced.pdf 1 1 1`.

**And section 44's whole-page target.** `issue19517.pdf` at 12 608 × 16 806 is no longer an ask:
`QuorraRasterizer::render` draws a target past `Limits::max_target_size` as whole-pixel
translations in tiles of 4 096 and stitches them, and the page agrees with the oracle.

## 61. A residue clip meets a mark by the area of their intersection (ADR 1467), and equal tangents are no corner (ADR 1468)

**Section 59's ask 2, finished on this side.** Where a mark's coverage and its residue clip's are both
fractional in a pixel, raster now draws the area of the two sets' intersection, computed from both
sets' edges under each one's rule, rather than `min` of the bytes; `min` stays wherever one set holds
the other and on the image lane. On the 64-gon fixture and a stroked variant every pixel is within one
rounding of the closed form, on the fan-out and the walk alike, at any thread count. At 1× it lowers
43 066 corpus pixels by 23 levels on average; nine pages' frames move, eight of them a little further
from your oracle (at most `bug1721218_reduced.pdf` 0.0054 → 0.0147), which is the direction expected
of an oracle that meets two bytes. None crosses the gate.

**And a join between segments that meet along one tangent is round** — the four cubics of a circle,
a curve continued by a line along its tangent — since §8.4.3.4 makes join styles significant only
"at points where consecutive segments of a path connect at an angle". Twelve pages moved at 1×, all
equal to your oracle to four places.

**One measurement for you.** `bug1721218_reduced.pdf` spends 97% of its 3.7 s frame flattening and
rasterising residue chains per mark: each of its 3 518 clipped shadings arrives under its own clip id
for one of two clipping paths, so raster's region cache (keyed by id) never sees a repeat. Keying that
cache by the chain's content on this side was tried and did not recover the time, for a reason not yet
established (ADR 1467 section 3); it is raster's to find.

## 62. `bug1721218_reduced.pdf`'s residue cost found and mostly removed (ADR 1479); an axis-preserving image meets its residue as a set (ADR 1480)

**Section 60 and 61's measurement, answered.** The page arrives as two own-space frames, each one
encoder. In each there are 3 515 residue chains, all distinct by id and by content, so keying
the region cache by content found nothing to share. The cost was one chain of 111 677 points,
which 3 025 shadings ask for over two-pixel tiles. Its region was declined because it costs
more bytes than those tiles, so each ask flattened the chain again and filled every edge.
Raster now keeps a residue link's flattening per frame by `(outline, transform bits)`. From
its second use it also lists the edges by device row, so a small tile reads only the edges
that reach its rows, in the plain walk's order. Nothing your oracle compares moves: the
change is byte-identical by construction and by corpus digest. The page goes from 7.2 s to
about 0.56 s. What is left is mostly the per-tile fill and the exact meet; admitting the
region would reach 0.39 s, but it moves bytes by one level on rare pixels (ADR 0049), so it
is not taken.

**The image lane, which ADR 1467 left on `min`.** An image whose placement keeps the axes is a
rectangle. Where that rectangle and a residue clip both cut a pixel, the pixel now holds
their intersection's area. An oblique image is still painted pixel by pixel, by whether each
centre is inside it, and `min` meets that set exactly. Building the image fixture also found
a defect: a horizontal edge running across a pixel did not bound a band in the exact meet, so
it can now move a path's rim pixel too.

## 63. A clip's residue is the same byte whichever region asks, so admitting a region is a price (ADR 1491); an oblique image's edge is its area (ADR 1492)

**Why admitting `bug1721218_reduced.pdf`'s region moved bytes (section 62).** Every pixel the
region crop and the per-tile fill disagree on was measured against the set's area from
`area_in_pixel`, and against an independent `f64` integral. The two agree with each other. On the
page there were three such pixels in 185 196 asks, and each one's area lies within 4·10⁻⁵ of a
level's half: 65.500037, 135.500024 and 59.500014 levels. The crop was off from the rounded area at
all three and the tile at two. Two tiles over the same pixel also disagreed with each other. So
neither construction is wrong by geometry; `f32` cannot decide those pixels. Raster now fills a
clip's residue, and only that, in `f64` from the same `f32` points. A mark keeps `f32`, because the
compute lane's bytes are the CPU lane's. After the change, every one of the 185 196 asks equals the
rounded area, and a tile is the crop of its region on all 2.9 million probe pixels. With that, which
side of the admission rule a chain falls on moves nothing, and the rule is priced by work: a fill
pays its bytes plus sixteen bytes per row piece of every edge in its rows. A last lever counts the
exact meet's winding into a pixel from whichever side holds fewer partial edges. That changes no
byte, since windings are integers. On the page, callgrind over one frame pair falls from 18.47 G
to 9.51 G instructions, and the zoom step from 514 to 274 ms at load 9; your backend takes 84 ms.
The digest is unchanged. On your corpus the `f64` residue moves no page at 1×, and at 4× it moves
eight pages, all equal to your oracle to four places. The priced rule and the fewer-side count
move none.

**An oblique image's edge.** Your §10.7.4 row reads the image paragraph's edge as departure (1): a
partly covered pixel is partly painted. Raster painted an axis-preserving image that way and an
oblique one by pixel centre. Both now take the image's area in the pixel, met with the clip
rectangle and, where a residue cuts the pixel too, with the chain (ADR 1480's meet). Four pages
move at 1× on every lane, and each has an oblique image: `image-rotated-black-white-ratio.pdf`,
`issue17147.pdf`, `bug946506.pdf` and `issue19360.pdf`. At 4× it is three of those plus
`images.pdf`. All of them were already in the agree count. Each moved toward your bytes or stayed
equal: `issue17147.pdf` went 0.0321 → 0.0000, and `bug946506.pdf` 0.0928 → 0.0831. Verdicts are
unchanged, and one-versus-many is 0 throughout. `crates/render-cpu/` was not opened.

## 64. Section 52's ask 2, answered on this side: a zoom step fills only what its window samples (ADR 1493)

**What the step's transfer was.** On a step to 2× each image at a new factor was reduced again,
whole, from its full samples; the reduced raster was premultiplied on one thread after that; and
the texture was uploaded whole. The photograph needs no reduction at 2×, so its step uploaded all
80 MB of its samples (12.6 ms) for a window that shows a fifth of them. Plans' step reduced four
frames whole, one after another. `issue13931.pdf` spent 3.7 ms premultiplying on one thread.

**What changed, all byte for byte.** An image's texture is still made at its grid's full size,
so the shader asks every pixel's coordinate as before. But only the 256-texel squares that a
frame's image ops can read are written: each op's corners are carried into texel space and
widened by two texels for the linear filter. A reduction is made for those cells alone. Each row
is premultiplied on the thread that reduced it. A band that is not opaque is read off
premultiplied column sums: the same sums `average_block` takes, added in another order. Released
images now also drop their reductions. Your oracle's `Image::area_averaged` is unchanged. Raster's
window and translucent constructions are held to it by tests, and partial fills are held to whole
fills by `tests/an_image_is_filled_where_it_is_sampled.rs`.

| page, step | before | after | bytes |
|---|---|---|---|
| photograph | 13.72 (transfer 10.81) | **3.24 (1.30)** | 80 087 104 → 6 553 664 |
| Plans | 24.44 (15.68) | **15.31 (6.80)** | 16 982 600 → 13 595 208 |
| `issue13931.pdf` | 9.14 (7.81) | **6.17 (4.95)** | unchanged |
| `images.pdf` | 11.52 (7.28) | **9.95 (4.95)** | unchanged |

Milliseconds, `frame_budget`, pinned, one sitting at load 3.0–3.4. The photograph's turn also
falls, 46.28 → 31.88 (transfer 13.27 → 1.86), because that turn's window shows a third of it.

**The device route, priced again.** On the photograph's step there is no reduction to move, and
the upload is now the window's 6.5 MB. A mip chain would make the step frame differ from your
§10.7.4 reduction. That frame is the one left on screen when the sharp pass is off or declined, so
the chain is not built. On the two pages whose window shows each image almost whole, the step's
transfer is still the reduction at the new factor: about 17 instructions per sample, scalar on
the baseline target.

## 65. `bug1721218_reduced.pdf`'s second render meets nothing again, and a sweep past its budget skips its sort (ADR 1517)

**Where the repeated asks were.** ADR 1503 counted 59% of the page's meet asks as repeats of a
pixel under another mark, and proposed keeping a clip's side of a pixel for one frame. Counted per
render, the repeats are elsewhere. Your four-component group is drawn as two frames of the same
elements (your ADR 1471): chromatic and black. Each is a render of its own. All of the black
render's 6 769 meets ask exactly what the chromatic render asked. Inside one render only 14% of
asks repeat. The black frame also uploads its clips again: the big clip is outline 17 in one
render and outline 14 208 in the other.

**What changed, byte for byte.** The device keeps each render's met residue tiles until the end
of the next render. They are keyed by what the meet reads: the mark's tile, rule and polylines,
and the chain's segments under their device transforms. A chain's content is compared whole once
a render and named by a number that never names other content. A meet whose bytes the frame's
edge budget could have decided is not kept. Every black-render meet now hits.

Separately, the topology sweep's sort of 111 k boxes used to end with the sweep past its budget.
That outcome is now counted before the sort, exactly.

| `zoom_frame` pair, one thread | before | after |
|---|---:|---:|
| `encode_scene` | 4.17 G | 2.61 G |
| `meet_residue` | 3.53 G | 1.79 G |
| `Topology::of` | 0.29 G | 0.09 G |

The 1.25× step on the GPU lane goes from 193.1 to **147.6 ms**, pinned minima of 3 × 5 interleaved
on exported trees. That is within twice your CPU backend's 84 ms. Corpus digests: 0 pages moved
on three lanes at 1× and 4×.

**One thing your side could take further.** The black frame still fills every mark the chromatic
frame filled, about 0.2 G a pair, and it still rebuilds the group residue for the big clip.
Drawing the two halves as one frame with two outputs would remove that. So would a scene that
names the black half's marks by the chromatic half's outlines. Either is a decision of yours under
ADR 1471.

## 66. The black frame of `bug1721218_reduced.pdf`'s group takes its tiles, its region and its clips from the chromatic frame (ADR 1529)

**One frame with two outputs was not built, and why.** Your ADR 1471 draws the four-component
group as two renders because a frame holds three components and an alpha. §11.3.3 composites per
component, so two renders of the same geometry are exact. The conversion out is per pixel over all
four, through a grid, so it runs once, after both. A render with four channels would be exact too,
but the device has no such target. So the second render stays, and it now shares what is not a
colour.

**What changed, byte for byte.** The device keeps each render's finished coverage tiles, filled
and met, for one more render. The key is the tile, the rule, the polylines and the chain's number
(section 65), compared word for word. It also keeps each chain's region with the price it was
admitted at. The black render asks the same admission and is handed the same bytes. On your side,
the frames of one group state their clips by one set of uploaded outlines, so the black frame
uploads none. The step's uploads go from 14 147 to 7 074.

| black render of the 1.25× frame, one thread | before | after |
|---|---:|---:|
| the render | 0.443 G | 0.249 G |
| `encode_scene` | 0.281 G | 0.111 G |
| `plan_group_residue` | 0.091 G | 0.000 G |

The 1.25× step on the GPU lane goes from 148.2 to **136.2 ms**, and the 1× frame from 153.1 to
145.4. Both are pinned minima of 3 × 5, interleaved on exported trees. Your CPU backend, re-taken
the same way through `zoom_frame`'s new `ZOOM_FRAME_BACKEND=cpu`, reads 47.2 and 56.3 ms. The old
84 ms was an unpinned figure, so the step is 2.4× and not within 2×. Corpus digests: 0 pages moved
on three lanes at 1× and 4×.

**What is left is mostly ours.** Each render spends 0.115 G building bind groups and recording
passes for 3 518 clipped shadings. The chromatic render's exact meet is 0.80 G. An encode that
leaves colours out, replayed with the black half's colours, would save the black walk's last
13 ms. That needs our encode to stop writing colours into instances as it walks.

## 67. `bug1721218_reduced.pdf`'s zoom step is inside twice your CPU backend (ADR 1555)

**Where the time was, by the clock and not the count.** By instructions the two things left after
section 66 were the same size: 0.23 G filling 3 515 small clip regions on the walk's thread and
0.24 G in the two renders' pass recording. By the clock they were not. Skipping every small
region's fill outright (a probe arm, wrong bytes) saved about 4.5 ms of the step, and making the
regions on other threads ahead of the walk saved 1.6 ms, so that is not kept. Building the passes'
bind groups took 9 to 10 ms of each render.

**What changed, byte for byte.** A shading quad made a uniform buffer and a bind group of its
own: 3 583 of each a render. A pass now lays every shading quad's 176 bytes into one buffer, makes
one bind group per paint and mask, and draws each quad at its own dynamic offset. Your page has five
ramps a render and no mask, so a render makes one buffer and five groups. The image and function
quads are unchanged. Corpus digests: 0 pages moved on three lanes at 1× and 4×.

| `zoom_frame`, GPU lane | before | after | your CPU backend |
|---|---:|---:|---:|
| the 1× frame | 116.0 ms | 89.2 ms | 47.0 ms |
| the 1.25× step | 108.4 ms | **79.2 ms** | 56.0 ms |

Pinned minima of 4 × 5, interleaved on exported trees, the CPU backend in the same sitting. **The
step is 1.41× the CPU backend.** On your table the step row reads 84.44 ms against 117.04, and the
turn 161.26 against 188.79.

## 68. `bug1721218_reduced.pdf`'s 1× frame samples its ramps beside each other (ADR 1567)

**Where the 1× frame's time was, beside the step's.** The 1× frame is the step plus what a first
sight of the group pays: the paint textures of 132 ramps, 67 for the chromatic frame and 65 for the
black, 7 ms of the frame's own thread, of which sampling the tables was 5.4 to 6.4 ms and a third of
those instructions `roundf`, a library call on the baseline target; and the outlines handed over
the first time, about 4.5 ms. By the clock the residue regions are the larger lever — answering
every region as a full tile (a probe arm, wrong bytes) took the frame from 88–92 to 59–60 ms — but
what of them can be moved off the walk's thread is section 67's made-ahead regions, 1.6 ms, and the
rest is each dot's own exact fill.

**What changed, byte for byte.** A ramp's table is walked with a cursor over its stops rather than
a scan per texel, and each component rounded by truncation and its fraction, which is `round`'s
answer for every value a component can take. A frame's new ramps are sampled beside each other on
up to its encode threads and made into textures in the order you named them. Corpus digests: 0
pages moved on three lanes at 1× and 4×.

| `zoom_frame`, GPU lane | before | after | your CPU backend |
|---|---:|---:|---:|
| the 1× frame | 85.2 ms | **81.5 ms** | 47.5 ms |
| the 1.25× step | 78.8 ms | 77.7 ms | 56.2 ms |

Pinned minima of 4 × 5, interleaved on exported trees, the CPU backend in the same sitting. **The
1× frame is 1.72× the CPU backend**, from 1.79×; the step is 1.38×. On your table the turn row
reads 159.23 ms, its `scene` 86.62 from 89.52.

## 69. `bug1721218_reduced.pdf`'s exact meets are measured from the two convex polygons (ADR 1582)

**Where the 1× frame's residue time is, counted.** The page's 3 515 regions are single-dot clips
under shadings that cover their whole tile, so they are filled and met by `min`; its exact meets
are another 3 256 a frame, each a radial shading's disc of 33 points under one clip of 3 014 dots,
about 11 400 pixels cut by both, at 45 000 instructions a pixel. The dots are 3 280 distinct shapes
(your producer writes each in page coordinates to 0.001 pt), not one under many translations, and
each is four cubics, not a circle — so neither a memo by sub-pixel phase nor a circle's closed form
is exact here. The region fills are at their floor: a polygon's own measure of a dot's coverage
was a fifth quicker than the fill, and not byte-identical by construction.

**What changed, byte for byte.** Where the mark is one convex polygon and the clip is, inside the
tile, convex subpaths whose boxes stand apart, the meet's area in each pixel is the intersection
polygon cut to the pixel and measured by the shoelace — on the frame's helpers, after the walk has
made everything the general meet reads, so a meet that is not convex is met as before. 6 444 of the
zoom pair's 6 512 meets take it. Corpus digests: 0 pages moved on three lanes at 1× and 4×.

| `zoom_frame`, GPU lane | before | after | your CPU backend |
|---|---:|---:|---:|
| the 1× frame | 81.3 ms | **79.5 ms** | 47.3 ms |
| the 1.25× step | 78.4 ms | 77.2 ms | 56.2 ms |

Pinned minima of 4 × 5, interleaved on exported trees, the CPU backend in the same sitting. **The
1× frame is 1.68× the CPU backend**, from 1.72×; the step is 1.37×. On your table the turn row
reads 154.59 ms, its `scene` 82.83 from 87.30. A step's `CommandEncoder::finish` (2.9 ms over its
three renders) and poll (3.0) are its 3 583 draws a render and the device drawing them; an
instanced shading draw and walking the black frame while the chromatic one draws are priced in ADR
1583 and not built.

## 70. `bug1721218_reduced.pdf`'s backdrops are copied by transfers, and composites apart share a pass (ADRs 1630, 1631)

**Where the 1× frame's passes were, counted.** The turn recorded 193 render passes: 59 of them
copied a composite's backdrop out of its accumulator through `blit.wgsl`, each a pass, a uniform
buffer and a bind group, and 35 drew a composite in a pass of its own, 22 of them only so that the
next child's copy could read what they wrote — where the two rectangles stand apart and it reads
nothing they wrote.
Adding `COPY_SRC | COPY_DST` to every layer texture, which a transfer needs, costs nothing RADV
shows: allocation, the first pass, a later pass and a sampling pass read the same to 0.1 µs, and
the same host instructions to 0.3%.

**What changed, byte for byte.** A backdrop with a source is `copy_texture_to_texture` of the
child's rectangle into a texture exactly its size — the blit's rectangle, copied without
conversion, behind the barriers `wgpu` puts between a pass and a transfer — and a composite waits
past the next child, the two drawn in one pass, where their rectangles meet nowhere and the bytes
the wait keeps alive fit under the peak the frame budget already priced, so no frame is refused
where it was drawn. 136 passes with the transfers, 114 with both. Corpus digests: 0 pages moved on
three lanes at 1× and 4×.

| `zoom_frame`, GPU lane | before | after | your CPU backend |
|---|---:|---:|---:|
| the 1× frame | 77.6 ms | **75.1 ms** | 47.6 ms |
| the 1.25× step | 75.4 ms | 73.8 ms | 56.9 ms |

Pinned minima of 8 × 5, interleaved on exported trees, the CPU backend in the same sitting. **The
1× frame is 1.58× the CPU backend**, from 1.63× in this sitting; the step is 1.30×, from 1.33×.
Every interleaved pair of the change read quicker than the tree before it. On your table the turn
row reads 149.10 ms, its `scene` 78.91 from 80.88; the step 81.61 from 83.05.
