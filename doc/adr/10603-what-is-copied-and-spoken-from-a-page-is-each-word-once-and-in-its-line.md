# 10603 — What is copied and spoken from a page is each word once, and in its line

Status: accepted. Session 3412. Findings 3206-W09, 3259-L04, 3212-R04, 3188-S4. Clauses: ISO 32000-2 §12.5.6.2 (Table 172), §14.8.2.5,
§14.9.3. Follows ADRs 0342, 3625, 9608, 9713.

## Context

Four places where the words a person gets are not the page's:

- a rich text's `<br></br>` was no line break where `<br/>` was one, though XML makes the two the same element;
- an element described by a phrase, met first inside a section that states a phrase of its own, was counted as spoken. The outer
  phrase is what is spoken there, so the element's next item, outside, was spoken as nothing;
- a small raised run on a line read from right to left was taken for a line of its own, because it goes back, and the text was
  copied with a line break before and after a footnote mark;
- copying in reading order looked for its page from the root of the page tree, once per page of the selection, although the pages
  copied from are the ones shown.

## Decision

1. The element's name is remembered from its opening tag, and an element closed at once ends the same way as one closed by a tag.
2. A section that states a phrase forgets, where it closes, which elements' phrases were met inside it. The next content item of such
   an element is the first one spoken.
3. A run in a smaller size that goes back is on the same line where it is raised, the line has right-to-left letters where it stands, and it **ends where the last run began**: a gap of up to half the
   height, or an overlap of a tenth of its own size. A run that goes back further, or stands under the last one, begins a line as ADR 9608 has it.
   The standard states no rule for lines; the two figures are this reader's choice.
4. The page's object is taken from the page that was read back.

## Consequences

The rule in 3 asks for the letters of the line and not of the run, since a mark's characters may be digits only. In a line of left-to-right letters
a small run that goes back begins a line, as before: a small line close under a title may end where the title began. A lowered run is not
taken for a mark in either direction, because nothing tells it from such a line.
