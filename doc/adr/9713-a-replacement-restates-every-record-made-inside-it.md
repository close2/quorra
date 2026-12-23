# 9713 — A replacement restates every record made inside it

Status: accepted. Session 3214. Review 3203 findings F01 and F09. Clauses: ISO 32000-2 §14.9.4, §14.8.2.2, §14.7.5.2. Extends
ADR 1515 and ADR 2976.

## Context

§14.9.4: "The ActualText value shall be used as a replacement, not a description, for the content". The enclosed text is cut
and the replacement written. A section inside had already recorded its range over the text that was cut, and only the glyphs'
spans were restated, so an inner artifact, language or content item lay over the replacement and over the text after it. A
glyph shown before the section, with an empty span where the section began, was given the section's text as well.

## Decision

`Interpreter::replace_content` is the one place a replacement is written. It restates what was recorded since the section
opened, counted from there and not found by span:

- a glyph, and an associated file, gets the whole replacement;
- a language, an alternate description or an expansion goes, since the text it was about is gone;
- an artifact covers nothing: it was the marks, and the text is the section's;
- of the content items, the first that read anything back gets the replacement and the others nothing — or none does, where
  the section is a content item or lies in one.

- an element's `/Alt` or `/ActualText` used up inside the section is given back, so an item of that element after the section
  still speaks it: the text that carried it was cut.

The section's own item is what is open around it, and a form's section lies in what its page has open: §14.7.5.2 lets a form
painted inside a page's item belong to that item. An inner `/Alt` is not spoken, because §14.9.4 replaces the content and a
description describes what is no longer there.

Where the word break between two replacements is taken away and a shown space with it, what was recorded over the space, and
every section still open, ends or begins where the space was.

## Consequences

- No mark moves. Copied, spoken and structured text changes on a page with a section inside a replaced one.
- A section without `/ActualText` pays nothing new; one with it takes eight counts when it opens. Closing it looks at the
  records made inside it and no others, each once, however the sections nest: the tests count the steps.
- The text the word breaks were taken from is a stack of ranges, not one range, so a cut inside a cut is found from the end
  and not by reading the page again (ADR 9841's bound holds for nested sections too).
