# 10635 — What keeps a stream is asked in one place

Status: accepted. Session 3420. Review 3418's C01 and C06, and finding 3406-N02. Clauses: ISO 32000-2 §12.5.6.23, §7.3.10, §14.7.5.2,
§12.5.5. Extends ADRs 3849 and 10538. Code: `redact/named.rs`, `redact/traces.rs`, `redact/kept.rs`.

## Context

A structure element may name the stream that its marked content is in, by a marked-content reference's `/Stm`. The count of an object's
uses left that key out, so that a tagged form is not taken for a shared one (ADR 3849). The report used the same count to choose what to
ask about. But the writer follows every reference. So the look of a stamp that the region took, or the content of the page itself, stayed
in the file for the structure tree alone, and no line said so.

## Decision

1. **One function says whether a key only points at a stream** (`only_points`). It is `/Stm`, and no other: every other key that names a
   stream says what it is for, and a reader reads it for that. The count of uses and the search for what goes both ask it.
2. **A stream that nothing keeps but what the removal takes, and that the structure tree points at, is written as null.** What the removal
   takes is each annotation of the region, whole, and the `/Contents` of the page. The references that stood in those are counted off.
3. **The reference goes with its sequence.** One into the look of an annotation taken is removed from the element's `/K`, as an object
   reference to that annotation is. One that named the page's own content by its stream now names the page's content by leaving `/Stm` out,
   as Table 357 says.
4. **The report does not count uses at all.** It asks the writer for each stream the region cut, or that an annotation taken drew through:
   forms, pictures and their alternates, shadings and their functions, tiling cells, Type 3 fonts, their descriptions, a button's
   icons, and the page's thumbnail. So a key that nobody thought of cannot make it silent.
5. **A page whose own version holds what another page marked is one of the pages that use the object.** A page redacted elsewhere writes
   a stream they share anew, with the first page's marks in it.

## Not chosen

A list of the keys that keep a stream. The standard has some forty, and extensions add more. `redaction_says_what_stays.rs` has a table
with a row for each kind, and it tests the rule and does not state it.

Taking out every object that only an annotation taken reached. Those that nothing points at are written nowhere already.

## What it costs

Objects that keep each other in a circle are not found by counting. They stay and are named. `/OBJR` keeps its object: where that is a
picture or a form, the file still has it and the line says so.
