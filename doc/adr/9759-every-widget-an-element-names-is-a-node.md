# 9759 — Every widget an element names is a node

Status: accepted. Answers review 3215's A05, A14 and A16.

## Context

ISO 32000-2 Table 368 has `Form` "used for each PDF widget annotation that belongs to the real content of
the document". Files put a whole set of radio buttons under one `Form`, or several fields in one
paragraph. A node is one control with one value and one place to press, so the element published the
first of its widgets. The others were not offered beside the structure either, because an element named
them (ADR 1381): they could be neither read nor pressed. The control, the flags, the value and the
annotation were each looked for apart, so with a link before the widget they were not of one object.

## Decision

1. An element keeps the first widget it names, and the control, the flags, the value and the annotation
   of its node are that widget's.
2. Every further widget is a `Form` element below it, in its language, named by its own field, standing
   among the element's content and children where the `/K` has it. The structure states that place, and
   the list of widgets no element names has none to give.
3. A widget an earlier element already is is not made a second time. One past the bound on a page's nodes
   goes to the list of widgets no element names, which is not cut by it.
   A cell's `/Headers` and a list's predecessor are pointed at their elements' places after every
   insertion. They are resolved once every element has its place, so a header that stands after the
   cell naming it is kept too: Table 384 asks no order, and such a header used to be dropped.
4. What no published element names is offered beside the structure, asked after the withheld elements are
   gone (ADR 9757) rather than before.
5. A field no element names is in the document's language (§14.9.2.3) unless its annotation states one.
   So are the elements of a page that drew no text. An annotation's empty `/Lang` is a statement that
   the language is unknown (§14.9.2.2, ADR 2976): it stands before both, and is carried as none.

## Consequences

An element with two or more widgets has children the document does not state. They are this reader's
answer to a file that breaks Table 368, and no consumer can tell them from the producer's.
