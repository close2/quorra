# Shapes that still disappear

Status: **items 1 and 3 closed (ADR 0226), their diagonal residual closed (ADR 0268), the boundary
itself — a rule *exactly* one device pixel wide — closed with ADR 0285, the cap a substitute
does not draw closed with ADR 0290 along with §8.5.3.2's dot, which nobody had measured, and item 6
— §8.4.3.5's mitre drawn as a bevel — closed with ADR 0398, where the prediction that it would take
three strokers was wrong on measurement and one was; item 2 is
fixed as far as any corpus document exercises it (ADR 0213) and its general case is unwitnessed;
item 4, the same subclause's clipping paragraph, is **paid for a fill and for a stroke** — the clip
chain composes as
a set intersection on **both** backends since ADR 0280 and quorra's own ADR 0030, and since ADR 0355
a *clipping region* meets a filled mark's own coverage by `min` on this backend rather than by a
product, since ADR 0363 a clip standing *beside* a soft mask does too, and since ADR 0535 a
**stroke's** does, by drawing it as the fill of its own outline with the library's own stroker.**
What is left of it on this backend is **nothing owed**: an image's edge is paid and has a witness,
and a group whose opacity is below 1.0 is a documented choice under §10.7.1's NOTE rather than a
debt (ADR 1348) — and the two backends that still multiply; and what is left of the file is two marks abutting — which item 2
had only across a cell's box edge, measured in its general form on a document the project owner
reported (ADR 0308). **It is not a defect of this
program**, and item 5 says on what evidence. **What an eight-bit raster does to a mark whose ink is
under one of its levels was this file's standing question and is answered** (ADR 0419): the standard
states a floor of one whole device pixel for the *aliased* algorithm and none at all for the
anti-aliased one §10.7.1's NOTE permits instead, beyond "no shape ever disappears" — which this tree
meets at the very bottom of the range. **One of the two marks that were left
there is paid** — §8.5.3.2's dot, on all three rasterisers, by stating it as the device pixel the
clause's own flooring identifies rather than as a circle no placement lets a raster hold (ADR 0420)
— and the other, the body of a sub-pixel rule on `render-raster`, is paid by the processor's
own construction (ADR 5270).
**And a seventh comes from the other end of the same sentence**: this file is about marks the coverage quantum *loses*, and item 7 is what the same
quantum does to a mark it keeps — an edge's coverage rounded to a quarter on `render-cpu` alone
(ADR 0474), **paid for the shape §10.7.4's own closed form covers** (ADR 0476).
**Item 8 is the largest loss this file ever held and its refusal half is paid** (ADR 0482): a mark
under a matrix with no inverse cost the whole page on all three backends, and now costs itself and
is reported by name. §10.7.4's own mark for a shape a *transform* collapsed is built for a solid
fill and a solid stroke, along a page axis or across it (ADRs 1348, 1360); a mark carried onto a
single point is the pixel under it (ADR 2330).
Priority: 11
Corpus: 5 known witnesses for items 1-7; 4 crawled documents and 1 of `format-corpus`' for item 8,
all of them in `doc/checks/fixed-documents.toml` or named in ADR 0482
Clauses: §10.7.4, §8.4.3.3 and §8.5.3.2 for the marks that are `O(w²)`, §8.4.3.5 for item 6,
§8.5.4 for item 4,
§11.3.7.3 for item 5 and §8.3.4 for item 8 — see `_scan-conversion.md`
Code: `crates/pdf-render/src/paint.rs`'s `paint_space` (item 8's condition, for all three
backends), `crates/pdf-render/src/sub_pixel.rs`, `crates/pdf-render/src/mitre.rs`,
`crates/render-cpu/src/stroke.rs` (item 4's `draw_stroked_outline`),
`crates/render-cpu/src/scan.rs` (item 4's composition),
`crates/render-cpu/tests/all/clip_intersection.rs` (item 4's identity, for a fill and for a stroke) and
`crates/pdf-model/examples/coincident_edge_probe.rs` (item 4's instrument: one rectangle stated
twice, eight ways, so that a composition still taking a product is a printed row) and
`crates/render-cpu/tests/all/group_clip_intersection.rs` (item 4's gate for the group blit, which also
pins that a group whose alpha is *not* its shape still gets the product),
`crates/pdf-model/src/content.rs`'s `tile`, `crates/pdf-render/src/repeat.rs`,
`crates/render-raster/examples/sub_pixel_marks.rs` and
`crates/pdf-model/examples/sub_pixel_width_census.rs` (the two instruments: what a backend does
with a mark, and what a page's own marks are),
`crates/render-raster/tests/sub_pixel_coverage.rs` (the gate, on **both** backends since 389),
`crates/render-raster/tests/mitre_limit.rs` (item 6's gate, on **all three**),
`crates/render-raster/examples/mitre_ladder.rs` and
`crates/pdf-model/examples/long_mitre_census.rs` (item 6's two instruments),
`crates/render-raster/tests/abutting_marks.rs` and `crates/pdf-model/examples/uncovered_share.rs`
(item 5's gate and its instrument — the gate's fourth scene is §11.6.2's discriminator),
`crates/pdf-render/src/edge.rs`'s `device_rectangles` and `DeviceRectangles::share_a_device_pixel`,
`crates/render-cpu/src/fill.rs`'s `rectangular_mark`, `crates/render-cpu/src/scan.rs`'s `Exact`,
`fill_rectangles`, `intersected` and `mask_shared_rectangles`,
`crates/render-cpu/tests/all/edge_coverage.rs` and
`crates/pdf-model/examples/rectangular_path_census.rs` (item 7's remainder, its gate and its
instrument),
`crates/render-raster/examples/edge_coverage_ladder.rs` and
`crates/pdf-model/examples/compare_rasters.rs` (item 7's two instruments),
`crates/render-raster/tests/singular_transform.rs` and
`crates/pdf-model/examples/singular_transform_census.rs` (item 8's gate and its instrument)

What is left beside §10.7.4's
"no shape ever disappears" for a fill with *no* area (ADR 0154) and for a redundant pattern-cell
clip, which are closed (ADR 0155). All three are the same sentence one step along, and none of them is the
anti-aliasing departure.

## 1 and 3. A stroke or a fill thinner than the rasteriser's coverage quantum — **closed**

Both were `render-cpu`'s alone, and both are paid (ADR 0226). `tiny-skia`'s scan converter supersamples four
times per pixel row and takes each sub-row's sample at its centre, so a fill under an eighth of a
pixel crossed no sample line and vanished; and its painter drew a stroke under a pixel wide as a
hairline smeared symmetrically about the path, so one within half a pixel of the raster's edge lost
the half of its smear that fell outside.

`pdf_render::sub_pixel_bands` draws an axis-aligned rectangle thinner than a device pixel as the
whole pixel line it lies in, at the coverage its own area there implies, and a sub-pixel stroke on a
straight axis-aligned rule is converted to the fill of its own outline first. Both backends
answer within one level of 255 of the shape's own area at every thickness measured, and
`tests/sub_pixel_coverage.rs` gates **both** against the area rather than against each other. The
before/after ladders, the cost, and every declined case are in ADR 0226.

Two consequences worth keeping here:

- **The oracle was the backend being accused.** `render-raster/tests/corpus.rs` calls a difference
  between the two backends quorra's by construction, so on a page of sub-pixel line work the render
  carrying the right ink was the one on trial. That gate went 914 agree / 42 differ to **920 / 36**,
  and `issue16038.pdf` — a page whose whole subject is a 0.53-pixel rule — moved **6.5359 → 1.8563**.
- **The rule takes a promotion away as often as it gives a mark back.** At 0.9 of a pixel
  `tiny-skia` rounded a rectangle up to a whole row, 11% heavy; `issue8125.pdf` page 1 left the
  oracle's contradicted list because of that half rather than the disappearing half.

### The residual they left — a rule that is not axis-aligned — **closed, and it was a different defect**

ADR 0226 named `22060_A1_01_Plans.pdf` as the witness and priced the answer as "a coverage span per
scanline rather than one rectangle per pixel line, which is a scan converter of our own". Measured
rather than inherited, **both halves of that sentence are wrong** (ADR 0268):

- **A diagonal does not disappear, and cannot.** A band lying between two of `tiny-skia`'s sample
  lines vanishes; a band that is *not parallel* to them crosses one every `1/(4 tan θ)` pixels of
  its length. A filled sliver 0.05 of a pixel thick reads 9.47 to 10.23 of its own 10 at every angle
  from 5° to 60°, where the axis-aligned one read **0** before ADR 0226. So a diagonal **fill** is
  owed nothing and is left alone.
- **What was failing was the other guarantee**, and only for a stroke: "[t]he area covered by
  painted pixels shall always be at least as large as the area of the original shape".
  `tiny-skia`'s hairline lays one pixel down per step along the line's **longer device axis**, so it
  carried `cos θ` of the rule's area — 3.4% short at 15°, 13.4% at 30° and **29.3% at 45°**, at
  every thickness under a pixel rather than only near the quantum.
- **And it needed no scan converter.** §10.7.4's own construction for a mark too thin to measure is
  a run of *whole pixels*, so the substitute is the same rule stroked one device pixel wide with the
  width it gave up carried in the paint's alpha — `pdf_render::substitute_width`, and §11.3.7.1's
  licence is the one ADR 0226 already used. Ink is then the shape's area at every angle.
- **`22060_A1_01_Plans.pdf` was never the witness.** Its page one is **72 sampled images** with a
  combined device footprint six times the raster, 24 fills and 40 strokes, of which 26 are
  sub-pixel and 98% of their length lies within 5° of a device axis — the hairline dropped **0.3%**
  of it. The page moved +0.06% and that is the correct answer. Its line work is §10.7.4's *image*
  paragraph and ADR 0025's area averaging; `oracle.rs` and `_scan-conversion.md` said "all strokes
  under a pixel wide" and have been corrected.
- **The real witness is `issue11473.pdf`**, whose three diagonal hatch swatches are `0.3985 w`
  strokes inside a §8.7.3 tiling cell: ink **0.6768 → 0.7566** where the two-ladder limit for the
  page is 0.752 to 0.760. Ten per cent under the geometry to on it.

## The rule that is **exactly** one device pixel wide — **closed (ADR 0285)**

Found by the same instrument in the session that closed the residual above, and paid in the round
after this file was last written. `at_or_under_the_quantum` is the comparison, `<` became `<=`, and
three things had to be settled with it: the *exact* construction stays strictly under the quantum
because snapping a one-pixel rule onto a row would be §10.7.5's stroke adjustment without `/SA`
(ADR 0208); the **cap comes back** at the quantum, because ADR 0268's `width / style.width`
overstatement is exactly 1 there; and the `0 w` stroke follows the rule rather than keeping the
hairline — §10.7.4's exemption is a `may`, §8.4.3.2's "1 device pixel wide" is a `shall`, and what
decides between the two readings is that `pdf_render::Stroke::device_width` resolves a zero width
in the shared crate so that both backends draw one mark.

**The whole corpus gate is byte-identical with the exemption in and with it out**, so the choice is
recorded as a choice. The reference oracle did not move a single verdict; step 7's ink sweep moved
31 rows up and none into the negative tail; the cross-backend gate cost two pages, at bounds this
project chose. What it fixed:

```text
  a 200-unit rule, one device pixel wide, total ink against its own 200
                    hairline (today)   the fill of the same outline
    30 degrees            173.20                  199.73
    45 degrees            141.42                  177.44
```

**−29.3% at 45°, on every `1 w` stroke at the page's own scale**, which is a large share of every
technical drawing in the corpus, and it is a `shall` rather than a preference: §10.7.4's rule about
painted area "applies both to fill operations and to strokes with non-zero width". It broke under
the clause's binary model too — a 45° band of width 1 and length `L` has area `L` and the hairline
paints `L/√2` pixels — so the finding does not rest on this tree's anti-aliasing departure.

**The 45° knife edge is `tiny-skia`'s and survives the fix.** The plain fill of a one-device-pixel
band at exactly 45° reads 177.44 of its own 200, because that converter quantises the band's
per-row run to quarter pixels. 177.44 is much better than 141.42 and it is not the geometry; the
gate's `TURNED_TOLERANCE` is set by it.

**And the ladder that set it was reading the substitute through a second approximation**
(ADR 0418). This construction carries a rule's given-up width in
the paint's **alpha**, so anything that biases the alpha's arithmetic biases a thin mark's ink in
proportion to how thin it is; `tiny-skia`'s low-precision raster pipeline was doing exactly that,
rounding a division by 255 *up* twice per pixel. At 45° the ladder read −0.2% at 0.05 of a pixel and
−8.5% at 0.1 where the wider rungs read a flat −11.3%: the bias very nearly cancelled the knife edge
and at the thinnest rung cancelled it outright. With the high-precision pipeline the column is
**−16.8%, −11.3%, −9.9%, −11.3%, −11.3%, −2.7%** and `TURNED_TOLERANCE` is 20%. Nothing about the
substitute moved; what moved is that the ladder measures it. **A residual flat in the width is a
scan converter's quantum; one that shrinks to nothing as the mark thins is an instrument.**

**And one thing this cost that no gate would have shown**: `zero_area_fill.rs`'s placement of
`50.3` put the stroke's band 0.1 of a pixel off its row at scale 2, which is *below* `tiny-skia`'s
quarter-row sample quantum, so the snapped fill and the unsnapped band came back byte-identical and
the test failed with both constructions correct. A test must be placed off the rasteriser's own
sample grid and not merely off the pixel boundary. ADR 0285 §"the test that had to move".

## The cap ADR 0268 did not draw — **closed (ADR 0290), the dot with it, and the dot again (ADR 0420)**

ADR 0268's substitute was the stroke's **swept body**, butt-capped, because a cap's area goes as
the square of the width where the body's goes with it: widening by `k` multiplies the cap by `k²`
where the body's alpha divides by `k` once. The answer is the missing factor rather than the
missing mark — `pdf_render::enlarged_mark` states any such mark at the substitute's width with an
alpha of `(w / W)²` — and Table 53's projecting caps lie *outside* the butt-capped body, so
`pdf_render::sub_pixel_caps` is a second, disjoint mark whose ink adds rather than a wider stroke
whose ink would be overstated by `W / w`.

**The same measurement found a mark nobody had looked at**: §8.5.3.2's dot, "a filled circle centred
at the single point", is `π w² / 4` and vanished outright at 0.1 and 0.2 of a device pixel — silent,
ungated and unwitnessed. It takes the same substitution, as does a zero-length dash's mark.

### What is left of it: an eight-bit raster's own floor — **the reading is settled (ADR 0419), two marks are left**

**The clauses this item rests on state no floor for an anti-aliasing device** (ADR 0419), so this
item is not "what an eight-bit raster does" as an open question. What it is is two measured residuals with a reason
apiece.

The reading, in three sentences and with the ladders in ADR 0419. §8.4.3.2's one-device-pixel
`shall` is about a width of **zero**; about a positive sub-pixel width the same subclause is
permissive — "[t]he actual line width achieved can differ from the requested width by as much as 2
device pixels" — and points at §10.7.5. §10.7.5 states the references' floor outright and conditions
it on stroke adjustment, whose Table 51 initial value is `false`, and `issue12295.pdf` states no
`/SA`, no `/ExtGState` and no `/GS`. §10.7.4's floor is one whole device pixel and belongs to the
**aliased** algorithm — `pdftoppm -aa no`, `gs -dGraphicsAlphaBits=1` and `mutool draw -A 0` all
answer exactly 1.02 of ink at every sub-pixel width on the same ladder, agreeing about the clause —
and for the anti-aliased algorithm §10.7.1's NOTE permits instead, the only unconditional
requirement left is that no shape ever disappears. With anti-aliasing on the four references floor
at **four different device-pixel widths**: `poppler` and `hayro` 1.0, `mupdf` 0.2, `ghostscript`
0.27. That is not one convention; it is four choices where the clause is silent, and `hayro`'s
source calls its own "as required by the PDF specification" while exempting text, patterns and
Type 3 glyphs from it.

**What was ours, and is paid.** Our column was the straight line through the origin at both
resolutions and it *reached zero* — a 200-unit rule at 0.002 and 0.001 of a device pixel drew no ink
at all, on both backends, at 0° and 30°. Every construction in `pdf_render::sub_pixel` carries a
mark's given-up area in the paint's **alpha**, and an alpha is eight bits, so each has a second
floor below the coverage quantum ADR 0226 answered. `pdf_render::expressible_coverage` states a
positive coverage under one level *at* one level — the one place the raster's depth is named — and
it reaches all three coverages: `SubPixelBand::coverage`, `EnlargedMark::coverage` and the turned
body's `style.width / width`, which `render-cpu` had been computing itself (trap 2). No document on
this disk is a witness: `sub_pixel_width_census` over 1005 first pages of every corpus here puts the
thinnest stated sub-pixel stroke at **0.05 of a device pixel**, and the three documents that can
reach the floor at all — `issue12810.pdf`, `issue13211.pdf`, `issue14117.pdf` — move by 0.00001 of a
level, 0.0000 and nothing at scale 1 and are byte-identical at 4×.

**What is left, each with what it needs:**

- ~~**`render-raster` still loses a sub-pixel *rule***, at 0.002 and 0.001 on an axis and at 0.001
  turned.~~ **Paid (ADR 5270).** `render-raster` takes the processor's widen-and-scale-the-alpha
  construction for a body under `pdf_render::unmeasurable_width`, its caps as marks of their own,
  and `sub_pixel_coverage.rs` holds both backends to it. A raster line states its exact area and
  was the route that lost it, so `thin_line` declines such a body. A scene kept across views keeps
  the thinnest body it measured and is rebuilt wherever another view could take it under one level.
  Unwitnessed still: nothing on this disk states a width that reaches it.
- ~~**§8.5.3.2's dot is worse than ADR 0290 recorded, and the alpha floor does not recover it.**~~
  **Closed (ADR 0420), and the diagnosis above was half wrong.** The alpha did survive: at 0.1 of a
  device pixel it is 2.55 levels. What took the mark was **placement**, which is the thing §10.7.4's
  second sentence is about — the same dot drawn on a pixel's *centre* landed with the geometry's own
  ink and on a pixel's *corner* landed with none, because a circle one device pixel across covers
  `π/4` of a pixel at the first and `π/16` at the second, and a quarter of 2.55 levels rounds away.
  So it was never "the raster's rounding takes the mark a second time" in general; it was one
  placement in four.

  The answer is the one shape whose coverage is not a fraction, and §10.7.4 identifies it: "let i =
  floor( x ) and j = floor( y ). The pixel that contains this point is the one identified as ( i,
  j )". `pdf_render::point_mark` states such a mark as that pixel, at the coverage its own area
  implies, as soon as the widened form can put no level into any of the at most nine pixels it can
  be divided between. **It is not the snapping ADR 0208 declines**: the ink is the mark's own area
  rather than a whole pixel's, and the pixel is the one the mark's own centre is in, so no
  coordinate moves to a grid line — what is given up is the mark's shape *within* one pixel. Total
  ink is the mark's own area on both sides of the boundary, so the two constructions differ about
  where the ink is and not about how much.

  **All three rasterisers needed it and all three take it**: the processor and quorra drew nothing
  at 0.1 and below, and vello drew half the area at 0.2 and nothing under it — which is why the
  decision is in `pdf-render` and why `sub_pixel_coverage.rs` and `headless_gpu.rs` both gate it
  now. Unwitnessed: 97 dots over 7 of 1242 corpus and specification first pages, the thinnest at
  **0.36** of a device pixel, and 30 zero-length dashes on one document at 0.5030.
- **§8.4.3.3's cap was deliberately *not* moved to that construction, and the reason is a
  distinction rather than an omission.** A cap is stated at the end of a body that lands — a
  0.1366-pixel rule's body is 35 levels — so the shape §10.7.4 forbids from disappearing does not,
  and what a cap loses is a share of one mark's ink rather than the mark. §8.5.3.2's dot is the
  whole mark, which is why it is the one that had to move. Concentrating a cap into the endpoint's
  pixel would also have to answer how it composites with the body's own substitute, which abuts it
  — the "one draw rather than two" the paragraph below prices — and that is a round of its own with
  `issue12295.pdf`'s 65 859 strokes as its measurement.

- **And the page below, which is the conclusion rather than a shortfall.**

`issue12295.pdf` is the witness and the residual is the *raster's*. All 65 859 of its sub-pixel
strokes are 0.1366 of a device pixel wide (`pdf-model/examples/sub_pixel_width_census`), so their
caps are 2170.93 device pixels of geometry — 1.14 levels of 255 over the page — and the page's ink
rose by **0.133**. A cap at that width is 0.0073 of a pixel of ink spread over the few pixels its
substitute covers, about **half a level of 255 each**, and half a level is what an eight-bit raster
rounds away. The mark no longer disappears, which is the clause's requirement; what lands is what
the raster can hold.

**What would recover the rest is one draw rather than two**: the cap's coverage *added* into the
body's own mark instead of composited beside it at its own alpha, so that one deposit of 40 levels
is made where two of 35 and half a level are made now. It needs the subpath's arc length — a
flattening for a curve — and a second construction for a path with joins, where one alpha cannot be
right for every subpath. It would also take back most of what this cost: **+146.8% of the
rasteriser's instructions on that page** (21.30e9 → 52.57e9 over 20 rasterisations), against +0.19%
on an ordinary page of text, and the profile says it is the second `scan::fill` per stroke rather
than the geometry.

A thin shape that is not a rectangle at all — a sliver of a triangle, a glyph stem — is declined
deliberately and permanently for the *exact* substitution: its cross-section is not constant along
its length, so a single coverage across a pixel line would be worse than what the rasteriser already
does. ADR 0226 argues it, and small text is the case that makes it a rule rather than a caution.
ADR 0268's substitute does not touch a fill at all, so it does not reopen the question.

## 4. A clip boundary that falls where another clip boundary already fell — **the chain is paid, and so is a fill's own coverage**

**Found by ADR 0279 and half taken by ADR 0280.** It is the same clause's *other* paragraph — the
one about clipping:

> For clipping, the clipping region consists of the set of pixels that would be included by a fill
> operation. Subsequent painting operations shall affect a region that is the intersection of the set
> of pixels defined by the clipping region with the set of pixels for the region to be painted.

A clipping region is a **set of pixels**, and §8.5.4 says what that does to a value: "[t]he effective
shape is the intersection of the object's intrinsic shape with the clipping path; the source shape
value shall be 0.0 outside this intersection." A clip zeroes what is outside it and is silent about
what is inside it. This tree multiplied instead, in *two* places — `MaskCache::build` composing a
chain, and `tiny-skia`'s `fill_path` composing the finished mask with the mark's own coverage.

### What was paid: the chain

`scan::mask_intersect` takes the smaller of the two coverages. The ladder — one page, the whole page
filled, under **n** `W n` clips of the same rectangle whose left edge lands at device 113.386 at 8× —
went from each rung being the one above it halved to flat:

```text
  coincident boundaries      1       2       3       4       5       6
  before                 0.5020  0.2510  0.1255  0.0627  0.0314  0.0157
  after                  0.5020  0.5020  0.5020  0.5020  0.5020  0.5020
```

`min` is exact where two boundaries coincide or nest, and where two unrelated ones share a pixel it
is never *below* the product, so it never moves further from the clause. It cost +0.19% of the
rasteriser on a page of text and **bought 8.75%** on the corpus's heaviest clip page, because the
scratch mask is allocated once per chain rather than once per link. Every oracle verdict, the
corpus's counts, both text gates and quorra's 917/35/5/17 are unmoved; 22 of 1794 per-page lines
moved in the third decimal place and none changed verdict.

### What was paid next: a fill's own coverage — **ADR 0355**

**The witness is `issue21346.pdf`**, which states the same device rectangle six times over — a
`W n`, three `/BBox` clips under §8.10.1 step c), the mark's own path and the mask group's — and its
edge has gone **0.041 → 0.163 → 0.306** of the mark, where departure (1) would give 0.827 and the
clause gives 1.000. `poppler` and `ghostscript` give 1.000, `mupdf` 0.755, `hayro` 0.327; the page
stays `CONTRADICTED_COINCIDENT_CLIP_EDGES` in `oracle.rs`, its failing similarity 0.9734 → 0.9781 →
**0.9846** against a bound of 0.9900.

**The price ADR 0280 wrote for this was wrong, in ADR 0268's direction.** It said reaching the mark
meant "not handing the mask to the library at all — rasterising coverage into a buffer of this
backend's own, composing with `min`, and blitting — which is this backend's own blitter". All three
steps are already public API on `tiny-skia`: `Mask::fill_path` is the buffer, `PixmapMut::fill_rect`
through that mask over the whole device pixels the mark reaches is the blit, and the composition is
a `min` between them. No scan converter and no blitter of ours. It costs +1.21% of the rasteriser on
a page of text and +5.54% on the corpus's heaviest clip page — and **+54% before one reused coverage
buffer replaced one allocation per mark**, which is the part worth remembering: `tiny-skia` takes a
mask only at the pixmap's own size, so a per-mark allocation is a band's worth of zeroing per mark.

**The corpus population is not the witness's.** It is a §12.5.5 widget appearance whose border rule
sits on the `/BBox` §8.10.1 step c) clips it by — `bug1844576.pdf`, `bug1844583.pdf`,
`issue16473.pdf`, `issue18823.pdf`, `multiline.pdf`, `textfields.pdf` — which is the same finding
`render-raster`'s differing list wrote about `issue21068.pdf` when a *redundant* clip came off its
comb separators.

### What was paid after that: a clip *beside* a soft mask — **ADR 0363**

The fold `MaskCache::combine` performs is one buffer, and the standard states the two in an order
the fold destroyed. §8.5.4 intersects the clipping path with the object's **own** shape — "[t]he
effective shape is the intersection of the object's intrinsic shape with the clipping path" — and
§11.3.7.2 then multiplies the mask shape into what comes out: "[t]he three shape inputs shall be
multiplied together, producing an intermediate value called the source shape". So
`fₛ = (fⱼ ∩ C) · fₘ` and not `fⱼ · (C · fₘ)`.

The cache keeps the soft mask's rows beside the product, and the composition needs nothing else,
because multiplication by a non-negative value distributes over a minimum: `min(M, C)·S =
min(M·S, C·S) = min(M·S, P)`. Rounding is monotone too, so the eight-bit form is *exact* rather
than bounded. The ladder, a half-plane at device 2.25 under a coincident clip and a mask of 128:
the mark's own 192, the mask alone 96, the product taken as a value **72**, the composition **96**.

**No corpus page can tell the two apart, and the population is why.** Over the 974 first pages:
120 commands take a clip and a soft mask together, 27 of them are fills reaching the composition,
14 decline because the clip is already a set under the mark, and **13 compose** — over
`bug1703683_page2_reduced.pdf`, `bug1721218_reduced.pdf`, `issue16287.pdf`, `issue17069.pdf` and
`issue18032.pdf`, whose rasters are byte-identical before and after at scale 1 and at 4×. The two
compositions part only where `M` *and* `C` are both fractional in one pixel, and at all thirteen
the mark is whole where the clip is not.

### What is left of item 4, each with what it needs

- ~~**A stroke's coverage.**~~ **Paid (ADR 0535), and the price this bullet quoted was wrong in
  ADR 0476's direction.** It said composing here meant "choosing between duplicating the library's
  stroker and contradicting its hairline". The first half does not exist: `tiny_skia::Path::stroke`
  and `tiny_skia::Path::dash` are public, are the same `PathStroker` and the same dasher
  `stroke_path` calls, and that method's own non-hairline branch is exactly the two of them followed
  by a non-zero `fill_path`. `render_cpu::draw_stroked_outline` performs them one call earlier so
  that `scan::fill` composes the result — the move `draw_long_mitres` had already made for
  §8.4.3.5's paths since ADR 0398, and `draw_rule_as_bands` and `draw_rule_at_one_pixel` for
  §10.7.4's sub-pixel substitutions before that. So three of the four constructions this backend
  draws a stroke with were already fills, and the fourth is now the same.

  The second half was answered by **moving the boundary rather than crossing it**, which is trap 2
  and is the finding worth keeping: `tiny-skia` chooses its hairline in `treat_as_hairline`, by
  mapping the width along the transform's two basis vectors and comparing `fast_len` against 1,
  where `pdf_render::thinnest_line` is the linear part's larger singular value. The two agree for
  every similarity transform — which is what a page transform is — and part by up to a factor of √2
  under a shear, so **a boundary the library was choosing for one backend is a boundary neither
  backend had chosen**. At or under `thinnest_line` §10.7.4's substitutions own the mark; above it
  the stroke's own outline does; the library's hairline is reached only where
  `carries_coverage_as_alpha` has already withdrawn every substitution, which is `scan::intersected`'s
  own first decline as well.

  **And a second thing fell out, because a stroke's mark is now a fill's mark**: a butt-capped
  straight rule along a device axis outlines to one axis-aligned rectangle, so ADR 0476's exact
  coverage applies to it and did not before. That is item 7's debt paid for the shape item 7's own
  closed form covers, reached from the other end. `a_stroke_and_the_fill_of_its_outline_are_one_mark`
  in `clip_intersection.rs` is what says the two operators state one mark; it read **three levels
  apart** before this and is the scene that would catch a stroker spelling the rectangle
  differently.

  What it cost, `callgrind_rasterise` under `RAYON_NUM_THREADS=1` over five rasterisations:
  −0.002% on the specification's page 101, −0.008% on its page 6, −0.000% on `colors.pdf` page 1,
  −0.001% on `22060_A1_01_Plans.pdf`, **+0.044%** on `issue12295.pdf` — whose 65 859 sub-pixel
  strokes all *decline* the new branch, so that column is the predicate on its own. It is a
  call-for-call substitution of the library's own two steps, which is why there is nothing to pay.

  **It has no dependency on item 5**, which was the first question asked of it, and the reason is
  worth stating: `Path::stroke` produces **one** path filled **once** under the non-zero rule, which
  is what `stroke_path` does with it anyway, so no mark is split into several and no seam is created.
  Item 7's remainder is the one with that dependency, and only for a path stating several rectangles.
- ~~**An image's edge**, which is `draw_pixmap`'s and is the library's own path.~~ **Paid, and the
  bullet was stale** (ADR 1348): `draw_image` fills its unit square through `scan::fill`, whose
  composable clip meets the mark's coverage by `min` like every fill's.
  `render-cpu/tests/all/image_clip_intersection.rs` is the witness: an edge covering 0.502 of its column
  reads 0.502 under a clip sharing it that cuts the image's other side, where a product reads 0.255.
- **A group's raster, which ADR 0355 recorded as *not owed* and which is owed.** That ADR argued
  "what a group's buffer carries at a pixel is §11.4.5's group alpha rather than one mark's
  coverage, so there is no second shape here"; §8.5.4's own third sentence answers it — the shape
  of a transparency group is "defined as the union of the shapes of its constituent objects" and
  "shall be influenced both by the clipping path in effect when each of the objects is painted and
  by the one in effect at the time the group's results are painted onto its backdrop". A group has
  a shape and the clip at the blit intersects it. What is true is narrower: **this backend's group
  buffer carries alpha, which is shape times opacity** (§11.3.7.1), and the two coincide only where
  every element's opacity is 1 — §11.6.4.2's default, which `ca`, `CA` and a nested soft mask make
  false.

  **This bullet used to price the answer at "a shape channel beside a group's raster, which nothing
  in this tree carries today", and that was one price quoted for two cases** (ADR 0492). Where the
  group's opacity *is* 1.0 everywhere the shape is already in the raster, so the price is **one
  boolean on the command and one linear pass over the band** — no channel, no second buffer, no
  second render. `pdf_render::Command::Group::alpha_is_shape` is that boolean, answered in
  `pdf-model` because only the interpreter knows §11.6.4.3's `/AIS` reading, and
  `render_cpu::scan::intersect_group` is the pass. **Paid on `render-cpu` for an isolated group**;
  the ladder below is the eighth rung moving and the
  other seven staying.

  The re-derivation's other half is that **the layers already held the shape**: `pdf-model`'s
  `shape_without_the_mask_and_the_constants` has built a command that draws a *group's* shape since
  ADR 0234 — "a group's shape is the union of its elements'" — `Command::Shaped` carries one
  through the display list, and `render-cpu` draws one in `encode_shaped`. So the general case is a
  second render of the group's content into a band-sized mask rather than a new mechanism, and it
  stays a documented choice rather than a debt (ADR 1348): the clipping paragraph intersects
  *sets of pixels*, and under the clause's own aliased rule a clip and a shape are each 0 or 1 at a
  pixel, where a product is the intersection; the two part only at a boundary pixel departure (1)
  gives a fraction, and how two fractions compose is scan conversion, which §10.7.1's NOTE leaves to
  the implementation — "Different implementations can perform scan conversion in different ways".
  `min` is chosen where the shape is at hand; a group's alpha is shape times opacity, and below 1.0
  the shape is not in it. No document has been shown to need the second render.

  **And it is where `issue21346.pdf`'s next factor actually is**, which is the correction below.

### Which composition is still a product — a ladder, and its eighth rung

**This item put to a document it built itself.** `crates/pdf-model/examples/coincident_edge_probe` is one 40 × 40
page holding one black fill of `[10 10 30 30.504]`, so a single device row holds the shape's edge at
coverage 0.504, restated a second time four ways and each of those with and without §11.6.5.2's
luminosity soft mask whose `/BC` is white — a mask worth 1.0 at every pixel, which cannot change
what any pixel should be and does change which composition the mark goes through:

```text
  restated as     no soft mask     soft mask       and in 662, before ADR 0492
  fill alone            0.5059        0.5059          0.5059  0.5059
  W n clip              0.5059        0.5059          0.5059  0.5059
  form /BBox            0.5059        0.5059          0.5059  0.5059
  group /BBox           0.5059        0.5059          0.5059  0.2549
```

(0.5059 rather than 0.5040 is one eight-bit level; 0.2549 is `0.504²` to four digits.)

**Seven of the eight gave the edge its own coverage and the eighth squared it**, which was the group
blit and nothing else — so of the three bullets above, the stroke and the image edge have no
witness on this construction at all and the group's raster has a two-factor one. The reason it took
this long to find a small witness is §11.4.4's NOTE 5: a group is flattened away unless a soft mask
is in force, so `draw_group`'s blit is only *reached* when there is a mask beside it, and every
probe anybody would write without one goes down the flattened path where ADR 0355 already pays.

**`issue7891_bc1.pdf` page 1 is the corpus witness for it**, and a cleaner one than `issue21346.pdf`:
object 16 is a form XObject whose `/Group` is a transparency group and whose `/BBox` is exactly the
rectangle its content fills, under a `/SMask`, so exactly two statements of one rectangle were
multiplied. Its two boundary rows are covered 0.504 and 0.456 and this tree painted them 0.2549 and
0.2079; they now read **0.5059 and 0.4549**. That page is `CONTRADICTED_TIGHT_CONSENSUS` in
`oracle.rs` before and after, which is what 662 predicted: the two rows are 0.0197 of a distance of
0.1721 from the nearer voting reference, so paying this moves the page toward the bound and past
neither.

**No gate in this tree can see the change, and that is a fact about the gates.** Measured both ways
by disabling the composition and re-running: the oracle's verdicts
are identical, the cross-backend gate is identical to the name and the mean, and step 7's ink sweep
moves four rows of 786 — all upward, 0.003 to 0.013 of 255, negative tail byte-identical. The
instrument that can see it is the probe.

### The witness's residual is not where ADR 0355 said it was

ADR 0355 wrote that the witness's mark "carries a soft mask *and* a clip … so what arrives at
`scan::fill` is a `Clip::Value`". **Nothing on that page arrives at `scan::fill` that way**
(ADR 0363). Instrumented, page one takes the clip-and-mask pair exactly twice and both consumers
are a *group's* plain blit; the only two marks reaching the composition are clipping regions with
no mask at all. Its similarity is 0.9846 with the change and without it.

With the group's raster meeting the clip as a set instead of by the product — the identity's own
answer, since that page's group lies inside its clip — device column 14 of row 89 goes
`(240, 245, 249)` to `(227, 237, 244)` against an interior of `(206, 223, 235)`: **0.306 → 0.571**
of the mark, where departure (1) gives 0.827 and the clause 1.000. The construction measured is
`min(group alpha, clip)` with the blit then carrying no mask — alpha standing in for the shape it
is not, which is the same approximation the item above says has to go away. So the group blit is one of the
remaining factors and not the last of them, and a round taking it owes the ladder again.

**The witness is off the oracle's contradicted list, and not by any of the above.** ADR 0476 changed *how finely each surviving factor is measured* rather
than how many there are: every one of the page's seven statements is the same axis-aligned device
rectangle whose edge falls at device 14.173, so each was worth `tiny-skia`'s quarter — 0.75 — where
its own coverage is 0.827. Measuring a rectangular fill and a rectangular clip region exactly took
device column 14 from `(240, 245, 249)` to `(232, 240, 246)`, **0.306 → 0.469** of the mark, and the
page agrees. The two edges stand in the ratio `(0.75/0.827)^4.4`, so **four to five factors are
still products** and everything above is still owed; what changed is that the page is no longer the
list's witness for it. **The group blit is taken and the ladder is 0.469 → 0.694**:
device column 14 of row 89 goes `(232, 240, 246)` to `(221, 233, 241)` against the same interior, so
`0.827^4.0` became `0.827^1.9` — about two of the page's factors paid and about two left.

Two things bound any attempt at the rest:

- **`min` is not exact for boundaries that merely share a pixel**, only for ones that coincide or
  nest. What is exact is intersecting the *paths* and rasterising once.
- ~~**`render-raster` still multiplies its chain**, inside the graphics library, so the two backends
  now compose clips by two different rules.~~ **Answered: quorra takes `min` there too** (its ADR
  0030, `doc/QUORRA_FEEDBACK.md` §18), reached from §8.5.4's own sentence rather than from this
  tree's reading of it — the graphics state holds *one* clipping path, so rasterising each link
  separately is a convenience and nothing in the standard composes two fractional coverages. **No
  gate could see it before and none can see it now**: product chain, `min` chain and `min` chain
  with a `min` mark all give 915 / 37 / 5 over the 957 pages, with no per-page line moving. Both
  sides still multiply where the clip meets the **mark**, and quorra records that as a choice with
  the same reason this file gives — two unrelated boundaries in one pixel are the common case, and
  only a conflation-free rasteriser answers the clause. **This tree stopped multiplying there for a
  *fill* in ADR 0355, and quorra stopped at a clip *rectangle* in ADR 1435** — two rectangles are
  intersected outright and a coverage byte meets one by `min` — so the two part at the mark only
  where the clip is a residue, which `doc/QUORRA_FEEDBACK.md` section 59's second ask carries.

  **And they part at the group blit too since ADR 0492, at no cost to the gate at all** — 933 agree /
  22 differ before and after, the same names and the same means. Neither of the other two backends
  *can* take it, which is where the composite is rather than a choice: `render-raster` hands a group
  to `raster_scene::GroupSpec` and the library multiplies the clip into one weight in
  `composite.wgsl`, and `render-gpu` hands it to Vello with the clip already open as a stack of
  layers. `doc/QUORRA_FEEDBACK.md` section 36 is that ask, and it asks for the flag plus a `min`
  rather than for a shape channel.

## 2. Two marks that abut across a cell's box edge without repeating

**The witness is closed and this is what is left of the item.** `issue16038.pdf`'s second square drew a rule its cell states on *both* box edges, so
Table 74's clip halved it and the two halves composited as `1 − (1−a)(1−b)` rather than adding —
0.1159 against the geometry's 0.1333. The two statements are one mark of the tiling, a whole
`/YStep` apart, and §11.6.2 forbids compositing portions of one object; folding them to the one
mark they describe puts the right square within 1% of the left at every scale (ADR 0213).

Three things that were written here and are worth keeping:

- **Removing the clip alone is not the answer.** It draws the rule twice at full width, which is
  what `mupdf` does and what makes its two squares differ by a factor of 1.63.
- **The NOTE that looks like the answer is not one.** §11.6.7's NOTE 2 recommends treating all
  tiles as a single transparency group against "artifacts due to multiple marking of pixels along
  the boundaries between adjacent tiles", and `tile` builds that group. Compositing inside a group is still compositing; the loss was
  *inside* it. (The note is §11.6.7's, not §8.7.3.1's; ADR 0827.)
- **The general case is still open, and no page in the corpus names it.** Two *different* marks
  hanging out of opposite edges of the box and meeting at the boundary: the clipped pair is then
  the right set of points, there is no repeat to fold, and joining them would mean either a
  coverage buffer per tiling or a boolean intersection of path against box — the second of which
  would bake a flattening resolution into a display list that has none. `repeated_subpaths`
  refuses the case by name: the fold's condition is that the mark's lattice copy reaching into the
  box is itself stated. What is left over is a seam one boundary pixel wide, which is what this
  item was about all along; `issue16038.pdf` was the family's only witness and its figure repeats,
  so the residual is *unwitnessed* rather than measured-and-left.

There is also a residual on the *witness*, which is not this and is smaller: both squares sit 1.5%
to 3% under the geometry at 2× and 4×, and that is the rules' **ends** abutting column by column —
the same seam one axis over, over one pixel column per three rather than the whole length of every
rule. It is `AMBIGUOUS_TILING_CELL_CLIP`'s own last paragraph.

## 5. Two marks that abut anywhere — **witnessed, measured, and ours after all** (ADR 0308, corrected by ADR 0582)

Item 2 above is this one inside a tiling cell, and the *unwitnessed general case* it hands on is
narrower than what a document actually does. **The project owner reported a witness**: a 50 MB Inkscape geological cross-section whose page is
one 148 MB content stream of **58 003 `f` operators, 2 868 970 curve segments, 57 413 colour
changes and no clipping path at all**. A dark green frame rule runs under it, and the owner's
screenshot shows the rule shining through the polygons drawn over it — and disappearing when the
page is magnified.

It reproduces exactly, and the mark either side of it is stated: the rule is two stroked
rectangles sharing a coincident edge (user x 1329.8279 and 1329.914, display-list commands 1 and
2), and the polygons over it are ordinary opaque fills three to seven device pixels across at page
scale. Result shape is the *union* of the backdrop's and the source's, "an 'inverted
multiplication' -a multiplication with the inputs and outputs complemented", so two marks each
covering half a boundary pixel unite to three quarters of it and a quarter of whatever lies beneath
survives. Four marks covering a quarter each leave `0.75⁴`, and *n* of them rise towards `1/e`:
**the seam gets worse the more pieces a drawing states its region in**, which is why a
cross-section of 58 003 polygons is where it is seen and a page of text is not.

### **This item said "the seam is what §11.3.7.3 states" and that was wrong** (ADR 0582)

ADR 0308's sentence was "the seam is not a deviation from the model — it is the model, applied to
the fractional shape §11.3.7.2's NOTE 1 says anti-aliasing produces"; the clauses that say where
the model's values live answer it. **The
model states no seam anywhere**, and four sentences settle it:

- §11.2, a `shall`: "Two scalar quantities called shape and opacity mediate compositing of an
  object with its backdrop. Conceptually, for each object, these quantities shall be defined at
  every point in the plane". §11.3.7.1 repeats it — "computed for every point on the page".
- §11.6.4.2, on what the value *is* at a point: for a path or a glyph "the shape shall always be
  1.0 inside and 0.0 outside the path". Two-valued, per point.
- So §11.3.7.3's union is a function of point values, and at every point of two abutting marks one
  of the two shapes is 1.0. **The union is 1.0 across the seam and nothing of the backdrop
  survives.**
- §11.3.7.2's NOTE 1 is what introduces the fraction, and it is a `can` in a NOTE about what
  happens "when such objects are rasterized to device pixels" — a step the model does not contain.

The seam is therefore a **non-linear function evaluated on pixel-averaged arguments**: averaging and
union do not commute. And §11.2's own NOTE 1 names that loss by its cause, which is the sentence
worth keeping: "the transparency model does not require a PDF processor to rasterize objects
immediately or to commit to a raster representation at any time before rendering the entire stack
onto the page. This is important, since rasterization often causes significant loss of information
and precision that is best avoided during intermediate stages of the transparency computation."

So it is a *departure* — `_scan-conversion.md`'s departure (1) meeting a non-linear composition,
licensed by §10.7.1's NOTE — rather than the clause's own arithmetic, and "every rasteriser measured
has it" is evidence that every rasteriser measured commits to a raster per object. **Nothing about
the artefact, the numbers below or the price changes**; what changed is that the value the clause
defines is now written down, and the gate below is still an *upper* bound so that a rasteriser
reaching that value passes unchanged.

The numbers, all from `crates/render-raster/tests/abutting_marks.rs` and
`crates/pdf-model/examples/uncovered_share.rs`:

```text
  two opaque rectangles abutting mid-pixel, share of the backdrop still showing
    render-cpu (tiny-skia)   0.2510      Union(0.5, 0.5) leaves   0.2500
    render-raster            0.2471      four quarter-covers      0.3164
    render-gpu (vello)       0.2510        cpu 0.3137, quorra 0.3137, vello 0.3176

  the same fixture, the references
    mutool draw              0.2510
    gs -dGraphicsAlphaBits=4 0.2200
    gs, anti-aliasing off    0.0000      — §10.7.4's own aliased rule, which has no seam
    pdftoppm                 0.0000      — and this one is **not** conflation handling

  the owner's page, share of a layer under the fills still showing (interior pixels)
    1x 0.1937    2x 0.1282    4x 0.0673    8x 0.0156
```

**`poppler`'s zero is trap 9 and the control says so.** A single rectangle whose right edge lands
half way across a device pixel reads 0.498 here, 0.533 on `mupdf` and 0.467 on `gs` — and **0.000**
on `pdftoppm`, which snaps an axis-aligned rectangle to whole pixels and is therefore aliased for
exactly the shape the fixture is made of. Restate the same pair of marks with a seam that is *not*
axis-aligned and `poppler` leaks too: 1.765 device pixels over the fixture's square against ours
2.698, `mupdf`'s 2.871 and `gs`'s 1.004. Three renderers with true analytic coverage — this tree's
two, and `mupdf` — agree to a level of 255; the two that do not are the two that are not
anti-aliasing the shape.

So **nothing here is `render-raster`'s** and no feedback section is owed: the three answer 0.2471,
0.2510 and 0.2510, all inside one level of 255 of the arithmetic. (Which backend holds which of the
first two has *exchanged* since ADR 0476 made the processor's rectangle exact, and the run is where
that is read rather than this table.)

**And the seam is between two *objects*, which is now a gate rather than an argument.** The same two
rectangles stated as two subpaths of **one** `f` leave **0.0000** of the backdrop on both backends,
because §11.6.2 makes them portions of one object and one scan conversion accumulates them —
`two_portions_of_one_path_leave_none_of_the_backdrop`. That is the discriminator between this item
and item 7's remainder, and it is why the two are different clauses (ADR 0583).

### What it would take, and what that costs

Only one thing removes it: **the marks are resolved against one another before either is
composited.** Two constructions, both priced rather than taken:

- **Draw at *N*× and box-filter down.** This is what `-dGraphicsAlphaBits` is, and its 0.2200
  above is that filter's quantisation rather than conflation — it is *not* exact either. Cost is
  `N²` of the rasteriser and `N²` of the raster's memory, on the one path where this project has
  said latency is the feature. It is the cheap answer to write and the expensive one to run, and
  it would be paid on every page including the ones that do not need it.
- **A conflation-free rasteriser**, keeping each boundary pixel's marks as sub-pixel geometry
  until the pixel is finished rather than as one accumulated coverage. That is the same project
  item 4 above names for the clip that meets a mark — "this backend's own blitter" — and it has to
  answer what a blend mode and a transparency group do to a fragment list, which item 4's version
  does not.

Neither is started, and the reason is written down rather than left as a silence: **the artefact
shrinks by roughly half per doubling of the magnification and is gone by 8×**, so it is worst
exactly where a reader is looking at a whole page rather than at its detail, and both cures cost
their most on the frame where time-to-first-page is measured. A round that takes this owes the
measurement above at both ends.

## 6. A mitre the file asked for, drawn as a bevel — **closed (ADR 0398)**

Found by taking `doc/corpora/pdf-differences`' 37 documents (`doc/todo/03` §14), which carry a case
built for this: `LargeMitreLimit.pdf` and `LargeMitreLimit-Beziers.pdf` set `333 M` on a 10-unit
line at angles from 16° down to 0.343°, and the whole subject of the page is whether the mitre is
drawn to the length its own angle implies.

§8.4.3.5 states the rule and its closed form, and the NOTE the corpus's own article is about:

The first sentence reads, as Issue #154 (published on pdf-issues.pdfa.org) corrects it, *The miter
limit shall be a number greater than or equal to 1.0 and shall impose a maximum on the ratio of the
miter length to the line width* (Figure 15 is the miter length), and the next is the standard's
own words:

> When the limit is exceeded, the join is converted from a miter to a bevel.

> NOTE
>
> Very large miter lengths are allowed.

So the expected value is derivable from the specification with no reference in it: for an interior
angle φ the ratio is `1 / sin(φ/2)`, a mitre is drawn whenever that is at or below the limit, and
because the ratio spans the *whole* join — the inner crossing to the outer one — the **tip sits
`(w/2) / sin(φ/2)` from the vertex**, half the mitre length. On the witness's four-line reduction
φ = 0.68752°, the ratio is **166.676** — well inside the stated 333 — and the tip sits **833.38**
units above the join, where `mutool` and `gs` put it to the pixel.

**What was paid, and how the diagnosis changed on measurement.** This section predicted that a fix
was "three strokers rather than one", because Vello and quorra "have their own strokers with their
own thresholds". `render-raster/examples/mitre_ladder` — the instrument that did not exist when the
prediction was written — says otherwise: **both device backends draw the tip within a pixel of the
clause's arithmetic at every ratio the limit admits**, and exactly one stroker was wrong.
`tiny-skia`'s `dot_to_angle_type` classifies a join by a normals' dot product *before* the limit is
read, so its `SCALAR_NEARLY_ZERO` of `1/4096` is the ratio `1/sqrt(1/8192)` = **90.51** in disguise.

So the answer is ADR 0226's shape rather than a rule about scan conversion: `pdf_render::mitre_wedges`
states which joins §8.4.3.5 admits and where each tip goes, `render-cpu` hands the library the ratio
it cannot draw and fills the bevelled outline with the mitres appended to it in one path, and the
gate holds **all three** backends to the clause's own arithmetic rather than to each other's pixels.
The population is the number nobody had: `pdf-model/examples/long_mitre_census` finds **2 of 1441**
first pages across every corpus on this disk, both of them the witness, and none of them dashed or
under a device pixel — the two cases the construction declines.

### What is left of it: nothing — both declines are answered

- ~~**A dashed stroke.** A dash decides where a stroke still has a join and the walk is over the
  undashed path, so `pdf-render` declines rather than putting a wedge at a vertex the dasher removed.~~
  **Paid (ADR 5325)**: §8.4.3.6 says "corners within dashes shall be treated with the current line
  join style", so the walk is over the dashes. `render-cpu`'s `draw_long_mitres` cuts the pattern
  with the dasher `draw_stroked_outline` strokes with and asks `pdf_render::mitre_wedges` of the
  dashes with the pattern spent, and `print-job`'s dashed mixed-mitre outline does the same.
  `render-raster/tests/mitre_limit.rs` draws the witness's join under two patterns that keep it
  (the processor read 0.16 of the wedge's 4166.97 pixels before) and one whose gap removes it.
- ~~**A stroke at or under one device pixel.** There the library draws a hairline, which has no joins
  at all, and items 1, 3 and the cap above own that geometry.~~ **Stale, and no shape disappears
  (ADR 5374)**: since ADR 1102 the processor's boundary is one *level* of the raster, not one pixel,
  and a stroke above it is the stroker's outline with its joins. Measured at widths 0.3 to 0.9
  device pixels, ratio 166.676: the processor and raster put the wedge within 0.41% of its closed
  form and Vello within 20%, each reaching the tip. `mitre_limit.rs`'s
  `every_backend_draws_the_mitre_of_a_stroke_under_one_device_pixel` holds it. Under one level
  the stroke is §10.7.4's substitute and its wedge is under the quantum too.

It is not reported, and ADR 0398 §3 argues why: the condition would be a prediction about a
library's stroker made in the layer above it, and a report with no members costs gated pages (trap
11). What watches them is `render-raster/tests/corpus.rs` — the two backends agree about a long mitre
now, so a page where a decline mattered becomes a differing page rather than a silence.

## 7. An edge's coverage rounded to a quarter — **paid for a rectangle (ADR 0476), open elsewhere**

Items 1 and 3 are what `tiny-skia`'s coverage quantum does to a mark *thinner* than it. This is
what the same quantum does to the edge of a mark thicker than it, and it took six hundred sessions
to be asked because the page it is visible on was filed under the anti-aliasing departure's own
name.

**The measurement** (ADR 0474).
`render-raster/examples/edge_coverage_ladder` puts a rectangle's edge at every twentieth of a pixel
and reads the boundary pixel:

```text
  shape   0.05  0.10  0.15  0.25  0.35  0.40  0.60  0.65  0.85  0.90
  cpu     0.00  0.00  0.25  0.25  0.25  0.50  0.50  0.75  0.75  1.00     <- before ADR 0476
  cpu     0.05  0.10  0.15  0.25  0.35  0.40  0.60  0.65  0.85  0.90     <- after
  quorra  0.05  0.10  0.15  0.25  0.35  0.40  0.60  0.65  0.85  0.90
```

Both axes, to a level of 255 on the device and to a quarter on the processor — `tiny-skia`
supersamples four times per axis at 0.125, 0.375, 0.625 and 0.875, so an axis-aligned edge, whose
four sub-rows all see the same run, is measured four ways and answers the same one. The whole-page
form of it is `colors.pdf`, where our raster reproduced the page's closed form **with every
coverage so rounded**, to one level of 255 over 595 × 841 pixels, while `hayro`'s reproduces the
exact form to two (ADR 0474).

**Why it is a defect rather than a third departure.** The departure §10.7.1's NOTE licenses is
anti-aliasing; what this file's own `AMBIGUOUS_TILING_CELL_CLIP` reading says about it is
"anti-aliasing gives the shape's area; coming out *under* it is a defect", and an edge covering a
tenth of its pixel painted **nothing** — §10.7.4's "The area covered by painted pixels shall
always be at least as large as the area of the original shape" is the sentence, and it is the same
one items 1 and 3 were paid to honour.

### What was taken, and the price that was feared did not exist

The geometry is the clause's own and needed no rasteriser: §10.7.4 defines a pixel as a product of
two half-open intervals and gives a filled shape the same form, so an axis-aligned rectangle's
coverage of a pixel is the **product of its two one-dimensional overlaps**, exactly, at every
placement. `pdf_render::edge` states it for both backends — `device_rectangle` decides which fills
are that shape and `rectangle_coverage` is the area — and `render-cpu` uses it in two places,
which have to be one rule:

- a **fill**, handed to `tiny-skia`'s *rectangle* scan converter rather than its path one;
- a rectangular **clip region's** mask, written from the same closed form, because this subclause
  says the region "consists of the set of pixels that would be included by a fill operation".

**Measuring only the first breaks the clause.** A mark painted at its exact area under a region
still measured to a quarter differs from the same mark unclipped by 26 levels of 255, where
§10.7.4's own set identity `S ∩ C = S` says a clip containing a mark takes nothing from it;
`clip_intersection.rs` caught it inside one round of writing.

**This item priced the cure at nine `scan::fill` calls where there was one. It is one call**, and
the library already contained the nine pieces: `PixmapMut::fill_rect` walks a rectangle as one
interior run, four edges and four corners in 8.8 fixed point, with no supersampling and no alpha-run
buffer. `callgrind_rasterise`, `RAYON_NUM_THREADS=1`, twenty repeats, two passes agreeing to 0.001%:

```text
  ISO 32000-2 p101 (text)      5,420,405,148 -> 5,396,982,320   -0.43%
  ISO 32000-2 p6   (one page-wide clip, 303 runs)
                               3,993,290,492 -> 3,608,520,927   -9.64%
  colors.pdf p1    (16 rectangles)
                               1,758,375,215 -> 1,617,776,872   -7.99%
```

Cheaper on all three, most on the clip-heavy page, because a page-wide rectangular clip stops being
a supersampled path fill. **The de-optimisation this item was afraid of is a speed-up**, and the
reason is worth keeping: the cost was priced as nine calls into a *path* converter, and the right
question was which converter, not how many calls.

### What it still owes

- ~~**Every shape that is not a single axis-aligned rectangle keeps the quantum**, where it is a
  sixteenth rather than a quarter and averages along the edge: a glyph, a curve, a diagonal, a
  stroke's outline that is not one rectangle.~~ **Paid by `render_cpu::area`** (ADR 1082), which
  measures the winding integral over each pixel exactly, and **for a path whose portions overlap
  too** (ADR 1341): a row where the winding leaves `0..=1` is measured as the filled set's own
  boundary, and a stroker's outline with a join or a second subpath is walked whole because a thin
  one shows no sign of its overlap. `render-cpu/tests/all/overlapping_portions.rs` is two squares
  overlapping at a corner under both rules; `render-raster/examples/ink_ladder` reads
  `issue20232.pdf`, `issue6081.pdf` and `multiline.pdf` at their own 8× ink from 1× up. What is left
  is an overlap confined to pixels a path that is not an outline only partly covers, with no whole
  winding of two in its row — bounded by the overlap's own area inside the pixel under
  the non-zero rule, and by twice it under even-odd, which owes the overlap no ink at all. Settling every
  mark's rows by ADR 1347's clusters would close it and was measured: ISO 32000-2's page 101
  +114%, `issue14415.pdf` seventeen times over. The walk itself is settled one cluster of a row at
  a time and cut only where strands meet (ADR 1347). Its cost is measured step by step, and the
  exact detector that would let a row skip its clustering costs every mark more than it saves
  (ADR 1373): ADR 1359's floor stands.
- ~~**A path stating *several* rectangles**, which is deliberate and is item 5's subject — two
  rectangles drawn as two marks composite by §11.3.7.3's union, so taking them one at a time would
  trade this defect for a worse one along every seam. A round that wants it needs the seam answered
  first.~~ **Seven eighths of it paid, and the dependency did not exist** (ADR 0583). §11.3.7.3 is
  what the standard says to do with two *objects*; a path's subpaths are portions of **one**, and
  §11.6.2 is a `shall` about exactly that — "[p]ortions of an object shall not be composited with
  one another, even if they are described in a way that would seem to cause overlaps". So the
  construction this bullet was declining is *forbidden* rather than weighed against a seam, and what
  the clause leaves open is only where the portions land. `pdf_render::device_rectangles` decomposes
  such a path into disjoint device rectangles and `DeviceRectangles::share_a_device_pixel` asks the
  clause's own question; where no device pixel receives two portions, each is drawn as its own mark
  at §10.7.4's exact area, for a mark **and** for a clipping region.

  The census, before the code (trap 14) — `pdf-model/examples/rectangular_path_census`, first pages
  at scale 1, pdf.js corpus: 223 545 fills, 12 987 one rectangle, **3419 several with no shared
  pixel**, 505 several sharing one, 3084 with a rectangular subpath declined. It cost +0.074% of the
  rasteriser on a page of text and bought −0.372% to −0.531% on the pages that state the population;
  135 of 974 first pages move pixels, and **a share of them is text**, because a glyph whose outline
  is two axis-aligned rectangles — an `i`, a `"`, an `=` — is a two-subpath fill like any other.

  ~~**What is left is the sharing half**, 505 of 3924 in that corpus, and its price is *not* item 5's
  rasteriser: it is one coverage buffer per mark with the portions' areas **summed** into it and the
  paint blitted once, which is `scan::intersected`'s shape already (ADR 0355) and would cost about
  what that cost.~~ **Paid, at the price written, to the buffer** (ADR 0590). `scan::Exact::Shared` is that population as a type, `scan::intersected`
  is the buffer, and what had to change about it is one sentence: it declined wherever there was no
  clipping region to intersect, and §11.6.2 asks for the same buffer with *no clip at all*. So two
  clauses now ask for it and either is enough — which is also why `is_a_set`'s cost decline is not
  applied to a mark of this shape, that test being about the clip's arithmetic and not the mark's.

  **The summing is where the round found something 711 had not priced.** Adding each portion's
  *rounded* level is a level or two out per shared pixel, and a coverage rounded away is the whole
  subject of this item — so `scan::mask_shared_rectangles` writes each portion at its own area first,
  keeping ADR 0476's interior run, and then revisits only the pixels two footprints have in common
  and writes the total there in one addition rounded once. The pixels that costs anything on are
  bounded by the portions' shared *boundary* rather than by their area.
  `two_portions_in_one_pixel_are_summed_and_rounded_once` separates all three candidate
  constructions and the rounding with them: 153 of 255 where §11.3.7.3's union would give 130, the
  larger of the two portions 77, and the sum of their two roundings 154.

  **What it moved, and it is exactly what the census named.** `raster_digest` over the pdf.js
  corpus: **22 of 958 first pages**, every one of them a page the census had listed and no other —
  the single listed page that did not move is `issue12963.pdf`, whose three such fills land where the
  quarter and the area agree. `callgrind_rasterise`, `RAYON_NUM_THREADS=1`, twenty rasterisations:
  **+0.063%** on ISO 32000-2's page 101, which states none of the population, **−32.3%** on
  `issue8187.pdf` (a barcode, fourteen fills of which six share a pixel), **+0.95%** on
  `issue840.pdf` at 97 such fills, **−0.27%** on `issue11913.pdf` at 96 and **+0.38%** on
  `160F-2019.pdf` at 45. The +0.95% is the buffer's clear, compose and blit per fill — ADR 0355's
  own cost on the pages that ask for it — and it is written down rather than optimised, because the
  page carrying it is one of twenty-two.

  Overlapping rectangles are not decomposed — §11.6.2's sentence names that case and the two fill
  rules answer it differently — and `render_cpu::area` measures them as the set the rule declares
  inside instead (ADR 1341).
- **A rectangle is measured exactly and then still *multiplied* into its clip** for an image's edge
  and for part of a group's raster, which is item 4: what moved is what each surviving factor is
  worth, and a fill's, a stroke's and an opaque group's are no longer among them. `issue21346.pdf`'s edge went
  0.306 → 0.469 of the mark, and the two stand in the ratio `(0.75/0.827)^4.4`, so four to five of
  that page's seven statements of one rectangle are still products.
- **A fill of one rectangle and the same area stated as abutting rectangles can differ by one
  level at a pixel**: the first is the library's 8.8 fixed point, the second the closed form, and
  ADR 0476 states that level. Making the fill exact was priced at `colors.pdf` +183% through the
  coverage buffer and ISO 32000-2 page 6 +48% as nine bands (ADR 1374). The closed form's floor is
  owed per shape: a mark none of whose pixels reaches a level is lifted to one, and every other
  mark's boundary slivers are rounded to their own level (ADR 1374).
- **`colors.pdf` is still contradicted and that is the predicted outcome**, not a residue: 643
  computed that the exact form would read ssim 0.98772 and 0.98001 against bounds of 0.98862 and
  0.98402, and the gate now measures 0.9879 and 0.9802. The pages belong to
  `CONTRADICTED_TIGHT_CONSENSUS` because the pair that votes is the pair furthest from the geometry.

## 8. A paint that cannot be positioned costs the page rather than the mark — **the refusal is paid (ADR 0482); §10.7.4's own mark is built for a fill and a stroke (ADRs 1348, 1360)**

Found on the SafeDocs crawl and not by ink: `4605705.pdf`
states eight `/Contents` parts, every one a Flate stream that decodes cleanly for tens of kilobytes
and then into garbage, and among the garbage is a `cm` whose matrix has no inverse. The whole raster
was refused and the 282 commands the page did draw went with it.

**The clause is §8.3.4's third NOTE, and no code in this tree had cited it.** It is the standard's
entire statement about a matrix with no inverse:

> Not all transformations are invertible, however. For example, if a matrix contains a, b, c, and d
> elements that are all zero, all user coordinates map to the same device coordinates and there is
> no unique inverse transformation. Such noninvertible transformations are not very useful and
> generally arise from unintended operations, such as scaling by 0. Use of a noninvertible matrix
> when painting graphics objects can result in unpredictable behaviour.

Three readings come out of it and the third was the item. **The mark has no area** — "all user
coordinates map to the same device coordinates" is a statement about the geometry, and a page
transform is invertible, so a singular command transform lands the whole path on a line or a point
at every scale. **The standard states nothing further**, and it is a NOTE besides. **And it says
nothing about the page**: §6.3.2.2 asks a rendering processor for the page's contents with no
exception for one command, so the refusal the clause licenses is the mark's.

### Three backends refused, not one, and each in its own spelling

The item predicted `render-gpu`'s matching refusal and was right; it did not predict the third,
which is trap 2's shape exactly.

```text
  render-cpu     CpuRasterError::UnsupportedPaint      page_to_path inverted the command transform
  render-gpu     GpuRasterError::UnsupportedPaint      Spaces::new, the same quantity
  render-raster  QuorraRasterError::Scene(InvalidStroke)  path_width x max_stretch, which is zero
```

**`render-raster` needs no inverse at all** — it positions a paint in page space — and refused
anyway, one step along and with a different error type, which is what says the inverse was never the
point. The inverse is `tiny-skia`'s and Vello's requirement, since both apply a draw's transform to
its paint as well as to its shape. Two libraries imposing a decision on two backends is precisely a
decision neither may take.

And what the two library backends were refusing *for*: both inverted before looking at the paint,
and a `Paint::Solid` reads the result never. **Every witness measured carries a solid colour**, so
the whole population of this defect was pages refused for a quantity nobody was going to read. The
doc comment's argument — "the alternative is a gradient placed somewhere arbitrary" — was right
about a case that does not occur.

`pdf_render::paint_space` is the condition now, once, for all three, with `Command::Image` under the
same guard because it is a marking command whose unit square collapses with everything else.
`pdf_model` names what it refused on `Unsupported::NoninvertibleMatrix`, which is the answer to the
other half of the item's question: the condition is a property of the *file*, decidable from the
display list before any target exists, so it never needed to be a rasteriser's error at all.
`crates/render-raster/tests/singular_transform.rs` is the pair, on all three backends, and
`crates/pdf-model/examples/singular_transform_census` is the instrument.

### §10.7.4's mark for a shape its *transform* collapsed — **built for a fill and a stroke**

**Built for a fill (ADR 1348) and for a stroke, along a page axis or across it (ADR 1360).** The
warrant is the clause's own `shall`: §10.7.4 states its rule for a shape whose "coordinates are
mapped into device space", and §8.3.4's third NOTE is informative and states no behaviour.
`pdf_render::collapsed_by_transform` restates a fill whose matrix has rank exactly one as its points
on the line the matrix carries the plane onto, and `collapsed_stroke_by_transform` restates a stroke
as the fill of the intervals §8.4.3.2's set covers there — each connected piece of the set is one
interval, from its caps, joins and bands alone, so no stroker is asked (trap 2). Along a page axis
the restatement is in page space and `split_collapsed_fill` draws the run of whole pixels; across the
axes it is in the frame whose x-axis is the line, and the band of one device pixel is drawn.
`DisplayList::restate_collapsed_marks` applies both in `pdf_model`'s finished list.
`pdf-model/tests/scan_conversion_collapsed_by_transform.rs` holds the fill's eighty pixels, the
diagonal's `70√2`, and a stroke's image from its closed form. A mark whose image is a single
**point** is restated as that point and paints the pixel under it (ADR 2330); still refused and
counted: a paint no space positions. An image paints nothing under §10.7.4's own image rule, since a
region of no area holds no pixel centre.

How the three things this item said a round owed were answered:

- **A warrant**: §10.7.4's `shall` against a NOTE that states nothing (ADR 1348).
- **A placement**: the run of whole pixels along a page axis; across the axes, the band of one
  device pixel `collapsed.rs` already draws where the grid is turned (ADR 1360). A rank-zero
  matrix leaves a point, which paints the pixel under it (ADR 2330).
- **A witness**: `examples/singular_transform_census` over **every corpus on this disk**.
  Page one alone, 35 documents state such a mark and there are 465 985 of them, four documents
  carrying 333 327, 49 715, 39 895 and 39 895 apiece. The old sentence — "[m]ost matching pages
  state *one* such mark among thousands, and the two whose count is large are a garbage stream and
  a page whose 280 are images" — was true of the pages that had been looked at and false of the
  disk, which is `doc/habits.md`'s own subject: a claim about this tree decays, and a claim whose
  denominator was never named decays quietly. `doc/todo/03` §50 has the run.

  **What is still true is the part that decides the item**, and it is the second sentence rather
  than the first: not one document anywhere — crawl or curated corpus — states such a mark under a
  **shading**, which is the paint the refusal was argued for, so every one of the 465 985 carries a
  paint no space positions. The measurement the bullet used to rest on is in `doc/history/653-*.md`;
  `examples/singular_transform_census` prints today's.

  **Three of the 35 left the population in the same session, and none of them was one of the
  four large ones**: `batch5/pdfcpu`'s 1737 marks were fifty-seven Type 3 fonts stating
  `/FontMatrix [0.00 0 0 -0.00 0 0]`, and ADR 0914 refuses such a font on §9.2.4's `shall` before
  any glyph description runs, so those three pages state no collapsed mark at all now — 464 248 on
  32 documents afterwards, every other count unchanged to the mark. That is a different clause
  answering first rather than this item being avoided: §9.2.4 is about an entry that fails to state
  a glyph space and fires before a shape exists, §10.7.4 is about a shape that exists and lands
  between pixels, and the 32 that remain are the second kind.

And one thing the witness taught that no amount of reading would have: **`4605705.pdf`'s matrix is
of full rank.** Its `a·d` and `b·c` are `2.8e22 × 1.4e18` and `-4.3e18 × -9.2e21`, which agree to
every bit an `f32` has, so the determinant cancels to zero in the arithmetic rather than in the file.
"Singular" is a property of the computation there, and the geometry such a matrix states is not
recoverable from anything the renderer can compute about it — a second reason not to build the run of
pixels on the strength of that witness. The three well-formed witnesses are the ordinary kind, `a`
or `d` exactly zero.

## 9. A clipping path that encloses an area **and** rules a line — the union, composed or named

Status: **taken** (ADR 1231). `render-cpu` composes the union; `render-raster` and `render-gpu`
refuse it by name and the frame falls back to the backend `CLAUDE.md` keeps for that. What is left
here is the ask that would let a scene state it, which is `doc/QUORRA_FEEDBACK.md` section 51.

**What the clause requires**, in its own words and with no inference in between:

> For clipping, the clipping region consists of the set of pixels that would be included by a fill
> operation.

§8.5.4 says the same from the operator's side — "For a given path definition, the same area that
would be filled by the f operator is the area that would be used for a clip" — and a fill of a path
whose subpaths both enclose an area and collapse along one axis paints both, the second by §10.7.4's
own EXAMPLE, "[a] zero-width or zero-height rectangle paints a line 1 pixel wide". The two are
filled under two different rules, because two marks that cross would cancel to a hole under the
even-odd rule. So the region is the union of two fills. That is a requirement about the *region*,
which is why it survives however a backend happens to represent a clip.

**What is built.** `pdf_render::clip_region` returns a `ClipRegion`: `One(path, rule)` where the
union is also one fill under one rule — every subpath collapsed, or every mark clear of every
area-enclosing subpath's own rectangle — and `Union { filled, marks }` where it is not. Nothing
about the union is decided in a backend. `render-cpu` fills the first into its mask and adds the
second into it from the scratch, capped at the pixel (`scan::mask_union`); the sum rather than `max`
or the source-over `a + b − ab`, because neither is the area of the union at a pixel both fills
reach partly, and §10.7.4 states which direction to be wrong in.

**Why the other two refuse rather than approximate.** `raster_scene::SceneBuilder::clip` takes one
outline and one rule; `vello`'s `push_clip_layer` takes one path and one rule. Each has a per-pixel
route — an alpha mask group, an image composited `DestIn` — and in both a mask *multiplies into a
draw that already carries the one the document gave it*, so the clip's union and the document's soft
mask would need a third mask neither scene has a vocabulary for. Refusing keeps the cross-backend
comparison honest: the two backends draw no page rather than a different one.

**What closing it in a scene would need** is section 51's ask: a clip taking two outlines and two
rules, unioned before the chain intersects it.

**There is no corpus witness and the census that says so is calibrated** (trap 13): `clip_region`
is reached 38 267 times over the 965 first pages `raster_golden` draws and substitutes a region
**0** times, so `raster_golden` is a control here and not a witness. The union's own evidence is
`render-cpu/tests/all/zero_area_clip.rs`'s
`a_clip_that_encloses_an_area_and_rules_a_line_admits_the_union_of_both` — a square with a rule
across it, under `W n` and `W* n`, held to the fill of the same path at two scales with every edge
on a pixel boundary, and calibrated by planting the old drop, which admits 900 pixels where the fill
paints 925.
