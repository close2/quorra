# 9716 — A real of integral value is the integer it spells

Status: accepted. Session 3214. Review 3202 finding L05. Clauses: ISO 32000-2 §7.3.3, §7.7.3.3 Table 31. Builds what the owner chose in
`doc/questions/A31` and `A39`; supersedes ADR 3541's choice that a `/Rotate` written as a real is absent; pays part of the
debt ADR 2564 lists.

## Context

§7.3.3: "A real number shall not be present when an integer is expected." The sentence binds a writer. The owner chose one
accessor wherever a table types an integer, `/Rotate` included, with a warning where one is easy. It was not built, and
`/Rotate 90.0` drew the page unturned.

## Decision

- **`Object::as_integral`** reads an integer as itself and a real of integral value as that integer. A fraction is no integer.
- **`Document::integer_key`, `integer` and `read_as_integer`** are the reader's route to it. They log
  `syntax/integer-written-as-a-real` at the object, and live in `pdf-syntax` so that every crate reading a document has them.
- **Asked through it now: what decides what a page shows.** `/Rotate` and `/Count` of the page tree; the graphics state's
  caps, joins and overprint mode; colour spaces, functions, patterns, shadings, halftones; an image's entries and its
  filters' parameters; a font's codes, widths, `/WMode`, `/Differences` and descriptor flags; an annotation's flags and a
  field's; page labels; `/StructParent`, `/StructParents` and `/MCID` on both sides, so that a page and its structure cannot
  read one identifier two ways. `pdf-transform` reads `/Rotate` the same.
- **`/Width` and `/Height` keep the nearest integer** (ADR 0912): there a fraction is read too.
- **A filter's parameters are among them**, which narrows ADR 3273: `/Predictor 12.0` is read as 12, and `/Predictor 12.5`
  is refused by name as before.
- **A font's `/Flags` is one**, where a bit set had been refused as a name rather than a magnitude: `4.0` spells one integer.
- **A validator keeps `as_integer`**: it judges what the file wrote.

## What is still owed

Entries that decide no mark: an outline's `/Count` and `/F`, `/NumCopies` and the print ranges, a destination's page number,
the entries of media, actions, collections, measurement, forms data and submission, a table cell's spans, `/ExtensionLevel`.
And the entries the file is opened by, `/Length`, `/Size`, `/W`, `/N`, `/First`, the encryption dictionary's and a font
program's `/Length1` to `/Length3`: these are read before a document exists to log at. A Type 2 function's `/N` is a number
and is not one of them.

## Consequences

- A page whose `/Rotate` is written `90.0` turns. A page written with reals throughout is the same page, and the test compares the two.
