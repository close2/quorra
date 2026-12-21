# 9186 — The Type 1 row's eight refusals re-read: three restated, five refused by name

Status: accepted. Session 3123. Re-reads ADR 8023's singletons. Context: ADRs 7325, 7973, 8805, 9182 to 9185.
Clauses: ISO 19005-2 section 6.2.11.2, ISO 19005-4 section 6.2.10.2, ISO 32000-2 §9.9, Adobe Type 1 Font Format
(1990), cited by section and paraphrased.

## The question

`fonts/type1-programs-follow-their-format` refused eight pdf.js documents under every shipped profile. Which of them
does the format let this converter restate without moving an outline or an advance? Each program was judged whole,
and each restatement judged again, so the departure behind an answered one is named too.

## The eight

| file | departure (section) | answer |
|---|---|---|
| `issue7769` | `lenIV -1` (5.12, 7.3) | restated, ADR 9182; converts |
| `issue18548_reduced` | `Subrs` 5 "not held" (chapter 8): the judge's misreading of a hybrid font's `Subrs` completed by `put` (2.4, 9.2) | judge corrected, ADR 9185; then the empty `BlueValues` (ADR 7325); converts |
| `issue1905` | `/BlueValues [0 0]` inside `/OtherBlues [-216 0]` (5.3, 5.8) | restated, ADR 9184; then `BlueScale` (ADR 8805) at `content-as-drawn` |
| `issue845r` | `/Igrave`, `/Iacute`… sidebearing other than the base's (6.4) | restated, ADR 9183; stops at `/fi` and `/fl`, built by `seac` from `/f` on another advance: refused |
| `issue2176` | `/BlueShift 5.1` (Figure 2b gives an integer) | refused: a threshold of the producer's; neither 5 nor 6 is stated |
| `issue1453` | `/i`'s unpaired `dotsection` (8.2); behind it a Flex 91 units tall where `BlueShift` is 20 (8.3) | refused: the second is the outline's own height, so the file stays refused whatever the first takes |
| `issue3207r` | `/N`'s Flex joining point off its extreme (8.3; ADR 7973) | refused, unchanged |
| `issue14462_reduced` | its `CharStrings` entries end with no `ND`, its `Subrs` entries' bytes are re-encoded as UTF-8 text, and its PFB's last segment states 532 bytes and holds none (2.4, 10.3) | refused: the program is not all there; which bytes the producer wrote is not in the file |

## Consequences

Three of the eight convert under the profiles that grant what each needs: `issue7769` and `issue18548_reduced` with
no loss, `issue1905` with `content-as-drawn`. veraPDF passes their outputs at 2b. Each page draws pixel for pixel as
its source's: the converted page for the first two, and for `issue1905` a copy of the source carrying only the
restated programs (150 and 300 dpi). The five refused keep their sentences, each naming its section.
