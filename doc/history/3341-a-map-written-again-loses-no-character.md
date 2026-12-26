# 3341 — A map written again loses no character, and what is lost is said

2026-12-26, a reading-and-fixing round beside the build lanes, branch `round-3341` at `ec401098a`. Answers review 3340's C01, C05, C06 and
C07. ADRs [10278](../adr/10278-a-map-written-again-keeps-the-count-a-range-goes-on-with.md),
[10279](../adr/10279-a-character-a-part-4-map-leaves-out-is-a-loss-that-is-said.md),
[10280](../adr/10280-a-map-that-did-not-decode-is-not-called-a-base.md),
[10281](../adr/10281-a-glyph-a-repair-lost-is-said-with-the-repairs-reason.md).

- **C01.** `<0000> <FFFF> <0000>` written again at PDF/A-4 keeps the producer's last code, so text past code 0x00FF is found as before. The
  review's proposal was tried for a statement the producer did not make; there is none. Four other places write a map from a reading and
  lost the count too: a damaged map, a map joined with its base, a map gathered from every source, a font drawn again.
- **What is still lost is said.** A count that would begin at U+FEFF has no place to begin. It is the loss `unknown-character` at part 4,
  asked of the profile and named in the report, on the statement page and in the file's history.
- **C06.** A font's own map that did not decode is no longer called its base.
- **C05 held in half.** The lost glyph was said, with the evaluator's reason in place of the repair's.
- **C07.** The example range passes its bound.
- **Left.** C02 (Q2839, the owner's), C03 and C04. No question asked.

**Gates.** No gate ran (0 of 0): the train's clerk runs them. Tests by name, through the shared slot: the five tests of
`maps_written_again`, one of `redrawn`, the test of C06 and two of C05, each red on the base and green here, and the tests beside them.
