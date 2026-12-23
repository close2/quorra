# 9804 — Each markup annotation the standard lists has its window, and one bad number shifts none

Status: accepted. Session 3231. Review 3223 findings T02, T24. Clauses: ISO 32000-2 §12.5.6.2, §12.5.6.5 (Table 176),
§12.5.6.15. Extends ADR 2814's list and ADR 3416's rule.

## Context

ADR 2814 gave a window to each markup annotation whose own clause says it displays one when opened. §12.5.6.2 has a list of its
own, of fourteen subtypes that "have an associated popup window", and its sentence on `/Contents` is a `shall`. A polygon, a
polyline, a caret and a file attachment are in that list only, and their text could not be read where they state no `/Popup`.

A link's `/QuadPoints` with an element that is no number was read without it, so eight remaining numbers enclosed a region the
file never stated. The reader of the words under a highlight did the same, and not the reader that draws it.

## Decision

- The four subtypes have the window the other ten have.
- A click on a file attachment opens its window and offers its file. That is what it already did where a `/Popup` is stated.
  Where the annotation states no text there is no window: the click is for the file. That is a choice.
- **A group has one window.** Where a group's primary states no `/Popup` and is of a listed subtype, its own window is the group's,
  and a click on any member opens it. A `/Popup` that a subordinate states is one of the entries §12.5.6.2 says "shall be ignored";
  shown beside it, that window held the same words twice. A caret grouped with a strike-out, which is how a replacement of text is
  written, is the common case.
- Adobe's `popupOpen` is still not a property of a file attachment for a script; this is about the person's click.
- A `/QuadPoints` of a link that holds a non-number is an entry not recognised, and the region is `/Rect` (Table 176).
- The words under a markup are found with the quadrilaterals it is drawn with, by the same function.
- An icon fit's `/A` with a non-number is Table 250's default.
