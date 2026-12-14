# 7189 — A structure element optional content hides entirely is left out of the accessibility tree

Session 2873. Status: **accepted** and **built**. Settles the cost ADR 7149 recorded. Context: ISO
32000-2 §8.11.3.1, §14.7.1, §14.8.2.4, §14.9.3, §14.9.4; ADRs 7149, 7125, 5557. Code:
`crates/pdf-model/src/content/report.rs` (`MarkedSpan::presence`),
`crates/pdf-model/src/content/run/marked_ops.rs`, `crates/viewer-core/src/accessibility.rs`
(`withhold_hidden`, `wholly_hidden`, `prune`), `crates/viewer-core/src/viewer/accessibility.rs`.

## Context

ADR 7149 made a screen reader read the current state of optional content: an element's name and
lines leave hidden bytes out. An element *every* content item of which is hidden was still
published, named by its `/T` or its own `/Alt` (`finish` falls back to the title when the content
says nothing), so a reader who switched a layer off was told "Figure: a map" or "Section: Notes"
over content a sighted reader of the same window is not shown. Three answers: leave the element
out, keep it unnamed, keep it as is.

## The reading

- **§8.11.3.1** binds drawing and leaves the rest to the processor: "[a]n interactive PDF
  processor may choose whether to use the document's current state of optional content groups
  (and, correspondingly, the document's visible graphics) or to supply their own states". The
  accessibility tree is such a feature, so either state may drive it.
- **§14.8.2.4**'s `shall` says what tagged PDF's *content* is — "all graphics objects in their
  entirety, regardless of whether they are visible". The readback still holds every hidden code
  (ADR 5557) and the document's structure is untouched; what changes is only which elements this
  viewer publishes. Its NOTE ("a text-to-speech engine could choose to speak invisible text") is
  a choice, not a duty.
- **§14.7.1** keeps logical structure "separately from its visible content": the tree is the
  producer's statement, and it is not edited. The published tree is a reading of it for one view.
- **§14.9.3** gives `/Alt` "for the benefit of users with visual impairments", and §14.9.4 asks
  replacement text to equal "what a person would see when viewing the content". A description of
  content nobody is shown describes nothing on the screen.

No clause requires any of the three answers; this records the choice the permission allows.

## Decision

1. **Left out.** An element optional content hides entirely is withheld from the published tree,
   its descendants with it; the parent links and the header and list indices are remapped by the
   same pass that drops elements with nothing on the page. Keeping it unnamed would announce a
   bare role ("figure", "section") with nothing behind it, which is worse than either other answer;
   keeping it as is was ADR 7149's cost.
2. **Wholly hidden is stated, never inferred.** `pdf-model` records on each `MarkedSpan` whether
   §8.11 hid the sequence as a whole (`Presence::HiddenByOptionalContent`: it opened inside, or
   was, a section whose `/OC` is off). An element is withheld when it encloses at least one
   content item, every item is a marked-content sequence, every one is recorded on this page, and
   every recording is hidden. A figure with no text is caught the same as a paragraph.
3. **What keeps an element**, each because absence is not evidence: an object reference (the
   interpretation records no presence for an object, and a hidden one is not recorded at all); a
   sequence the page did not record; an element with no content item; a sequence that opened
   shown and hides part of itself (ADR 7149's per-byte rule names it by its shown text).
4. **Turning the layer on** with `Command::SetGroup` interprets the page again and the elements
   come back. Extraction, redaction and `pdf_syntax::Document` are untouched.

## Consequences

- Tests: `viewer-core` `headless::a_structure_element_a_layer_hides_entirely_is_left_out_until_the_layer_is_on`
  (a `Figure` with no text, a titled `Sect` and its `P` withheld; a partly hidden `P` kept; all
  back after `SetGroup`).
- Every host follows without an edit: `viewer-accessibility`, GTK, Qt and the C ABI publish the
  nodes `viewer-core` answers.
- The limit: an element whose content is an object reference to a hidden form or image `XObject`,
  or a sequence inside a hidden form `XObject` (never interpreted, so never recorded), is still
  kept, unnamed unless it has a `/T` or `/Alt`. Recording a presence for an object would close it.
