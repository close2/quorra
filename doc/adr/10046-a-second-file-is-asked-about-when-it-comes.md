# 10046 — The pages an import takes from another file are asked about when that file comes

Status: accepted. Session 3287. Clauses: ISO 32000-2 §12.7.8.3.3 (Table 253, `/F`), §12.8.2.2, §7.6.4.2. Extends ADRs 1239 and 10040.

## Context

An import may name a page of a second file, which a host is asked for. The reader's level was asked when the FDF file came. The
second file comes later, after a dialogue or a password, and its pages were added at whatever level had been set before.

## Decision

- **The level of the moment the pages would be applied is the one asked.** A page added is assembling, by ADR 10040's reading of
  a certification. An appearance for a field's widget, or a value for this document's own field, is filling in the form.
- The second file is held as it was read while the question stands, and is not asked for again.
- **A `no` or a refusal declines each reference by name**, with the reason that the file was given and not applied. The next
  file is then asked for. The rest of the import stays: it was let through on its own question.

## Consequences

At `ask`, a person who allowed the FDF file is asked a second time when its other file comes. At that moment the program knows
that the file exists and was read, which the first question could not say.
