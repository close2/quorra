# 3449 — What a document says within PDF/A's bounds, mended after its review

2026-12-27, `pdf-viewer-lane5`, `round-3449` at `eab0984ed`, a build round. No new ADR; 10628 to 10630 corrected in place.

- **3417 onto this tree**, first, as a commit of its own.
- **Review 3448 of it**, all ten findings and the lost `winner` test:
  - C01, high: a pattern selected in a part moved into a form keeps its place (the form's `/Matrix` undoes the `cm` around it) and its beginning.
  - C02: a number tree's keys, and a number that is an object of its own, stay integers.
  - C03: a number changed in a page's content is in the file's history.
  - C04: old names past 256 KB go into a stream the catalog names, where the document was refused.
  - C05 with C08: the forms of one resource dictionary share one, and several content streams of a page are read as one.
  - C06: the comparisons of inks are bounded and remembered.
  - C07, C09, C10: an old name left behind, two strings under one key, and what a simulated press shows of a renamed ink.
- **Found on the way.** `pdf-archive` named one stream of a page for an operator no standard lists, however many forms of that page used it. With
  nested content now in forms, that hid the marks of an annotation and its page was photographed twice. Each stream is named now.

## Documents whose outcome moves

Each by its rule; no list of files was made from a corpus.

- Content nested past 28 levels that selects a pattern there: the pattern lies where the page has it; where it cannot, the page is a picture.
- A number past the bound in a number tree: its key is another free number, where it was a real no reader finds.
- More than 256 KB of old names: an archive, where it was refused.
- An unknown operator in two forms of one page: the same verdict, with both named.

## Left

- 3239-M12 and 3248-M03 are in the queue again on the orchestrator's word. They were written before it came; the patch is outside the tree.
- 3445-C02 is only in round 3412, whose `reserve_set` this tree does not have. 3241-S03 is in `sites.rs`, which round 3438 holds.
- 3248-M18 with 2320-L04, and 3342-note.

**Gates.** Targeted, as the orchestrator asked; no walk ran, because the train that joins the lanes runs them. Clippy with `--tests` over
`pdf-archive`, `pdf-archive-convert` and `quorra-transform`: exit 0. `pdf-archive`: 602 of 602. `pdf-archive-convert`: 1912 of 1912. Conformance: 606 of
610. Of the four, `records` also named this file before this paragraph stood, and names ten older ones; `repair_census`
(`pdf-syntax/src/document/encryption.rs`) and `xfa_form_boundary` (`xfa-form/src/packet.rs`) name files no commit of this lane touches; the teaching stamps are
stale in every walk of the train, and this round's files are among those of `how-a-document-becomes-pdfa.md`, which nobody has stamped again.
