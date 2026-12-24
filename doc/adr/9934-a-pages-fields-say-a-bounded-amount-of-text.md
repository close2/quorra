# 9934 — A page's fields say a bounded amount of text

Status: accepted. Answers finding 3225-S01, and closes what ADR 9762 left under *What stays*.

## Context

Every widget of a field shows the field's whole value, so each widget's node in a page's structure
answer states it, and states the place of each of its characters (ADR 1501). ISO 32000-2 bounds neither
a value's length nor a field's widgets. A page of 4096 widgets of one value of a megabyte asks for four
gigabytes of text and many times that in places, from a file of two megabytes. ADR 9762 bounded the same
product for a choice field's options and left this one.

## Decision

1. A page publishes 1 048 576 bytes of its fields' values at most, counted over every widget that shows
   them, in the order of the page's nodes. The value the count runs out in keeps its beginning, up to a
   whole character; the values after it are empty. Every widget is still a node, with its name, its state
   and its place.
2. A widget's layout is asked for when its node is made, and only where some of its value is published.
   Before, the layouts of every widget an element names were held together.
3. The page says that text was left out (`StructureCut::field_text`, `QUORRA_STRUCTURE_CUT_FIELD_TEXT`),
   as it says every bound it met (ADR 8974). A screen reader hears a sentence for it. The cut crosses to
   the confined worker's host as a word where it was a byte, because the eighth flag filled the byte and a
   flag this build does not know is still refused.

The number is some hundreds of pages of printed text. What a person types into a field is read from
`Query::Fields`, one value for a field, and is not counted.

## What stays

The platform's tree takes the values as they come, with no count of its own: it makes one run for each
line it is handed and copies nothing between widgets, so its size follows the answer's.

A field's name is copied to each widget too, and is not counted: a name cut short would call two fields
the same thing.
