# 3445 — What a person reads, copies, hears and finds listed, read by somebody else

2026-12-27, `pdf-viewer-audit3445`, `round-3445` at `0884ad39a`. A read-only audit; no code changed.

- **Subject.** Round 3412 (`0884ad39a`), with ADRs 10602 to 10608, without its item 0.
- **Result.** [Review 3445](../reviews/3445-what-a-person-reads-whole-audit.md), `3445-C01` to `C08`: 1 high, 2 medium, 5 low.
- **C01.** The data of a certified XFA form are made again from every changed object with a `/T`, also one the form does not lead to, so a stray
  object lets a foreign value pass as filling in. It has to be mended before the round is gated.
- **C02.** A Greek or Russian value over a `/DR` font with a Latin encoding is refused though the pack is there.
- **C03.** A link tells the first place it leads to and no other, and nothing where it submits a form.
- **C04 to C08.** A launched file that is no PDF declined over unsaved edits, a file name that speaks for the program, a retyped note shown with its
  old words, a line break lost under a title, and three parts without a test that needs them.
- **Question.** None; Q2937 is unused.
- **Not covered.** What the review lists as not read.
- Six fix groups; no two share a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
