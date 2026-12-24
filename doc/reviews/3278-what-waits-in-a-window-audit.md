# Review 3278 — What waits in a window: what the fixes of review 3276 left open

2026-12-24. Found by reading while review 3276's findings C01 to C06 were fixed (ADRs 9993 to 9995). Neither was run. L02 is fixed by round 3280 (ADR 10011); L01 is open.

Findings: [findings.json](3278-what-waits-in-a-window-audit/findings.json). **0 high, 0 medium, 2 low.**

| id | severity | what | new with |
|---|---|---|---|
| 3278-L01 | low | an annotation two pages list, with no place for its marks on either, gets neither page kept as a picture | 3267 |
| 3278-L02 | low | the Windows app attaches a chosen file to whichever document is in front when its picker closes | older |

L01 settles the first of the points review 3276 left open. It asked whether a loss could go unreported there: it does not, since each
page's removal is reported by itself. More is lost than has to be.
