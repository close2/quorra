# 9952 — A widget beside the form belongs to the field it names

Status: accepted. Sessions 3268 and 3271. Found by session 3268 in working through audit 3266; audit 3270 finding C03.
Clauses: ISO 32000-2 §12.8.2.4, §12.5.6.19, §12.7.4.

## Context

A `/FieldMDP` transform locks fields by name. The comparison finds which field a changed object belongs to by walking
down from the form's `/Fields`. A page shows every widget its `/Annots` names, whether or not a `/Kids` array leads to
it, and the widget names its field in `/Parent`. One the walk did not come to belonged to no field, so a change of it
broke no lock.

## Decision

**A changed field or widget the walk down did not come to is followed up its `/Parent` entries, and is the field whose
name that gives.** The climb has the bound every climb of a field's ancestry has. Past it the object has no name here,
and a lock that asks is told the change is undecided.

**Where a changed object is in no field by either way, the widgets the signed revision's pages show are read as well.**
A page may show a widget whose field the form does not list and which did not itself change, and an update may change
only the stream it shows. That stream then belongs to the field the widget names. A widget written directly inside a
page's `/Annots` has no object number to be found by, and a lock that asks is told the change is undecided.

## Not chosen

Reading every page's `/Annots` on every comparison: the cost would be the document's. They were already met by the walk
that says what reaches a changed object, so only the widgets it met are entered, and only where a change is in no field.

## Consequences

A change to such a widget, or to what it shows, is held against the lock on its field.
