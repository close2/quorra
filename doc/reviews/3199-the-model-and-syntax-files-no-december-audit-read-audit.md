# Review 3199 — the document model's and the syntax layer's files that no December audit read

2026-12-22. A read-only audit of the files of `pdf-syntax` and `pdf-model` that review 3170 listed as
unread, with the parts of `pdf-transform` and `viewer-core` that call them. It audits main at
`d836292e2`, and was worked in the worktree `pdf-viewer-audit3199`. Nothing was built or run. Each
finding is evidence from reading the code and the standard, and each names the failing test a fix
round writes first.

Findings:
[`3199-the-model-and-syntax-files-no-december-audit-read-audit/findings.json`](3199-the-model-and-syntax-files-no-december-audit-read-audit/findings.json),
`3199-D01` to `D15`: **15 findings: 1 high, 7 medium, 7 low.**

## The question

Four things were asked of each file. Does a valid file read wrong, or a broken one read as whole with
nothing said? Is everything the producer wrote still there after a writer or a page-tree edit? Does a
cache or a shared buffer answer for another object? Is there eager work on the launch path?

## Where a page moves to another tree

The three most visible findings have one cause. A page's inheritable attributes (ISO 32000-2 §7.7.3.4)
are written out when it is copied, and an attribute that nobody stated is left out. That is right
only where the new parent states nothing either.

- **D01.** The in-place update does this for every page it inserts or replaces.
- **D02.** The viewer's save does it for a page that a template action adds.
- **D03.** The same action drops `/UserUnit`, which is not inheritable and has to be carried.

`page_tree_edit.rs` itself is right about `/Count`, `/Parent` and the inherited attributes of the pages it moves.

## The findings

| id | severity | shape | one line |
|---|---|---|---|
| D01 | high | attribute of the wrong tree | A page inserted or replaced in place takes the destination tree's /Rotate and /CropBox, so it is shown turned or cropped. |
| D02 | medium | attribute of the wrong tree | A page added by a template action is upright on screen and turned in the saved file, where the tree states a /Rotate. |
| D03 | medium | entry dropped | A template page carried from another document loses its /UserUnit, so it is shown and saved at the wrong size. |
| D04 | low | one bad item shifts the rest | One unreadable pair in /GPTS or /LPTS gives every later point its neighbour's position. |
| D05 | medium | wrong question asked | A certified document's pages are deleted, inserted and replaced in place with no restriction raised at any level. |
| D06 | low | value read as nothing | An XMP value with a qualifier reads as no value, and an array item with one as an empty string. |
| D07 | low | display system set aside | A map whose /GCS and /DCS name one projected system shows degrees where it should show an easting and a northing. |
| D08 | low | tolerance undone | Two WGS 84 systems that differ in the last digits are refused as two datums. |
| D09 | medium | two numberings | A linearised, encrypted output with /EncryptMetadata false encrypts the metadata it says is in the clear. |
| D10 | medium | indirect read as direct | A field whose /T or /FT is an indirect object is not walked, so its signature crosses into a whole-file write unsaid. |
| D11 | low | order of operations | A premultiplied JPEG 2000 image is un-premultiplied after /Decode, so some colours are wrong under partial opacity. |
| D12 | medium | eager, no total bound | Listing attachments reads every /RF array at open, and the product of two bounds is sixteen million pairs. |
| D13 | low | outside answered as inside | A point off an equal-area map's edge reads as a real place, often the far side of the earth. |
| D14 | medium | claim kept, part broken | A note added to a PDF/UA-2 file whose tags use the producer's own namespace gets a tag that namespace does not define. |
| D15 | low | bound per item only | Links that share one action loop hold a PDF/UA-2 conversion for a very long time. |

D09 is reached by library callers only: no command of ours asks for both settings together.

## What holds

- **The syntax layer.** The object cache is keyed by number and generation, and a repaired document
  starts with an empty one. A shared buffer is a range of the file or of one decoded stream, and no path was
  found by which it answers for another object.
- **The lexer**, over malformed numbers, strings and names, follows §7.2 and §7.3.
- **An incremental update appends.** No path was found that rewrites a byte before it.
- **The projections** other than D13's refuse a point outside their map. Their formulas were read for
  consistency with the sections their comments cite, and were not compared line by line with
  guidance note 7-2.
- **`pdfua/`.** Beside D14 and D15, and 3174-H11, which is open, each check asks what the sentence it
  quotes asks.
- **The changes since 2026-12-04** in the rest of `pdf-model` produced D12 and nothing else.

Four remarks, none of them filed:

- `write.rs` says an addition naming `/Size`, `/Root` or `/Prev` is overwritten, but the additions are
  applied last. Its only outside caller names none of them.
- In `content/list_budget.rs` and in `pdfua/content.rs` (`truetype_cmap`), one function's doc comment
  now stands above another function.
- `structure::Tree::walk` stops at a depth of 64 and says so, and the `pdfua` checks do not ask. A
  claim over a deeper tree is kept with part of the tree unread.
- `structure/owners.rs` stops at the same depth and does not say so.

## What was read, and what was not

Read whole, production code without the test modules:

- `pdf-syntax`: `shared_bytes.rs`, `document.rs`, all of `document/`, `lexer.rs`, `write.rs`,
  `serialize/{closure,unsigning}.rs`, `crypt/public_key.rs`, `repair.rs`, `object.rs`, `revision.rs`,
  `version.rs`, `secret.rs`; `serialize.rs` to its cross-reference stream; `linearize.rs` from line 880
  (3170 read what precedes).
- `pdf-model`: `xmp.rs`, `xmp/serialisation.rs`, `page_tree_edit.rs`, `measurement.rs`,
  `restriction.rs`, `image/jpx.rs`; `geospatial/` but for the data table below; `pdfua.rs` and
  `pdfua/`; `view/{field_name,field_tree,work,script_requests}.rs`,
  `structure/{owners,roles,logical}.rs`, `displayed_text.rs`, `tolerance.rs`,
  `content/colour_marks.rs`.

Read as the change since 2026-12-04 only, with the code around it where the change asked for it:

- `view.rs`, `view/{fields,settings,pages,annotations,scripts}.rs`, `view/scripts/`, `page.rs`,
  `page_label.rs`, `structure.rs`, `type3.rs`, `submission.rs`, `variable_text.rs`, `form.rs`,
  `tab_order.rs`, `outline.rs`, `inline_image.rs`, `aform/`, `action.rs`, `attachment.rs`,
  `output_intent.rs`, `repair.rs`, `media.rs`, `printed.rs`, `collection.rs`, `rich_text.rs`,
  `destination.rs`, `xfdf.rs`, `own_threads.rs`, `thumbnail.rs`, `article.rs`, `file_spec.rs`,
  `retrieval.rs`, and the files of `content/` that 3170 does not list.
- For their callers, parts of `pdf-transform/src/{update,merge,lib,attachments}.rs`,
  `view/writing.rs` and `viewer-core/src/viewer/answers.rs`.

**Not read**, and no claim is made of it:

- `geospatial/epsg/dataset.rs`, a data table of eleven thousand lines, was sampled only.
- The end of `serialize.rs`, whose changes 3170 read.
- The test modules, but for the few lines that settled a question.
- `pdf-model`'s `xfa/`, which 3169 and 3173 audited, and the files on 3170's and 3174's own lists.

## Not re-filed

3174-H11, 3187-S4 (the length of one attachment's related names, beside which D12 stands), 3172-V17,
2365-B05 and 3170's own findings were met again and are not filed twice.

## Fix groups, in order

No file is in two groups, so the groups can run beside each other.

1. **A-the-in-place-update**: D01, D05. `pdf-transform/src/{update,lib}.rs`,
   `pdf-model/src/restriction.rs`.
2. **B-the-appended-page**: D02, D03. `pdf-model/src/view/{pages,writing}.rs`.
3. **I-the-filed-annotation**: D14. `pdf-model/src/pdfua/filing.rs`.
4. **F-the-unsigned-write**: D10. `pdf-syntax/src/serialize/unsigning.rs`,
   `pdf-transform/src/form_subset.rs`.
5. **H-the-attachment-list**: D12. `pdf-model/src/attachment.rs`, `viewer-core/src/viewer/media.rs`.
6. **E-the-linearised-metadata**: D09. `pdf-syntax/src/{linearize,serialize}.rs`.
7. **C-the-map**: D04, D07, D08. `pdf-model/src/measurement.rs`, `geospatial/{mod,datum}.rs`.
8. **J-the-map-edge**: D13. `pdf-model/src/geospatial/projection.rs`,
   `geospatial/projection/{azimuthal,spherical,equal_earth}.rs`.
9. **D-the-packet**: D06. `pdf-model/src/xmp.rs`.
10. **G-the-premultiplied-image**: D11. `pdf-model/src/image/jpx.rs`.
11. **K-the-action-loop**: D15. `pdf-model/src/pdfua/navigation.rs`.

## Questions

None.
