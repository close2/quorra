# 7109 — A bare CFF's `/Differences` `.notdef` is held to glyph 0's width

Session 2863. Status: **accepted**, built in `crates/pdf-font/src/name_keyed.rs` (`simple_code_table`'s third value),
`crates/pdf-font/src/loading.rs` (`GlyphNameOrigin`, `SelectedNames`),
`crates/pdf-font/src/loading/codes.rs` (`LoadedFont::glyph_name_origin`) and `crates/pdf-font/src/loading/program.rs`
(`LoadedFont::named_notdef`), which `crates/pdf-font/src/shown.rs` (`width_disagreement`) and
`crates/pdf-archive/src/table/fonts.rs` (`widths_agree_with_the_program`) read. Context: ADR 6678, which built the Type 1
half; ADR 7038, which read the bare CFF's own encoding and left this. Clauses: ISO 32000-2 §9.6.2.1 (Table 109, NOTE 1),
§9.6.5.1 (Table 112), §9.6.5.2; ISO 19005-2 section 6.2.11.5; ISO 19005-4 section 6.2.10.5; Adobe Technical Note #5176
sections 11 and 12 (cited and paraphrased).

## The question

ADR 7038 decided that a code a bare CFF's *own* encoding leaves without a glyph names none, although the table this crate
builds spells it `.notdef` (Appendix B's predefined encodings print `.notdef` at every code they assign nothing). A
`/Differences` entry naming `.notdef` produces the same string in the same table. What width does the clause require for
that code, and how does `pdf-font` tell the two apart?

## What the texts say

§9.6.5.2: an `/Encoding` "shall override a Type 1 font's mapping from character codes to character names", and

> The Differences array maps codes to the names of glyph descriptions that exist in the font program, regardless of
> whether those glyphs are referenced by the font's built -in encoding or by the encoding specified in the BaseEncoding
> entry.

§9.6.2.1's NOTE 1 makes a CFF "functionally equivalent" to a Type 1 program, and §9.9.1 sends a CFF table through
§9.6.5.2, so the same algorithm governs a bare CFF. Technical Note #5176 section 11 makes glyph 0 `.notdef`, present in
every font: a `/Differences` `.notdef` therefore names a glyph description that exists, glyph 0, and the code draws it.
Its Type 2 charstring states a width (or the Private DICT's `defaultWidthX`), and Table 109 requires the dictionary's
widths to "be consistent with the actual widths given in the font program". Section 6.2.11.5 (part 4's 6.2.10.5) holds
every glyph referenced for rendering to that consistency and names no glyph it leaves out.

## The decision

**The width the clause requires is glyph 0's charstring width**, compared against `/Widths` (or `/MissingWidth` outside
the range) to a thousandth of a unit, as for every other glyph. A code the program's own encoding spells `.notdef` stays
passed over (ADR 7038).

**The distinction is the name's origin, typed.** `simple_code_table` layers the program's built-in names into the slots the
document's `/Encoding` left empty, and now returns the set of codes it filled that way; `LoadedFont` keeps it beside the names as `SelectedNames`, and
`glyph_name_origin` answers `GlyphNameOrigin::Document` or `GlyphNameOrigin::Program` for any named code.
`named_notdef` answers a bare CFF's `.notdef` only for `Document`. A Type 1 program keeps both origins (ADR 6645: its
array holds the *name* `.notdef` in each filled slot), so its behaviour is unchanged. A string test could not do this:
both origins spell the same eight bytes, and `pdf-font`'s test control is exactly that pair.

## Consequences

- A file whose `/Widths` disagrees with glyph 0's width at a code its `/Differences` names `.notdef`, in an embedded bare
  CFF, now fails section 6.2.11.5 / 6.2.10.5 as well as 6.2.11.8 / 6.2.10.9 (the latter unchanged).
- The converter's width restatement reads the same `program_advance` (`pdf-archive-convert`'s `program_statement`), so
  such a code is restated to glyph 0's width where it restates; which files it restates is its own decision.
- Layout is untouched: `metrics::program_widths` still skips glyph 0 when filling a dictionary with no `/Widths`.
- **Left**: an `OpenType` program whose `CFF ` table is reached through §9.6.5.2 (`type1_cff_in_opentype`) records the
  origin too but `named_notdef` does not answer it, since its `hmtx` and charstring widths are two statements and the
  second (`program_charstring_advance`) reads `program_glyph` only. The same reading applies; it is the next step.
