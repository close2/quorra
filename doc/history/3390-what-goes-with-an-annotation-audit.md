# 3390 — What goes with an annotation, read by somebody who did not write it

2026-12-27, `pdf-viewer-audit3390`, `round-3390` at `6bedc44e0`. A read-only audit; no code changed.

- **Subject.** The rest of round 3383 (`6bedc44e0`), ADRs 10468 to 10472, and the `title.patch` that follows it.
- **Result.** [Review 3390](../reviews/3390-what-goes-with-an-annotation-audit.md), `3390-C01` to `C07`: 0 high, 2 medium, 5 low.
- **C01.** An object that a signed `/P` or `/Pg` names, and an update defines, passes at every level as one nothing leads to.
- **C02.** A locked field's inherited value, where it is an object of its own, changes at level 2 and the lock says nothing.
- **C03.** A part or a value written again so damaged that it reads as null passes as one that says nothing.
- **C04, C05.** A button's value that no button has a state for is not said; a new sentence promises more than is said.
- **C06, C07.** ADR 10471 overturns a decision of ADR 9957 without naming it; one guard has no test.
- **Held.** What names a part from anywhere else keeps it refused; the walks are linear; the standard's words are verbatim.
- **Gating.** Not as it stands: C01 and C02 go first, and both are small.
- **Question.** None; Q2886 was not used. A store that comes to hold less is Q2855's.
- **Not covered.** What the review lists as not read.
- Four fix groups; no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
