# 9863 — One import has one allowance for its pairs, charged where they are built

Status: accepted. Session 3244. Review 3243 finding C03. Amends ADR 6119. Clause: ISO 32000-2 Table 252.

## Context

ADR 6119 prices the fields of an FDF times the widgets each is matched to before a pair is built. A template's `/Fields` is the
same kind of list, was matched by the same function on three routes, and had no price.

## Decision

`match_fields` asks a `Matching`, the allowance of one import, before it builds a pair. The catalog's `/Fields`, its embedded files'
and every template's are charged to one of them, 64 MiB together as before. A list past what is left is refused whole and said
once; no list after it is matched or priced, because pricing costs a step for each widget reached. Fields of a template in a
second file are matched when that file arrives, under an allowance of their own: a person supplied it, and at most sixteen are
asked for.

The map from a widget to its field's other widgets was built once for every template, and a renaming template searched the whole
table once a pair. Both are read once an import now.

## Consequences

`match_to_document` and `match_fields` no longer take the document: whether a field below inherits what the file states is asked
where the import is applied (ADR 9861).

A renaming template still reads the field table of its own page each time it is named. That is a product of the file's templates and
the page's widgets, with no price.
