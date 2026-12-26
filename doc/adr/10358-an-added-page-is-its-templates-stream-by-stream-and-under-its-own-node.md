# 10358 — An added page is its template's stream by stream, and under its own node

Status: accepted. Session 3357. Clauses: ISO 32000-2 §7.3.8.2 Table 5, §7.7.3.2 Table 30, §7.7.3.3 Table 31, §12.7.7,
§12.8.2.2.2 Table 257. Extends ADRs 9831 and 10344.

## Context

A page added after a certification is permitted where it is a page of the signed `/Templates` tree. The comparison put the data
of its streams end to end and its filters after that. Four pages passed that draw something else, or stand elsewhere:

- a copy of the content whose stream names an external file, for which the data in the document is ignored;
- a copy divided at another octet, where `1` and `0` become `10`;
- a copy with a filter moved to the stream beside it;
- a page that names another node as its `/Parent` than the one that gained it. What it inherits was read from the first.

And the node's `/Count` could say any number.

## Decision

1. Content is compared stream by stream: the length, the data, and every entry of Table 5 that says what the data stands for
   (`/Filter`, `/DecodeParms`, `/F`, `/FFilter`, `/FDecodeParms`).
2. A page is one the node gained only where its `/Parent` is that node.
3. The node's `/Count` grows by the number of pages it gained.

## Consequences

A copy that joins the template's streams into one is refused, as it was. Table 31 lets a writer do that, with white space
between them; telling such a copy from a change would take a reading of the tokens, and refusing it hides nothing.

Tests: `revision::tests::what_an_added_page_is`.
