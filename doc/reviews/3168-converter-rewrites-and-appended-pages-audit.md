# Review 3168 — what the PDF/A converter rewrites, appends and imports

2026-12-21. A read-only audit of `pdf-archive-convert`'s rewriting of objects and content, its appended
and imported pages, and its attachments. It audits `9a33122af`, the converter's stack before it was
brought to main, and was worked in the worktree `pdf-viewer-audit3168`. Nothing was built or run. Each
finding is evidence from reading the code, and names the failing test a fix round writes first.

Findings: [`3168-converter-rewrites-and-appended-pages-audit/findings.json`](3168-converter-rewrites-and-appended-pages-audit/findings.json),
`3168-R01` to `R22`: **22 findings: 5 high, 9 medium, 8 low.**

The decisions, profiles, statements and signatures were review 3166's half, and the fonts are another
round's.

## The main result

**Each rewrite is right alone, and two of them on one object are not.** Every preparation reads the source
and hands `rewrite_dictionary` a finished value, and the steps run one after another over the dictionary
being written. Where two write the same entry, the later one inserts a value made from the source and the
earlier one's work is gone. The preserved pages fall out of the page tree (R01), relocated marks out of a
photographed page (R02), the parent tree has two writers (R06), and a relocation undoes two repairs of the
page's `/Resources` (R12).

The second conversion in `settle.rs` hides part of this. It runs when the first output does not
conform, and repairs what the validator can see. R01 and R02 leave a conforming file with content missing,
so nothing runs again, and the report says the content was kept.

## The findings

| id | severity | what |
|---|---|---|
| R01 | high | Appended pages vanish when the page tree root's `/Kids` is restated. |
| R02 | high | Marks relocated onto a page that is also photographed are lost. |
| R03 | high | The removed annotation's walk of the parent tree is exponential in its depth. |
| R04 | high | The XFA kept as a file is decoded once per name in its array, with no total. |
| R05 | high | Every configuration's `/Order` gets its own list of all missing groups. |
| R06 | medium | The removal's parent tree and the appended pages' or the rebuilt one overwrite each other. |
| R07 | medium | Pages imported from another PDF show its hidden layers. |
| R08 | medium | A JPEG 2000 image with opacity of another depth is written with the wrong depth. |
| R09 | medium | An `/Info` entry whose key is not UTF-8 is dropped in silence. |
| R10 | medium | A text file holding a tab or a form feed can never be appended. |
| R11 | medium | A statement composed in the fallback is not registered. |
| R12 | medium | A relocation undoes the language and unreferenced-resource repairs of its page. |
| R13 | medium | Two linear searches run once per item. |
| R14 | medium | A page's inherited `/Resources` is not followed when its content is scanned. |
| R15 | low | One file the face cannot set discards every other text and drawn file. |
| R16 | low | A form without `/Resources` loses the page's `/DefaultRGB`. |
| R17 | low | The Table 349 values are read without the text-string test the others get. |
| R18 | low | The nesting test for a relocation measures the end, not the deepest point. |
| R19 | low | Two remedies take their work from the 32 places a failure prints. |
| R20 | low | An indirect `/S` hides a Hide action from the never-shown test. |
| R21 | low | A rewritten packet keeps the source's `/DL`. |
| R22 | low | `/UserUnit` is not carried to an appended page. |

Two more candidates were found here on their own and are review 3166's: hidden annotations whose marks a
`preserve` draws (3166-A01), and the relocation's dropped `/BM` (3166-A02). `derived.rs`'s
`shown_appearance` does test Hidden and NoView, so the flag is honoured for an imported page's annotations
and not for the document's own.

## Looked wrong, and holds

- **A removed annotation still reached through a reply's `/IRT`, a popup's `/Parent` or a Hide action's `/T`.**
  ADR 2219 decided it for popups: the report means removed from the page, not erased from the file. ADR 4371
  went further for the structure tree alone. R06 is filed on the latter's own words.
- **A wrong `/Count` after pages are appended.** The first output fails its requirement and the second
  conversion repairs it. Only the `/Kids` half is lost.
- **R03 in an ordinary tagged file.** The validator finds a parent-tree node reached twice and the conversion
  refuses by name. It is reachable only where the structure tree claims no content item, which is what the
  finding's input does.
- **A page bracketed twice**, by the larger units and by a relocation: the depths are summed.
- **The default relocation of hidden marks** (ADR 6149) reads the flags, `/OC` and `/BM`.
- **Attached files' names, the import's recursion, the spare numbers' saturation, and a producer's page
  resources** under an appended page: unique, bounded, refused, and copied before they are changed.
- **The as-drawn proof** compares the display list and the text and not the marked-content identifiers. No
  input was found where they would differ.
- **A JPEG 2000 image the transcoder leaves early without its dictionary edits** is repaired by the second
  conversion.
- **A Type 3 font's widths against its renamed `.notdef`**: the combination is refused.
- **A content array shared by many pages** is read once per page, which the survey already pays.
- **Transfer functions, halftones, overprint, the supplied CMYK, the grey default, the duplicate profiles, the
  separations, the boundaries, the recovered objects and the appearance states** were read by the Sonnet
  sweeps named below, which brought no lead there that held.
- **`icc.rs` decodes a profile per array naming it.** Whether the document's decode memo covers the size that
  would matter was not established, so nothing is filed.

## What was read

By me, whole unless said: `prepare/appended_pages.rs`, `prepare/annotations_and_attachments.rs`,
`rewrite/annotations.rs`, `page_structure.rs`, `catalogue.rs`, `configurations.rs`, `streams.rs` and
`values.rs`, `larger_units.rs`, `unreferenced.rs`, `relocated_by_default.rs`, `removed_structure.rs`,
`parent_tree.rs`, `settle.rs`, `tagged.rs`, `derived.rs`, `attach.rs`, `xfdf.rs`,
`hexadecimal.rs`, `integer_reals.rs`, `inline_filters.rs`, `inline_smoothing.rs`, `shown_alternates.rs`,
`actual_text.rs`, `accessibility.rs`, `default_rgb.rs`; most of `rewrite.rs` from its preparations on; and
parts of `as_drawn.rs` (all but its last tenth), `languages.rs`, `type3_widths.rs`, `drawn.rs`, `preserve.rs`, `prepare.rs`, `pdf-transform`'s
`page_tree.rs` and `pdf-archive`'s parent-tree row.

Three Sonnet sweeps read the rest that is named here, and each lead filed from them was read again:
`prepare/metadata.rs` with `named_types`, `history_entries`, `same_value` and `header`; the colour and image
remedies with `transcode.rs`, `jpeg2000.rs`, `icc.rs` and the first half of `prepare/colour_and_graphics.rs`;
and `sites.rs`, `hidden_for_good.rs`, `in_place`, `boundaries.rs`, `recovered.rs`, `collections.rs`,
`undecodable.rs`, `appearance_states.rs`, `rewrite/attachments.rs` and `prepare/files_and_structure.rs`.

Not read: `roles.rs`, `ascii_data.rs`, `compact_reals.rs`, `component_counts`, `destination`, `external`,
`smoothing`, `census`, `press`, `protection`, `unjudged`, `fenced`, the second half of
`prepare/colour_and_graphics.rs`, `prepare/font_rewrites.rs`, and the parts of `prepare.rs`, `rewrite.rs` and
`preserve.rs` outside the paths above.

## Fix groups, in order

1. **F1-the-last-writer**: R01, R02, R03, R06, R12. `rewrite.rs`, `rewrite/page_structure.rs`,
   `rewrite/annotations.rs`, `removed_structure.rs`, `tagged.rs`, `parent_tree.rs`, and
   `relocation_resources` in `preserve.rs`. The general repair is one rule: a step edits the dictionary being
   written and never inserts an entry made from the source over it.
2. **F4-hostile-counts**: R04, R05, R13, R19, R20. `attach.rs`, `xfdf.rs`, `sites.rs`,
   `in_place/linked_popups.rs`, `undecodable.rs`, `hidden_for_good.rs`.
3. **F3-imported-pages**: R07. `derived.rs`.
4. **F2-appended-files**: R10, R11, R15, R18, R22. `prepare/appended_pages.rs`, `preserve.rs`. After F1, which
   also touches `preserve.rs`; R22's second half is in `derived.rs`, after F3.
5. **F6-images-and-resources**: R08, R14, R16. `transcode.rs`, `hexadecimal.rs`, `rewrite/values.rs`.
6. **F5-information-and-packets**: R09, R17, R21. `prepare/metadata.rs`.

Review 3166's A01 and A02 are in the same relocation code as F1 and F2, and are best fixed with or before them.

No question goes to the owner.
