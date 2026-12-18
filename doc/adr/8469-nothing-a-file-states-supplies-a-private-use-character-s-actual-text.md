# 8469 — Nothing a file states supplies a Private Use character's `/ActualText`

Session 3033. Status: **accepted**.
Context: ISO 19005-2 section 6.2.11.7.3; ISO 32000-2 §14.9.3, §14.9.4, §14.9.5, §9.10.2,
§14.8.2.5; ADR 0816 (the fence), ADR 5858 (each showing judged), ADR 5945 (the fence kept).

## Context

`fonts/actual-text-covers-private-use-characters` is the largest fenced site at 2a over pdf.js and
`doc/corpora` (14 documents) and the veraPDF corpus (5). ADR 5945 kept the fence because an
`/ActualText` states what a Private Use character was for. The question asked again here is
narrower: does a file *already state* that answer somewhere a converter could carry it from, so
that writing the entry restates the producer rather than inventing for it?

§14.9.4 asks for "text that is equivalent to what a person would see when viewing the content".
The candidate sources, each read against its clause and against the 19 witnesses:

1. **The `/ToUnicode` CMap.** It is the statement the row fails on: §9.10.2 ranks it first, and
   it says the code is U+E000–U+F8FF.
2. **`/Alt`.** §14.9.3 makes it a description, "a complete (or whole) word or phrase substitution"
   with a word break between consecutive ones; §14.9.4 NOTE 2 says `ActualText` is "different from
   the treatment of Alt". Copied across it would change both what the text says and where its
   words break. Two witnesses carry any (`me450f12project10_report` 73, `sakula` 3), on other
   elements.
3. **`/E`.** §14.9.5's expansion of an abbreviation is pronunciation, not what is seen. No witness
   states one.
4. **A glyph name.** §9.10.2 reads names only for a simple font whose encoding is predefined or
   whose `Differences` use the standard Latin or Symbol sets, and only where no `/ToUnicode` is
   given. Over the witnesses: the composite (`Identity-H`) and TrueType fonts state none — their
   programs carry a `post` table of format 3 or none (`sakula`, `issue16263`, `102924`, `225189`,
   `me450…`); the Type 1 Symbol pieces name `parenlefttp`, `radicalex`, `copyrightserif`, whose
   Adobe Glyph List values are themselves Private Use; `MathematicalPi-Six`'s `H11569` and TeX
   Gyre's `Oogonekacute` name no character at all.
5. **The U+F0xx convention.** §9.6.5.4 reads a `(3,0)` subtable at 0xF000 plus the code to *find a
   glyph*; it says nothing of what the glyph means. Reading `Symbol`'s Annex D encoding off the low
   byte because a font is *named* Symbol is other readers' heuristic, not a statement of this file.

And where the entry would go: §14.9.4 places it on a structure element or a `Span` property list.
Six of the 14 are untagged, so a `BDC`…`EMC` would be written into the producer's content stream
(ADR 0816); in a tagged file an element's `ActualText` replaces the text of every content item it
owns, so writing it would also state the text of all the rest of the element.

## Decision

The fence stays, now with the reading of every source a file could offer: none of the 19 witnesses
states a non-Private-Use text for a single code they show, and the two that come nearest (a
description, a heuristic) are each named by the standard as something else. Level A's subject is the
text the glyphs stand for, and the honest route is the one `doc/pdf-a-mitigations.md` names: 2u,
which does not state the rule. An operator's mapping table (`supply`) stays imaginable and stays
unpromised, since it needs the span located inside the producer's stream.

## Consequences

- No code changes. `a_private_use_character_no_actual_text_covers_is_refused_at_the_content_stream_fence`
  stays the pin. The census count (sources) and the converter's refusals do not move.
- `doc/pdf-a-mitigations.md` and `doc/todo/72` §2 cite this reading beside ADR 5945.
- Reopened by a witness whose file states a replacement for a shown Private Use code — a glyph name
  in a standard set its encoding names, whose Adobe Glyph List value lies outside the Private Use
  Area — in a tagged file where one structure element owns that showing alone.
