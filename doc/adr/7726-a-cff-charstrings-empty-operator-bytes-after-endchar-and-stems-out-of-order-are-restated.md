# 7726 — A CFF charstring's empty operator, its bytes after `endchar` and its stems out of order are restated; a call into a subroutine the program lacks is refused

Session 2940. Status: **accepted**, built in `crates/pdf-font/src/cff_charstrings_followed.rs`
(`pdf_font::cff::with_charstrings_followed`), answered at the converter by
`crates/pdf-archive-convert/src/compact_layout.rs` under the rewrite `compact-font-layout-followed`.
Context: ADR 7317 (the judge, and the census naming these files), ADR 7277 (the layout's
restatement this follows), ADR 7445 (the Type 1 precedent: bytes after `endchar` removed, three-stem
hints written as their zones). Clauses: ISO 32000-2 §9.9 (Table 124); ISO 19005-2 section
6.2.11.2; ISO 19005-4 section 6.2.10.2. Adobe Technical Notes #5176 and #5177, whose notices grant
no copying: each rule is paraphrased under its section number (`doc/third-party-data.md`).

## The question

Round 2889's judge refuses six pdf.js files at `fonts/compact-font-programs-follow-their-format`
on their charstrings alone; their layout follows #5176. For each departure, is there a restatement
that invents nothing — every mark the producer stated kept, nothing a reader draws changed — or is
the program refused by name?

## What each file departs by (a probe of the judge's departures, every program)

| file | programs | the judge's departures (each a glyph's own bytes) | answer |
|---|---|---|---|
| `issue6132` | 13 | 265 path operators with no argument (`hlineto`, `vlineto`, `rlineto`, the curves), most just before `endchar` | restated (1) |
| `endchar.pdf` | 1 | glyph 102's `vvcurveto` with none | restated (1) |
| `issue18030` | 1 | `.notdef`'s `280 endchar endchar` | restated (2) |
| `bug1529502` | 1 | glyphs 24 and 28: `71 cntrmask` before any stem | restated (3) |
| `issue10084_reduced` | 1 | 156 `hstem`s after `vstem`s in 69 glyphs, none with a mask or a call | restated (4) |
| `issue8097_reduced` | 2 | glyph 95: `callgsubr` into an empty Global Subr INDEX, and with an empty stack | refused (5) |

## Decisions

**1. A path construction operator with no argument is removed** (`issue6132`, `endchar.pdf`).
#5177 section 4.1 defines each of `rlineto`, `hlineto`, `vlineto`, `rrcurveto`, `rcurveline`,
`rlinecurve`, `vvcurveto`, `hhcurveto`, `vhcurveto` and `hvcurveto` by its arguments: one or more
sets of them, each set one segment. With none there is no set, so the operator states no segment;
the stack it clears is empty. Removing the byte keeps every segment the glyph states, in its bytes.
A moveto with no argument is not taken: a moveto closes one contour and opens another, and
removing one would join two. Not invented: nothing is written; one byte the note gives no meaning
to is dropped.

**2. Bytes after the `endchar` that ends a glyph are removed** (`issue18030`: `.notdef`'s
`endchar endchar`). Sections 3.1 and 4.2 end a charstring at `endchar` and its run with it, so
no interpreter reads what follows. ADR 7445's Type 1 precedent, for the same reason.

**3. A `hintmask` or `cntrmask` with no stem hint declared is removed** (`bug1529502`, two glyphs,
`71 cntrmask` before the first `rmoveto`). Section 4.3 makes a mask one bit per declared stem,
padded to whole bytes, so a mask over no stem is no bytes long and selects nothing: the next byte
is the next operator, which is how `skrifa` reads it. The judge stops such a glyph at the mask,
since a length counted from nothing is not a length it vouches for; the restatement does not need
it to, because it is judged again and drawn again whole. The width before the mask (section 3.1's
optional width at the first stack-clearing operator) passes to the `rmoveto` after it, the next
such operator, which takes it. A counter mask over no counters controls nothing, so no
presentation is lost: no loss is recorded.

**4. Stems declared out of section 3.1's order are written horizontal first**
(`issue10084_reduced`: 69 glyphs that state `vstem` before `hstem`). Section 3.1 orders the hints
`hstem`, then `vstem`; section 4.3 numbers the stems by that order only for a mask to name them.
Where a glyph declares every stem at its start in its own bytes, holds no `hintmask` or
`cntrmask`, and calls no subroutine (every glyph of this program), the stems are the same set
whatever their order: each `hstem` and `vstem` is written with the bytes the producer gave it,
horizontal first, and the width moves to the front with them. No outline, advance or stem changes.
A glyph with a mask, a call or a stem past its start is refused by name.

**5. A call into a subroutine the program does not hold is refused** (`issue8097_reduced`, glyph
95 of two programs: `callgsubr` with an empty Global Subr INDEX, and with an empty stack). Section
4.7 locates a subroutine by its biased number in the INDEX; this INDEX holds none, so what the
glyph draws past the call is not in the file. Choosing an outline for it would be this
converter's, not the producer's: refused as `the CFF program's charstrings`, naming the glyph,
the byte and the section.

**The proof.** Every restated program is judged again whole — layout and charstrings — and every
glyph drawn from both programs: each segment and each advance the same, or the program is refused
(`DrawsOtherwise`). The judge lists at most 64 departures a pass, so the restatement repeats on what is left, and every pass is judged within what is left of the judge's one budget (ADR 7317's 50 000 000): a program built to need many passes costs no more than one built to need a long judgement, and a restatement the budget leaves unjudged is refused (`Unjudged`) rather than written. The converter then proves the drawing again (`compact_reals::draws_as_it_did`),
as for ADR 7277's restatements.

## Considered and not taken

- **Refusing all six by name.** Four of the five departures are forms around statements the
  program makes completely; refusing them would keep a conforming answer out of the archive
  for a byte no reader reads.
- **Supplying a value for the zero-argument operator** (a zero-length segment). It would draw a
  point no producer asked for: an invented mark, the authoring line.
- **Reordering stems in a glyph with a mask** by renumbering the mask's bits. It is arithmetic the
  note would allow, but no program on this disk needs it; it waits for one.
