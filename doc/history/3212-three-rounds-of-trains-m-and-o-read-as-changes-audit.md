# 3212 — Three rounds of trains M and O read as changes

2026-12-22, `pdf-viewer-audit3212`, branch `round-3212` on `land-O` (`4270a794a`). Read-only: no code, no ADR, no
question. Record: review 3212 and its `findings.json`.

- **Subject**: `433f67e52` (round 3188, train M), `99126524b` (round 3192, train O), `4270a794a` (round 3179, train O),
  each on its own and then in the functions it touches as they stand merged.
- **Findings**: seven, none high. Medium: a landscape page printed from GTK is fitted inside the paper's margins unturned
  (R01); a file path typed before a tab changes is never committed in the native windows (R02); four bounds of the
  reader lost the sentence that told a person of them (R05). Low: R03, R04, R06, R07.
- **Trains**: nothing in 3188 is a reason to hold train M. R05 is a step back in train O, small to mend.
- **Method**: a claim was filed only after a try at refuting it. Two from round 3192 fell: a new silent walk is a third
  case of `3172-V20`, which is open, and a slow loop over sections is bounded. GTK's own source for the installed branch
  settled R01.
- **Not read**: some of the test files of 3188 and a seed script of 3179, named in the review.

**Gates.** The round changed no code and was told to run no cargo command, so neither a gate nor a test ran, and every
finding is from reading. No gate ran (0 of 0).
