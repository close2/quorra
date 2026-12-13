# 2859 — An embedded PDF/A file judged by the part it may claim, and ICC.1:2010-12 held

Lane 5, in `pdf-viewer-lane5`, branch `round-2859` from `main` at `60bfd9c83`. Round 2853 found a PDF/A-2b file
admitted with an embedded PDF/A-4 file; this round reads the clause, then catalogues the ICC text A2310 fetched.

**Embedded files (ADR 7077).** ISO 19005-2 section 6.8 admits an embedded file that complies with part 1 or part 2;
ISO 19005-4 section 6.9 one that conforms with part 1, 2 or 4. Each part has a conforming file state its own part
number (6.6.4, 6.7.3), so a file naming a part off its container's list conforms to none on it and fails on that
alone. `embedded-files/embedded-file-is-itself-pdfa` (and its part 4 twin) now reads the declared part
(`metadata::declared_part`) against `admitted(part)`; the verdict memo is keyed by the enclosing part too;
`pdf_archive::table::embedded_file_fails` takes the target, which the converter's in-place rejudging passes. The
converter's answer is unchanged: the failing embedded file is taken out and the loss named. Part 3's own section 6.8
is not read (A60: not held, not a target). One test walks parts 1 to 4 inside part 2 and part 4. On round 2853's 22
outputs at 2b the new check refuses 11, the same 11 veraPDF fails on 6.8 alone.

**ICC.1:2010-12 (ADR 7078).** `IccEdition::TwentyTen`, version 4.3.0.0 (section 7.2.4), Profile ID by section
7.2.18's method, required tags by clause 8, whose display and output lists are ICC.1:2022's. Part 2's 6.2.4.2
disjunction gains it as ISO 15076-1:2010's text; it admits nothing ICC.1:1998-09 refuses, so no part 2 tag verdict
moves. Profiles stating 4.3.0 are now judged where rows key on the version (6.2.3's destination profile, part 4's
6.2.4.2 tags, a JPEG 2000 `colr` profile). `pdf-colour`'s ICC reader keeps no required-tag list: nothing to extend.

**Ledger.** No PDF/A row changes status (`embedded-file-is-itself-pdfa` and the ICC tag rows stay `Implemented`;
`icc-profiles-conform-to-a-permitted-edition` stays `Unchecked`, its text now naming three held texts of four). No ISO
32000 clause row touched. No owner audit file edited; `expected-failures-current.json` unchanged (empty).

**Gates.** `final.sh` over `pdf-archive` and its eighteen reverse dependencies, one run, stamps equal: fmt 0, clippy 0,
bins 0, windows 0, nextest 0 (4979 of 4979), audit-diff 0 (failed 0, expected 0), doc 0, conformance 100, fuzz 0, the
validator's corpus 0, the converter's corpus 0, `pdf-model` corpus 0, `raster_golden` 0, `drawn_while_read` 0.
Conformance failed only on this paragraph's placeholder; rerun on this record: 0 (540 of 540).

**Left, in order.** (1) ICC.1:2003-09 (4.1.0): the ICC's request page has no form. (2) Each class's input form
(`scnr`) under ICC.1:2010-12 and ICC.1:2022. (3) The XMP serialisation on Adobe's Part 1. (4) The font validators.
