# Which of this project's restrictions are load-bearing, and which are habit

Status: **raised by the project owner on 2026-08-10**, asking why search is single-threaded,
whether that is an over-restrictive *security* decision, which rules could be relaxed to simplify
the code or make the program faster, which are worth putting behind flags, and how much memory a
viewer may reasonably spend. This file is the audit, with each restriction's warrant separated from
its habit.
**Two of the five are settled** (ADR 0256): item 2, the
readback cache, is built with a bound and eviction, and item 4 is subsumed by it exactly as this
file predicted. The flag `--cache-text` is **declined**, with the condition that would revive it
written into its entry below. **A third is settled** (ADR 0257):
item 5's bound was not only wrong but hiding a quadratic walk, and both are fixed. **Item 1 is
measured and settled** (ADR 0260), and the measurement moved
item 3 rather than unblocking it: what is left is item 3 alone, and it is now a question about
memory rather than about a lock.
Priority: 49 — the project's own decisions, the band `43`–`48` already occupy. Nothing here is a
defect; several entries are cheap wins and one is decided outright by a number the owner supplied.
Code: `CLAUDE.md`, `doc/ui-boundary.md`, `crates/pdf-syntax/src/document.rs`,
`crates/viewer-core/src/viewer.rs`, `crates/viewer-core/src/search.rs`

## First, the question as asked: why is the search single-threaded?

**It is not a security decision, and it is not one decision.** It is two, and only the second is a
real constraint.

**1. `viewer-core` rule 4 — "no threads the core was not handed, and no blocking."** This is an
*embeddability* rule, not a security one. GTK, Qt, Win32 and AppKit all forbid touching the
interface from another thread and expect an application to return to its event loop promptly; a
core that spawned threads or blocked could not live inside one. It is also what lets the confined
worker and the C ABI drive a search with the same three verbs the window uses. **And note the
wording: "threads the core was not handed."** The rule already permits a core given a pool to use
it; what is missing is an API to hand one, not permission.

**2. The page loop is single-threaded; the work inside a page is not.** `interpret` already uses
rayon — `image.rs` bands §8.9.5's per-sample colour conversion across `rayon::current_num_threads()`
— so "single-threaded" was never true of the program, only of the loop over pages. What stops the
*loop* parallelising is neither rule: **`pdf_syntax::Document` caches parsed objects behind
`RefCell` and is therefore `!Sync`.** That is an implementation choice, not a principle, and it is
the actual blocker. Options, none free: `RwLock` or a sharded cache (lock traffic on the hottest
path in the program), or N documents in N threads (N parses, N caches — the memory the owner named).
~~**Measure the lock version before believing either.**~~ **Measured (ADR 0260), and the sentence
above is wrong in the one word that matters**: the
`RefCell`s were not *the* blocker, because **N documents in N threads needs nothing from
`pdf-syntax` and was available the whole time** — and on this machine it is the faster of the two,
1.18 s against 1.61 s over 1023 pages on 24 threads. What `!Sync` blocked was the *cheaper* of the
two in memory, not the faster one. The lock itself costs **0.021%** of a page interpretation's
instructions and nothing measurable in wall clock, so it shipped; the parallel search did not, at
625 to 966 MB of peak resident against 225. ADR 0260 has every table.

So: the honest answer is that the search is a pump for the hosts' sake, the work inside a page
already parallelises, and cross-page parallelism is not blocked by anything — it is **declined on
memory**, which is a different sentence and the one the measurement supports.

## The memory question, and the owner's own number settles one item

> "I am also not against caching text for a search (and therefore using memory), it should just not
> use too much. (1 GB is definitely too much, below 10 MB is definitely ok. Not sure how this is
> usually handled. Should a user just expect a big PDF to use more memory? Should we have
> performance flags?"

**The readback of ISO 32000-2's 1023 pages is 2.66 MB** (ADR 0250 measured it). That is inside the
owner's "definitely ok" band by a factor of four, for the largest document this project owns — so
**the readback cache ADR 0250 declined is decided, and it was declined against a bound nobody had
been given.** What it needs is a *bound with eviction*, not an absence: a cap in megabytes,
least-recently-used, stated in one place, and observable.

On the general question, the honest answer: **yes, a reader should expect a large document to cost
memory, and every viewer works that way** — but the discipline that makes it acceptable is that the
cost is *bounded and legible*, not that it is small. This tree already has the pattern in three
places: `MASK_BUDGET` (32 MB), the confined worker's address-space ceiling (4 GiB), and
`MAX_SAMPLES` (halved on measurement). A fourth for the readback is the same shape.

## The audit: what is load-bearing, what is habit

**Keep, and they are not negotiable — these are the security decisions and they are cheap:**

- **`#![forbid(unsafe_code)]` in every crate that touches PDF bytes.** It has a real cost: a priced
  `memfd` document hand-off stopped on exactly this, and it forecloses SIMD
  intrinsics. Keep it anyway — hostile input reaching `unsafe` is the failure this project cannot
  recover from, and the escape hatch already exists in the right place (`viewer-qt` and
  `viewer-ffi` lift it; neither parses a document).
- **The sandbox, and `--no-sandbox` as the flag that trades it.** Already a flag, already the safe
  default, already prints what it gave up.
- **The resource budgets** (`MAX_OPERATIONS` until ADR 1809, `MAX_LIST_BYTES` 2 GiB, `MAX_FORM_DEPTH`,
  `MAX_TILES` until ADR 0810, the decode deadline). These are what stand between a decompression bomb and the machine. A "trusted
  document" flag that lifted them is *plausible* but should be argued as a whole, not per constant.
  **What they cost is measured, over 65 944 crawled documents** (ADR 0269): 48 reach `MAX_TILES`,
  31 `MAX_OPERATIONS`, 4 `MAX_FORM_DEPTH` and 1 `MAX_STATE_DEPTH` — **84 refusals over 83
  documents, 0.127% of the web** (`7680183.pdf` reports two of them), against 0.2% of a
  sample of 4000 and 0.105% of one of 1896, so the rate is stable at three sample sizes.
  ~~What is still owed is one of the 84 read with the bound lifted in a scratch build, to
  find out whether the constant costs a mark or stops a bomb.~~ **Done for all 83** (ADR 0271),
  one process apiece with the bound lifted, and the
  answer is different for each of the four:

  | bound | the population, lifted | why it stays |
  |---|---|---|
  | `MAX_FORM_DEPTH` **64** | ~~**all four documents are cycles** — lifted to 256, all four reach 256~~ ~~True of the crawl's four and `MOZILLA`'s seven, and false of `batch2/GHOSTSCRIPT`'s sixteen: fourteen are cycles and two are finite nestings~~ **Decided (ADR 0793), and the population was the instrument's**: a tiling cell was run at `MAX_FORM_DEPTH - 1`, so lifting the constant lifted the cell's start with it and a cell holding two levels of forms reached *any* bound. At 64, with one counter in `Interpreter::run` for every kind of nested stream, **twenty-five of the twenty-seven witnesses draw whole reporting nothing** — the two real nestings among them — and `GHOSTSCRIPT-698226-0` and `700301-0` report the bound at 64 and at 256 alike, which is what a cycle is. The value is a stack figure: about 4 KiB a level for a form, 5 for a group, 9 for a Type 3 glyph under `[profile.release]` (`examples/form_depth_cost`), against the 2 MiB every thread `interpret` runs on has by default | the attack it exists for — and the cell was outside it: a pattern whose cell fills with itself overflowed the stack before ADR 0793. Unbounded recursion exhausts the *stack*, which the confined worker's 4 GiB ceiling does not see and which Rust turns into an abort rather than a report |
  | ~~`MAX_TILES` 4096~~ **retired (ADR 0810)** | all 48 terminate, 0.06–14.2 s, wanting 4104–895 500 tiles; **14 of 48 want under twice the bound** | 1 000 000 *empty* tiles interpret in 889 ms **reporting nothing** — an empty cell executes no operator, so `MAX_OPERATIONS` never sees it and this is the only bound on the loop — **and an empty cell need not be looped at all**, which is what retired the count: a cell with no marks replicated any number of times is no marks, so the loop is not entered, and every other site is a copy bounded in commands, `MAX_TILE_COPIES` |
  | `MAX_OPERATIONS` 4 M | all 31 terminate, wanting 4.1–53.6 M **lexer tokens** — the word was *operators* here and in ADR 0271 and the counter was counting tokens (ADR 0306) — 0.27–49.9 s; the worst peaks at 1.57 GB for 495 marks | **a count is not a cost** — one `sh` paints the page — so no larger number bounds the time either. The cancel does, at 0.83–1.97 ms |
  | `MAX_STATE_DEPTH` 256 | one document, wanting **337** | ISO 32000-2 §C.2's Table C.1 prints **28** as the depth a writer could rely on. 256 is nine times the standard's own figure and the document wants twelve times it |

  **And the two documents that are slow are still not among them**, which was true before this
  reading and is the shape of the answer: the bound stops the work inside the per-document budget
  rather than after it. Both slow documents were diagnosed in the same session and neither was a
  budget at all — see the new item below.
- **`Document` immutable and `interpret` a pure function of (document, view state).** This looks
  like a restriction and is actually the foundation of the test strategy: the oracle's 1794-page
  comparison means something only because interpretation is reproducible. A **cache beside** it
  breaks nothing — purity is about the answer, not about how fast it is reached.

**Relax or re-examine — each of these is habit rather than warrant:**

1. ~~**`Document`'s `!Sync`.** The blocker above. Worth one measurement round.~~ **Done**
   (ADR 0260). The five `RefCell`s are `RwLock`s, `Document` is
   `Send + Sync` with a compile-time assertion saying so, and the `loading` set is **per thread**
   rather than per document — the one hazard the swap could have introduced, since a shared set
   would answer §7.3.10's null to the second of two threads that wanted one object at one moment.
   Cost: **+0.021%** instructions through `callgrind_interpret` (2 208 807 721 → 2 209 269 060),
   **−0.14%** through `callgrind_open`, and a cold sweep inside its own spread over seven
   interleaved samples apiece. What the counter build found on the way is the part worth keeping:
   `Document::get` is asked **829 times a page** and answers 92.7% of a cold sweep from the cache —
   **and a fully warm cache is worth 5.5% of the wall clock**, so the object cache is not where a
   sweep's seconds are.
2. **The readback cache.** ~~Decided by the owner's bound; needs eviction and a number.~~ **Done**
   (ADR 0256): `crates/viewer-core/src/readback.rs`, 4 MiB per open
   document, least-recently-used, one constant in one place, and readable through
   `Viewer::readback_cache` and `quorra --trace=search`. A repeated document-wide sweep of ISO
   32000-2 fell from 5.45 s to **7.27 ms** and the window's from about five seconds to **0.021 s**;
   the *first* search did not move, which is the honest half of the result. It lives beside
   `interpret` rather than inside it, for the reason the "keep" list above gives: purity is about
   the answer and not about how fast it is reached, and `pdf-model` gained nothing — not a `&mut`,
   not an interior mutability, not a lifetime.
3. **Rule 4's missing half.** The rule permits a handed pool and nothing hands one. **Still open,
   and item 1 changed what it is about.** It is no longer waiting on a lock — it is waiting on a
   memory argument. `parallel_sweep` puts a 1023-page sweep at 1.61 s shared or 1.18 s per-thread
   against 6.11 s on one thread, for **625 MB or 966 MB of peak resident against 225 MB**; the
   owner's own bar is that 1 GB is definitely too much. A round taking this owes three things:
   the API that hands a pool in (and whether the core takes a `&ThreadPool` or a
   `dyn Fn(&dyn Fn())` so that a host with no rayon can supply one), **a bound on how far ahead a
   search may read**, since a search stops at the first match in document order and N threads
   reading N pages ahead throw most of it away, and the arrangement chosen with its memory named
   — shared costs less and stops scaling past eight threads; per-thread costs more and does not.
   ADR 0260 §4.
4. **`viewer-core` re-interprets a page per search step and throws the result away.** ~~Independent
   of threads: the same page interpreted for a search and then again to draw it is two
   interpretations. Item 2 subsumes it if the cache is keyed by page.~~ **Subsumed, as predicted**:
   the cache *is* keyed by page, and `settle` now puts the page it interpreted to draw into it, so
   a find bar's search no longer re-reads the page the person is looking at. The remaining half —
   the page a search *lands* on being interpreted again to draw it — cannot be subsumed, because
   drawing needs a display list and the cache deliberately holds only the readback.
5. ~~**`MAX_CHILDREN` 65 536 in `Tree::walk`**~~ — **done, and it was worse than this entry
   recorded** (ADR 0257). The bound was on *items over the whole tree* and it overshot, so the
   71 371 once written down here was the bound rather than the tree: it is
   **129 389**, and `logical_order` walks the whole tree once per page, so §14.8.2.5's reading order
   for any page of ISO 32000-2 was a prefix. Two things were wrong and both are fixed. The bound is
   now `MAX_ELEMENTS` at 2²⁰ — eight times that tree — separate from `MAX_CHILDREN`, which stays and
   bounds one `/K` array; and it **reports**, through `Reading::truncated`, which `logical_text` (now
   `Option<String>`) and `logical_range` refuse on rather than answering a prefix. **And the walk was
   quadratic**, its visited set a `Vec<Dictionary>` searched linearly and compared whole: keyed by
   `ObjectId` it is **16.8 s → 151 ms**. `pdf-model/tests/structure.rs` holds the count and the flag,
   which is the assertion that did not exist to be made.

## What the census left open: two bounds count the wrong quantity

**Raised by ADR 0271 and not taken there**, because neither is a constant to move — each is a
change to *what* is bounded, and both need the argument before the code.

- ~~**`MAX_TILES` bounds a count where it means to bound work.**~~ **Retired** (ADR 0810), on
  the sentence at the end of this bullet
  turned round: the empty-cell measurement said the count could not be dropped in favour of
  `MAX_OPERATIONS` *while the loop ran for an empty cell*, and a cell with no marks replicated any
  number of times is no marks, so it does not. Every other site is a copy charged before it is
  made to the page's budget and to the tiling's own — `MAX_TILE_COPIES`, 65 536 *commands*, the
  cost in its unit, sixteen times the count at a one-command cell — and only copied where the
  fill's interior reaches its cell (`pdf_render::lattice_reach`), with the prefix cut to whole rows.
  **Why a per-tiling bound survives at all was measured**: charging copies to the page's budget
  alone let `PDFIUM-1497-2.pdf`'s two largest tilings — 448 632 and 389 205 sites of a
  four-command cell — take the whole four million, starving the frame and title block after
  them, in eleven seconds and 0.9 GiB where the count drew the page in 2.2 s; the same page under
  the copies budget is 2.2 s, 0.19 GiB and every mark. ~~**What was open is one item with two
  witnesses**: `2760154.pdf` (762 930 sites) and `PDFIUM-1497-2.pdf` want more copies than any
  budget in commands can afford at a page turn, and what they want is a cell rendered *once* and
  replicated by the rasteriser — §8.7.3.1's NOTE 2's own suggestion — which is a paint the
  display list does not have and three backends would have to draw.~~ **Closed by argument and by
  measurement** (ADRs 0827 and 0828), and the
  premise went first: §8.7.3.1 has no such note. The two printed under it are Table 74's — a
  `/BBox` of zero height or width still painting one pixel, and `/XStep` and `/YStep` differing
  from the box — and the sentence about a cell "evaluated once and then replicated" is §11.6.7's
  **NOTE 1**, which says it of the *opaque* imaging model and gives it back in the transparent one
  only "in the common case in which the pattern consists entirely of objects painted with the
  Normal blend mode". `doc/todo/11` had caught the same misattribution in itself four sessions
  after making it, and three other places in this tree kept it. Then the price, both arms in one
  sitting with the two constants lifted in a scratch build (`examples/open_one`, scale 1, the
  machine idle): `PDFIUM-1497-2.pdf` draws a **byte-identical** raster whole or cut — 11.9049 of
  ink either way, the two PNGs equal to the byte — for 1.87 s and 0.19 GiB against 10.53 s and
  0.93 GiB; `2760154.pdf` is 0.33 s and 0.02 GiB against 2.08 s and 0.42 GiB, and everything the
  budget withholds from it is worth a mean of 1.087 of 255 (33.583 of ink against 34.670), the
  pale wash behind its title. **Ninety-four and eighty-one per cent of those gaps are
  rasterisation**, not the display list, so the paint that keeps this tree's geometry replication
  would buy the peak and between a twentieth and a fifth of the time and leave both pages looking
  as they do; the paint that would buy the rest is a device-resolution tile blitted per site,
  which bakes a flattening resolution into a display list that has none (`doc/todo/11`'s own words
  about the same construction) and composites tile edges with one another where §11.6.2 forbids it
  — the 13% loss ADR 0213 removed — and which two of the three backends are other repositories
  with no notion of a pattern. **Reopened and
  closed by work** (ADR 10202): a plain A4 hatch at two points lost half its page to the same bound, so past it the
  sites are joined into blocks of one path, and both pages are drawn whole; their rows in
  `doc/checks/fixed-documents.toml` say so. What is left is a stroked hatch at half a point, whose clip costs the device
  five seconds on its first frame, and the cells ADR 10202 lists as not joined. The argument that was here
  is kept for what it measured: `7680183.pdf` wants 42 282 tiles
  and takes 14.2 s; `2760154.pdf` wants 765 440 and takes 8.7. So the number that decides admits
  the expensive document and refuses the cheap one, and raising it would move an arbitrary line
  rather than a wrong one. **And a chain of nested patterns is the same shape one level up**
  (ADR 0793): a cell filling with another pattern tiles nine cells of the inner tiling — the span
  takes a neighbour each side even for a fill inside one cell — so the chain is 9ⁿ commands, and
  `examples/form_depth_cost --pattern --write 8` is 8 503 056 commands, and a deeper one is stopped by
  `MAX_LIST_BYTES` at 2 GiB of list, with a report, from a file a few kilobytes long. **The corpus has one**:
  `ContentStreamCycleType3insideType3.pdf` cycles through a tiling cell, and every copy of the cell
  carries its clip, which no count of operators sees — 3.93 million commands and 2.05 million
  clips, a 1.8 GiB peak, and 3.16 GiB in the `page` fuzz target, which keeps two interpretations
  alive. **`MAX_LIST_BYTES` bounds it in its own unit** (ADRs 1507, 1810): 2 GiB of display list
  per interpretation, charged as commands, copies and clips are made. What the bound is really for is the *loop* — an empty cell at 0.89 µs
  a tile is four days at the trip count a file may state — so the shape wanted is a budget over
  cells replayed *and* operators executed, checked as the loop runs, with the same refusal by
  name at the end. The empty-cell measurement is the one that says the count cannot simply be
  dropped in favour of `MAX_OPERATIONS`.

  **Those two seconds figures were measured through a quadratic and a round re-taking the survey
  should expect both to fall** (ADR 0399). A cell whose content is §8.9.7's inline image — which is
  what `iTextSharp`/`CubePDF` hatching is, and a large part of the population that reaches this
  bound — cost `image::RasterCache` one unfindable entry per cell and a linear probe over all of
  them, so a tiling's cost grew with the *square* of its cell count and had nothing to do with
  `MAX_TILES`. Two documents of the same family went from 122.7 s and 12.0 s to 1.0 s and 0.5 s
  without a bound moving. **The argument in this bullet survives that** — an empty cell executes no
  operator, so the trip count is still unbounded by anything but this constant — but the *inversion*
  it rests on is now evidence of the memo rather than of the count, and re-measuring is the way to
  find out which of the two it was.
- **`MAX_OPERATIONS` has the same defect one layer up**, and its population says so: 30 of the 31
  documents it stops are legitimate drawings wanting 4.1–53.6 M tokens, and the thirty-first
  produces 495 marks from 53.6 M. A count cannot tell them apart because one operator's cost is
  unbounded. The honest instrument is a *deadline*, which this tree has in the confined worker
  (ADR 0241, a kill at 0.83–1.97 ms) and **not inside `interpret`, by decision** (ADR 1507): a
  clock there would make the prefix drawn depend on the machine's load, and the oracle, the fuzz
  target's purity check and `replace` all rest on `interpret` being a function of the bytes. The
  memory half has its own unit now, `MAX_LIST_BYTES`. The `page` target's two slow units of text
  shown with no font set (553 483 and 16 716 558 shows) are Type 3 glyph descriptions that invoke
  themselves until `MAX_OPERATIONS`, so their time is the operator bound's and not the shows':
  what the shows and the reports beside them cost beyond lexing is taken off (ADR 1521 — a
  repeated report is one lookup, a fontless show reads none of its string), 15.34 → 12.61 G and
  46.64 → 40.62 G instructions. What is left of the two is lexing and the glyph description's
  stream being looked up again per code (`NestedContent::of`, a fifth of the second unit), which
  is per-operator work every bound already counts.
- **The `page` target's slow units are six shapes** (ADR 1571, callgrind over all 70 on disk): the
  Type 3 glyph cycle above (3 units), nested forms and patterns that reach their depth and tile
  bounds (18), image samples through the `DeviceCMYK` press, bounded only by the image's own
  sample count (29), substitute-font search (2), content lexing and tiling (15) — and three units
  sharing one TrueType font whose `post` table is format 2.0 with 5125 glyphs
  (`slow-unit-0c5ebcab3dec74b1571560be89ddeb8ab3b64b92`, `…2b9f6ddf…`, `…e788c7ce…`). That one is
  no longer a cost: a face's `post` names are resolved once and inverted once (`pdf_font`'s
  `PostNames`, ADR 1584), and the unit's page is 14 487 → 132 M instructions.
  `crates/pdf-font/tests/post_table_names.rs` holds it at the unit's size and at 65 535 glyphs.
- **A composite font's `/W` and `/W2` are held as the runs they are stated in** (`pdf_font::runs`,
  ADR 1596). A `c1 c2 w` range is one run whatever it spans and `c [w1 w2 …]` one run of
  consecutive values, the first statement of a CID winning as §9.7.4.3 says, so a table costs at
  most two runs per statement and one value per number the array holds — bounded by the array the
  parser already read, which is why it has no budget of its own. The 65 536-entry cap per range is
  gone with the expansion. `issue16553.pdf`'s page 1 is 104.4 → 62.3 M instructions and its widths
  44.8 → 5.7 M; `fuzz/seed_widths.py` hands the `page` target 4096 ranges 65 536 CIDs wide.
- **And it was counting the wrong quantity as well, which is a different fault from the one above
  and is fixed** (ADR 0306). Every "operators" in this file's budget rows means *lexer tokens*: the
  one increment site was the token loop, and §7.8.2 puts an operator after its operands, so a `c`
  cost seven. The counter now counts operators, the value stays at four million, and the
  re-measurement is 48 pages of 926 680 past four million tokens against **8** past four million
  operators. The argument in the two bullets above survives it unchanged — a count is still not a
  cost — but the *rate* this file quotes was measured through the old unit and a round re-running
  the survey should expect the `MAX_OPERATIONS` row to fall.

Neither was a defect when this was written: both bounds refused loudly and both refused 0.127% of
the web. This was here so that a round which wanted to admit `MAX_TILES`' 48 knew the price was a
new mechanism rather than a bigger number — and the mechanism turned out to be one line, the
empty cell not looped and the copies bounded in their own unit (ADR 0810); all but the two that
want a hundred thousand sites are admitted whole.

**"Refuse loudly" was true and was not the whole sentence, and the half it left out was a
defect** (ADR 0477). `MAX_TILES` refused loudly *and refused the
sites it had already been sized to afford*: the check sat in front of the cell's interpretation, so a
fill wanting twenty thousand sites was given none rather than four thousand. §8.7.3.1 asks the
processor to "paint the cell on the current page as many times as necessary to fill an area", so a
budget decides *how many* and not *whether*, and this row's own subclause already applied §7.8.2's
prefix rule to the cell's content stream while the lattice threw its prefix away. The affordable
prefix is drawn now, the report is unchanged, and **the worst case is unchanged** — a fill cost at
most 4096 sites before and costs at most 4096 sites now — which is exactly what keeps this separable
from the two bullets above. `7803372.pdf` of the crawl goes from 9.083 to 11.096 of ink against three
references between 21.3 and 22.4, so **the bullets above are still owed the other four fifths**: the
count is still not the cost and admitting the 48 still needs the mechanism rather than a bigger
number.

## A third bound, and it was the only one spent by another document — **taken**

**Found** (ADR 0416) by reproducing a nondeterminism
`tools/safedocs survey` had had since `colour::Press` existed. `MAX_PRESSES` was 8, the table was
`static`, filled from the front and never evicted — so the ninth *distinct* four-component blending
space a process met was refused, and which document that fell on was decided by the order rayon ran
them in. Three quiet runs of one unchanged binary over 287 crawled documents printed **30, 36 and
33** such refusals; with the constant raised to 256 in a scratch build, two runs were byte-identical
and none.

**The two bounds above count the wrong quantity; this one counted the right quantity and charged it
to the wrong payer.** Every other budget in this tree is spent by the document that reaches it,
which is what let ADR 0271 open the 84 documents that reach one and say what each costs. That one
was spent by whatever the process interpreted first, so the same file drew differently depending on
what else had been opened before it — a viewer defect as much as an instrument one, and invisible to
every gate because the 974 name **0** distinct ICC presses and the four submodule corpora none at
all. The web names **28** (`examples/press_census`, twice, identical).

**Road 3 is taken** (ADR 0417), with one amendment to how
this file had priced it. The three roads were: raise the constant (rejected — it moves the line
rather than the payer); lease a slot and reclaim it (rejected — a refusal would still depend on the
neighbours, and then on the core count, which looks reproducible and is not); or make the budget
per-interpretation, which is what every other bound here is.

**The amendment is that road 3 named one object where there are two.** It priced "memory becomes
live interpretations × their own presses", which treats the budget and the *store of sampled
presses* as one thing. A budget decides what is drawn and must be the file's; a store decides how
fast an answer is reached and never what it is, so it may be shared where a budget may not — which
is this file's own "keep" list about `Document`, one item up. **The measurement is what forced the
split**: `examples/press_cost` puts sampling a press at 17 to 46 ms against a 14 to 18 ms
interpretation of the same page, so a table with the interpretation's lifetime and nothing behind it
would have doubled to quadrupled every page turn of a document whose pages share a press.

So `colour::MAX_PRESSES` bounds the distinct presses **one interpretation** may name — a page naming
a ninth is refused the ninth, on every run and on every machine — and `colour::MAX_CACHED_PRESSES`
holds eight sampled presses most-recently-used-first behind it, which is exactly what the process
spent before, so nothing about the change costs steady-state memory. The survey's incomplete count
over those 287 documents is **19 on three runs with every verdict line byte-identical**, against 45,
46 and 47 before with the lines differing; 19 is what the `MAX_PRESSES = 256` build printed with the
bound removed altogether. What it costs is +0.0045% of the instructions to interpret an ordinary
page and about 5% of the survey's wall clock, the second of which is mostly work rather than
overhead — 27 more documents are drawn in ink, which is a page interpreted twice.

**What is left here is one number and one sentence, neither of them a defect.** The cache is eight
and the crawl names 28, so a 24-thread survey samples 60 to 69 times for 28 presses; a cache of 32
would hold the whole population at 34.6 MB and what it buys is inside the run-to-run spread, which is
why it was not taken. And the budget bounds one interpretation rather than all of them at once,
exactly as `MAX_TILES` and `MAX_OPERATIONS` do, so a host running N holds up to N × 8 presses —
8.6 MB for a viewer, 207 MB for a 24-thread survey at its worst, and no host in this tree comes near
it.

**Worth a flag, and the tree already has the idiom** (`--no-sandbox`, `--cpu`, `--backend`,
`--ignore-restrictions`, `--trace=<topics>`):

- ~~`--cache-text[=MB]` or a general memory budget — the owner's question in flag form.~~
  **Declined by measurement (ADR 0256), and the condition to revive it is stated**: 4 MiB holds the whole readback of ISO 32000-2 — 2.66 MB, the largest document this
  project owns, against a corpus whose largest is `freeculture.pdf`'s 352 pages — with `evicted` at
  zero on every run. There is no document in reach whose owner would want to type a number, and the
  rule three bullets below says what a flag may not be. **Build it when a document arrives whose
  readback exceeds the budget**, which the report says out loud: LRU under a forward sweep is
  exactly the pathological case, and a non-zero `evicted` beside a search that is slow twice is the
  measurement that justifies the knob.
- `--threads=N`, if item 3 goes anywhere; also the honest place to expose "use one thread" for
  reproducing a bug. **And it is now the flag with a right default to find**: the measurement in ADR
  0260 says the answer is not "as many as the machine has" — shared stops improving at about eight
  and the memory keeps climbing to 24.

  **A second thread count now exists in this tree and it was decided the other way, which is not a
  contradiction** (ADR 0377). quorra's `Options::encode_threads` divides one frame's coverage
  rasterisation, and this host chooses it in `render_quorra::options()` from
  `std::thread::available_parallelism` — *as many as the machine has*, because the measurement says
  so at every load the machine could be put under and because the memory that stopped the search
  case does not arise: a frame's queue is bounded by quorra at a fraction of its own frame budget,
  where N documents in N threads meant N parses and N caches. The two answers differ because the
  measurements differ, which is the point. No flag was added, and what would justify one is written
  in that ADR: a person needing a single-threaded *window*. The gate that needs another number has
  `PDFVIEWER_RASTER_ENCODE_THREADS`, which is a gate's knob and not a person's.
- **What a flag may not be**: a way to avoid deciding. `CLAUDE.md` principle 1 is that a shortcut is
  documented as a deliberate decision with its cost, never taken silently — and a knob whose default
  is wrong is a decision deferred onto the user. Every flag here should have a right default and
  exist for the person who knows their document.

## What this file is not

It is not a licence to relax the four in the "keep" list because a round found them inconvenient.
Each has a written argument; `CLAUDE.md`'s own rule is that an exclusion is revisited **by argument,
never by attrition**, and that applies to the restrictions as much as to the scope.
