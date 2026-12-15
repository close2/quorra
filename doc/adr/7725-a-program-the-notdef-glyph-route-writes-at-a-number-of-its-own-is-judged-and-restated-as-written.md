# 7725 — A program the notdef-glyph route writes at a number of its own is judged and restated as written

Session 2940. Status: **accepted**, built in `crates/pdf-archive-convert/src/type1_format.rs` and
`crates/pdf-archive-convert/src/compact_layout.rs` (`followed` takes the `cmap` restatement's objects), wired in
`crates/pdf-archive-convert/src/prepare.rs`. Context: ADR 7621 (the same answer for sfnt programs), ADR 7445 (the
Type 1 charstring restatement `issue11477_reduced` needed), ADRs 2578 and 2620 (the route that gives a shown code
the glyph its program lacks). Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2
§9.9 (Table 124).

## The question

`pdf-font` restates `issue11477_reduced`'s Type 1 program clean (ADR 7445), yet the conversion's recheck
failed `fonts/type1-programs-follow-their-format` on its output. Which route writes the program unrestated?

## What was found

The font shows codes whose `/Differences` names glyphs its subset lacks, so the notdef-glyph route
(`fonts/cff_notdef_glyph.rs`, run from the `cmap` restatement `CmapRestated`) gives each one by writing the
program again — the source's, with the glyphs appended — **at a new object number**, under a new descriptor the
font names from then on. The Type 1 route answered only the numbers the validator named and the metrics route's
copies, so the restatement went to the source's number, which nothing in the output reaches any more, and the
program written was the source's charstrings, three-stem hints and all. The CFF route had the same gap
(`issue9278`'s programs are written this way); ADR 7621 had closed it for sfnt programs only.

## Decision

**Each route judges what is written, wherever it is written.** `type1_format::followed` and
`compact_layout::followed` take the `cmap` restatement's objects, as `sfnt_format::followed` does, and restate
each Type 1 or bare CFF program a descriptor among them names, as they restate the metrics route's copies. The
restated program goes over the route's at the same number, last (`Prepared::write_followed_programs_over`,
unchanged), so the glyphs given stay and the departures go. Nothing is invented: the restatement is the one ADR
7445 or ADR 7726 already argues, applied to the program that is actually written, and a program it cannot restate
is now refused by name before the output is written rather than failing the recheck after.

## Considered and not taken

- **Giving the glyphs to the restated program instead** (the notdef-glyph route starting from the row's
  restatement). Equivalent in the output, but it couples a font-identity route to every format row's answer;
  judging last, over whatever was written, is the order ADR 7621 set and covers any future writer too.
