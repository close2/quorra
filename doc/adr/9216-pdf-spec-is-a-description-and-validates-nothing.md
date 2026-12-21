# 9216 — `pdf-spec` is a description, and validates nothing

Session 3127. Status: **accepted, built** (`pdf-spec`'s manifest description and crate comment;
`doc/crate-map.md`'s row). Review 2485's O06. Context: ADR 0003; `pdf-archive`'s `version_survey.rs`.

## The question

`pdf-spec` was described as "PDF object model validation" in its manifest, its crate comment and
the crate map. Nothing checks a document against its tables. Restate the responsibility, or build
the validator the words promised?

## The decision

**Restate it as what is.** The crate is the Arlington PDF Model as static tables: object types,
their keys, value types, links and the version each entered PDF, with Arlington's predicates carried
verbatim. Its one shipped consumer, `pdf-archive`'s version survey, walks a file along the model's
typed links and asks when each key and name value entered PDF, so that a PDF 2.0 header can be
written as PDF/A-2's `%PDF-1.7` only where nothing in the file is PDF 2.0's; `pdf-model`'s
`integer_entry_census` example reads it too. That is a description consulted by a question, and the
three places now say so. A validator is not built here: it is a feature of its own, with its own
question of what a reader is told, and it would be started on that argument rather than to make a
description true.

## Consequences

- ADR 0003's title names the use the tables were built for; it is a record and keeps it, and the
  crate comment points here for what they are today.
