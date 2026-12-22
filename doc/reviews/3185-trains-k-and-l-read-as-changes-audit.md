# Review 3185 — trains K and L read as changes, before they land

2026-12-22. A read-only audit of the twelve rounds stacked in two trains: 3149, 3151, 3154, 3148,
3150 and 3152 (train K, `24405c4fe..ed5e0ec1f`), and 3153, 3155, 3156, 3157, 3158 and 3159 (train L,
`ed5e0ec1f..cf40bc312`). It was worked in the worktree `pdf-viewer-audit3185`. Nothing was built or
run. Each finding is evidence from reading the code, and each names the failing test a fix round
writes first.

Findings: [`3185-trains-k-and-l-read-as-changes-audit/findings.json`](3185-trains-k-and-l-read-as-changes-audit/findings.json),
`3185-K01` to `K15` for train K and `L01` to `L05` for train L: **20 findings: 2 high, 10 medium,
8 low.**

## The question

Each round passed its gates on its own branch. What no gate had read is the rounds together, and each
fix as a change: what it broke, what it left at a sibling site, what is said when a new bound cuts,
whether a new test takes its value from the standard, and whether a counted regression can now pass a
merge unseen.

## The two high findings are both a new output with no bound on its size

- **K01.** The XFDF file kept at PDF/A-4f and 4e writes an inherited value once for each field under
  it. A 1 MiB `/V` above a hundred thousand children asks for about 100 GB from a file of about 2.3 MB.
- **K09.** Extracting one attachment now decodes every related file of its `/RF` into one list of
  events, up to 4 096 of them, with no bound on their bytes together. All may name one stream.

## The findings

| id | severity | round | one line |
|---|---|---|---|
| K01 | high | 3151 | The kept XFDF file has no size bound, and an inherited value is written once per field. |
| K02 | medium | 3151 | A field value stated as a stream, and a rich value that does not decode, are left out of the file with nothing said. |
| K03 | low | 3151 | The count of unnamed fields sees only the roots; a nameless node's named children are lost uncounted. |
| K04 | low | 3151 | The report offers the remedy where the action's removal cannot be made. |
| K05 | medium | 3148 | The redaction warning follows a Screen action back to the page, and names pages and fonts as payload. |
| K06 | medium | 3148 | Attributes in an indirect array, or in a stream, keep the summary the redaction was to remove. |
| K07 | low | 3148 | The warning's sentence holds a run of eighteen spaces. |
| K08 | medium | 3150 | A file with related files is handed over twice; the clause's example, which the test misquotes, lists the file itself. |
| K09 | high | 3150 | Related files are decoded together with no bound on their bytes, in the window's process. |
| K10 | low | 3150 | Every related PDF opens at the fragment meant for the file the link named. |
| K11 | low | 3150 | An AAC clip whose leading silence passes the reply's bound is refused for good. |
| K12 | medium | 3152, 3157 | The turn gate's witness depends on a sandbox worker the merge builds after it. |
| K13 | medium | 3152 | No counted row measures the work of a page turn, so a merge cannot see it grow. |
| K14 | medium | 3152 | A day judged in part, or not at all, still moves the start of the next bisection. |
| K15 | low | 3152 | The daily run can stop on the load of its own build, and drops the walk it had finished. |
| L01 | medium | 3156 | An indirect `/HalftoneName` is kept as the text of its reference and not as the name. |
| L02 | medium | 3155 | A Tab at a page's edge can read the whole page tree, and once for each page of it. |
| L03 | medium | 3155 | GTK's shrink to fit now fits the sheet, so the printer's margins cut the page and nothing says so. |
| L04 | low | 3155 | A radio set that must keep one button on still takes a text that is no button's name. |
| L05 | low | 3153 | Type 3 text in a clipping mode refuses the redaction, though §9.3.6 has it add nothing to the clip. |

## The rounds together

- 3152 and 3157 both change the turn gate, and K12 is where they meet: 3157's record gives the missing
  worker as why two readings differed, and 3152's merge order builds that worker after the gate.
- 3151, 3154, 3156 and 3159 each add a kept file to the converter. Their names, their report rows and
  the shipped profile's keys agree in the merged text. 3156 reads one entry in a way its siblings do
  not (L01), and 3151 alone kept no bound (K01).
- 3148 and 3153 both change the redaction, in different functions; the merged text does what both
  records say.

## What holds

- 3149's list of standard types, 3154's transfer functions and 3159's threshold screens, bounds
  included, with their tests.
- 3148's XFA readings; 3150's document memo, collection sort, artifact search, article cache, datum
  aliases and point data.
- 3153: a hidden form is entered with nothing drawn at both places a `Do` is skipped, and the count of
  codes agrees with the redaction's walk. The orientation test is exact for lines and curves.
- 3155: `/Bl`, `/PC`, `/PO` and `/Fo` come in the order ADR 9440 gives; the print defaults; the carried
  page keys and the inline elements' count.
- 3157's refusal of another profile, and its script row.
- 3158 against §7.5.4 to §7.5.8.4: the skipped `/Index` pair, the duplicates, the newest trailer of a
  rebuild, the inherited entries, the hybrid stream and the far header. Every new class is in the
  archive validator's map. The ledger notes the range changed say what the code does, but for
  §7.11.4.2's, which K08 and K09 qualify.

## What was read, and what was not

Read: the code and test change of each of the twelve commits, and the functions it touches as they
stand on the branch. ADRs 9399, 9407, 9415, 9423, 9424, 9439 to 9441, 9455 and 9463 to 9469, and 9096.
The change of the ledger, of `keep-everything.toml`, of `pdf-a-mitigations.md`, of `02-every-round.md`
and of `verify.md`.

**Not read**, and no claim is made of it: the rows of `pdf-model/src/geospatial/epsg/dataset.rs`, a
generated table; the `raster_golden` lines beyond their count, since no page was drawn; the range's
other ADRs; the teaching pages; the three audits train K carries as records (3166, 3169, 3170). No cost
in a finding was measured: each is worked out from the code.

## Fix groups, in order

No file is in two groups, so the groups can run beside each other.

1. **F4-related-files**: K09, K08, K10. `viewer-core/src/viewer/media.rs`,
   `pdf-model/src/attachment.rs`, `viewer-core/tests/attachment_offers.rs`.
2. **F1-the-xfdf-file**: K01, K02, K03, K04. `pdf-archive-convert/src/xfdf.rs`,
   `prepare/annotations_and_attachments.rs`, `lib.rs`.
3. **F6-the-merge-and-the-daily-run**: K13, K12, K14, K15. `tools/{batch,state,daily-clocks}.sh`,
   `render-raster/tests/turn_path.rs`, `doc/checks/turn-path.toml`.
4. **F3-the-redaction-report**: K06, K05, K07. `pdf-transform/src/redact/traces.rs`, `redact.rs`.
5. **F7-the-tab-walk**: L02. `viewer-core/src/viewer/editing.rs`, `pdf-model/src/tab_order.rs`.
6. **F8-the-gtk-print**: L03. `viewer-gtk/src/host/printing.rs`.
7. **F2-what-the-kept-files-hold**: L01. `pdf-archive-convert/src/halftones.rs`.
8. **F9-small-refusals**: L04, L05. `pdf-model/src/view/fields.rs`, `pdf-transform/src/redact/text.rs`.
9. **F5-the-sound-worker**: K11. `pdf-media-worker/src/aac.rs`.

## Questions

None.
