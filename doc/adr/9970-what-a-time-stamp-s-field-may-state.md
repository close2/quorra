# 9970 — What a time-stamp's field may state is a closed list

Status: accepted. Session 3273. Review 3272 finding C05. Clauses: ISO 32000-2 §12.8.5, §12.5.6.19 Tables 191 and 192, §12.8.2.2.2.
Amends ADR 9951.

## Context

§12.8.2.2.2's Table 257 lets a document time-stamp stand at every level. ADR 9951 recognised one whose widget shows
nothing: no appearance, no action, no area. The entries it asked for were the ones known to draw. A widget whose `/MK` is
absent drew a background, a border and a caption this program read from the widget's own dictionary, where Table 192 does
not put them, so a time-stamp's field could show words and be ranked as nothing.

## Decision

1. **The field a time-stamp was added in may state these entries and no other**: `/Type`, `/Subtype`, `/FT`, `/T`, `/V`, `/P`,
   `/F`, `/Rect`, `/M`, `/NM`, `/Ff`, `/Parent`, `/Kids`, `/StructParent`, `/DA`, `/Q`, `/DR`, `/H`, `/Border`, `/BS`; and `/AP`, `/AS`
   and `/MK` where its rectangle covers nothing, `/MK` with `/R` alone wherever it stands. Any other entry makes the update a
   signing, which level 1 refuses and levels 2 and 3 permit. Every widget under its `/Kids` is held to the same.
2. **Table 192's entries are read from `/MK` and from nowhere else**, on the page as well.

## Not chosen

Adding the entries of Table 192 to the list of those that draw: the list of what draws grows with every reader's extensions,
and an entry missing from it passes unseen. An entry missing from the list of what is harmless is refused, and is seen.

## Consequences

A producer that writes `/TU`, `/Lock`, `/OC` or an entry of its own into a time-stamp's field has it ranked as a signature: at
level 1 the change is refused. A file that wrote `/BG` into the widget itself is drawn without it, as the standard has it.

The census of 1345 signed files holds 131 fields of document time-stamps. None states an entry outside the list; 30 state an
appearance, each over a rectangle that covers nothing.
