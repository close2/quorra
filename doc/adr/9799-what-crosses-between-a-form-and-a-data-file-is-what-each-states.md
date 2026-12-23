# 9799 — What crosses between a form and a data file is what each of them states

Status: accepted. Session 3231. Review 3223 findings T04, T05, T18, T28. Clauses: ISO 32000-2 §12.7.4.1, §12.7.4.2,
§12.7.6.2 (Table 240 bit 6), §12.7.8.3.2 (Tables 226 and 249), §7.3.10; XFDF 3.0 *value*, *String encoding conventions*;
XML 1.0 sections 2.2, 2.11, 3.3.3.

## Context

An import matched each field of an FDF or XFDF to the widgets of the same name. A field above others has no widget, so every
file that writes a hierarchy, which Table 249's `/Kids` is for, was answered with "the document has no field `address`", and a
`/V` or `/SetFf` stated there was lost. An empty partial name was dropped from the FDF's names and kept in the document's, so
`p..a` never met itself; this program's own FDF writer writes that node, and its XFDF reader keeps it. And an array imported
from the FDF kept its indirect elements, whose numbers mean other objects in the document it was put into.

The XFDF writer escaped markup alone. A bare CARRIAGE RETURN comes back from any XML reader as a LINE FEED, a tab or LINE FEED
in a field's name comes back as a SPACE, and one control character makes the whole file unreadable.

## Decision

Into the form:

- A name with fields below it is a field of the document. It is not reported as unmatched.
- `/V` and `/Ff` (with `/SetFf`, `/ClrFf`) stated of it go to each widget below that inherits that entry: neither the widget
  nor a field between states its own. A dictionary nearer the widget comes later in the file and replaces entry by entry.
- Any other entry stated of it belongs to a widget or is not inherited. It is named in the import's refusals.
- The widgets such a field reaches are priced under the bound every import has.
- An empty partial name is a level of the name, on both sides. A node with no `/T` is still none.
- What is imported is a value. Every reference is resolved in the FDF before it leaves it, to a bounded depth.

Out of it, as XFDF:

- A CARRIAGE RETURN is written `&#xD;`; in an attribute the tab and the LINE FEED are references too.
- A multi-line field's line ends are written as LINE FEEDs. The finding asked for `&#xD;` there as well; XFDF 3.0's
  *value* element has each written as one LINE FEED, so the finding is not followed there.
- A character XML 1.0 cannot carry is left out, and the field is named in what the submission owes.
- XFDF's octal escape (`\007`) is not used. It is recommended for strings whose encoding is unknown; a name and a
  value are text strings, and a reader could not tell the escape from four typed characters.

## Consequences

The model writes the inherited value into each widget's own field when it is saved, not into the parent, because its edits are
keyed by widget. The document shown and reopened is the same; the file states the value more than once.

The converter's own XFDF writer (`pdf-archive-convert/src/xfdf.rs`) does write the octal escape. The two differ on purpose
here and nobody has asked for them to agree.
