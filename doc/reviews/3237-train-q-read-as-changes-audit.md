# Review 3237 — train Q read as changes, before it lands

2026-12-22. A read-only audit of the five commits stacked on `land-Q`: `13320c282` (round 3232, the daily clock run
and the quotation gate), `ef678c556` (3222, questions and marks), `01ba5f1f8` (3220, hostile content and layers),
`25d464ff4` (3207, thin marks) and `5317707a8` (3225, what a screen reader is told). It was worked in the worktree
`pdf-viewer-audit3237`. Nothing was built or run. Each finding is evidence from reading the code, and each names the
failing test a fix round writes first.

Findings: [`3237-train-q-read-as-changes-audit/findings.json`](3237-train-q-read-as-changes-audit/findings.json),
`3237-C01` to `C07`: **7 findings: 1 high, 4 medium, 2 low.**

**C01 is new in round 3222 and holds the train.** The others can follow it.

## The question

Can a yes be spent on something other than what was asked? Can a mark or an edit land elsewhere, or be lost unsaid? Is
a page's paint laid down twice, or taken off by a layer it is not in? Can a stream or a table make the program recurse,
or cost the square of its length? Is a screen reader told what the page shows? Do the two sides of the confined wire
agree? And where two of the five touched one function, does the merge mean what each meant?

## Where the findings gather

- **A question outlives the file it was about** (C01, C02). Round 3222 made questions wait for one another, where
  before the later one replaced the earlier. What a question names was not looked at again: a tab, whose file the first
  answer may have replaced, or a purpose, of which the core remembers one.
- **An exception stated for a colour and not for its mask** (C03). ADR 9686 carries ADR 3006's sentence on to fills. The
  sentence is true of a colour that is opaque where it lands, and a soft mask makes one that is not.
- **What a table's cells hold** (C04, C06). Round 3225 no longer reads a whole table to know what is on the page, and its
  two shortcuts forget what is deeper than a cell and which table a bound was spent on.

## The findings

| id | severity | what |
|---|---|---|
| C01 | high | A yes to one document's scripts, import or full screen goes to the file a link put in its tab. New in 3222 for the Qt, C and quorra windows. |
| C02 | medium | Two files of one purpose are asked about and the core remembers one: the wrong request is answered, and the second yes does nothing and says nothing. |
| C03 | medium | An opaque fill or stroke under a soft mask is laid down twice where its portions overlap, on the processor and on raster; Vello is right. |
| C04 | medium | Content below a cell of another page is left out of the accessibility tree, and the tree says it is whole. New in 3225. |
| C05 | medium | A replaced section's languages are found by a walk that is quadratic in the stream. New in 3225. |
| C06 | low | A table's spent bound takes the places from the cells of every later table. New in 3225. |
| C07 | low | Two items out of order on one line are read with a space in the name and without one in the line. New in 3225. |

## Where the commits meet

- 3222 and 3225 share `view.rs`, `view/annotations.rs`, `viewer.rs`, `viewer/geometry.rs`, the wire and the C header.
  The wire is `PDFVCF33` in `MAGIC` and in `doc/ui-boundary.md`, and 3222's new command is carried on both sides.
  3225's reading asks a new question of an annotation, `annotation_withheld`, which does not know of one a person
  deleted; its one caller adds the deleted ones itself, so 3222's rule holds there.
- 3220 and 3225 share `annotation.rs` and `content.rs`. The hand-made join says what both meant: what is hidden, what
  is withheld and what is displayed stay three questions.
- 3207 and 3232 share no source file with the other three or with each other.

## What holds

- **Consent.** A question's subject and its words travel together through the queue. A withdrawn script question is
  not answered by the dialogue still on the screen. A removal is answered for the file whose names were listed: every
  replacement in a tab, after a password prompt or without one, goes through `Arrivals::settle` and gets a new sitting.
- **Marks.** Free text goes to the page under it or is refused aloud. The editor, the files panel, the focus and replies
  read the annotations as a person left them.
- **Hostile content.** Dictionaries and arrays share one count and are stepped over without recursion. The division of a
  long page keeps a statement only as its operator reads it. A mask built in a hidden layer is built whole, and the
  layer's own marks stay hidden.
- **Thin marks.** The transfer channel's shared draws give each pixel the highest run over it, whatever the order of
  the draws, and every pass takes at least one run. The overlap asked over a mark's own columns starts at its first
  column on the page, so nothing cut off on the left is missed. The chord count is the curve's own bound.
- **The clocks.** The walk's processors and ceiling are handed over and never derived twice, a walk outside them ignores
  them, and an unreadable cpuset claims nothing. The bands that moved are the three the owner's answer names. The
  quotation gate can only pass more than it did, by words of a neighbouring clause on a shared page, and prints those.
- **The tests.** Those read would fail with their fixes taken out. C03 and C04 name a shape the tests beside them do not
  use: every new test of C03's states no mask, and C04's cells hold their content directly.

## What was read, and what was not

Read whole: the source, the ADRs and the tests of 3207, 3220, 3222 and 3225, and the source, the scripts and the gate's
tests of 3232; around them the functions they change, among them the core's `outcomes.rs`, the plan of the divided
page, the soft mask, the structure walk and the windows' question handling.

**Not read whole.** 3232's `daily_clocks` test; the held patches in Q2708 and Q2721, which are not in the tree; the C++
of the Qt window beyond its question dialogues; the ledger rows and the teaching stamps, which the merge restamps.
**Not asked**: whether the merge passes its gates, and what round 3229 changes.

## Fix groups

In order. G1 lands before the train; G2 follows it, since the answer it changes is written in a file of G1's. G3, G4
and G5 share no file with those or with each other and can run beside them.

1. **G1, questions** (C01): `viewer-host`'s `question_queue.rs`, `presentation_pump.rs`, `native_window.rs`,
   `native_window/requests.rs`; `quorra`'s `app.rs` and `dispatch.rs`.
2. **G2, requests** (C02): `viewer-core`'s `interact.rs`, `open.rs`, `command.rs`, `event.rs`, `viewer/outcomes.rs`;
   `viewer-confined`'s `protocol.rs`.
3. **G3, one object** (C03): `render-cpu`'s `one_object.rs`, `fill.rs`, `stroke.rs`; `raster-gpu`'s `encode/fill.rs`;
   `render-raster`'s `stroke.rs`; `pdf-render`'s `thin_segment.rs`.
4. **G4, structure** (C04, C06, C07): `viewer-core`'s `accessibility.rs` and `viewer/geometry.rs`.
5. **G5, marked content** (C05): `pdf-model`'s `content/run/marked_ops.rs` and `content/text/readback.rs`.
