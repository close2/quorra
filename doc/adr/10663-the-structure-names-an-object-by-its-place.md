# 10663 — The structure names an object by its place

Status: accepted. Round 3427. Finding 3364-N02. Clauses: ISO 32000-2 §7.3.10, §14.7.2, §14.7.5.

Code: `crates/pdf-model/src/structure.rs` (`leads_to`, `place_named`, `ListedAnnotations`), `crates/pdf-model/src/structure/owners.rs`,
`crates/viewer-core/src/accessibility.rs`.

## Context

An indirect object may be nothing but a reference to another object. Every other reader follows such a chain to the object at its end
(`Document::place_of`, `Document::value_of`), one bounded chain. The structure reader compared the numbers as they are written. So a
structure element whose `/Obj`, `/Pg`, `/K` or `/Stm` went through such an object was not joined to its annotation, its page or its form, and
a screen reader heard nothing of it.

## Decision

**Two references are the same object where their chains end at the same place.** The structure tree, its parent tree, a marked sequence's
owner, the tab order and an annotation's appearance stream all go through `place_of`.

**An annotation is named as the page lists it.** A window knows an annotation by the reference in the page's `/Annots`, because its focus
and its clicks are stated in it. `ListedAnnotations` takes any reference that ends at that annotation back to the one the page lists. What a
page does not list keeps the place itself.

## Left

A role map's memo is still kept by the number as written: a second spelling costs a second entry and answers the same. Attribute objects
are handed on as they are referenced, and their one consumer resolves them.
