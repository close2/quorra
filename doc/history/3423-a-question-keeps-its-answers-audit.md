# 3423 — A question keeps its answers, read by somebody else

2026-12-27, `pdf-viewer-audit3423`, `round-3423` at `eec567ef0`. A read-only audit; no code changed.

- **Subject.** Round 3405 (`eec567ef0`), which mends review 3404, with ADRs 10445, 10459, 10554, 10555 and 10556.
- **Result.** [Review 3423](../reviews/3423-a-question-keeps-its-answers-audit.md), `3423-C01` to `C08`: 0 high, 4 medium, 4 low. The
  patch may be gated as it stands; C01 and C02 should be mended before it lands.
- **C01.** A form field that loses the keyboard to a dialogue counts as the person's act, so the limit of three in a row never comes.
- **C02.** At `ask`, a wrong password for a linked file takes back the yes of the document that stays open.
- **C03.** A field that prints another value can stand behind eight kinds of lesser loss, and four hosts do not show the whole list.
- **C04.** The draft's doubt about glyph outlines: a font stated directly is loaded at each `Tf`, and outlines are charged to nobody.
- **C05 to C08.** The side panel's clicks, a host written as a number, the end of the print card, two sentences of `quorra.h`.
- **The joins.** No wrong merge seen in the three files shared with round 3401.
- **Question.** None; Q2918 is unused.
- **Not covered.** What the review lists as not read, the print's waiting loops first.
- Five fix groups; no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
