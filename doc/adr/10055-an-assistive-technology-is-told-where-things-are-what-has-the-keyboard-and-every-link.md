# 10055 — An assistive technology is told where things are, what has the keyboard, and every link

Status: accepted. Session 3289. Review 2325's Y01, Y03, Y07 and the C interface's part of Y02.
Clauses: ISO 32000-2 §12.5.1, §12.5.3, §12.5.6.5, §14.8.4.7.2 Table 368, §14.9.3. Amends ADRs 1369 and 1381.
Code: `crates/viewer-accessibility/src/reading.rs`, `tree.rs`; `crates/viewer-core/src/viewer/accessibility.rs`.

## Context

Three things in the published tree were false or missing. Every place in it is in the window's pixels, and a client's click is answered from the
tree last published, but only a page turn, a resize or an edit published again: after a scroll a click landed where the link had been.
The tree's focus was always the window, so a person who pressed Tab was told nothing. And ADR 1369 offered the fields of an untagged page
but not its links or notes, though its argument, that §12.5.1's click makes a thing reachable, is about every annotation.

## Decision

- **`Showing` holds the page's place**, so a scroll or a zoom is a page shown somewhere new and is published. That is once a frame while the
  page moves, and only while a client is attending. ADR 0228 measured such a publication at 0.17 to 0.33 ms on the document it
  used; it was not measured again here. Waiting for the scroll to end would leave a click false for as long.
- **The node that is the focused annotation takes the tree's focus.** Where a toolkit has a control of its own over that field, the
  toolkit says so on the same bus, and this tree leaves it to it: two objects with the focus would have one field announced twice.
- **Every annotation a person can reach is offered where no element names it**: a widget as `Form`, a link as `Link`, any other as `Annot`,
  after the structure's own nodes and in §12.5.1's tab order. A popup is not, being its parent's text.
- **The name is `/Contents`**, §14.9.3's alternate description. Without one, a link is called by the page's text its region covers, then by
  the URI it opens; another annotation by its subtype. The standard names no fallback, so these are choices. A link with none of them is
  published as a link without a name.
- **A C host reads the same annotations** through `quorra_structure_unreached`, as nodes past the elements. The page's structure, its text
  and these are then all that a bridge on Windows needs from the interface. The bridge itself is not built.

## What shows it

`viewer-accessibility/src/reading/tests.rs`, `tests/tree.rs`; `viewer-core/tests/untagged_widgets.rs`;
`viewer-ffi/tests/structure_layout_and_languages.rs`.
