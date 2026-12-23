# 9840 — A line has the space its element's name has

Status: accepted. Session 3238. Review 3237 finding C07. Clauses: ISO 32000-2 §14.8.2.5.1, §14.7.5. Extends ADR 9764.

## Context

An element is read in the order its `/K` names its items, and where that is not the order the page drew them in, no readback
stands between two of them: the separator the page has there belongs to another neighbour. ADR 9764 has the element's name
write one space between two such items. The element's lines, which a caret and AT-SPI's Text interface read, wrote none, so two
items close together on one baseline were `Hello World` in the name and `HelloWorld` in the line.

## Decision

The line writes it too, by the same rule: where a code stands on the page before the one it follows, and neither side brings
whitespace. The space is the character's before it, as every space without a glyph is. Within one item the codes' text only
rises, so the rule meets nothing but the step from one item to another.

## Consequences

The name and the lines of an element read in its own order agree on their words. An element drawn in its own order is
untouched.
