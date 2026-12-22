# 9762 — A page's lists are published up to a number of options

Status: accepted. Answers review 3215's A12.

## Context

ISO 32000-2 §12.7.5.4 gives a choice field its options, and every widget of the field shows all of them.
Each widget's node copied the field's control, options included, whether or not anything asked for the
node, and the platform's tree made a node of each option of each widget. ISO 32000-2 bounds neither
factor. A page of 4096 widgets of one list of 32 768 options asks for 134 million nodes, from a file of
about a megabyte, and the nodes are made in the host, which is not confined. Each widget no element
names was also found by a search of every field's widgets.

## Decision

1. A page's fields are read once and found by widget. A control is copied for a node that is published
   and for no other.
2. A page publishes 65 536 options at most, counted over every widget that shows them, in the order of
   the page's nodes. A list the count runs out in keeps its first options; the lists after it have none.
   Every widget is still a node, with its name, its state and its place.
3. The page says that options were left out (`StructureCut::options`), as it says every bound it met
   (ADR 8974).
4. The platform's tree holds itself to the same count, because what it is handed came from a process it
   does not trust.

The number is two whole lists of the length `pdf-model` reads. A page of ordinary forms holds a few
thousand.

## What stays

The text of one field is still copied to each widget that shows it. A field's text is bounded and a
page's widgets are, and their product is not.
