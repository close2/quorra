# Review 3357 — What the signature mends left

2026-12-26. What round 3357 found while it mended review 3356 and asked each admission of the comparison whether something can hide behind
it. The holes it could close are closed (ADRs 10356 to 10360). These three are not.

Findings: [findings.json](3357-what-the-signature-mends-left/findings.json). **0 high, 1 medium, 2 low.**

| id | severity | what |
|---|---|---|
| 3357-N01 | medium | An update can empty the signed store, a revocation list among it, and is set aside as validation material |
| 3357-N02 | low | A store, and then a filled field by a program that writes the catalog again, is not ranked |
| 3357-N03 | low | A template's page added below the root node, or with its streams joined, is refused |

**N01 is a change nobody is told of.** Table 257 sets aside what is necessary to *add* a store, and emptying one adds nothing. It is left
because honest programs renew a store by putting newer data in the place of older, so refusing every loss would refuse them. The way that
hides nothing and refuses nobody is to say it without ranking it, which is what Q2855 asks the owner for a trailer that leaves an entry out;
one answer can serve both.
