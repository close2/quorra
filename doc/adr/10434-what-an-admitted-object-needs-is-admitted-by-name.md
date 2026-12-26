# 10434 — What an admitted object needs is admitted by name

Status: accepted. Session 3378. Findings 3375-C03, C05, C06 and C07. Clauses: ISO 32000-2 §7.3.10, §7.11.3 Table 43,
§12.5.6.19 Table 192, §12.6, §12.7.5.5 Tables 235 to 237, §12.8.2.2.2 Table 257. Extends ADR 10378; amends ADRs 10379 and 10383.

## Context

ADR 10378 admits a signature field or an annotation and takes back what stands anywhere nobody looked. What such an object names was
therefore refused, and some of it can be written in no other way: Table 235 has `/Lock` and `/SV` each be "an indirect reference", an
attached file's data and a sound are streams, and a button's icon is a form `XObject`. A second signer whose program did as the
standard asks was told that the author's signature was invalidated.

## Decision

1. **An object that an admitted one names is admitted with it as a part** (`revision/part.rs`): a lock, a seed value, a field's value,
   a text, a file, a file's data, a sound, an action, a set of triggers, plain values. It takes the kind of the object naming it, so
   it is permitted from the level that permits that one, and one written there is judged no differently (§7.3.10).
2. **A part is what its table says and no more.** It says it is nothing else (`/Type`), it states the entries its table gives it, and
   what it names is asked in turn, entry by entry. Two tables let a dictionary hold more, a seed value's private entries and an
   action's by its type, and what those name is asked as plain values.
3. **Only an object the updates added, that the signed revision named nowhere, is a part**, and it stands as that part alone. A lock
   the seal also draws, or a file a page also shows, is taken back.
4. **A button's icon stands at `/MK` and in its appearance**, and is one use (Table 192's `/I`, `/RI`, `/IX`).
5. **An action that arrives with an annotation acts, and each level says what it says of it.** Level 1 permits nothing. Level 2 has no
   annotation in its list, and a signature field with `/A` or `/AA` stays refused. Level 3 permits the annotation, and Table 172 and
   Table 191 give it its action. What the action does is not something the update wrote, so no level ranks it; the report says that
   an annotation came with an action, which may run without a person using it (Table 197's `/PO`).
6. **A lock follows every trigger of its field.** In `/AA` the letter `D` is the mouse button and not a destination, so each entry
   there is an action.

## Not chosen

*Admitting whatever an admitted object reaches.* A reach has no end that a table states, and it is what ADR 10378 closed.

*Refusing an annotation that acts.* The table permits creation without a condition, and a link is the commonest one.

## Consequences

Left refused, each a choice: a file's thumbnail, the payload of a 3D, movie, screen or rich media annotation, and a destination,
an array of actions' targets or an `/MK` that is an object of its own. No clause makes any of them a reference but the first, and a
producer met with one is a reason to add its table. A signature's own `/Reference` or `/Prop_Build` as an object stays refused by
clause: "all objects in a signature dictionary are direct objects if the dictionary contains a byte range signature" (§12.8.2.4).

Tests: `revision::tests::what_an_added_object_needs`, `what_a_lock_covers::a_locked_field_whose_script_changed_is_changed`.
