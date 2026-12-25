# 10110 — The focus is not on what is hidden

Status: accepted. Session 3301. Review 3298's C08. Clauses: ISO 32000-2 §12.5.3 Table 167 bit 2, §12.5.1.
Amends ADR 0118. ADR 10083 leaves hidden widgets out of the fields a window is given, which is the same rule for the list.
Code: `crates/viewer-core/src/viewer/geometry.rs` (`focus_quad`).

## Context

Tab passes hidden annotations over. A script, an action or a layer can hide the widget the focus is on already, and the focus was still
answered: a ring round nothing, and a key that turned a box nobody could see. Table 167 says of the Hidden flag: "do not render the
annotation or allow it to interact with the user".

## Decision

**The question where the focus is has no answer while the focused annotation is not there for a person.** Every key a window sends to a field,
and the ring, begin with that question. The place itself is kept, so Tab goes on from it, and an annotation shown again has its focus back.
A field being typed in when it is hidden gives the keyboard to the page and is committed (ADR 10050).

## What shows it

`crates/viewer-host/tests/field_keys.rs`.
