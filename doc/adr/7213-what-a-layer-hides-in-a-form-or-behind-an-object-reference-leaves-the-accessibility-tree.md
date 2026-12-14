# 7213 — What a layer hides in a form or behind an object reference leaves the accessibility tree

Session 2876. Status: **accepted** and **built**. Closes the limit ADR 7189 recorded. Context: ISO
32000-2 §8.10, §8.11.3.1, §8.11.3.3, Table 93, §14.7.5.2 (Table 357), §14.7.5.3 (Table 358); ADRs
7189, 7149. Code: `crates/pdf-model/src/content/report.rs` (`Interpretation::hidden_objects`),
`crates/pdf-model/src/content/xobject.rs` (`note_met_object`, `meet_object`),
`crates/pdf-model/src/content/annotations.rs`, `crates/pdf-model/src/content.rs`
(`hidden_every_time`), `crates/viewer-core/src/accessibility.rs` (`ContentItem::hidden_on`,
`withhold_hidden`).

## Context

ADR 7189 withholds an element whose every content item is a marked-content sequence the page
recorded hidden. Two kinds of content were never recorded, so their elements stayed, named by `/T` or
`/Alt`, over nothing a sighted reader is shown: a sequence inside a form `XObject` drawn while a layer
is off, or whose own `/OC` is off; and §14.7.5.3's object reference to an annotation or `XObject`
whose `/OC` is off.

## The reading

Table 93, of a form's `/OC`: "If it is determined to be invisible, the entire form shall be skipped,
as if there were no Do operator to invoke it." §8.11.3.1 lets a `Do` inside a hidden section be
skipped the same way, and §8.11.3.3 hides an annotation whose group is off. So interpreting such a
form to find its sequences would be against the `shall` for drawing and pointless for the tree:
nothing it holds is shown. What the page can state is the skipping itself, by the object skipped —
which is exactly what Table 357's `/Stm` and Table 358's `/Obj` name.

## Decision

1. **The page states the objects it skipped.** `Interpretation::hidden_objects` holds every form or
   image `XObject`, appearance stream and annotation that §8.11 hid as a whole *every time* the page
   met it. The interpreter records each meeting, shown or hidden, keyed by the object; one shown
   meeting makes it shown, because what it drew is then in `marked` and `objects`. Only on a page of
   a document stating `/Marked true`, as `objects` is: an untagged page pays nothing.
2. **`ContentItem::hidden_on` reads it.** A sequence whose `/Stm` names such an object is hidden; an
   object reference to one is hidden; a sequence the page interpreted keeps ADR 7189's rule.
   `withhold_hidden` withholds an element every one of whose items is hidden.
> **Amended by ADR 7286 (session 2885): this item's last sentence does not hold — what a skipped form names is
> stated by its bytes and hidden by Table 93 — and its two cases are owed; ADR 7286 narrows the construction.**

3. **What it cannot say, kept by "stated, never inferred"**: a form nested inside a skipped form was
   never reached, so a sequence whose `/Stm` names the inner form keeps its element; so does a
   sequence in a form whose `/K` breaks §14.7.5.2 by stating no `/Stm`, which `named_sequences`'
   recovery can match only against what was interpreted. Reading a skipped form's resources to name
   what it would have drawn is a guess about content the file says was not drawn.

## Consequences

- Tests: `pdf-model` `hidden_objects` (the three ways an object is skipped; a form shown once is not
  hidden, in either order; an untagged page states nothing) and `viewer-core`
  `headless::what_a_layer_hides_in_a_form_or_behind_an_object_reference_is_left_out_until_the_layer_is_on`
  (`Chapter | Shown` with the layer off; the form's `P`, the `Figure` and the `Annot` back after
  `SetGroup`).
- Hosts follow without an edit, as under ADR 7189. Extraction, redaction and the drawing are
  untouched: nothing new is interpreted.
