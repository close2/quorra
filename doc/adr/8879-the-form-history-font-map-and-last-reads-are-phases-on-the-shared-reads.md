# 8879 — The form, history, font-map and last reads are phases on the shared `Reads`

Session 3085. Status: **accepted, built** (`pdf-archive-convert`'s `prepare.rs`: `FormReads`,
`HistoryReads`, `FontRestatements`, `LastReads`). Todo 74 section 16; ADR 8871 (the shared `Reads`
and the shape these follow), ADRs 8768, 8789 and 8847 (the phases before); ADRs 1257 (the
dynamic form), 2674, 2681, 8501 (the history cut, the information rows, the
parent tree), 2246, 3570, 7157, 7382 (the font restatements), 0947, 1199, 1209, 2568 (the actions
and the external data).

## The decision

Todo 74 section 16 named four more stretches of `Prepared::of` that take no object number from
`Spare` and whose later readers read only their results. Each is now a struct with an `of` that
borrows the one `Reads`, which is built once the survey is out of `Surveyed` rather than just before
`NamedLosses`, since the first of these phases comes before the fonts:

- **`FormReads`**: the reference XObjects an operator's `preserve` keeps, then the interactive form
  read once for each of `/NeedAppearances` and `/XFA`, with ADR 1257's refusal of a dynamic form.
- **`HistoryReads`**: ISO 19005-4 section 6.7.5's incomplete history entries cut from the packets as
  the editors before it left them (handed in as one `Edited` with no history yet), section 6.1.3's
  information rows read against the packet that cut leaves, the entries their statement page lists,
  and the parent tree rebuilt. `Prepared::of` builds the `Edited` the packet is written from by
  adding the cut to the same value.
- **`FontRestatements`**: the identity `CIDToGIDMap` and the font maps as read, each with its history
  entry, after the substitution whose written fonts the first reads.
- **`LastReads`**: the structure tree's fence, §12.6's action trees read after the annotations the
  subtype rows remove, the external data out of what the caller resolved and the plan names, and the
  `/ActualText` entries removed.

Every preparation that takes a number from `Spare` stays where it was, in the order it takes them.
Two reads move, each past one such preparation: the reference XObjects from between the shipped
CMaps and the transcodes to after the transcodes, and the actual texts from after the page
boundaries to before them. Both are functions of the document, the report and the target alone, so
which runs first decides nothing, and no number moves. `Prepared::of` goes from 1 030 lines to 900
and keeps its `too_many_lines` expectation. What is left in it is the preparations that take a
number, with the histories and withdrawals between them that read the packet's outcome; todo 74
section 16 says why a further cut is a different argument.

## Proved unchanged

`quorra-transform archive` built from `main`'s `prepare.rs` and `supplied_cmyk.rs` and from the
change (this ADR's four phases and ADR 8878's removal), each arm in a directory of its own with its
own `quorra-transform-worker` (the two differ), over the 38 pdf.js files to 2b and 4 and the veraPDF
corpus's `PDF_A-2b` (986) and `PDF_A-4` (487) directories: 1 549 conversions, 1 165 written and 384
refused with exit 4 in each arm. All 2 714 outputs and messages are identical once dates and
identifiers are masked; the 74 that differ raw are the same 74 in which two runs of the change's
build differ.
Callgrind ran `convert` in process over `rotated_freetexts.pdf`, `calrgb.pdf` and `franz_2.pdf` to
2b, five runs an arm interleaved: median 654 489 535 instructions before and 654 445 439 after
(−0.007%), the arms' runs spread 0.010% and 0.022%.
