# The launch path: 110 to 119 ms to the first frame, and what is left on it

Status: **open**, measured as ADR 0179's timeline; four of its five items
are closed and the fifth is **partly answered**: §9 of `doc/QUORRA_FEEDBACK.md` asked for the
first frame's fixed cost to be warmed, and quorra's ADR 0031 found a fifth of it was an instrument
of its own and moved it to the constructor — 2.2 to 2.5 ms off, confirmed here. What is left was an
**API question**, and ADR 0313 **answered it and closed it**:
the API arrived (`Device::warm_for`, quorra's ADR 0035), the first frame was measured across both
revisions here, and this host still cannot call it — with a second reason that is upstream's own.
Item 5 has the table. **What is left of item 5 is a number nobody has taken**, and it is the
owner's: a launch on the real adapter through a real window.
Priority: 42 — performance, measured and priced, not yet taken
Corpus: every document; the two costs that scale do so with the *document*, not with page one
Code: `crates/viewer-ui/src/bin/quorra.rs` (`Launch`), `crates/pdf-model/examples/open_cost.rs`,
`crates/render-raster/examples/bring_up.rs`, `first_frame.rs`, ADRs 0179, 0180, 0181, 0182

## The launch path is a gate (ADR 0884)

**There is a gate now, and this file should stop being where a round reads these numbers.**
`crates/viewer-ui/tests/launch_path.rs` measures principle 2's four figures and the fifth it makes
a gate of its own, over four documents, with a band on each in `doc/checks/launch-path.toml`;
`tools/state.sh launch` prints them and `doc/todo/02` §2 runs it. ADR 0884 is the construction —
including why a wall-clock band is believable on this machine at all — and ADR 0885 is the
reading. Three consequences for the items below:

- **Item 1's question is now answered by a command rather than by this file.** The open is tens of
  times more expensive on 1023 pages than on 5 and the *launch* is not, because `document joined`
  and `device up` come back as the same figure in every run: the document thread finishes before
  the graphics device does, so the whole of the open is hidden. The margin is now legible as well
  as the ratio.
- **Item 5's "number nobody has taken" is half-taken.** A launch on the *real adapter* is measured
  every time the gate runs — headless, on this machine's Radeon 890M through RADV, which
  `doc/environment.md` says is reachable without the owner's session. What
  is still the owner's is the other half: that adapter through a real window, with a swapchain and
  a present.
- **The "Nothing eager" rule quoted below has one clause that is false as written**, and it is not
  the one this file was about: a page naming a font it does not embed sends `pdf_font::substitute`
  through the machine's font directories on the launch path, which roughly doubles time to first
  page. It is *needed to show page one*, so it is not eager by the rule's own definition — but the
  bullet says "[n]o system font enumeration" without a condition. The gate carries such a document
  as a row so the cost has a band rather than a sentence; ADR 0885 has the evidence, and the
  wording is the owner's to change.

## The one band that would not sit, and what settled it

Four runs of the gate on `main` held twenty-seven of the twenty-eight figures inside their bands,
and `doc/PDF20_AN001-BPC.pdf`'s cold open — held to `0.49 .. 0.80` — read **0.87, 1.30, 0.72 and
0.86**. Three hypotheses were put to it — the gate's copies sweeping the disk, the disk itself, and
a regression — and **all three are refuted, two of them by construction**. ADR 0902 is the reading
and ADR 0903 the change; `doc/questions/Q29` is what is left for the owner.

- **The copies are reflinks, so the sweep hypothesis is refuted by one command.** `std::fs::copy`
  is `copy_file_range`, and on btrfs `copy_file_range` is a reflink: `filefrag -v` prints the same
  physical extents for the gate's copy and for the repository file it was made from, flagged
  `shared`. No copy this gate has ever made has had an extent of its own. A copy written with
  `--reflink=never` — which does get fresh extents — reads cold in `0.109 / 0.125 / 0.543` ms
  against the reflink's `0.109 / 0.127 / 0.613`. **A copy is not a rewrite, and on a
  copy-on-write filesystem it is not even a write.**
- **The disk is not what moves this figure**, so a latency probe beside the throughput one would
  not have separated anything. In every one of the twelve-run set's excursions the *warm* open —
  which has no disk in it at all — moved by a **larger** proportion than the cold one (×1.28,
  ×1.38 and ×2.15 against ×1.13, ×1.14 and ×1.88), while `io_ms` stayed inside `2.0 .. 4.5`
  throughout.
- **There is no regression.** `git diff db4a76f1 HEAD` over `pdf-syntax`, `pdf-model`,
  `viewer-core` and `pdf-font` is an outline change — the same page-tree walk, held —
  plus `type3.rs`, a test and an example, and not a line of `Document::open` or of `Open::around`'s
  cost. The calibration probe *is* `Document::open` plus `Pages::new` plus `interpret` on fixed
  bytes, and it reads 0.703 to 0.749 ms against the `0.62 .. 0.78` derived for it.

**What is true instead**, and it is a fourth thing none of the three named: the calibration probe
is the **quickest of fifty passes inside one warmed process**, and every figure it guards is
**one first pass in a fresh one**. Over twelve consecutive runs the probe moved 1.3 % while the
figures moved by factors of two. The rule that leaves a round is general — *a probe has to be made
of the same stuff as the figure it guards* — and it is a finer version of ADR 0884's own sentence
about sensing every subsystem: that one is about *which* subsystems, this one about the *state*
they are in.

**And the band that will not sit is not the one the four runs named.** Of six failing runs in twelve, five
failed on `doc/pdf.js/test/pdfs/bug1815476.pdf`'s cold open and one on `PDF20_AN001-BPC.pdf`'s.
Reversing the check file's own derivation rule, every clock figure's median today sits within a few
percent of its derived maximum — high for the two smallest documents, *low* for the two largest,
which is a per-operation cost and not a regression:

| figure | derived range | 12 runs on merged `main` | median against derived max |
|---|---|---|---|
| `bug1815476` cold open | 0.376 .. 0.417 | 0.42 .. 0.95, median 0.50 | **+20 %** |
| `bug1815476` warm open | 0.271 .. 0.292 | 0.28 .. 0.60, median 0.34 | **+16 %** |
| `PDF20` cold open | 0.576 .. 0.667 | 0.67 .. 1.35, median 0.72 | +8 % |
| `PDF20` warm open | 0.412 .. 0.475 | 0.45 .. 1.01, median 0.47 | −1 % |
| `WTPDF` cold open | 2.294 .. 2.55 | 2.44 .. 5.16, median 2.50 | −2 % |
| `ISO 32000-2` cold open | 22.59 .. 25.33 | 22.35 .. 50.73, median 23.16 | −9 % |

**And the gate declines nearly everything when it is run the way `doc/todo/02` §2 runs it.** In
a full gate sequence the launch line read its calibration at 1.577 ms against
`0.62 .. 0.78` at a one-minute load average of about 20 — two other rounds building and walking —
printed `NOT JUDGED`, printed all twenty-eight figures with the reason beside each, and exited 0.
The guard is working; the consequence is that principle 2's four numbers are gated in principle and
unwatched in practice, which is what `Q29` is about.

**No band was moved, for the second round running.** A band is a claim about a machine, and
widening one to admit a loaded machine puts the loaded machine into the claim. What changed is the
instrument: every child now reports its **first pass** beside its best of fifty (printed, not
judged — there was no quiet machine to derive a band on), and a figure that is declined says which
probe declined it and what all three probes read. What is owed is the band for that first-pass
probe, about ten minutes of an idle machine, and it is the first of `Q29`'s three options.

**And the figure with no clock in it is settled by ADRs 0910 and 0911, which are the one account
of it.** Everything above is about clocks, and a clock the gate can decline to judge;
`peak_mib` could be declined by no probe, because contention does not lower a memory high-water.
Five rounds met it: it was derived identical over forty-four runs and fell 12% an hour later,
would not sit for the next two, fell 13% below already-widened floors in a third, and was lowered
by a fourth and restored by the merge on a fifth's evidence. **No band was ever widened**, and the
refusal was right.

**What it was measuring was mostly not this program.** `VmHWM` counts every resident page, and in a
process that has brought the graphics device up **nine tenths of them are pages of a mapped file**:
52 MiB of `libLLVM.so` (which `libvulkan_radeon.so` links directly), 26 MiB of `libgallium.so`
(which comes with `libEGL_mesa.so`), against 11 MiB of memory this program had asked for.
`libLLVM.so` is 163 MiB on disk, so *how much of it is resident* is decided by the page cache and by
fault-around — and a neighbouring round walking a corpus, or a machine under pressure, is exactly
what evicts it. Measured: evicting those two libraries and nothing else took the figure from 108.4
MiB to 81.2 MiB while the anonymous total moved by 30 KiB, and over one afternoon the whole-process
figure was seen at 92 and at 180 MiB on the same binary. ADR 0910 has the tables.

**ADR 0909's table is the same quantity seen from the other end**, and the two measurements do not
disagree:

| | a failing run under pressure | nine runs alone | an eviction, deliberate |
|---|---|---|---|
| the machine | ~9 GiB free, 19 GiB of swap in use | 29 GiB free | quiet, two libraries evicted |
| `peak_mib`, four documents | 99.1, 103.1, 104.2, 116.5 | 161–164, 168–169, 168–169, 180–182 | 108.4 → 81.2 on the bring-up child |
| the anonymous share | not measured | not measured | 11.16 → 11.16 MiB |
| `open_peak_mib`, no device in it | 7, 8, 18 MiB, in band | 7, 8, 18 MiB, in band | unmoved |

ADR 0909 read that as memory *pressure* and was right about the direction; the mechanism is that
pressure makes the kernel reclaim a mapped library's resident pages, which is what the eviction did
on purpose to two named files. The last row is the control in all three, and it is a control because
that process maps no driver.

**So the gate bands the anonymous high-water** (`peak_anon_mib`), judged on any machine like the
other two figures with no clock in them, and prints `VmHWM` beside it unbanded; the graphics
device's own share is a figure of the bring-up gate (`bring_up_anon_mib`, ADR 0911), printed and
not banded as this program's, and each row is judged beyond it (ADR 2667). The four documents separate at 27, 31, 32 and 44
MiB where the old figure separated them by a tenth against a band 82 MiB wide.

That answers the three things the merge left open, and two of them by removing the question:

1. **the availability probe** ADR 0909 asked for is not owed. A figure that is a property of this program
   needs no probe, and a figure that is a property of the page cache should not be banded for a
   probe to rescue;
2. **`Q32`'s question** — should the high-water carry a minimum at all — is superseded by `Q37`:
   neither edge of the whole-process figure is a claim about this program, so a one-sided band on it
   would be a guard that can neither cry wolf nor see one;
3. **the first-pass band** `Q29` asks for is still owed, and is still the same idle ten minutes.

What the gate no longer claims — how much memory the *process* occupies, which is what a user's
machine pays — is `doc/questions/Q37`.

## And the clock half is settled the way the memory half was

Everything above is a clock that four rounds could not trust. What the number is *made of* is
three quantities, of which one is this program's. ADRs 0916 and 0917; the
owner's `A29` — "combining option 1 and 2 sounds good" — is what it was built against.

| what a launch clock contains | who owns it | the instrument |
|---|---|---|
| the work | this program | **`open_kinstructions`**, counted under callgrind in this program's own object (ADR 2666), spread 0.00007% to 0.004% over five runs; and **`read_calls`**, `syscr`, identical on every run |
| the rate this machine executes it at today | the machine | the calibration probe, which over-reads it: +74% against the figure's +43% in a controlled arm |
| the time the thread had no processor | a neighbour | `sched_info.run_delay`, counted exactly, **subtracted**; a figure that lost more than a tenth of itself to it is declined |
| a cold open's round trips to the disk | the machine | **`io_latency_ms`**, a 128 KiB single-extent probe evicted beside every cold sample, where `io_ms` reads eight mebibytes and measures throughput |

The experiment is eight spinning processes pinned to exactly the eight CPUs this gate pins its
children to: the figure rose 43%, the probe 74%, and **the kernel's wait counter read exactly zero
in all twenty samples** — a neighbour that shares a core rather than queueing for one. Where the
wait *does* appear is the tail: of fifteen consecutive warm opens, fourteen read 0.97 to 1.08 ms
with a wait of zero and one read 3.947 with a wait of 2.825.

**What the gate does now.** Without `PDFVIEWER_LAUNCH_CLOCKS` it judges twenty-one counted and
steady figures on any machine in three seconds — that is `doc/todo/02` §2's line. With it, the
nine-sample clock run is `doc/verify.md`'s, for a round that has the machine. **No band was
widened, for the sixth round running.**

**And the machine moves under the gate.** On 2026-09-04 the fifty-pass probe read 0.703 to 0.724
ms in this gate's runs; on 2026-09-06, idle, the same binary read 0.849 to 0.951 over 300 samples,
with one busy thread on a performance core reaching 3.74 GHz against a rated 5.16 at 63 °C. The
bands here are a claim about a processor doing 5.16 GHz. That is why `calibration_first_ms` still
has no band — not a busy machine, a different one — and why the clock run prints `NOT JUDGED` and
exits 0 rather than reporting a regression nobody caused.

**And 2 and 3 are answered, by the owner.**
[`A32`](../questions/A32-a-memory-band-whose-floor-nothing-controls.md) is *recommendation
approved*, and `Q32`'s recommendation is: **take the floor off `peak_mib` and put a floor on
`open_peak_mib` instead** — the figure in the same row that has no graphics device in it and no
spread at all across the forty-four runs the bands were derived from. That keeps a two-sided claim
about the *program's* memory, which is what would catch a harness measuring nothing, and stops
making one about the *driver's*, which is what has failed a gate three times for a reason no code
can explain. [`A29`](../questions/A29-a-clock-gate-on-a-machine-three-rounds-share.md) is
*combining option 1 and 2 sounds good*.

So the three floors this section argues about are not a question any more, and `A32` is applied:
`peak_mib` is banded nowhere and printed on every run, `peak_anon_mib` is what each row of
`doc/checks/launch-path.toml` states — but the signed form's, whose reading is the device's scatter and
which `peak_heap_mib` judges (ADR 10076) — and the open's memory carries the two-sided band — an owner's
decision rather than another measurement, so nothing above is a reason to put a `peak_mib` floor
back (ADRs 0910, 0911). That figure is `open_anon_mib`, the open's anonymous high-water, because
its whole `VmHWM` moved with the page cache as well (ADR 2244).

**One thing is left and it now has an instrument**: `bug1815476.pdf`'s cold open, a per cent or two
over its ceiling on quiet machines with every probe in band. Either the program's open grew or
this machine's small-read latency did; `open_kinstructions` settles the first exactly, and the
second reads 0.125 to 0.199 ms against an earlier 0.109.

## Why this is a todo and not a caveat

`CLAUDE.md`'s startup section states two rules this path breaks:

> **Nothing eager.** No system font enumeration, no full page-tree walk, no configuration or
> recent-file scanning, no thumbnail generation on the launch path.

> **Incremental parsing.** Opening a document reads the trailer and the objects page one needs —
> not the whole file. **A 500-page document must open no slower than a 5-page one.**

Measured when this file was written: **27.8 ms against 0.84 ms**, on 1023 pages against 5. The
rule had been written down and never instrumented, which is the same shape as every claim this
project has found stale — with the difference that this one is about a number, so the instrument
settles it.

**And the instrument now says the rule holds, by a route nobody had considered.** (That is the
*parsing* half of the sentence; the *bytes* half — "not the whole file" — holds because the open
reads the file on disk where its offsets point, ADR 0809, and `examples/open_cost` prints both
routes.) 41% of the open went in ADR 0180; what was left went *beside* the window in ADR 0182 and is joined after a device
bring-up that costs 13 to 19 ms. Measured three runs each:

```text
                         ISO 32000-2, 1023 pages    PDF20_AN001-BPC, 5 pages
document joined            +5.2 to +5.6 ms            +2.6 to +5.4 ms
process start → frame      110 to 119 ms              105 to 124 ms
```

**The two documents cost the launch the same**, and what the join measures is the handshake rather
than the file. That is the rule satisfied where a person can see it. What is *not* satisfied is the
rule read as a statement about `Document::open` itself — 10 to 13 ms against 0.2 — and item 1 below
keeps that question open, now correctly labelled as a question about the function rather than about
the launch.

## The items, in the order the timeline ranked them

### 1. `Document::open` — **taken, 41% off** (ADR 0180)

§7.5's trailer and cross-reference table, for 101 318 objects. Localised with
`crates/pdf-syntax/examples/callgrind_open.rs` and fixed the same round: **40% of it was one
searched `BTreeMap` insert per entry**, re-deciding §7.5.6's "most recent copy" rule 101 318 times
for a rule that is a property of the whole file. One stable sort and one bulk build instead —
130.7 M instructions per open to 76.6 M, and the launch timeline's `document open` step from
+27.8 ms to +21.0. ADR 0180, with two allocation fixes beside it.

**The design question is answered and built: ADR 7485.** §7.5.8's cross-reference streams are a
compressed table, and a processor that wants object 12 must find its entry — which does not require
materialising the other 101 317. The open keeps each stream's decoded records and a lookup reads the
one its number falls in, newest section first; the whole chain is filed only when a question about
every number is asked. ADR 7414 argued it and set the measurement first; ADR 7485 has the split and
the result, and ADR 7486 the launch band. **What is left is the decode**: the inflate and §7.4.4.4's
predictor, which a lookup cannot skip. ADR 7525 took the predictor's copies (the row buffers it
unfiltered through, one `memcpy` pair and one `memset` a row) and ADR 7701 its loop's bookkeeping
(the rows and the output walked in step, `Up` inline). The inflate is the library's, and ADR 7702
measured whether a lookup could stop it early: page one's records sit at the end of the stream in 28
of the 33 stream-table documents in `doc/`, so it would not. **A classic table is read once and by
its layout** (ADR 7749): the window is sized from the subsection's count once it runs out, rather
than doubled and read again, and an entry that keeps §7.5.4's 20 bytes exactly is read by them and
any other is tokenised. Every classic-table open in `doc/` fell, by 12 % to 83 %; the hybrid ITU-T
H.264's open is now mostly its `/XRefStm`'s inflate, where page one asks for the stream's fifth record.
**ADR 7829 weighed the partial inflate on it and did not build it**: it would take up to 42.9 M of
H.264's 72.0 M and at most 0.15 M from any row of the launch set, and a decode stopped early cannot
know a stream is past `Limits::max_stream_len`, which today refuses the section.

**The floor this paragraph quoted was four hundred and eighty rounds old, and its *ranking* was
what had rotted** — the total having been re-taken in the meantime and the composition not. It read
"76.6 M instructions, of which inflating the two cross-reference streams is 18 M and nothing can
remove it, so the remaining ceiling on this route is roughly a further 40%", and two rounds have now
gone at the three quarters it dismissed in a subordinate clause. ADR 0667 took §7.4.4.4's predictor
(−11.15%) and ADR 0677 took §7.5.8.2's `/W`, re-derived once per stream instead of once per record
(−10.49%, and the whole of it inside `read_section`). **Both were larger than the inflation the
sentence called irreducible**, and neither was on any list.

So the number a round should re-derive rather than read is what `callgrind_open` prints today, and
the two lessons this paragraph earned are worth more than any figure:

- **A composition decays faster than a total**, because a total is what a later round re-takes.
  Whoever re-runs a floor re-runs the attribution under it, or the ranking that decides the next
  move is the ranking of a tree that no longer exists.
- **`#[inline(never)]` on one function is the attribution instrument here.** Under this profile's
  fat link, callgrind reports a hot callee's cost against its caller's name with the inlined
  library code filed under `uint_macros.rs` and `slice/index.rs`; one temporary attribute and one
  rebuild turn that into a row. ADR 0677 §"How this was found".

### 1a. …and what was left of it is now *beside* the window rather than in front of it

**Taken** (ADR 0182). Nothing the window needs — an
event loop, a window, a graphics device — depends on the document, and the document depends on
none of them, so `main` opens it on a thread of its own and `resumed` joins that thread *after*
the presenter exists. `document joined` now lands 3 to 6 ms after `graphics device`, where
`document open` used to be a step of 21 to 28. `viewer-core`'s rule 4 is kept: the core is made on
that thread and moved back, single-threaded throughout.

**So items 1, 3 and 5's second bullet are the only launch costs still on this list that are ours**,
and item 1's is now its decode (ADR 7485).

### 2. `Outline::read` — **taken off the open, ADR 1543**

The open read §12.3.3's outline (35.5 M instructions on ISO 32000-2's 988 items) and, for the
caption's section, placed §7.7.3's whole page tree (65.1 M) — 100.6 M of a 185.1 M open, and 4.2
MB of the 4.3 MB a cold open read, for a section name page one does not need. Neither is read by
`Command::Open` now: the opening caption names a section only where both are already read, and a
host reads them off the thread that draws through `Viewer::preparation` / `Viewer::prepared`, which
`quorra` runs on a thread of its own at the join and the gate mirrors. Every other reader is a
first use.

**Every host takes it** (ADR 1553). `quorra-gtk` and `quorra-qt` ask at the join, run it on a
thread, look for the answer on GTK's main loop or on Qt's drawing timer, and build the contents
panel again when it lands; the panel says it is reading the outline meanwhile rather than reading it
on the toolkit's thread. The confined worker starts the thread itself after an open's anticipation,
inside its confinement, and the section rides on its next events frame. The C ABI hands a caller
the handle (`quorra_preparation_take`, `quorra_preparation_run`, `quorra_prepared_hand_back`) and
reads the section off the event (`quorra_event_page_section`).

**And the device is the longer thread on every row.** `bug1815476.pdf`'s page one was the one
whose interpretation outlasted the device, and 246.5 M of its 318 M instructions were
`pdf_model::image::unpack` turning three CCITT stencils' one-bit samples into RGBA a `sample_rgba`
call at a time. A one-component image of at most eight bits is now unpacked a byte at a time from a
table `sample_rgba` itself fills (ADR 1557): the stencils' decode is 5.4 M where it was 244 M, and
page one is interpreted at 20.3 to 20.9 ms against a device up at 22.9 to 24.0.

**What the device thread does between "device up" and "frame drawn" is the frame** (ADR 1558): the
gate prints its stages, and on the five rows it is a scene of 0.1 to 0.3 ms and a device span of
5.4 to 9.2 — encode 1.6 to 3.8, transfer 0.2 to 2.6, readback 0.6 to 1.0 (headless only), one
pipeline compiled on first use (0.3 ms) on three rows, and the driver's own remainder. Nothing in
it waits for warmth; a first frame drawn a hundred milliseconds after the device costs what one
drawn at once does. **What did wait was a window's read of `Device::startup`**, 3.2 to 4.3 ms on
the real adapter for the whole warm set, because the warm-up's state sat under the compile lock;
it has a lock of its own now. Under `Xvfb` the window's first present still waits for the warm set
on `llvmpipe` (31.7 ms from device to configured surface either way, the wait moved into the
ground's present); on the real adapter through a real window that is the owner's to measure.

### 2a. What the item said before, and it was wrong twice

**This entry said "6.716 ms for 38 items" when it was written, and 38 is `items.len()`** — the top
level, which for a book is its chapters. 988 items at 3.4 to 6.7 µs apiece is one indirect object
fetch and a text-string decode each, which is proportionate; the example prints both counts now.

So this is not a defect and the item is **eagerness** rather than cost: 3 to 7 ms of a launch is
spent reading a panel nobody has opened. §12.3.4's thumbnails are already deferred to the first
time their tab is shown, with the argument written down; the outline is not, and the reason it is
not is a real one — `Open::around` needs it for the title bar's section (`Outline::section_at`)
before the first frame. **The question to settle is whether the section is worth 3 to 7 ms at
launch**, or whether it should arrive on the frame after the page. ADR 1543 settled it the second way, once the
device came up in 17 ms and the walk the section needs turned out to be twice the outline.

### 3. `signature::signatures` — **taken** (ADR 0181)

§12.8's field walk found nothing and charged 1.681 ms for it, on every launch of every document
with a form. The empty answer was reachable without it and the *standard says so*: §12.7.3's
Table 225 bit 1 exists so that a processor need not "scan the entire document for the presence of
signature fields", and Table 224 defaults the entry to 0. **1.681 ms → 0.017 ms**, counted over
the corpus before it was trusted, and it corrected a ledger row that had called the entry
"signature behaviour". ADR 0181.

### 4. The graphics device — **taken, 30 ms off** (ADR 0185)

ADR 0179's table said restricting the wgpu instance to Vulkan moves the cost from instance
creation into `request_adapter` and the total does not move, and that what was left to try was
**overlap** — an instance needs no window. On the real adapter the first half does not hold: GL's
initialisation is a second driver nobody chooses, and leaving it out took about 9 ms off cold
bring-up (ADR 1532). That needed quorra's agreement, because
`Device::for_surface` created the instance itself.

**It agreed** (`doc/QUORRA_FEEDBACK.md` §8, answered at `7d5dafb`, their ADR 0014): five startup
fields where there were three, and `create_instance` + `for_surface_with_instance` so a host can
make the instance early. `main` now spawns *two* threads at its first line — one for the document,
one for the instance — and `resumed` joins the instance before building the presenter and the
document after it, because the device needs the first and not the second.

```text
graphics instance   +0.006 to +2.6 ms   (hidden behind EventLoop::new)
graphics device     +13.2 to +19.2 ms   (was 33.4 to 45.1)
start → first frame   110 to 119 ms     (was 145 to 152)
```

**What is left of this item is not ours**, and the launch gate names each step of it on the
device thread (ADR 1569). On a quiet machine (ADR 1585) the steps are: the instance about 9.4 to
10.6 ms (the Vulkan loader and both installed drivers), the adapter check 3 to 6 ms (the kernel
driver answering for the GPU), `request_adapter` 0.1, `request_device` about 1.0 to 2.1, and about
1.2 of the device's assembly and the host's caches. `wgpu`'s validation of indirect calls, two
compute pipelines compiled for a call raster never makes, is off. `wgpu` offers no other lever
that measured: the backend set, the adapter options, the features and the limits each read inside
their spread. The loader's software driver, `lavapipe`, costs about 3.5 ms of a 17 ms bring-up,
most of it in the adapter check. No route inside the binary leaves it out (ADR 1585). The one
admissible route is a launcher's `VK_LOADER_DRIVERS_DISABLE=*lvp*`, and that is the owner's
`doc/questions/Q270`.

**And a launch after an idle second pays about 4.4 ms more**, 2.5 of it in the adapter check: the
gate's children born after 1.5 s of idle read 19.4 to 25.5 ms where children born back to back read
16.0 to 17.7, and a 30 ms spin on the pinned cores first moved nothing, so it is the device's idle
state and not the processor's clock (ADR 1647). The call is the first `AMDGPU_INFO_DEV_INFO` the
Vulkan driver asks in the adapter check: after about 50 ms without work, opening the render node
starts about 5 ms of power-up in the kernel driver, and that query waits for the rest (ADR 1658).
Nothing that keeps the device awake is taken, because the owner's display would pay for it. The
device thread now opens the awake render nodes before the loader runs, so the power-up overlaps
`wgpu::Instance::new`; the gate prints that step as `device_wake_ms`.

### 5. The first frame's excess over the steady frame is the page's own work

`crates/render-raster/examples/first_frame.rs` prints a first frame and the frames after it per
stage, with the page faults and raster's phases, and the excess is read off it rather than carried
here. On the machine's real adapter it is the encode: the page's glyphs rasterised once into the
atlas, with the device's idle state behind the first submission (ADR 1658) — not shader
compilation (a settle before the first frame makes it slower, not faster) and not resource
creation: the two textures a warm-up thread could make are worth 0.1 to 0.2 ms, inside the frame's
spread, and are not moved (ADR 1668). The frame's own timestamp query lives with the device
(ADR 0031); `Device::warm_for` exists and cannot take the page-sized textures' cost before a
viewport exists (ADR 0313); the command-buffer pool is not grown ahead of the frames (ADR 1606).
`CLAUDE.md`'s "nothing on the launch path waits for warmth" therefore costs nothing here. The two
levers left are the encode's thread spawns on every frame with new geometry and the 4× offscreen
host pass over the read-back raster (ADR 1668, "Unfinished"). The window half of a launch on this
machine's own display is the user's to measure: `AI` has no X authority cookie for it (ADR 0126).

## 6. The *native* hosts have a launch path too, and it is a different number

This file's five items are `viewer-ui`'s, which drives its own event loop and presents itself.
`quorra-gtk` and `quorra-qt` place somebody else's widgets, so their launch has a term
`viewer-ui`'s does not: **page one's answer comes back through a main loop that is inside the
toolkit's own first frame.** Measured on a quiet machine, twenty
alternating pairs an arm (ADR 0678): `viewer-gtk`'s `opened` → first frame went from 9.5 ms to 53.4
when the drawing moved to a thread, and back to 9.9 once a window with nothing on the screen waited
for page one instead of polling for it. The instrument is `--trace=launch` in either binary and
`--trace=launch,frames` for the wait beside the draw; `doc/verify.md` has the A/B's shape.

**Two things stay open here and neither is ours to close alone:**

- **The 44 ms was llvmpipe's magnitude.** What is structural is that page one waits on a loop inside
  its first frame; what that frame costs is the driver's. On a real adapter it is smaller, and by how
  much is item 5's last paragraph's question in a second window.
- **A native launch is measured with a warm page cache only.** Every number above is a warm page
  cache and a warm loader, which is right for an A/B and short of `CLAUDE.md`'s "measured with a
  cold page cache". The warm gate exists: each window's `tests/launch_path.rs` holds its window,
  bring-up, page one and first frame on both lanes to `doc/checks/toolkit-launch.toml` (ADR 2125),
  and ADR 2124 reads what the device lane costs there. `quorra`'s own gate takes the cold half:
  `cold_open_ms` drops the document's pages before each open, and `cold_first_page_ms` does the
  same before each first-page child, with `fincore` asked that the drop took effect and a drop
  that did not — the copy on `tmpfs` — declining the figure rather than judging it (ADR 2158).
  **The toolkit harness does not have that stage, and what it would take is priced in ADR 2158**:
  a writable copy in place of the repository's document, a third interleaved set of launches on
  both windows, and bands in `doc/checks/toolkit-launch.toml` — for a term that `quorra`'s gate
  measures already, since the document is the same and its open is `viewer-core`'s `Command::Open`
  in all three windows. What a cold *toolkit* launch would add is the toolkit's own shared objects read from
  the disk, and those are the ones an unprivileged gate may not drop: a dropped `libgtk-4.so` is
  dropped for every process on the machine.

## 7. Annex F's parameter dictionary, if the figure ever moves — **declined, priced, not closed**

§6.3.2.1 recommends that "Linearized files should be read as specified in Annex F", and its ledger
row is `implemented` with the recommendation's declining named as a choice, since ADR 1225
measured what declining costs and a `should` is not a requirement (ADR 1622). This item is
what the ADR declined to build, kept here so that a later round starts from the plan rather than
from the question.

**The instrument is `crates/pdf-syntax/examples/linearised_census.rs`**, and it answers three
things over any set of directories: how many documents state `/Linearized` inside §F.3.3's
1024-byte window, how many of those state an `L` that is not the file's own length and are
therefore what Table F.1 calls not linearised at all, and what an open reads before page one in
bytes, read calls and objects, against Table F.1's `E`. `LINEARISED_CENSUS_COLD=<directory>` makes
each figure the quickest of seven opens of a copy whose pages were dropped first, and
`LINEARISED_CENSUS_VERBOSE=1` prints a line per document. It does **not** need a display, a
graphics device or the sandbox, so it runs at any load.

**What it found, and why nothing was built.** Run it for the numbers; what does not change with a
run is the shape. Most genuinely-linearised files are opened by reading more than their own
first-page region and by resolving the page tree §F.3.10 puts at the far end — so the
recommendation really is declined rather than reached by another construction. But the whole of
open-to-page-one on the largest linearised document in the corpus is a fraction of the *band* on
time to first page, whose largest single term is cold graphics bring-up, by `CLAUDE.md` principle
2's own choice to put the device on the critical path. F.1 prices its own recommendation in exactly
that currency: a processor without it "can still successfully process linearized files although not
as efficiently".

**The two parts worth taking, in order of cost, and neither needs a hint table.** §F.4's tables
compute byte ranges for a single HTTP request (§F.2), which this program never issues; both of
these come out of Table F.1's parameter dictionary, which is 1024 bytes at the front of the file.

- **`/N` and `/O` in place of a page-tree walk.** Table F.1 gives the page count and "[t]he object
  number of the first page's page object" directly, and §F.3.7 makes that object self-sufficient —
  its required attributes "may not be inherited from ancestor page tree nodes". Small, local to
  whoever asks `pdf_model::Pages` for page one, and it removes every object resolved beyond `E`.
- **A lazy `/Prev` chain.** §F.3.4 makes the first-page cross-reference table sufficient on its own
  for page one, so a reader that followed `/Prev` only on a miss would never read the main table —
  the larger of the two savings in bytes. **This one is not a local change**: `XrefTable::len`,
  `object_numbers` and the trailer merge are statements about the whole chain, and the oracle rests
  on `Document::open` being a function of the bytes alone. It needs its own argument and its own
  gate.

**Both are gated on Table F.1's `L` test**, and that is not optional: a large minority of the
files in this corpus that state a parameter dictionary describe a file that no longer exists,
because §F.3.6 says an incremental update invalidates the hint tables and §F.1 says the result
"shall be treated as ordinary PDF". A route that trusted `/O` on one of those would open the wrong
page and report nothing. Whoever takes this item runs the census first and reads that column.

**Where the figure stands (ADR 8573).** Under the cross-reference index that reads one record a lookup
(ADR 7485), the page-one walk resolves two to four objects, almost always exactly one of them at or
beyond `E`: that one object is all `/N` and `/O` would remove. Cold, on the three launch-path rows
that are linearised, locating page one costs 0.08 to 0.26 ms in all, against `first_page_ms` bands
about forty milliseconds wide, so neither part is built. What reopens it is that census, cold,
printing a launch-path row whose page one is located in a measured share of its band.

## 8. A document's scripts are timed after the frame — **closed, a stage of the gate**

The gate's first-page child hands its viewer the runner a window at `on` hands it, so every row's
time to first page is a reader's who lets scripts run, and sends `Command::Presented` once the
frame's figures are read: the open sequence starts `pdf-script-worker` at its first trigger, and
the run prints `script_open spawn_ms=… first_run_ms=…` on the timeline. `opt_demo.pdf` bands the
two; a worker started before any row's frame fails the run. The spawn stays at the first trigger
rather than the present, and no realm is kept warm, for the reasons and figures ADR 1620 states.

## What is deliberately not here

**Nothing, since item 5 — and item 6, which is a *second* launch path rather than a sixth item on
this one.** This section used to say the first present was not yet an item because
nobody had split it; it is split now, and the half that is ours is item 5's second bullet.
