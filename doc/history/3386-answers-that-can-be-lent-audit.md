# 3386 — Answers that can be lent, read by somebody else

2026-12-26, `pdf-viewer-audit3386`, `round-3386` at `7f6355f73`. A read-only audit; no code changed.

- **Subject.** Round 3381 (`7f6355f73`), with ADRs 10458 to 10460.
- **Result.** [Review 3386](../reviews/3386-answers-that-can-be-lent-audit.md), `3386-C01` to `C09`: 0 high, 4 medium, 5 low. For a document in
  this process the commit asks and acts as before, so it may be gated.
- **C01.** Behind a pipe a print is refused before its pages are counted, and the refusal ends the grant the count needs: no try succeeds.
- **C02.** Space and the arrows are dropped during a read, where they wait today, and a host is not told that this was the reason.
- **C03.** A key that waits because its control is unknown is written down as one that operated nothing, and then acts on what is there.
- **C04.** With `ask` required and `query` its default, a host behind a pipe that forgot to say what it knows would not compile.
- **C05 to C09.** A level that needs no count waits for one, a comment on timers, a reason about the C interface, seven stale comments, a
  test that is missing.
- **For the plan.** Frames that crossed are shared already, so `Answer::Frame` may stay lent. A host counts its render tokens once a window. Several
  questions belong in one message, or both sides can block on writing.
- **Question.** None. Q2882 is unused.
- **Not covered.** What the review lists as not read.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate to judge. No gate ran (0 of 0).
