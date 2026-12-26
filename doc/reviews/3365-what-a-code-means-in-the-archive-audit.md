# Review 3365 — What a code means in the archive

2026-12-26. A read-only audit of round 3345 (`eec0f36d7`, ADRs 10302 to 10305), read as a change by a reader who did not write it. It was
worked in the worktree `pdf-viewer-audit3365`. Nothing was built or run: every finding rests on the code read, and each names the test a fix
round writes first. No test named here has been seen red.

Findings: [findings.json](3365-what-a-code-means-in-the-archive-audit/findings.json). **0 high, 2 medium, 2 low.**

| id | severity | what | from this commit | group |
|---|---|---|---|---|
| 3365-C01 | medium | An `/Encoding` taken from a font still takes its characters with it, unsaid, where the new map cannot keep every part | half mended by it | F1 |
| 3365-C02 | medium | A TrueType font written as Type1 is named by its program's glyph names, which replace the text it stated | older | F2 |
| 3365-C03 | low | A font is declined for redrawing where a count reaches a code the file says nothing of | yes | F1 |
| 3365-C04 | low | Names this reader assumed are written as the file's beside an embedded face | older | F3 |

## Whether the train may carry it

Yes. In what was read, the commit makes no archive say something false that was not said before. C01 is a loss that was there and that the
commit ends for most fonts. C03 is the one step back, and it refuses rather than misstates.

## The one place, against the clause

§9.10.2 gives its methods "in the priority given": the `/ToUnicode`, then the glyph name for a simple font, then the collection for a
composite one. `Source::says` keeps that order. The producer's value comes first where it is usable. The font's own stated text comes next, then this
reader's count, and it is a count only where the reader itself would read the code by counting. Last comes "nothing says", for which the clause leaves
a processor to its own choice. A counted value is never written as a mapping.

Held under attack: sources that contradict each other, sequences and ligatures, surrogate pairs and halves, U+0000, U+FEFF and U+FFFE,
U+FFFD as the file's own word, private-use values at Level A, one-byte and two-byte codes of equal value, a predefined CMap, a Type 3 font
with and without `/BaseEncoding`, and differences beside a base encoding.

## The routes

| asks what a code means | what it does with the answer |
|---|---|
| a font that owes a map (`derive_one`, `map_of_every_code`) | right |
| a map beside a given encoding (`map_beside`) | right, and the loss is named at the right row |
| an encoding taken away (`for_a_removed_encoding`, three callers) | **C01** |
| a font drawn again (`redrawn/written.rs`) | **C03** |

| does not ask | why it may, or not |
|---|---|
| `font_files/type1_names.rs` | **C02** |
| `fonts/described.rs`, `described/from_*.rs`, `shipped_program.rs` | **C04** |
| `font_maps/to_unicode.rs`, `to_unicode/placeholders.rs` | they write the producer's own map again, and prove that it answers alike |
| `font_maps/encoding_cmap.rs`, `encoding_cmaps.rs` | the CIDs are proved the same for every code |
| `collections.rs` | it restates a collection where this reader reads no text by it, or where the program names it |
| `fonts/rekeyed.rs`, `machine_cid.rs`, `pack.rs` | the producer's map and CIDs stay; a counted code is refused, not used |
| `fonts/fresh_cid.rs`, `cid_notdef_glyph.rs` | the text before and after is compared |
| `cff_notdef_glyph.rs`, `empty.rs`, Type 3's `.notdef` | the file's name is kept, or one that states no character |
| `fonts/twin_codes.rs` | argued by ADR 2723 |
| the unshown font of `sites.rs`, `standard_route_names` | the names are the file's own |
| the picture's text layer, `preserve.rs`, `reader_resources.rs` | they write new text and its own map |

The validator's crate writes neither a map nor an encoding.

## What is said

- `unknown-character` is asked in each profile that converts, and the stopping profiles stay stopping. No case was found where it is said and
  nothing was lost. C01 is the case where a character is lost and it is not said.
- A picture of a page does not name the loss again for a counted code: its text layer already lists that code as unnamed.
- U+FFFD at a code of which the file says nothing is no loss, and is counted in the report as before.
- A font made symbolic keeps its glyphs: the callers compare each shown code before the encoding goes.

## The bounds, the sorted names, the joins

- **ADR 10304.** Each code is looked up once and the priority among ranges is kept.
- **ADR 10305.** The sort is stable, so the first glyph of a name is still the one found. The cost no longer depends on the order.
- **Round 3351** meets this commit in how a new object's number is found, in `prepare.rs`, `redrawn.rs` and its tests. Both changes are present
  in each function. **Round 3358** touched none of the files in question.

## Doubts not filed

- At part 4, where the survey did not read every string, a symbolic font's restated `cmap` and a placeholder in its `/ToUnicode` can meet. The map
  without the placeholder is then written over the one that kept the encoding's names. It needs three rare things at once and was not
  followed to its end.
- `placeholders.rs` keeps the codes it took out by value and not by length. A map that holds `<01>` and `<0001>` would be asked about both.

## Fix groups

1. **F1** (C01, C03): `to_unicode.rs`, `to_unicode/by_code.rs`, `sites.rs`, `fonts/truetype_cmap.rs`, `fonts/made_symbolic.rs`,
   `redrawn/written.rs`. **Round 3364 has C01's first case as an item of its brief**; the second case and C03 belong with it.
2. **F2** (C02): `font_files.rs`, `font_files/type1_names.rs`, `rewrite/values.rs`.
3. **F3** (C04): `pdf-font`'s `shipped_program.rs`; `fonts/described.rs` and its `from_*.rs`.

No two share a source file. F2 and F3 call `map_beside`, whose signature F1 leaves alone.

## What was read, and what was not

Read whole: the converter's `to_unicode` directory, `redrawn.rs`, `redrawn/written.rs`, `fonts/made_symbolic.rs`, `empty.rs`, `cff_notdef_glyph.rs`,
`encoding_cmaps.rs`, `type1_names.rs`; the commit's source diffs and ADRs; review 3344. In part, the functions named above and those around
them: `sites.rs`, `prepare.rs`, `rewrite.rs`, `decision.rs`, `font_maps`, `truetype_cmap.rs`, `described.rs`, the composite routes,
`collections.rs`, the text layer; in `pdf-font`, `tounicode.rs`, `codes.rs`, `glyph_names.rs`, `opening.rs`, `shipped_program.rs`; in `pdf-model`, `type3.rs`
and `show.rs`; the validator's `table/fonts.rs`.

Not read: `glyph_indices.rs`; most of `reader_resources.rs`, `preserve.rs`, `report.rs` and `lib.rs`; the bodies of `tounicode.rs`'s tests; the
conformance ledger's changed rows beyond their opening words; the teaching page's change. ISO 19005's text is not in the tree, so what it asks was taken from the ADRs
and the validator. No file was converted, so how many files these findings reach is not known.
