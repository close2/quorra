# Review 3167 — the font programs the converter restates, repairs and embeds, against the font standards

2026-12-21. A read-only audit of `pdf-font`'s repairs, format judges and writers, and of the PDF/A
converter's font routes, over what was written since 2026-12-04. It audits `round-3161`
(`9a33122af`), the converter's unlanded stack, and was worked in the worktree
`pdf-viewer-audit3167`. Nothing was built, run or timed: every cost below is an estimate from
reading the code. Each finding names the failing test a fix round writes first.

Findings:
[`3167-font-repair-and-embedding-audit/findings.json`](3167-font-repair-and-embedding-audit/findings.json),
`3167-F01` to `F18`: **18 findings: 7 high, 7 medium, 4 low.**

## The question

- Does a rewritten program draw the same glyphs at the same widths for every code the document
  shows, and is that checked rather than assumed?
- Are charstrings, encodings, charsets, `cmap` selection, widths, vertical writing and
  `/CIDToGIDMap` read as their clauses say?
- What do the format judges refuse that the standard permits, and pass that it forbids?
- Is every count, offset and recursion a hostile program states bounded in time and in bytes?
- Is any `/ToUnicode` or name invented and not said to be?

## The answer

**The font arithmetic holds.** No finding is against a charstring, a bias, a mask, a `seac`, a
charset or a width rule. **The gaps are of two kinds.**

- **Work outside the budgets.** Each judge and writer has a budget for the walk it was written
  for. The table directory, the bracket matching, the shared INDEXes and the proofs around that
  walk have none. One of these, F01, runs when a font loads for viewing.
- **Fonts that share something.** Three routes give two fonts one descriptor or one dictionary and
  check only one of them: F07 draws the wrong character, F10 leaves codes unproved, and F12 leaves
  a name behind.

No invented `/ToUnicode` or name was found that is not reported as such.

## The findings

| id | severity | one line |
|---|---|---|
| F01 | high | The proof of a restated `cmap` format 4 subtable reads its arrays again for each of 65 536 codes, per subtable, when a font loads. |
| F02 | high | The Type 1 judge recurses once per nested array element with no bound: a few hundred kilobytes of text overflow the stack and abort. |
| F03 | high | The CFF judge holds a shared Local Subr INDEX once per Font DICT, and a shared CharStrings INDEX once per Top DICT: about 68 GB from 1 MB. |
| F04 | high | Overlapping sfnt table records are each copied whole: about 40 GB from 10 MB. A judgement stopped by its budget is taken as complete. |
| F05 | high | After a descriptor is renamed, the converter walks and caches every object number up to the trailer's `/Size`. |
| F06 | high | The twin-code split writes one `cmap` body per record though records share a subtable, and expands overlapping segments. |
| F07 | high | Two re-keyed fonts sharing a descriptor: where both state a CID, the second draws the first's character at the first's width. |
| F08 | medium | Four Type 1 token and Subr walks are quadratic and not priced. |
| F09 | medium | The Type 1 charstring judge copies the glyph's name per departure, also past the number it keeps. |
| F10 | medium | A direct font dictionary equal to one already written is skipped, so codes only a later page shows are never proved. |
| F11 | medium | The proofs that a CFF program draws alike open the program and its Private DICT again per glyph. |
| F12 | medium | Widening a shared pack subset renames it and leaves the earlier CIDFont's `/BaseFont` on the old name. |
| F13 | medium | A machine's CFF face given empty glyphs at its own widths is written modified under its own names, against ADR 5517. |
| F14 | medium | The explicit-resources remedy finds each page from the root of the tree, quadratic on long flat documents. |
| F15 | low | Three quadratic walks over sfnt records, one of them on the font-load path. |
| F16 | low | The simple-font route asks the face about every occurrence of a code, not every code. |
| F17 | low | Writing a CID-keyed CFF face whole builds its CID map once per glyph used. |
| F18 | low | Three quadratic loops in the converter's font passes. |

## What holds

- **Restated Type 1 programs.** The `eexec` prefix survives re-encryption; the `seac` sidebearing
  sum, the splitting of `hstem3` and `vstem3`, Flex and hint replacement follow the Type 1 book.
- **The Type 2 judge.** Argument counts, the width rule, mask bytes, nesting to 10, the subroutine
  bias, the transient array and `endchar`'s four-argument form. **The CFF judge's** INDEX, DICT,
  charset, encoding and FDSelect checks, and the restatements built on them.
- **Restated programs are judged again**, and the read-backs of `type1_to_cff`, `cff_rekeyed`,
  `cff_cids_given` and `shipped_program` compare what they claim to.
- **The writers' budgets**: `ProgramBudget`, `PROGRAM_BYTES`, `GlyfReads`, and the sharing of
  Private DICTs and Subrs in `embed/cff.rs`. `skrifa` bounds composite glyphs.
- **`tounicode.rs`'s last-byte rule** (§9.10.3), `cmap.rs`'s disjoint spans, word spacing, and
  Table 116's predefined names in `stated.rs`, whose Korean rows were checked by one name only.
- **The converter**: CFF subsetting, Table 124's filing, the photograph's placement and rotation,
  the `format_4` and `format_6` builders, and vertical fonts refused by name rather than lost.

## Looked at and not filed

- **Two descriptors over one font collection, each restated as read.** The later program would
  replace the earlier at one object. `font_files::face_of` already refuses a collection whose
  holders state different names, and Table 124's row always asks it of a collection.
- **`pack::rename` replacing a machine CID face's gains on a shared descendant.** That order needs a
  profile that withholds `machine-face`, and the pack route names that loss, so the conversion stops.
- **A nonsymbolic TrueType font without `/Encoding`**, whose codes are filled through
  StandardEncoding and not recorded as this reader's choice. ISO 19005 fails that font already.
- **A code going from glyph 0 to no glyph** in `on_the_same_glyphs`: documented there, and a shown
  code is held through `given`.
- **A trailing odd byte of an Identity-H string** read as a CID by `composite.rs` and `rekeyed.rs`:
  the output reaches `.notdef` by it and is refused.
- **A negative width clamped to 0** and **a misaligned `vmtx`**: caught by `proves` and by the judge.
- **A machine face with twin codes**, its written `/Encoding` not read back by
  `machine_face_proved`: no input was found whose two readings differ.
- **The photographed page's pixel bound**, absent on the narrow gate: stated there as a choice.
- **Not settled.** `sfnt_format::mapped_by_stream_only` does not see a font written directly in
  another dictionary, so it may restate a format 6 subtable that font reads; whether any code then
  changes was not traced. `font_files.rs` reads a shared program again per dictionary naming it;
  its cost was not worked out.

## What was read

By me, whole or in the load-bearing part, tests aside, in `pdf-font`: `restate.rs`, `embedding.rs`,
`sfnt.rs`, `sfnt_conformance.rs`, `sfnt_followed.rs`, `sfnt_format_six.rs`, `cmap_search.rs`,
`as_read.rs`, `cff_conformance.rs` and its `charstrings.rs`, `cff_followed.rs`,
`cff_charstrings_followed.rs`, `cff_rekeyed.rs`, `cff_cids_given.rs`, `type1_conformance.rs` and its
`charstrings.rs`, `type1_followed.rs`, `type1_glyphs_given.rs`, `type1_hints_restated.rs`,
`type1_widths.rs`, `type1_to_cff.rs`, `shipped_program.rs`, `modified_name.rs`, and `truetype.rs`
60-480. `embed/`, `cff.rs`, `pairs.rs`, `tounicode.rs`, `encoding.rs` and `cmap.rs` by their change
since 2026-12-04. In the converter: `fonts.rs` 985-2240, `rekeyed.rs`, `twin_codes.rs` 60-365,
`as_read.rs`, `pack.rs` 215-520, `machine_cid.rs` 60-300, `bystanders.rs`, `sfnt_format.rs` 60-380,
and the lines each finding names.

Three Sonnet sweeps read the rest of `fonts.rs` and `fonts/`, `font_files.rs`,
`reader_resources.rs`, `font_widths.rs`, `type1_format.rs`, `compact_layout.rs` and
`compact_reals.rs`. Every lead filed was re-read at its lines, and the finding's `source` says so.

Not read: the `stretch` modules, most test files, `pdf-font`'s `loading/` beyond the calls
followed, and `read-fonts` and `skrifa` themselves.

Not re-filed: 2492-U01 to U16, 2345-T01 to T11, 2331-N01 to N06, 2471-M01 to M07, and 2500-W02,
which already lists `photographed.rs` and `reader_resources.rs` for copying each `/Parent`. F03 is
the shape of 2492-U04 in a file written after it.

## Fix groups, in order

Each group owns its files, so they can run beside each other.

1. **G1-cmap-search-and-sfnt**: F01, F04, F15. `cmap_search.rs`, `sfnt.rs`, `sfnt_conformance.rs`,
   `sfnt_followed.rs`. First, because F01 is on the viewer's own path.
2. **G2-type1-judge**: F02, F08, F09. `type1_conformance.rs`, `type1_conformance/charstrings.rs`,
   `type1_hints_restated.rs`, `type1_widths.rs`.
3. **G4-converter-routes**: F07, F05, F06, F10, F12, F13, F16, F18. The converter's `fonts.rs`, and
   in `fonts/` `rekeyed.rs`, `bystanders.rs`, `twin_codes.rs`, `pack.rs`, `empty.rs`,
   `described.rs`, `truetype_cmap.rs`, `cid_notdef_glyph.rs`, `notdef_glyph.rs`.
4. **G3-cff**: F03, F11, F17. `cff_conformance.rs`, `cff_followed.rs`,
   `cff_charstrings_followed.rs`, `cff_rekeyed.rs`, `cff.rs`, `embed/cff.rs`.
5. **G5-converter-pages**: F14. `reader_resources.rs`.

## Questions

None for the owner.
