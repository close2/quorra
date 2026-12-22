# 9757 — An annotation the screen does not show answers for no element

Status: accepted. Answers review 3215's A03.

## Context

ISO 32000-2 §12.5.3's Table 167 says of `Hidden` "do not render the annotation or allow it to interact
with the user" and of `NoView` "do not render the annotation on the screen or allow it to interact with
the user". A widget no structure element names is offered to assistive technology only where
`annotation_present` lets it be (ADR 3413). A widget an element names was not asked: its control, value,
flags, place and click were published with the element, so a tagged form that shows a section by a hide
action read its hidden fields aloud, and a click on one reached nothing.

The set the tree withholds held what §8.11 hid and what a person deleted. The interpreter records no
meeting with an annotation a flag keeps off the page, and records none at all in a document whose
`/MarkInfo` does not claim tagged PDF.

`annotation_present` is not the question to ask in its place. It refuses a read-only stamp and a
watermark, which take part in no interaction and are on the page to be read.

## Decision

1. `pdf_model::view::annotation_withheld` answers whether an annotation is neither on the screen nor
   there to be reached: what `displayed` and §8.11.3.3's `/OC` keep off the page, less what `present`
   still offers (`NoView` with `ToggleNoView`, which appears under the pointer), and Table 167's
   `Invisible` on an annotation of no standard type.
2. The page's withheld annotations join the set the tree withholds, and so do the appearance streams
   only they name, because Table 357's `/Stm` can make a sequence inside one an element's content.
3. An element all of whose content is withheld is left out, as one §8.11 hid whole is (ADR 7189). An
   element kept for its other content keeps none of the withheld object: no control, value, name,
   place or click comes from it.
4. `present`, the question the pointer, the keyboard's focus and the list of widgets no element names
   ask, reads a hide action that *set* the Hidden flag as it reads one that cleared it. It read the
   second alone, so what an action had hidden was off the page and could still be pressed, focused and
   announced. Table 167 has a hidden annotation neither rendered nor allowed to "interact with the user".

## What is not withheld

Text that is clipped away, covered or in the page's own colour stays in the tree. §14.8.2.4: "For the
purposes of tagged PDF, page content shall be considered to include all graphics objects in their
entirety, regardless of whether they are visible when the document is displayed or printed." The flags
and optional content are statements that the content is not there for the reader; a clip is not one.

## Consequences

The page's `/Annots` is walked once more per tree of a tagged page. The answer changes on tagged
documents alone.
