# 8327 — An imported comment's replacement waits for the import to ask the reader's level

> **Amended by ADR 8357**: the held import is built, and option 1 with it.

Session 3015. Status: **accepted; nothing built**. Context: `doc/questions/A1347` (option 3 now,
option 1 later), ADR 4176, ADR 8125 (deletion's standing). Clauses: ISO 32000-2 Table 166 `/NM`,
§12.7.8.3.4, §7.5.6.

## The reading

A1347's option 1 is "reported in-place §7.5.6 replacement (passing through the restriction policy as
a modification) once deletion/replacement is built". Its first condition is met: `ViewState::
remove_annotation` deletes, and a save writes the deletion by §7.5.6 (ADRs 8165, 8245). Its second is
not. Deletion and moves ask the reader's level for `Operation::Annotate` and Table 167's bit 8
through `rearranging_standing`, before the edit is logged, where a host can answer `ask`. An import
asks no level at all: `interact::import` runs when a host supplies the file Table 253 named, and
neither its field values nor its annotations pass a `Standing`. A replacement made there could honour
`off`, `on` and `warn` but not `ask`, and CLAUDE.md asks that a refusal be able to become an "ask".

## The decision

The refusal by name stays (ADR 4176). Option 1 is built when the import route asks the level once,
before applying, in a place a host can answer: a held import, as a password prompt holds a file until it is answered (ADR 1345),
whose question names every annotation it would replace. Then each replacement is a deletion of the
page's annotation and an addition of the imported one in the same log, reported per annotation.
