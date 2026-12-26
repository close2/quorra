# 3344 — Kept bindings, hatches without their clips, and maps written again, read as changes

2026-12-26, `pdf-viewer-audit3344`, `round-3344` at `1405eef1d`. A read-only audit; no code changed.

- **Subject.** Rounds 3336 and 3341, ADRs 10254 to 10257 and 10278 to 10281, and where they meet the other commits of train X.
- **Result.** [Review 3344](../reviews/3344-kept-bindings-hatches-and-maps-read-as-changes-audit.md), `3344-C01` to `C05`: 0 high, 3 medium, 2 low.
- **C01.** At PDF/A-4 an encoding the converter gives a font names the codes its rewritten map leaves out on purpose.
- **C02.** Round 3339's map beside an encoding writes U+FFFD over characters this reader counted on to. It is not in the train yet.
- **C03.** A redrawn font can lose counted characters with nothing said.
- **C04 and C05.** A count is dropped that a map could hold; carrying counts has no bound on its work.
- **The seam.** The review has a table of what the map beside an encoding holds for each code. The entries of `counts_for` alone do not
  mend it, since a glyph name answers before a count.
- **Held.** The kept binding's key and its life, the hatch cut to its box, the rows that fit, and the claim that a split range states nothing new.
- **Question.** None. Q2839 covers the one choice that is the owner's; Q2843 is unused.
- **Not covered.** What the review lists as not read.
- Two fix groups; they share no source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
