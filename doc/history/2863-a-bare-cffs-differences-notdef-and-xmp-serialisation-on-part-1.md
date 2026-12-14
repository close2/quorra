# 2863 — A bare CFF's `/Differences` `.notdef` held to glyph 0's width, and XMP serialisation read on Part 1

Lane 5, in `pdf-viewer-lane5`, branch `round-2863` from `main` at `e0937832f`. Round 2854's *Left* (1) and (2).

**Bare CFF (ADR 7109).** ISO 32000-2 §9.6.5.2's `/Differences` maps codes to names of glyph descriptions in the
program, §9.6.2.1's NOTE 1 makes a CFF the same algorithm's other format, and Technical Note #5176 section 11 makes
glyph 0 `.notdef` in every CFF: so a `/Differences` `.notdef` selects glyph 0 and Table 109 holds the dictionary's
width to glyph 0's charstring width. The program's own encoding spelling `.notdef` at an unassigned code stays a code
with no glyph (ADR 7038). `pdf-font` now keeps which encoding gave each name: `simple_code_table` returns the codes the
built-in encoding named, `LoadedFont` holds them beside the names as `SelectedNames`, `glyph_name_origin` answers
`GlyphNameOrigin::Document` or `Program`, and `named_notdef` answers a bare CFF's `.notdef` for `Document` only (a
Type 1 program unchanged). Tested on the shipped serif face; the control is the program's own `.notdef`, no width.

**XMP (ADR 7110).** Adobe's *XMP Specification Part 1* (2012) fetched under A2310 item 2 and catalogued in
`doc/third-party-data.md` (held outside the tree; cited and paraphrased, its notice grants nothing). It prints itself as
ISO 16684-1:2011(E) and reads word for word as the held preview over their overlap, so it is read as that text. Part 2
imports clause 7 through *conform*, part 4 through §14.3.2's grammar. A second walk in `pdf_model::xmp`
(`Xmp::rdf_serialisation`) reads what a spelling shows: new row `metadata/xmp-packets-use-only-the-rdf-xmp-presents`
(both parts; sections 7.2, 7.4, 7.5, 7.8, 7.9.2.5, 7.9.3.3), and `metadata/xmp-packets-describe-one-resource` (part 2,
sections 6.1 and 7.4) `Unchecked` → `Implemented`. The umbrella serialisation row stays `Unchecked`, its reason now a
missing reader of each value's form, not a missing text. Converter consequence written for lane 4 in ADR 7110.

**Teaching.** Re-read whole and stamped: the glyph walk's stages 1–4, the text walk's stage 1, the PDF/A walk's stage 5,
and each whole walk. Only the PDF/A walk's counts moved, rerun on the invoice: 151 met, over 159, ten not checked.

**Ledger.** §9.6.5.2 (`implemented`) gains two tests. PDF/A: one new `Implemented` row, one `Unchecked` → `Implemented`.
No owner audit file edited; `expected-failures-current.json` unchanged (empty).

**Gates.** `final.sh` over `pdf-font`'s 33 reverse dependencies and itself, one run, stamps equal: fmt 0, clippy 0, bins 0,
windows 0, nextest 100, audit-diff 0, doc 0, conformance 100, fuzz 0, the validator's corpus 0, the converter's corpus 0,
`pdf-model` corpus 0, `raster_golden` 0, `drawn_while_read` 0. Nextest's one failure (9590 of 9591), not in the
manifest: the converter's unconsidered-requirements ratchet naming the two XMP rows, now listed in
`archive_unconsidered.txt` for lane 4. Conformance's two: this paragraph's placeholder, and `metadata.rs`'s held
history count falling from 3 to 2 (a sentence the module comment no longer carries), now written down. After those
three edits the ratchet test (0) and conformance (0) were rerun alone, on this record.

**Left, in order.** (1) The same `.notdef` reading for an `OpenType` program's `CFF ` table. (2) Sections 7.5 to
7.9's value-form shapes, which need `pdf_model::xmp` to report each value's spelling. (3) A top-level description with
no `rdf:about`, measured on the corpus first. (4) Lane 4's answer for the two XMP rows. (5) The ICC texts; the Type 1
and CFF validators (ADR 6439).
