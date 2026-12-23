# 9803 — A Title and a Caption are inline nowhere

Status: accepted. Session 3231. Review 3223 finding T11. Clauses: ISO 32000-2 §14.8.4.1, Tables 366 and 372.

## Context

§14.8.4.1 settles the category of an element "that may either be a block level structure element or an inline level structure
element". The reader applied it to every type with more than one category. Tables 366 and 372 give `Title` and `Caption`
"Grouping or Block", so a table's caption was read as inline, copied text ran it into the first cell, and its `/TextAlign` was
passed over.

## Decision

Both are block level. The standard gives no rule that chooses between grouping and block for them; the two end alike here, and
block level is the one that "enclose[s] actual content", which a caption and a title do. That is a choice, as block level
outside a block already was.

## Consequences

An element inside a caption in a table is now inside a block, so one that may be inline is inline there.
