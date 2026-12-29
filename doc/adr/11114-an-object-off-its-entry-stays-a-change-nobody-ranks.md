# 11114 — An object off its entry stays a change nobody ranks: no signed file of the census has one

Status: accepted. Session 3471. Prices ADRs 10499 and 11112. Clauses: ISO 32000-2 §7.5.4, §12.8.2.2.2.

## Context

ADR 11112 takes an entry for right only where the first digit of the object's number stands, and refuses to rank a change where two entries
differ or one is not read. An honest update could be refused by it, and the census over signed files had not been run since.

## What was counted

The 1 345 signed files with 1 654 signatures, judged before and after. **No verdict changed.** 1 338 of them open; 530 signatures have an
update after them. No file has an entry stated in doubt. The updates of 31 signatures lie in files where entries are off the first digit (a
document security store, and one test file of pdf.js); none of them is judged otherwise.

## Decision

The rule stays as it is, with no allowance for entries off by a line end or two. An allowance would be a rule about which wrong entries are
harmless, and there is no honest file here that needs one. A file that does is the reason to come back.
