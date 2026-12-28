# 10605 — A form field's value is laid out in the pack's face where no other draws it

Status: accepted. Session 3412. Finding 3395-N05. Clauses: ISO 32000-2 §12.7.4.3, §9.5, §9.6.2.2; ISO 19005-2 section 6.3.3. Follows ADRs 2534, 2934, 10389.

## Context

The converter constructs an appearance for a field that has none, and embeds the face it is drawn in. A value in Greek, Russian or Polish was
drawn from the document's font or from a face of the machine. On a machine with no fonts the document was refused, although the converter
had been given the Latin-Greek-Cyrillic pack and used it for the text of the pages. The refusal's sentence spoke of an annotation whose
artwork the standard does not state, which is not what was wrong.

## Decision

1. The layout may be given faces in reserve (`ReserveFaces`). They are asked last: the document's font, this machine's, and then these,
   which is ADR 10389's order for the pages. Nothing is asked of the pack while the others draw the value whole, so a pack is read only
   for a field that needs it. The viewer gives none.
2. A font of the document's keeps its name and its codes; the reserve face stands in for the program it does not embed. A font this
   program chose is replaced by one of the fourteen standard names with a code for every character of the value and the widths it was laid out by. The second conversion
   (ADR 2534) embeds the program, as for any constructed appearance.
3. The pack holds a serif and a fixed-pitch design. A value asked for in a sans is set in the serif. The standard states no preference,
   and a value in a neighbouring design can be read.
4. The refusal of a field says that the value could not be drawn whole, and where a face was looked for.

## Consequences

A value with a character outside the pack, a Chinese one for example, is still refused on a machine with no fonts: the archive would hold a part of the
value. The CJK packs are keyed by a font's character collection, which a `/DA` naming a simple font does not state.
