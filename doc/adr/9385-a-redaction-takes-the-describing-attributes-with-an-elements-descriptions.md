# 9385 — A redaction takes the describing attributes with an element's descriptions

Status: accepted. Answers review 2324's D13.

## Context

A structure element the removal reaches loses `/ActualText`, `/Alt`, `/E`, `/Phoneme` and `/T`
(ADR 3926), but its attribute objects (`/A`) were written as they stood. Two standard attributes
describe content in words: §14.8.5.7's Table 384 `/Summary`, "A summary of the table's purpose and
structure", and §14.8.5.6's Table 383 `/Desc`, a field's alternate name.

## Decision

1. Where an element is restated without its describing entries, `/Summary` and `/Desc` leave each
   attribute object of its `/A`, by the owners those clauses allow them under: `/Summary` under any
   owner but `Layout`, `List`, `PrintField` and `Artifact`; `/Desc` under any but `Layout`, `List`,
   `Table` and `Artifact`. The departure names them (`/A /Summary`).
2. An attribute object that held one is written back into `/A` directly, without it: an indirect
   one may be shared with an element the removal did not reach, which keeps its reference.
3. Attribute objects reached through `/C`'s class map are shared by the whole class and are left;
   the search elsewhere (ADR 3725) still reads them for the removed words.

## Consequences

`no_place_the_region_binds_keeps_what_it_held` carries both attributes on the document element and
fails on the previous walk.
