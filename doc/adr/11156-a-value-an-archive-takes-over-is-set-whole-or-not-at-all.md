# 11156 — A value an archive takes over is set whole, in another face where the document's has no codes for it

Status: accepted. Session 3471. Finding 3445-C02. Clauses: ISO 32000-2 §12.7.4.3, §9.6.2.2, §9.6.5; ISO 19005-2 section 6.3.3.
Amends ADR 10605, decision 2; extends ADR 2858.

## Context

The usual form names Helvetica or Times with a Latin encoding. A Greek or Russian value has no codes in it, so ADR 10605's faces in
reserve could not help: the document's font keeps its name *and its codes*, and what it has no code for was left out. The converter then
refused the document, with the pack beside it that has every letter. Only a form whose `/DR` lacks the font altogether was archived.

§12.7.4.3 sets the value in the font the `/DA` names. It says nothing of a value that font cannot show.

## Decision

1. **A writer that may not hold part of a value has it set in another face** (`SubsetNames::setting_whole`). The converter asks for it. A window
   and a save do not: they draw the letters the document's font has and say what they left out, as before.
2. The document's font is asked first, and a value it has the codes for is set in it. Where it falls short, the *whole* plain value is set in one
   of the fourteen standard fonts, in the document's family, weight and slope, by the routes any font this program chooses takes: the
   compiled-in face, the machine's, the pack. In a rich value only the characters none of its fonts has go to another face.
3. Where no face draws all of it, the document's font keeps the value and the conversion is refused, as before.
4. The archive shows a face the producer did not choose. That is the loss `stand-in-face`, granted or asked as it stands, and its sentence
   names this case. The report names the font set aside.

## Not chosen

*Only the missing letters in another face, in a plain value.* A plain value is one run in one font (§12.7.4.3), and two designs within a word
read worse than one. *Giving the document's font more codes.* Its encoding is what the document says.

## Consequences

The compiled-in sans has Greek and Cyrillic letters, so a form in Helvetica is archived without a pack. One in Times needs the pack or a machine's
font. A value outside both, a Chinese one, is refused as ADR 10605 says.

Tests: `a_value_is_set_whole_in_another_face_only_for_a_writer_that_asks`,
`a_value_the_documents_font_has_no_codes_for_is_set_in_another`, and with the pack `…_is_set_in_the_packs`.
