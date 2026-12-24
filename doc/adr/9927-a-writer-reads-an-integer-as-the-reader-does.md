# 9927 — A writer reads an integer as the reader does

Status: accepted. Session 3259. Review 3260 findings C01 and C02, review 3202 finding L05. Clauses:
ISO 32000-2 §7.3.3, §7.7.3.3, §8.7.3, §14.7.

## Context

`pdf-transform` copies pages and acts on their numbers: `/StructParents`, a structure element's marked-content
identifiers, `/PatternType`, a form's `/Q`. It asked for each with `Object::as_integer`, while the reader takes a real
of integral value too (ADR 9716). A file that writes `/StructParents 3.0` was drawn and read aloud correctly, and then
merged with its old number left in place, where that number is another document's element.

## Decision

**A transform reads every integer entry it acts on with `Document::integer_key`,** the reading the page itself gets.
What is written back is an integer.

The trailer's `/Size` in `optimize.rs` stays on the plain reading. The number is computed anew there, and the old one
is only compared with it.

**So does the rest of `pdf-model`, wherever a document is at hand to log the repair:** outlines, actions,
destinations, viewer preferences, collections, requirements, measurement, media, forms data and attachments. Four
readings stay plain. A stream's `/Length` and the other numbers read before a document exists have no document to log
at. An inline image and a content operand have readers of their own that log at their own site. The PDF/UA checks
judge what was written, so a real there is the finding. `/BE`'s and `/MH`'s media fits (Table 291) are still read as
written.

## Consequences

Five tests in `integers_written_as_reals.rs` hold a redaction, a merge and a deleted page to what the same file does
with its numbers written as integers.
`pdf-model/tests/integers_written_as_reals.rs` reads one document's outline, viewer preferences, collection,
requirements and extensions twice and holds the two readings equal.
