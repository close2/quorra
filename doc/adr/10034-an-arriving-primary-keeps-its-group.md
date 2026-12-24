# 10034 — An annotation that arrives in the place of a group's primary becomes its primary

Status: accepted. Session 3286. Review 3285 finding C01. Clauses: ISO 32000-2 §12.5.6.2, §12.7.8.3, Table 166 `/NM`, Table 172. Extends ADRs 8357 and 9912.

## Context

ADR 9912 has an import that replaces an annotation by its `/NM` leave the group that annotation is in. That held where the
annotation replaced was a subordinate, which nothing names. A primary is named by each of its subordinates, in the entry a
reply uses, and the replacement followed every `/IRT`: the members of the group were deleted as replies.

§12.5.6.2 tells the two apart:

> The group consists of a primary annotation, which shall not have an IRT entry, and one or more subordinate annotations, which shall have an IRT entry that refers to the primary annotation and an RT entry whose value is Group .

## Decision

- **A subordinate of the annotation replaced stays**: an `/IRT` whose `/RT` is `Group` is not followed from it. A reply to it
  goes as ADR 8357 has it, and so does the whole of any group a deleted reply is the primary of.
- **Its `/IRT` names the annotation that arrived.** The clause has the entry refer to the primary, and the object it named is
  freed by the same update. The save writes the subordinate again with that entry and a new `/M`, and the display and a later
  deletion or move read it so before any save.
- **What the arriving annotation states of itself is kept as its file states it.** Where it states an `/IRT` of its own, a
  subordinate then names another subordinate, which ADR 9912 reads as one group.

- **Table 167's `Locked` is asked of a subordinate that stays.** The bit forbids a change of the annotation's "properties" as
  well as its deletion, and `/IRT` is one of them. It is asked with the annotations the replacement takes away.

## Consequences

`Replacement::gone` no longer counts a subordinate, so the host reports the thread alone. An arriving annotation that states no
`/IRT` in the place of a subordinate leaves that subordinate's group, because its own file says that it is in none. A save that points a
subordinate at its new primary is a modification of an annotation where a usage rights signature is asked (Table 258).
