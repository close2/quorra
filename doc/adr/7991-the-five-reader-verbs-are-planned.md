# 7991 — The five reader verbs on annotations are planned, in order, in `doc/todo/33`

Session 2973. Status: **accepted; planned, not built** (`doc/todo/33-annotation-editing.md` section 4).
Answers `doc/reviews/2379-annotation-authoring-audit` N05, whose own fix is the plan.

A reader could mark up, draw free text, attach a file and retype a note, and could not place a note,
reply, set a review state, delete or move — the five things a commenting tool does with a thread
another tool wrote. Section 4 plans each as one §7.5.6 incremental update of the kind the existing
verbs write, in the order: text note, reply, state, delete, move.

Two readings the plan rests on. §12.5.6.3 says a state reply's "T entry ... shall specify the
user", and the state is set "for the specified user"; ADR 4175 leaves the author empty by default,
so the state verb is refused out loud where no author is set rather than written without the entry
the clause requires. Deletion and moving are what Table 167's `Locked` restricts, so both are gated
through `crate::restriction::asserted`, where a host's level applies, never as a refusal at the
call. The writer already frees objects (`pdf_syntax::write`'s free list), so a deletion leaves the
producer's objects in the earlier revision byte for byte.

Nothing was built this round: the plan was the finding's fix and the round's budget went to N04.
