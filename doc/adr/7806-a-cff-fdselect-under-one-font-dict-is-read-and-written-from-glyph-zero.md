# 7806 — A CFF `FDSelect` under one Font DICT is read, and written, from glyph 0

Session 2950. Status: **accepted**, built in `crates/pdf-font/src/cff.rs` (`selected_font_dict`, the
reader) and `crates/pdf-font/src/cff_followed.rs` (`first_range_at_glyph_zero`, the restatement),
answered at the converter by `crates/pdf-archive-convert/src/compact_layout.rs` under the rewrite
`compact-font-layout-followed`. **Amends ADR 7277**, whose reason for refusing `bug1146106` does not
hold for that file. Clauses: ISO 32000-2 §9.9 (Table 124); ISO 19005-2 section 6.2.11.2; ISO 19005-4
section 6.2.10.2. Adobe Technical Note #5176 (4 December 2003) section 19 and Tables 28 and 29,
paraphrased under their numbers (`doc/third-party-data.md`).

## The question

pdf.js `bug1146106` embeds a CID-keyed program (`OCHAIconsBounded`, four glyphs) whose format 3
`FDSelect` holds one range, `first` 1 and FD index 0, and a sentinel of 4, under a Font DICT INDEX of
one Font DICT. ADR 7277 refused it because section 19 then selects no Font DICT for glyph 0, and
choosing one would be choosing what the producer meant. Is the layout valid, malformed but
unambiguous, or ambiguous?

## What the note says

- Section 19: the FD index a range states is used to access one of the Font DICTs in the Font DICT
  INDEX; in format 3 the ranges are ordered by increasing `first`, and the first range must have a
  `first` of 0.
- So the program is **not valid as written**: its first range starts at 1.
- It is **not ambiguous**. With one Font DICT in the INDEX, the only FD index any range of any
  `FDSelect` can state is 0, and 0 is what the first range states. Glyph 0 under any reading the
  format allows is under Font DICT 0; nothing is chosen. With two Font DICTs or more the glyphs
  before the first range could be under either, which is ADR 7277's reason, and it holds there.

## The decision

- **The reader reads it so** (`selected_font_dict`): where the `FDSelect` selects no Font DICT for a
  glyph of a CID-keyed program and the Font DICT INDEX holds one, the glyph is read under that one.
  Every reader route in `pdf_font::cff` — drawing, widths, the subroutine walk, the re-keyed
  program — asks this one function, so the window and the converter's draw-for-draw proof read the
  section alike. Before, glyph 0 failed as `selects no subfont`.
- **The restatement writes it so** (`first_range_at_glyph_zero`): the first range's `first` is
  written as 0, in place, two bytes, every other byte kept; the program is judged again, and any
  other departure goes through ADR 7277's restatements. Two Font DICTs or more, an FD index other
  than 0, or an `FDSelect` of no range keep the refusal, by that departure.
- The validator's judge is unchanged: the source still departs from section 19, and is reported so.

## Consequences

- `bug1146106` no longer refuses at this row. Its glyph 0 (`0 0 vmoveto 0 vlineto endchar`) is a
  path of no length, so the page draws as it did.
- Tests: `a_first_range_past_glyph_zero_under_one_font_dict_is_written_from_it`,
  `a_first_range_past_glyph_zero_under_two_font_dicts_is_refused_by_name`.
