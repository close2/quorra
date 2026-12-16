# 7277 — A CFF program is restated in the layout Technical Note #5176 gives it where nothing drawn changes

> **Amended by ADR 7806** (session 2950): `bug1146106`'s format 3 `FDSelect` starts at glyph 1 under a Font DICT INDEX of
> one Font DICT, so every FD index section 19 lets a range state is 0 and nothing is chosen: it is read and restated from glyph 0.
> The refusal below stands for two Font DICTs or more. ADR 7805 adds a Private DICT's removed `12 15` to the restatements.

Session 2884. Status: **accepted**, built in `crates/pdf-font/src/cff_followed.rs`
(`pdf_font::cff::with_layout_followed`, `NotFollowed`) and `crates/pdf-archive-convert/src/compact_layout.rs`
(`Rewrite::CompactFontLayoutFollowed`). Context: ADR 7173, which made the validator's row
`fonts/compact-font-programs-follow-their-format` and left the converter's answer to lane 4; ADR 3426, the reals
restatement beside it; ADR 0808, the rebuild shape; ADR 0816, the fence; ADR 3569, the program written as read.
Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124); Adobe Technical
Note #5176 sections 4, 6, 15, 16, 18 and 19, Tables 6 and 23 — cited and paraphrased, never quoted
(`doc/third-party-data.md`).

## The question

The row judges a bare CFF program's layout. Which departures can a converter repair without deciding anything the
producer did not state — the authoring line's question, *does it invent marks?* — and what does it do with the rest?

## The answer, by departure

- **A delta array with no operand** (`OperandCount` on `BlueValues`, `OtherBlues`, `FamilyBlues`, `FamilyOtherBlues`,
  `StemSnapH`, `StemSnapV` in a Private DICT). Table 6 makes a delta one or more numbers; Table 23 gives these six no
  default, so the entry absent states no zones and no snap widths, which is what the empty array stated. **Dropped.**
  pdf.js `issue1002`, `issue14048`, `issue3694_reduced`.
- **A Font DICT locating no Private DICT** (`Missing(Font, Private)`). Section 15 requires a Private DICT and allows
  one of no bytes; section 18 asks one of each Font DICT. An empty one states every Table 23 default and no local
  subroutines, which is what a missing one left. **Given one**, the Font DICT's own entries kept.
- **A header of major version 0 or 79** (`issue4668`, `issue6782`, `issue7598`, `issue9949`). These are sfnt and
  `OTTO` programs a producer filed as `Type1C`; `font_files` files each under its format (ADR 2307), and in the output
  it is no bare CFF program. **Answered by the refiling.**
- **Everything else is refused by name** — `NotFollowed` carries the departure, and the report's cause names its byte
  and section. `bug1146106`'s format 3 `FDSelect` starts past glyph 0, so section 19 selects no Font DICT for glyph 0
  and choosing one is choosing what the producer meant; `bug1308536`'s Private DICT, once its digitless reals are
  restated, holds `FamilyName`, a Top DICT operator (section 15). A number that does not end, an offset outside the
  program, a count that disagrees: the value meant is not in the file.

Neither repair changes a value a reader reads, so neither invents a mark; and the converter holds itself to that
rather than assuming it: every glyph of the restated program must draw the outline the program drew, segment for
segment (`compact_reals::draws_as_it_did`), and the restated program is judged again before it is written.

## Which program is judged

The program **this conversion writes** at the object, not the source's bytes: the embedding's program where it writes
one again (as read, ADR 3569, or whole), otherwise the source's with its digitless reals restated as ADR 3426 restates
them, because both go into the one stream. A program written as read that already follows the layout is left to the
preparation that writes it: `issue9278`'s eighteen Private-less Font DICTs are replaced by the as-read repair
(ADR 0808), which conforms, so the rewrite reports none done there.

## How

ADR 0808's shape: the Top DICT re-encoded with every offset in the five-byte form, the rest copied and shifted, and
the restated structures appended — a CID-keyed program's `FDArray`, then each Private DICT with a copy of the Local
Subr INDEX it locates directly after it, so `Subrs`, relative to its DICT (section 16), stays positive. The structures
replaced stay as unreached bytes; the note locates each by an offset alone.

## Consequences

- `archive_unconsidered.txt` loses the row. The converter's pdf.js corpus writes seven of the eleven files the row
  refused (four restated or written as read, three refiled); `issue3694_reduced` at part 4 and `issue9949` are refused
  on other rows; `bug1146106` and `bug1308536` stay refused, on this row, by section.
- veraPDF passes the outputs of `issue1002`, `issue14048`, `issue3694_reduced`, `issue9278` and `issue4668` at
  PDF/A-2b, and `issue14048` and `issue9278` at PDF/A-4.
- Not covered: a program the metrics route restates from the as-read one (`restated_from_the_program_as_read`) is
  written by that route; a departure it kept would fail the output's validation and refuse the file there, which
  is a refusal rather than a wrong file.
