# 8966 — A symbolic font's `/Encoding` removal keeps the PDF/UA claim of a document meeting its part

Status: accepted. Session 3096. Refines ADR 4369's classification of `symbolic-truetype-encoding-removed`. Clauses:
ISO 32000-2 §9.10.2, ISO 14289-1 sections 7.21.6 and 7.21.7, ISO 14289-2 sections 8.4.5.7 and 8.4.5.8.

## Context

`accessibility::bearing` named the removal as changing "a font's encoding, from which a reader may derive the text's
Unicode values", so every conversion making it cut the claim. The PDF/UA corpus walk of `doc/todo/81` found 8 inputs per
PDF/A-2 level losing the claim to it and to nothing else, and the question left was whether a font's `/ToUnicode`
mapping every shown code keeps each value, since §9.10.2 says "A PDF processor can use these methods, in the priority
given, to map a character code to a Unicode value" and puts the `/ToUnicode` CMap first.

Reading the inputs answered a different question. Every one of them is a veraPDF `PDF_UA-1` file whose removed
`/Encoding` belongs to `/SegoeUI`, an unembedded TrueType font flagged symbolic, stating `/WinAnsiEncoding` and no
`/ToUnicode`, which only the form's `/DR` names: no resource dictionary beneath a page names it, so no operator shows a
code in it. The `/ToUnicode` route is unreachable where the claim could cross at all: both parts say "Symbolic TrueType
fonts shall not contain an Encoding entry in the font dictionary" (part 1 section 7.21.6, part 2 section 8.4.5.7), and
`pdf_model::pdfua::check` reads that sentence over every font beneath a page. A document whose page shows a symbolic
font stating an `/Encoding` does not meet its part, and the claim is cut over that finding whatever the encoding maps.

## Decision

Where the document meets its part, `accessibility::unshown` does not name the removal. The removal then reaches only
fonts no page names; §9.10.2's methods each map a character code, and with no code shown in such a font, no Unicode value
of the document's text changes. Part 1 section 7.21.7 and part 2 section 8.4.5.8 ask a map "for at least all referenced
glyphs", of which such a font has none. The removal is also what the same sections require, so it brings the file
towards the part, which ADR 4369 already counts neutral. Where the document does not meet its part, the removal stays
named beside the shortfall: such a document may show the font, and the reading above does not hold for it.

`bearing` keeps its one exhaustive match; the document fact is read in `unshown`, beside the version rules that already
depend on the claim.

## Consequences

- The 8 inputs keep their claim at PDF/A-2b, 2u and 2a, unless another rewrite is named; at PDF/A-4 a part 1 claim still
  goes over the header (ADR 4369's version rule).
- A form field filled later in that face is a question for the filling processor's appearance, not for this file's text.
- Tests: `tests/archive/pdf_ua.rs`, a `/DR`-only face kept at the three levels, and a shown face stating an `/Encoding`
  and a complete `/ToUnicode` cut with the part unmet.
