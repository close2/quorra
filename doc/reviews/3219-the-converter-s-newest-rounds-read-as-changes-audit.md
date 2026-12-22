# Review 3219 — the converter's newest rounds read as changes, and the archive writer around them

2026-12-22. A read-only audit of round 3191 (`8ddb107bf`) and round 3193 (`6b5a2e2a1`), hunk by hunk, then of the
functions around each hunk, then of the parts of `pdf-archive-convert` that no review since December names. It was
worked in the worktree `pdf-viewer-audit3219`. Nothing was built or run. Each finding is evidence from reading the
code, and each names the failing test a fix round writes first. Line numbers are those of `6b5a2e2a1`.

Findings: [`3219-the-converter-s-newest-rounds-read-as-changes-audit/findings.json`](3219-the-converter-s-newest-rounds-read-as-changes-audit/findings.json),
`3219-C01` to `C18`: **18 findings: 2 high, 14 medium, 2 low.** Neither high finding is in what round 3193 changed.

## The question

The converter checks its own output and writes nothing that fails. What that check cannot see is what this review
looked for: a page that changed and still conforms, a loss the report does not name, a file refused though its operator
allowed everything it needs, and a hostile file whose repair has no bound.

## Where the findings gather

- **The appearance the window builds and the archive does not** (C01). Table 224's flag asks for appearances for every
  widget. The conversion clears the flag and builds them only for a widget with no `/N`, so a stale one is archived
  where the window shows the field's value.
- **A cost asked once per item, over the whole file** (C02, C04 to C06, C11, C12, C15, C17). A walk, a font program or a
  dictionary is read again for every stream, font or object that asks. The bounds that exist are on one item.
- **The order of the stream writers** (C03, C10). The first writer that answers for a stream is the only one. Two of
  them answer for streams a later writer was to change.
- **The reading and the writing take different routes** (C09, C16). An imported page's annotation loses its blend mode;
  a rebuilt page takes its fonts from `/Parent` where the reader took them from above.
- **The report and the decision** (C07, C08, C13, C18). What the validator could not read is not passed on. An allowed
  loss is not turned into its rewrite. A type called unmapped is mapped. Tags of a photographed page stay, and the
  report says none was lost.

## The findings

| id | severity | what |
|---|---|---|
| C01 | high | Clearing `/NeedAppearances true` keeps a stale or empty `/N` where the window lays out the field's value, so the archive shows another value than the file did. |
| C02 | high | Past the bound on printed findings, every clean metadata stream costs up to three walks of the whole file's packets. |
| C03 | medium | A name-keyed CFF program under a CIDFont is rewritten by a layout repair that wins over the re-keying, while its map is still dropped: other glyphs are drawn where the widths agree. |
| C04 | medium | The width repair compares every font of a shared program with every other, loading the program each time. |
| C05 | medium | One full program is written for each font with a descriptor of its own; equal copies are not shared. |
| C06 | medium | The bound on Type 3 procedures is asked of one procedure at a time, and claims are searched against groups. |
| C07 | medium | "Not fully read" is said by the validator and never reaches the conversion's report. |
| C08 | medium | `damaged-data-as-decoded` is authorised and its rewrite is not asked for where the same row also takes `content-as-drawn` or a photograph, so the file is refused. |
| C09 | medium | An appended page of an embedded PDF draws its annotations without their `/BM`: a highlight covers its text. |
| C10 | medium | A metadata stream that is cut or damaged is written by the damage's writer, and the packet's edits are dropped. |
| C11 | medium | A page's inherited `/Resources`, written directly, is copied to every page with no budget. |
| C12 | low | The choice of a separation's winner is quadratic in the inks, under a remedy the operator turns on. |
| C13 | low | The lowering writes a `/RoleMap` entry that changes the role of another namespace's element, and calls the type unmapped. |
| C14 | medium | Removing an action gives a second button the actions of the first; two buttons on one removed action are refused. |
| C15 | medium | Malformed `/Lang` entries in one `/Properties` cost streams × lists². |
| C16 | medium | A page rebuilt into a recovered tree loses the fonts and the box it inherited where its `/Parent` is missing. |
| C17 | medium | The pages to photograph are found by walking every page again for each named object. |
| C18 | medium | Where `/K` names an array object, a photographed page's leaves stay in the structure tree and the tagging loss is not reported. |

C01 supersedes ADR 1257's section 2, so its fix writes an ADR. No owner question was needed.

## Weighed and not filed

- **A CIDFont's own descriptor taken without asking whether the machine-face route wrote it** (`rekeyed.rs`,
  `home_of`). The only profile that reaches that state stops on `machine-face`, so nothing is lost in silence. A fix
  round in that file can ask it in one line.
- **The width tolerance of `rekeyed::agree`** can drift over several fonts; the output's own check catches it.
- **The edits a stream's replacement passes over.** Where a branch replaces a stream and skips a dictionary edit, the
  output fails and is refused; only C03 and C10 pass the check.
- **A shared `/Encoding` edited for one font.** For the nonsymbolic TrueType case the value written is the one its
  absence already means.
- **`cmap` subtables and `/CIDSet` not named when dropped**: decided in ADRs.
- **`HiddenAnnotations::written` searched per dictionary**, objects × hidden annotations: seconds at most.
- **An ICC profile judged once per array that names it** (`icc.rs`, `ShortProfiles::visit`), where its comment says
  once: what a repeated judgement costs depends on the decode cache, which was not followed, so it is not claimed.
- **Misspelt keys of a configuration, and part 4's signature loss missing from `Conversion::losses()`**: raised by a
  sweep and not settled here, so not claimed.
- **Already in the queue, and seen again:** 3194-O03 (a membership dictionary written directly, `derived.rs`), 3194-O04
  to O06, and 3168's `/UserUnit` finding for imported pages.

## What holds

- **Round 3193's descriptor, twin-code and bystander repairs** (`described.rs`, `twin_codes.rs`, `bystanders.rs`): read
  whole, no finding.
- **Round 3191's** reach, ICC, resolved copy and `/Info` changes: nothing beside what 3194 filed.
- **The action rebuild's bounds**: one entry per object and position, and one allowance for the file.
- **Halftones, undecodable streams, character collections and external data**: each refuses by name what it cannot
  reach, and each loss is stated.
- **The damage restated for section 5.1**: the bytes written are the ones the window drew, within the decode's bound.

## What was read, and what was not

**Read whole by this review**, with every hunk of rounds 3191 and 3193 outside tests and ADRs 9637 to 9644: `fonts.rs`
from line 130, `font_widths.rs`, and under `fonts/` `photographed.rs` (from 200), `rekeyed.rs`, `pack.rs`, `composite.rs`,
`machine_cid.rs`, `bystanders.rs`, `twin_codes.rs`, `described.rs`, `described/{from_pack,undrawn}.rs`, `empty.rs`
(to its proof), `made_symbolic.rs`, `no_descendant.rs`, `as_read.rs`, `names.rs`, `notices.rs`, `untagged.rs`,
`embedded_cmap.rs`, `lgc_pack.rs`, `notdef_format.rs`; and `cid_keyed_programs.rs`, `compact_reals.rs`, `roles.rs`,
`external.rs`, `destination.rs`, `component_counts.rs`, `attach.rs`, `unjudged.rs`, `protection.rs`, `press.rs`,
`census.rs`, `fenced.rs`, `actions.rs`, `languages.rs`, `halftones.rs`, `undecodable.rs`, `recovered.rs`, `collections.rs`,
`derived.rs`, `base_standard.rs` (from 95) and its `descriptor_extents.rs`, `removed_structure.rs`,
`default_rgb.rs` (from 60), `icc.rs` (58 to 697), `prepare/annotations_and_attachments.rs`.

**Read whole by a delegated sweep**, and here only where a candidate stood: `decision.rs` and `decision/`, `remedies.rs`,
`lib.rs`, `config.rs`, `config/steps.rs`, `report.rs`, `report/records.rs`, `statement.rs` and `statement/`, `prepare.rs` and the
rest of `prepare/` but for `appended_pages.rs`, `preserve.rs`, `rewrite.rs` (1 to 900 and from 2530), `rewrite/`, `sites.rs`,
`font_files.rs`, `font_maps.rs`, `font_subtypes.rs`, `cmaps.rs`, `encoding_cmaps.rs`, `base_font_names.rs`,
`to_unicode.rs`, `type1_format.rs`, `sfnt_format.rs`, `compact_layout.rs`, `type3_glyphs.rs`, `type3_widths.rs`, and the
`.notdef` files under `fonts/`. Of `signatures.rs`, `lowering.rs` and `placeholders.rs`, parts.

**Not read**: the new tests of rounds 3191 and 3193, so whether each fails on the old code is not answered; ADRs 9621 to
9625; `rewrite.rs` 900 to 2530; `prepare/appended_pages.rs` outside the parts a finding rests on (review 3168 read it);
`smoothing.rs`; the rest of `signatures.rs`, `lowering.rs`, `placeholders.rs` and `icc.rs`; `shipped_program.rs` in
`pdf-font` outside the hunk; and `pdf-archive`'s rows outside the hunks and the readings named above, which reviews 3171
and 3172 cover. A file of the converter in none of these lists was not read.

## Fix groups

1. **G1-forms** (C01): `prepare/annotations_and_attachments.rs`, `decision/annotations_and_attachments.rs`;
   `pdf-archive`'s `table/interaction.rs`; one public reading in `pdf-model`'s `appearance.rs`.
2. **G4-cost** (C02, C04, C05, C06, C11, C12, C15): `prepare/metadata.rs`, `fonts.rs`, `type3_widths.rs`, `rewrite.rs`,
   `rewrite/values.rs`, `rewrite/annotations.rs`, `remedies.rs`, `languages.rs`.
3. **G2-stream-writers** (C03, C10, C17): `rewrite/streams.rs`, `cid_keyed_programs.rs`, `compact_layout.rs`,
   `compact_reals.rs`, `sfnt_format.rs`, `ascii_data.rs`, `base_standard.rs`, `fenced.rs`.
4. **G3-decision-and-report** (C07, C08, C13): `decision.rs`, `lib.rs`, `report.rs`, `report/records.rs`, `lowering.rs`.
5. **G6-structure** (C14, C16, C18): `actions.rs`, `recovered.rs`, `fonts/untagged.rs`.
6. **G5-derived** (C09, with 3194-O03 and 3168's imported `/UserUnit`): `derived.rs`.

Files are those of `pdf-archive-convert` unless another crate is named. No two groups share a file.
