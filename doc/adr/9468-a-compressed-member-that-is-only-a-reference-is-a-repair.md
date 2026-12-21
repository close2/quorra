# 9468 — A compressed member that is only a reference is a repair

Status: accepted. Session 3158. Answers review 2326's F14. Clauses: ISO 32000-2 §7.5.7, §7.3.10.

## Context

§7.5.7: "An object in an object stream shall not consist solely of an object reference." §7.3.10's
2020 NOTE allows the chain only outside one: "Any object outside of an object stream (see 7.5.7,
"Object streams") can consist solely of an object reference." Such a member was stored and followed
by `resolve` without a word, and `resolve`'s comment called a reference to a reference "unusual but
legal" without the condition.

## Decision

The member is kept and followed — the reading every other chain gets — and the stream that holds it
records the new class `OBJECT_STREAM_MEMBER_A_REFERENCE` (§7.5.7) at the member's number, once, when
the stream is expanded. `resolve`'s comment states the condition.

Test: `reader_review_2326.rs::a_compressed_member_that_is_only_a_reference_is_a_repair`.
