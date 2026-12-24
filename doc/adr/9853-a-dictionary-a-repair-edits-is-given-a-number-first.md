# 9853 — A dictionary a repair edits is given a number first

Status: accepted, built as `crates/pdf-archive-convert/src/numbered.rs`; point 3 superseded by ADR 9924. Succeeds ADR 9774 section 4 for the default
colour spaces of inherited resources.
Context: finding 3239-M16; ISO 32000-2 §7.3.10, §7.5.6; ADRs 0947, 1099, 2502, 2674.

## The question

Every rewrite of the converter edits objects by number. A file may write an annotation, a form field,
a chained action or a structure element directly in the array or entry that holds it, and sixteen
places refused such a file: the thing was forbidden, its remedy existed and was authorised, and nothing
could name it. §7.3.10 lets any object be labelled as an indirect one, so the number is ours to give.

## The ways

- **Teach each repair to edit through the parent.** The flags row does it already. Sixteen repairs
  would each hold a second form of their edit, and the next one written would refuse again.
- **Number every direct dictionary.** Right, and it would write again almost every file with a link:
  an action in `/A` and an appearance dictionary in `/AP` stand inside their annotation as a rule.
- **Number what a repair finds by number**, chosen: annotations, fields, pages, outline items, chained
  actions; and where a requirement needing it failed, structure elements, the structure tree root,
  fonts with their descendants and descriptors, graphics states, halftones and their components, file
  specifications, property lists and the resources of a page tree node.

## Decision

1. A source that fails something and holds one of these is updated (§7.5.6) with each as an object of
   its own, and the conversion, its check included, runs over the result. The source's own numbers
   stay, so the report names what the source names.
2. An encrypted source is updated under its own encryption. One whose cross-reference table was
   rebuilt by scanning has the objects appended for the scan to find, and its last `startxref` again,
   so the reader meets the same table first. Only a source that opens with a password alone is written
   whole and in the clear, since the update would ask for the password again.
3. **A number is not given at the price of a finding.** The result is used only where every
   requirement the source failed fails in it at least as often. A copy can state what was read as if it
   were what was written, and the row that named the damage would be met without a word.
4. Only values inside an object are walked, never references, so nothing is entered twice; the walk
   stops at the parser's nesting bound and at 2^18 dictionaries.
5. An action in `/A`, `/AA` or `/OpenAction` and a dictionary in `/AP` stay where they are: their
   repairs edit the object holding them, which after this pass has a number.
6. One font, graphics state or property list written in many resource dictionaries becomes one object,
   so a font repaired once embeds its program once. An annotation or a field has an identity its value
   does not state, so equal ones stay apart.
7. **The resources pages inherit are one object** where a default colour space has to be written into
   them. ADR 9774 held the copies to 32 MiB and refused the document past it, for where its producer
   wrote a dictionary. The bound stays for what cannot be shared: a document no number could be given
   (the bounds of point 4, a file that cannot be written again). The forms, patterns and fonts an
   inherited dictionary names are given their defaults as those of a page's own dictionary are.

## Cost

A source that holds such a dictionary is checked twice, and its bytes are held once more while it is
converted. A source that holds none is walked once by object. No loss is taken and no picture moves.
