# 10386 — A date the update's cross-reference stream names is a date

Status: accepted. Session 3363. Clauses: ISO 32000-2 §7.5.8.2, §14.3.3. `doc/questions/A2770`. Amends ADR 10342.

## Context

ADR 10342 admits an information dictionary that only gained a new date, where nothing else in the document names it. In a file saved
with cross-reference streams the trailer's entries stand in the stream's own dictionary, so `/Info` was named by an object of the
update. The comparison took that for a second use, and every such save of a certified form was refused for its date.

## Decision

The `/Info` of a cross-reference stream that carries the update is the trailer's entry and no second use. The other entries, and any
other stream, are read as before.

## Consequences

Certified files saved this way move from refused to permitted at levels 2 and 3 where the date was the only thing in the way. The
census counts them.

Test: `revision::tests::what_a_save_says_besides::a_date_the_cross_reference_stream_names_is_a_date`.
