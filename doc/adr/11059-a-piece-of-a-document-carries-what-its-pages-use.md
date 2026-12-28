# 11059 — A piece of a document carries what its pages use

Status: accepted (`doc/questions/A2948`) and built, points 1 to 5; point 6 waits for the window of ADR 11057. Sessions 3462, 3469.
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

**Ours.** Each of our files held about 1.5 MB of fonts that its page does not use. They hung on the form dictionary: the document's `/AcroForm` crossed
whole, its fields were taken out, and `/DR` with the fonts stayed, for no field. `merge` already left out a form
without fields, for the reason that its defaults are *for fields that do not exist*. And the tags and the outline
were walked whole again for each piece. ADR 11140 has what the building measured, and two more ways to the same fonts that it found.

## Decision

1. **A piece without fields carries no form dictionary**, as `merge` does it. Where a note of text without an appearance needs a font of `/DR`
   (§12.5.6.6 gives it a default appearance string), the piece carries that font and no other.
2. **A piece with fields** carries of `/DR` what its fields' appearance strings name, and what the appearance streams of their widgets name. All of
   `/DR` stays where a script may set a font, or where rich text may name one.
3. **What the pieces share is worked out once**: which page each bookmark, name, element and field belongs to, then each piece takes its part.
4. **A warning is said once**, with the number of pieces it is true of; the JSON report keeps them by piece.
5. The bound that keeps it so is counted in the crate's tests, on small documents made for it: which fonts, pictures and classes a piece holds.
   A split of the whole standard is not among the merge's gates: its bytes follow from those counts.
6. In the window (ADR 11057) the sizes in the list are then true and small; *Save this page as…* in the page's menu writes one piece.

**Systems.** None.

**Beneath.** `crates/pdf-transform/src/split.rs`, `form_subset.rs`.

**Scope.** None of `CLAUDE.md` needs to change; principle 2 asks for it.

**Size.** 2 rounds. **It is the one plain fault this study found in what we ship.**

**Left to the owner.** Nothing. Points 1 and 2 change what a piece holds, not what its page shows; the page is drawn before and after to hold that.

## Not chosen

- *Dropping `/DR` always*: a note without an appearance would be drawn in another font.
- *Leaving it to `optimize`*: run on such a piece it still left 1.5 MB, because the form dictionary does name those fonts.
