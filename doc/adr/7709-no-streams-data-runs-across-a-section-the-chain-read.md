# 7709 — No stream's data runs across a section the chain read

Session 2938. Status: **accepted**.
Context: ADR 7661 (the guard, `update::reads_back`); ADR 4015 (a header inside a stream's data is
no object); ISO 32000-2 §7.3.8.1, §7.5.4, §7.5.6; `crates/pdf-syntax/src/xref.rs` (`scan`).

## Context

ADR 7661's fuzz run found an insertion whose written file re-opened with no catalog. The
source's newest section gives the catalog, object 1, an entry that states neither `n` nor `f`
(§7.5.4), so `XrefTable::declared_and_unread(1)` holds and the object is read by its own header,
from the header scan. That part survives the update: the update's section does not describe
object 1, and `declared_and_unread` still answers `true` in the written file. ADR 7661 suspected
it, and it was not the cause.

The cause is the scan. The source's object 11 is a stream whose `/Length` no `endstream` confirms,
and no `endstream` follows it at all, so the scan steps over nothing (ADR 4015's damaged stream)
and finds the catalog's header after it. The update appends objects that end in `endstream`. In
the written file the first `endstream` after object 11 is in the update, so the searched extent
of object 11's data ran across the source's own cross-reference section and over every header
after the stream, the catalog's among them.

## Decision

§7.5.6 appends an update "to the end of the file, leaving its original contents intact", each
revision ending in its own section, trailer and `%%EOF`, so an object of one revision ends
before that revision's section. **The header scan is handed where the chain read its sections
(`XrefTable::section_offsets`), and a stream extent containing one steps over nothing**, as one
with no `endstream` after it already does. A rebuilt table read no section, so the whole-file
rebuild passes none and is unchanged.

`update::reads_back` stays: another reader may repair less, and an update that would hand on a
file no reader can enter is still refused by name (ADR 7661).

## Consequences

The fuzzed insertion now writes a file that re-opens through its catalog with two pages
(`fuzzed_assembly.rs`), and `cross_references.rs` holds the chain alone: the same file with and
without an appended stream, the catalog read by its header in both. Neither test passes
without the change. A stream whose stated extent a section of the chain falls inside is a file
whose `/Prev` points into a stream's data. Its section is read anyway, and its stream now hides
nothing.
