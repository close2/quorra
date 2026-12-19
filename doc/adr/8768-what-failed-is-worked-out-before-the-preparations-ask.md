# 8768 — What failed is worked out before the preparations ask

Session 3071. Status: **accepted, built** (`pdf-archive-convert`'s `prepare.rs`, `FailedRows`).
Todo 74 section 16; ADRs 1990, 2536, 2539, 2596, 2600, 2638, 2669, 2676, 2681, 2917 (the device
rows it adds).

## The decision

`Prepared::of` is some 1 700 lines of preparations in the dependency order its comments state, under
a `too_many_lines` expectation. Its first phase decides nothing else: it reads the input's failed
rows and adds the device row an output intent is prepared as for each route that writes device
colour the input did not use — an unreadable profile's alternate, a derived file's or a drawn
attachment's appended pages, a statement page, a packet's text — and whether an appended page
needs that intent. Every later step reads its two results and nothing it computed on the way. So
it is `FailedRows::of`, its comments moved whole, and `Prepared::of` begins by destructuring it;
the rebinding `let failed = failed;`, which ended the mutable phase, is the destructuring now.

This is a first cut, not the split. The remaining preparations read most of each other's locals,
and a split that passed them one by one would hide the dependency order the expectation's reason
defends; each further cut wants a struct for a group the later steps read from, as ADR 8589's
`Cut` and `Numbering` were. Todo 74 section 16 names the next group.

## Proved unchanged

`quorra-transform archive` built from `main`'s `prepare.rs` and from the change, over every
twenty-fifth file of `doc/pdf.js/test/pdfs` (38 files) to `--to 2b` and `--to 4`: 54 conversions
written and 22 refused with exit 4 in both. Every output file and every message is identical once
the creation and modification dates and the document identifiers are masked, and two runs of the
same build differ in exactly those (18 of the 130 files, the same 18 either way). The command's
worker cannot run under Valgrind (it refuses the Landlock call Valgrind does not know), so
callgrind ran `pdf_archive_convert::convert` in process from a probe over three of those files
(`rotated_freetexts.pdf`, `calrgb.pdf`, `franz_2.pdf`) to 2b, five runs an arm interleaved: median
651 398 192 instructions before, 651 378 717 after (−0.003%; identical runs spread 0.015%).
