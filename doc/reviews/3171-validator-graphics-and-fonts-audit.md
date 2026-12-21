# 3171 — The PDF/A validator's graphics and font rows audited

A read-only audit of main at `9a33122af`. It built nothing and ran no gate. I worked in the
worktree `pdf-viewer-audit3171`.

The question is whether the graphics rows (ISO 19005-2 6.2.2 to 6.2.10, ISO 19005-4 6.2.2 to
6.2.9) and the font rows (6.2.11 and 6.2.10) answer what their clauses ask, on every input, and
whether the converter's remedies behind them meet the clause and say what they cost. The evidence
is the code, read against the two parts, their errata and ISO 32000-2. Every finding was read, not
run, and names the failing test a fix round writes first.

The findings are in `doc/reviews/3171-validator-graphics-and-fonts-audit/findings.json`, ids
`3171-G01` to `G13` (graphics and the survey), `T01` to `T13` (fonts), `R01` (reach) and `C01` to
`C02` (converter): **29 findings: 2 high, 15 medium and 12 low.**

## The questions

- **A breaking file that passes.** Yes, by several routes. The two that matter most: a survey
  stopped at a bound reports nothing (G01), and one code stands for a whole Private Use range (T01).
- **A conforming file that fails.** Five shapes: G02, G05, G12, T03 and T09. G08 adds a null `BM`.
- **The wrong edition.** One row: T11, the fifth collection exempted at part 2. The rest ask each
  part its own text, and `editions.rs` accounts for the shifted numbers.
- **A pass by silence on what does not read.** G13, T05, T07 and T13 in the rows, R01 in the
  exemption.
- **A walk cut without a report.** G01, G09 and T08.
- **Coverage claims.** The readings of 6.2.2 to 6.2.11 match the clauses sentence by sentence. One
  is carried by rows that do not reach it: part 4's page-level intent (G07).
- **The remedies.** Two do less than their sentence says: C01 and C02.

## The findings

| id | severity | one line |
|---|---|---|
| G01 | high | The content survey's bounds (20 million tokens, 4 096 nested streams a document, depth 8, 100 000 observations) set a flag only the two blending-space rows read. No cut is recorded, so a file past one is reported conforming on a prefix. |
| T01 | high | Of a ToUnicode range reaching the Private Use Area only the first code is kept, and 64 mappings a font. Every other code of the range is shown without `ActualText` and passes at 2a. |
| G02 | medium | An image is recorded with no blending space: part 4 fails a licensed DeviceRGB image, and passes an image over the blending space's own CMYK profile. |
| G03 | medium | A form is walked once per page and component counts, so its second invocation under another blending space, overprint state or text mode is not judged. |
| G04 | medium | A stencil mask painted in the initial colour is not counted as DeviceGray. |
| G05 | medium | `/G`, `/RGB` and `/CMYK` are read as device spaces outside inline images, in the validator and the renderer. |
| G06 | medium | A shading pattern's `ExtGState` is walked as a table of states, so its own `TR`, `BM` or `RI` passes. |
| G07 | medium | A page-level output intent's profile is not held to required tags or a correct Profile ID. |
| G13 | medium | An `ICCBased` array with no profile stream passes every ICC row and every device row. |
| T03 | medium | A form's marked-content identifier is looked up under the page's `StructParents`: wrong both ways. |
| T04 | medium | At part 4 a Private Use `ActualText` in a directly written `Properties` table is not judged. |
| T05 | medium | `FontFile2` naming a dictionary counts as an embedded program. |
| T06 | medium | The CMap rows miss an Encoding stream with no `Type`, and the program's `usecmap`. |
| T08 | medium | A font past 4 MiB of shown strings is skipped by the glyph-definition row, unreported. |
| T09 | medium | Mode 3 is excused per font, so an invisible text layer in a visible font can fail a conforming file. |
| R01 | medium | An owner whose content does not decode exempts every resource it holds. |
| C01 | medium | `DeviceCMYK` is written where another `DefaultCMYK` in force remaps it, under a sentence saying the colour is the same. |
| G08 | low | A null `Colorants` entry passes and a null `BM` fails. |
| G09 | low | The structural walks stop at depth 32 in silence. |
| G10 | low | A dictionary in `HT` stating neither type entry is no halftone to the rows. |
| G11 | low | Printed runs of spaces, a retired sentence of 8.6.5.5, Table 66 cited for Table 65, misplaced comments. |
| G12 | low | A nested `DeviceRGB` group inside an ICC RGB one is refused the blending-space licence. |
| T02 | low | Fonts and descendants written directly in another object escape two rows. |
| T07 | low | A missing `CIDSystemInfo`, or string of one, is not a disagreement. |
| T10 | low | A Type 3 procedure with no `d0` or `d1` passes; a rotated `FontMatrix` scales to zero. |
| T11 | low | `KR` is exempted at part 2, and the registry is not compared. |
| T12 | low | Stale statements about which texts are held; two misplaced comments. |
| T13 | low | A missing `Flags` silences the TrueType encoding rows. |
| C02 | low | A halftone of a type and a name alone loses the name and is left without its required entries. |

## Looked wrong, and holds

- **A group's `CS` over the output intent's own profile** is not reported at part 4. ADR 2098 reads
  the group's space as what a use is compared with, not a use, and the clause's NOTE 2 is about a
  colour converted or not, which a group space is not.
- **An unreadable destination profile licenses every family.** The 6.2.3 row reports the profile, so
  the device rows would only repeat it.
- **Type 3 text in mode 3** is judged: ISO 32000-2 has the mode not affect it.
- **A soft-mask image in DeviceGray** is not reported: TechNote 0010 A026.
- **The named-resources row at part 2**, whose text lacks the sentence: A002 extends it.
- **Any ICC method in a JPEG 2000 colour box**, the `TransferFunction` rule at part 4 (erratum
  #314), and the direction of the supplement comparison (erratum #77, A1043) follow the text.
- **`HTP` at part 2, `HTO` at part 4; CharSet, CIDSet and `CIDToGIDMap`'s restriction at part 2;
  the standard 14 exemption at part 2** are each scoped to the right part.
- **`.notdef` is judged in every text mode**, which both parts state.
- **`reach` exempts nothing when its own walk stops**, and falls back whole.
- **The converter.** `icc.rs` answers a short profile by what is drawn through it and refuses a
  mixture; its `Alternate` is read under the page's defaults on both sides, so only the omitted entry
  moves (C01). `destination.rs` re-reads its result with the row's own test. `collections.rs`
  restates only what this reader does not read. `encoding_cmaps.rs` proves each code's CID.
  `cid_keyed_programs.rs` refuses a shared program. `font_widths.rs` narrows a range to what the
  array holds. `to_unicode.rs` derives by 9.10.2 and refuses a font over one unnamed code.
  `type3_glyphs.rs`, `type3_widths.rs`, `overprint.rs`, `transfer.rs`, `spot_separation.rs` hold too.

## What was read

Whole, tests aside, in `pdf-archive`: `lib.rs`, `requirement.rs`, `table/graphics.rs`,
`table/fonts.rs`, `survey.rs` and its modules, `reach.rs`, `type1_sections.rs`, `examination.rs`; and
`coverage.rs`'s readings of 6.2.2 to 6.2.11 in both parts. In `pdf-font`: `stated.rs`, `shown.rs`.
In the converter: `decision/fonts.rs`, `decision/colour_and_graphics.rs`, `duplicate_profiles.rs`,
`type3_glyphs.rs`, `overprint.rs`, `component_counts.rs`, `destination.rs`, `encoding_cmaps.rs`,
`font_widths.rs`, `cid_keyed_programs.rs`, `collections.rs`.

In part: `finding.rs`, `report.rs`, `repairs.rs`, `errata.rs`, `clarification.rs`, `table.rs`,
`editions.rs` (its shifts and most readings), `pdf-font/src/program.rs`, `icc.rs` (to the tag
writer), `to_unicode.rs` (to the unshown fonts), `transfer.rs`, `halftones.rs`, `type3_widths.rs`,
`spot_separation.rs`.

Not read: `unjudged.rs`, and most tests, so a test may already state a shape filed here as open; the
three format judges in `pdf-font` (`cff` and `type1` conformance, `sfnt_conformance`), so what the
program-format rows find inside a program is not answered; and in the converter `default_gray.rs`,
`default_rgb.rs`, `supplied_cmyk.rs`, `press.rs`, `font_subtypes.rs`, `base_font_names.rs`,
`font_maps.rs` and `fonts/`.

Not re-filed: 2341-A01 to A06, 2370-T10, 2384-C04, 2384-C05, 2390-Q01 to Q07, 2474-G03, 2500-W09 and
3166-A01 to A14.

## Fix groups, in order

1. **F1-survey** — G01, G02, G03, G04, G12, T04, T08, T09. Owns `survey.rs`, `survey/`, `repairs.rs`,
   and the call sites in the two tables. First: it changes what every content row reads.
2. **F2-fonts** — T01, T02, T03, T05, T06, T07, T10 to T13. Owns `table/fonts.rs`,
   `pdf-font/src/stated.rs`, `shown.rs`, `cmap.rs`, and `decision/fonts.rs`'s two comments. T01 needs
   nothing of F1 and can go at once; T03 needs the survey's stream beside each identifier.
3. **F4-graphics-rows** — G06 to G11, G13. Owns `table/graphics.rs`, and G11's citations in
   `component_counts.rs`, `rewrite.rs` and `decision/colour_and_graphics.rs`.
4. **F5-reach** — R01. Owns `reach.rs`.
5. **F6-converter** — C01, C02. Owns `duplicate_profiles.rs`, `icc.rs`, `halftones.rs`.
6. **F3-colour-names** — G05. Owns `pdf-colour/src/colour/parsing.rs`, `pdf-model`'s `grammar.rs`, and
   `names_a_family`. It can move a page's drawing, so the oracle judges it; after F1.
