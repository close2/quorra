# Review 3279 — What the redrawing guessed: three faults met while review 3277 was fixed

2026-12-24. Found by reading while review 3277's findings C01 to C06 and C08 were fixed (ADRs 10001 to 10005). The third was met in a run.

Findings: [findings.json](3279-what-the-redrawing-guessed-audit/findings.json). **0 high, 2 medium, 1 low.**

| id | severity | what | new with |
|---|---|---|---|
| 3279-L01 | medium | a predefined encoding given to a TrueType font that states none names characters nobody stated | older |
| 3279-L03 | medium | a TrueType glyph whose description cannot be read is not drawn, and nothing says so | older |
| 3279-L02 | low | a content reader's own bound is not seen by the rewrites that ask whether the survey stopped short | older |
