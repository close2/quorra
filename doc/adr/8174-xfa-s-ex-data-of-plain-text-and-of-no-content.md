# 8174 — XFA's `exData` of plain text, and one of no content

Session 2996. Status: **accepted**. Context: ADR 7798 (rich text laid out), which read a field's
`exData` of `text/html` as its rich default and declined every other one with "content type is not
text/html". It reads XFA 3.3 pages 182 and 708–709, and moves no ISO 32000-2 ledger row.

## What the pages state

Page 708's `contentType`: "The following values are allowed for documents containing text:
text/plain — Unadorned text", and "Support for other text types, such as text/html is
implementation-defined". Its *Content*: "When no data content is provided, the data content may be
interpreted as representing a null value".

## The construction

- **An `exData` of `text/plain` is plain text**: the field is not rich, its content is its default
  (page 182), and the data that fills it is plain, as a `text` value's is. A draw already read one so.
- **An `exData` with no content is a null value**, whatever its type: the field shows nothing and
  nothing is declined. `xfa_issue13584`'s two `District_Name` fields are of this kind — an empty
  `exData` of `text/html` — and the old sentence misnamed them.
- `RichDefault` holds what a rich field's `exData` gives: `Null`, `Markup` or `Unread`.

## What is declined, by name

An `exData` of any other type with content (`text/xml`, an absent type), or of `text/html` whose
content is not markup: page 708 leaves those implementation-defined, and this layout draws nothing in
their place.
