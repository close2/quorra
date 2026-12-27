# 10606 — A link says where it leads before it is followed

Status: accepted. Session 3412. Finding 2325-Y13. Clauses: ISO 32000-2 §12.5.6.5, §12.6.4.2, §12.6.4.3, §12.6.4.6, §12.6.4.8.

## Context

A screen reader was told that an element is a link, its words and its place. The words are the producer's and may name another place than
the action. The address was met only after the click, in the question a host asks before it opens one.

## Decision

1. An element that is a link carries where it leads: an address, a page of this document, or another file. It is the first action, in §12.6.2's order, that leads
   anywhere, and else Table 176's `/Dest`. A link that only resets a form leads nowhere and says nothing.
2. The address is published in the property the platform has for one (`org.a11y.atspi.Hyperlink`'s `GetURI`), which a screen reader speaks
   when it is asked. A page and a file are a sentence of the description, because that property holds an address.
3. Control characters and the characters that reorder text are written as their escapes and the length is bounded at 4096 bytes, as in the
   host's question. The confined wire carries the document's own string: the escape is the work of whoever shows it.
4. A page's links share eight megabytes of addresses. An address is kept whole or not at all, because a part of one is another address, and the page says that it was cut. The links of a page
   are read under one allowance, the one a click has for its own link: ten thousand links may share one chain of actions that states megabytes.

## Consequences

Where a link's words are missing its name is still its address, as it was. The C interface and the Windows host are given the new field by the
core and do not publish it yet.
