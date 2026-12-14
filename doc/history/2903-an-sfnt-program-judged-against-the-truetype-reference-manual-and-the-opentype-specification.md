# 2903 — An sfnt program judged against the TrueType Reference Manual and the OpenType specification

Lane 5, `round-2903` from `main` at `5e3e6fe38`: round 2896's *Left* (2). ADRs 7430 to 7436 and Q2404 unused.

**The texts.** ISO/IEC 14496-22 is not held; A2310 admits OpenType 1.9.1, so no question was filed. The Manual's
chapter 6 and OpenType's font-file and seven table pages were read on their sites (`doc/third-party-data.md`) and
are paraphrased by page; where they differ, what either admits is admitted (§9.6.3 and its NOTE 1).

**The judge (ADR 7429).** `pdf_font::sfnt_conformance::judge` (`crates/pdf-font/src/sfnt_conformance.rs`) reads the
directory (search fields, tag order, tables inside, aligned, zero padding, checksums, `checkSumAdjustment`), `head`,
`maxp` (1.0 under `glyf`, 0.5 under `CFF `), `hhea`/`hmtx`, `loca` and every `glyf` description whole (contour ends,
flags, coordinates, components, no cycle), and `cmap`'s records and nine formats, naming each departure with its table
and byte. Not judged, each said why: the instructions, other tables, outline-derived values, one-text rules. Budget
ADR 7317's 50 000 000; at most 64 departures listed. 18 tests, each fixture's verdict from the page it cites.

**The row.** New `fonts/sfnt-programs-follow-their-format` (both parts, `Implemented`): every `/FontFile2` and
`/FontFile3` `OpenType` program opening with a scaler type, its `CFF ` table then judged as a bare CFF. The umbrella
stays `Unchecked` (instructions, other tables) and still names every sfnt program. Coverage and editions carry the
row; `archive_unconsidered.txt` gains one line (the orchestrator's leave, nothing else in `pdf-archive-convert`).
Fuzz target `sfnt_conformance`, seeded by `sfnt`'s recipe.

**Evidence.** 4 485 documents: 2 897 sfnt programs, all read whole in 1.3 s, the most work 961 368 (pdf.js
`issue5994`). 377 conform, 2 520 depart in 1 097 files: first a checksum in 1 791 (mostly stated 0), a table off its
boundary in 475, search fields 130, tag order 59, composite bit 4 37, `cmap` order 22, six others; no `CFF ` table
departs. The converter, with no answer for the row, refuses it on 202 pdf.js files a profile (3 more outputs
still fail it), 155 to 157 of its other corpora's, and 47, 9, 19 and 58 of the press corpus's (2b, 2u, 2a, 4).

**Teaching, ledger, `vstem3`.** No stamped stage rests on a changed file; §9.9 gains the judge and two tests; no
owner audit file. `vstem3`'s entry asks equal centre distances, no tolerance: ADR 7373's reading is the only one.

**Gates.** One `final.sh` run, on the source before the last edit (repair-census markers in the judge alone), stopped
in the walk-lock queue before pdf-model's three corpora: fmt 0, clippy 0, bins 0, windows 0, nextest 100 (9 785 run,
15 failed: ten `pdf-archive-convert` archive tests, three viewers' Shift+A conversions, `viewer-ffi`'s ABI test, `quorra-transform`'s
report, each a file the converter now refuses on the row), audit-diff 0 printing those 15 as new (expected 0), doc 0,
conformance 100 (the repair census, since fixed, and this paragraph's placeholder), fuzz 0, the validator's corpus 0,
the converter's corpus 101 (two tests, the same refusals). On the final source conformance alone: 0 (its records
test rerun after this file was cut to 40 lines); the rest waits on lane 4's answer.

**Left, in order.** (1) Lane 4's answer for the row (`checksummed`, a re-laid directory), then the gates rerun.
(2) A TrueType instruction interpreter. (3) Round 2863's `OpenType` `CFF ` forms.
