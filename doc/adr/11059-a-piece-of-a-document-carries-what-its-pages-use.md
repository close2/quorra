# 11059 — A piece of a document carries what its pages use

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3462.
Clauses: ISO 32000-2 §12.7.3, §12.7.4.3, §12.5.6.6. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Run here**: ISO 32000-2, 1023 pages, 19.2 MB, into a file for each page.

| | Processor time | All files together | Ended |
|---|---|---|---|
| qpdf 12.2.0 | 5 s | 318 MB | in full |
| ours | 359 s on four threads | 1595 MB | in full, with 7903 lines of warnings |
| pdfcpu 0.16.4 | 293 s | 829 files when stopped after 4 minutes | no |
| cpdf 2.9.4 | 239 s | 80 files when stopped after 4 minutes | no |
| poppler 25.03 | 240 s | 21 files when stopped after 4 minutes | no |

**In a window** nobody shows this; a person sees that one page mailed is 1.5 MB, and cannot tell why.

**Ours.** Each of our files holds about 1.5 MB of fonts that its page does not use. They hang on the form dictionary: the document's `/AcroForm` crosses
whole (`crates/pdf-transform/src/split.rs:1177`), its fields are taken out, and `/DR` with the fonts stays, for no field. `merge` already leaves out a form
without fields, for the reason that its defaults are *for fields that do not exist* (`crates/pdf-transform/src/merge.rs:3058`). And the outline, the
names, the tags and the losses are worked out from the whole document again for each piece.

## Decision

1. **A piece without fields carries no form dictionary**, as `merge` does it. Where a note of text without an appearance needs a font of `/DR`
   (§12.5.6.6 gives it a default appearance string), the piece carries that font and no other.
2. **A piece with fields** carries of `/DR` what its fields' appearance strings name.
3. **What the pieces share is worked out once**: which page each bookmark, name, element and field belongs to, then each piece takes its part.
4. **A warning is said once**, with the number of pieces it is true of; the JSON report keeps them by piece.
5. The bound that keeps it so: a split into single pages of that document, counted in instructions and in bytes, among the gates.
6. In the window (ADR 11057) the sizes in the list are then true and small; *Save this page as…* in the page's menu writes one piece.

**Systems.** None.

**Beneath.** `crates/pdf-transform/src/split.rs`, `form_subset.rs`.

**Scope.** None of `CLAUDE.md` needs to change; principle 2 asks for it.

**Size.** 2 rounds. **It is the one plain fault this study found in what we ship.**

**Left to the owner.** Nothing. Point 1 changes what a piece holds, not what its page shows; the page is drawn before and after to hold that.

## Not chosen

- *Dropping `/DR` always*: a note without an appearance would be drawn in another font.
- *Leaving it to `optimize`*: run on such a piece it still left 1.5 MB, because the form dictionary does name those fonts.
