# Review 3260 — Fonts and page numbers, read as changes

2026-12-23. A read-only audit of round 3214 (`319a2b254`, fourteen font and page findings fixed, ADRs 9709 to 9716) before train T
lands. It was worked in the worktree `pdf-viewer-audit3260`, at `8b526fe3d`. Nothing was built or run; every finding rests on the
code read, and each names the test a fix round writes first.

Findings: [findings.json](3260-fonts-and-page-numbers-read-as-changes-audit/findings.json). **0 high, 4 medium, 2 low.**

| id | severity | what | new with |
|---|---|---|---|
| 3260-C01 | medium | redaction does not read `/MCID 0.0`, `/K [0.0]` or `/PatternType 1.0`, which the reader now does: an `/Alt` or a pattern cell's text stays in the output, unsaid | leak older; shown or spoken since 3214 |
| 3260-C02 | medium | merge, split and insert carry a real `/StructParent` unchanged into a renumbered tree, where it names another element | 3214 on the reader's side |
| 3260-C03 | medium | the PDF/A converter reads an annotation's `/F 2.0` as no flags and writes Print over it: a hidden annotation is shown | older; differs from the reader since 3214 |
| 3260-C04 | medium | a font written directly in the resources is compared whole on every string shown | 3214 (ADR 9712) |
| 3260-C05 | low | number trees take no real key, so page labels and a parent tree written with reals are lost | gap in ADR 9716 |
| 3260-C06 | low | a replaced sequence that holds another keeps the word break the clause takes away | older, in a function 3214 rewrote |

**Nothing holds train T.** C01 is the one to fix first, because a redaction that leaves something behind must say so. It is not
high: taking round 3214 out would leave the same bytes in the output, and a file has to write these entries as reals. C01, C02, C03
and C05 have one cause: ADR 9716 changed how the reader reads an integer, and the programs that write files still read it the
old way.

## The questions, answered

1. **Glyphs and widths the base drew right.** None found wrong. An empty `cmap` slot, a CID past the program's end, the larger of
   `maxp` and `loca`, the order of named glyphs and a literal Type 1 `/Encoding [` were each followed through the code.
2. **Text that differs from the page.** C06, and the structure of C02 and C05. No text is invented for a CID past the end.
3. **Rotation, boxes and inherited values.** The viewer, the transforms and the lineariser agree on `90.0`, `-90`, `450`, an
   indirect number, a null, a fraction, and a value inherited past an unusable one. The hand-made join with round 3209 keeps both
   rounds' rules, and a raw value copied down reads the same after it.
4. **Hostile input.** C04. The nested `/ActualText` sections and the loop over open sections are held by the depth bound of 256,
   and the repair log keeps a bounded number of sites. A clean file pays one lookup per string shown, as before.
5. **Clauses that do not say what the code does.** None found in the source diffs read.
6. **Tests that pass without their fix.** None found among those read.

## Looked wrong, and holds

- The bisection of `/ToUnicode` ranges: a range whose low end is past its high end is refused earlier, so the map's range cannot
  panic, and what is searched is sorted and disjoint.
- The glyph count from `loca`: the length used is already the offsets less one.
- A page tree with a real `/Count`: the editor walks the leaves, and the transform refuses it by name.
- A root's `/Rotate 0.0` in an insert: an explicit 0 is written, which changes nothing.
- Redaction of a real `/ShadingType`, `/BitsPerComponent`, image size or mesh bits: the page is refused by name.

## Not settled

- C04's cost is an estimate from sizes. The fix round's counter settles it.
- `crates/pdf-model/src/xfa/generated.rs:688` and `crates/pdf-model/src/view/writing.rs:1535` also read `/F` with `as_integer`. The
  first decides whether a signature is visible, the second whether an added annotation needs a description. Neither was followed
  far enough to say what a person would see.
- Whether a real key in a number tree is logged (C05) is the fix round's to decide.

## Fix groups, in order

| group | findings | owns |
|---|---|---|
| F1 | C01 | `crates/pdf-transform/src/redact.rs`, `src/redact/`, `tests/redaction_leaves_no_trace.rs` |
| F2 | C02 | `crates/pdf-transform/src/{merge,split,structure,update}.rs`, `src/update/structure.rs`, `tests/{merge,split,update}.rs` |
| F3 | C03 | `crates/pdf-archive-convert/src/{rewrite,derived,hidden_for_good,relocated_by_default}.rs`, `src/rewrite/annotations.rs`, `src/prepare/{appended_pages,annotations_and_attachments}.rs`, `tests/archive/annotation_flags.rs` |
| F4 | C04, C06 | `crates/pdf-model/src/content/text/{accounts,show,readback}.rs`, `src/content/{font,run/text_ops,run/marked_ops}.rs` |
| F5 | C05 | `crates/pdf-syntax/src/tree.rs`, a page label test in `crates/pdf-model/tests/` |

No two groups share a file, so they can run beside each other. Three running or waiting pieces of work do touch them: round 3256
names `update.rs`, and so does review 3254's group F3, so F2 comes after both; round 3251 works in `pdf-syntax` and
`pdf-transform`, so F1, F2 and F5 start from its result; round 3246 works in the converter, so F3 does.

## What was read, and what was not

Read whole: every source diff of the round outside the teaching text, its ADRs, its record and its tests in `pdf-model`. Read
around the changes: `pages.rs`, `merge.rs`, `split.rs`, `structure.rs`, `update.rs`, `redact.rs` and most of `redact/` in the
transforms; `page.rs`, `page_tree_edit.rs`, `structure/owners.rs` and the text and marked-content modules in the model;
`truetype.rs`, `composite.rs`, `type1.rs`, `program.rs`, `cmap.rs` and `tounicode.rs` in the fonts; `linearize.rs`, `tree.rs` and
`object.rs` in the syntax; the converter's readers of `/F`.

Not read: the teaching diffs, the ledger notes in full, `form.rs` and `appearance.rs` outside their diffs, the round's other font
tests in full, ADRs 9693 to 9697, and the rest of the converter. The round's own list of what it left, and Q2715, were not filed
again.
