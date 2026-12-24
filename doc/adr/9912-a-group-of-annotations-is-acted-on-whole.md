# 9912 — A group of annotations is acted on whole

Status: accepted. Session 3255. Review 3202 finding L04. Clauses: ISO 32000-2 §12.5.6.2, Table 167, Table 172. Extends ADRs 8125, 8126 and 8357.

## Context

§12.5.6.2:

> Operations that manipulate any annotation in a group, such as movement, cut, and copy, shall be treated by interactive PDF processors as acting on the entire group.

A move and a resize acted on the one annotation named. A deletion followed `/IRT` to the replies only, so the caret of a
replacement stayed where its strike-out was deleted.

## Decision

- **The group** is the annotations of one page joined by an `/IRT` whose `/RT` is `Group`, followed both ways. The clause has one
  primary, and both entries are Table 172's, so only markup annotations are in one: a widget that writes them is not moved
  or deleted with a comment. A file whose subordinate names another subordinate has written a chain, and it is one group here.
- **A move** carries every member by the same distance. **A deletion** takes every member, with the replies and popup windows of each.
- **A resize** puts every member through the map that takes the named one's rectangle to its new one. The clause asks that the
  operation act on the group and does not say what a size given to one member is for the others. This is a choice: the group is
  scaled as one drawing.
- **Table 167's locked bit** is asked of every member, because the operation is done to every member.
- **A popup window moves alone**, and a reply does not move with what it answers. Neither is in the group.
- **An import that replaces an annotation by its `/NM`** (ADR 8357) does not delete the group: the arriving annotation takes the
  place of one member.

## Consequences

One command moves or deletes more than the annotation under the pointer. That is what the clause asks, and the outline a host
draws round the selection is still of the one that was named.
