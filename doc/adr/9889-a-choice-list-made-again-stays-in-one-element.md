# 9889 — A choice list made again stays in one element

Status: accepted, 2026-12-23; the built part is `crates/xfa-form/src/datasets.rs` (`group_mark`).
Context: audit finding 3195-S1; XFA 3.3 pages 150 and 198–199.

## The question

A choice list that takes several values is written as an element holding one `value` element each. With
every choice cleared the element is empty, and an empty element reads as a data value. The next selection
was then written beside it, in a second element of the same name, and the merge bound the first.

## Decision

An emptied element is written with `xfa:dataNode="dataGroup"`, page 150's own means of saying which kind an
element is that its content does not show, and is recognised by it. The next selection is written into it.

An empty element the file's producer wrote without the mark is left as a data value: nothing in it says
that it held choices, and the writer does not guess.

## Consequences

Every group written with nothing in it is marked, one the merge made among them: a subform whose fields
all bound elsewhere is read back as the group it is.

A form saved with a cleared list carries one attribute more in the packet. No page changes.
