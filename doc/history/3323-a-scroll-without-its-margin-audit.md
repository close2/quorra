# Session 3323 — a scroll without its margin, reviewed before its gates

- **Subject.** Round 3321's changes (`127bee142`) and the 3313 draft under them, against `538d96cfb`.
- **Result.** Review `doc/reviews/3323-a-scroll-without-its-margin-audit.md` with its `findings.json`: 0 high, 5 medium, 2 low.
- **Verdict.** Not to be gated as it stands. Quorra's keys and clicks beside a read (C01 to C04) come
  first, together with round 3315's `Edit::Turn`, which changes the same lines.
- **Order.** The edits keep their order. What fails is quorra working out a key or a click from a state
  that the waiting commands are about to change.
- **Not filed again.** Every page on the screen is read in place at a later key: 3303-P01, open.
- **Question.** None.
- **Not covered.** Several hosts and tests were read only where they call the changed code. The review
  lists them.

**Gates.** This round read code and wrote three records; it changed no source, and its brief forbids
builds. No gate ran (0 of 0).
