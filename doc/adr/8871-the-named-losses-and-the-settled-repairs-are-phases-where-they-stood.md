# 8871 — The losses the history names, and the repairs settled after the photographs, are phases where they stood

Session 3084. Status: **accepted, built** (`pdf-archive-convert`'s `prepare.rs`: `Reads`,
`NamedLosses`, `SettledRepairs`). Todo 74 section 16; ADRs 8768, 8789 and 8847 (the phases before
these, whose shape they follow); ADRs 1964, 2498, 2638, 2689, 2693, 2749, 2907, 3494, 7093, 8677
(the entries named), 3521, 3522, 3533, 3643 (the damaged data and the reals).

## The decision

Past the Type 3 glyph procedures, `Prepared::of` held two stretches that take no number from `Spare`
and whose later readers read only their results:

- **`NamedLosses`**: the entries the packet's history names before the packet is written, each a
  condition of its rewrite — the transfer functions, smoothing, the halftone names, the unselected
  appearances, the hover shape, the overprint modes and the supplied `/DefaultCMYK`'s states, the runs
  as drawn, the Type 3 widths, the undecodable streams and the ASCII data — with the three stream
  preparations (`transfers`, `undecodable`, `ascii_data`) whose entries three of them are. ADR 8847
  left the two annotation histories out of `AnnotationReads` for this group.
- **`SettledRepairs`**: section 5.1's damaged data answered, section 6.1.13's values walked and
  settled as reals against every stream another repair writes, then the damaged-data answer settled
  against the reals, with its history entry. The streams the other repairs write are handed in as one
  list in the order they were prepared, the order the walk's `others` always had.

Both stay where they stood, so the order of every preparation is unchanged, and both borrow one
`Reads` (the plan, the document, the report, the failed rows and the survey) rather than taking
five arguments each beside their own. `Prepared::of` keeps its `too_many_lines` expectation.

Not taken in: the photographed set and the TrueType preparation that follow, which read the fonts'
output and take `Spare`; the form, XFA and reference-XObject reads before the fonts, left for a cut
of their own with the history cut, the information rows and the parent tree (todo 74 section 16).

## Proved unchanged

`quorra-transform archive` built from `main`'s `prepare.rs` and from the change, each arm in a
directory of its own with its own `quorra-transform-worker` (the two workers differ), over the 38
pdf.js files to 2b and 4 and the veraPDF corpus's `PDF_A-2b` (986) and `PDF_A-4` (487) directories:
1 549 conversions, 1 165 written and 384 refused with exit 4 in every arm. All 2 714 outputs and
messages are identical once dates and identifiers are masked; the 74 that differ raw are the same 74
in which two runs of the change's build differ. Callgrind ran `convert` in process over
`rotated_freetexts.pdf`, `calrgb.pdf` and `franz_2.pdf` to 2b, five runs an arm interleaved: median
651 487 851 instructions before and 651 479 642 after (−0.001%), the arms' runs spread 0.027% and
0.012%.
