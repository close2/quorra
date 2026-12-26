# 10304 — The counts a font needs are found by its codes and not by its ranges

Status: accepted, 2026-12-26. Context: principle 3, ISO 32000-2 §9.10.3; ADRs 0971, 10278; review 3344, finding C05. Code:
`crates/pdf-font/src/tounicode.rs`. Tests: `tounicode.rs::the_counts_reaching_many_codes_ask_for_each_code_once`,
`the_counts_reaching_some_codes_answer_for_them_as_the_map_does`.

## The question

`counts_for` asked of every range that counts on whether it reaches each code the font shows. Both numbers are the file's. A font of 16 384
ranges showing 32 768 such codes took 12.08 seconds on this machine, for one font.

## Decision

**`ToUnicode::counts_reaching` looks each code up once**, by the bisection that already answers for a code a page shows, and gathers the
ranges the lookups land on. The work grows with the codes shown, each at a bisection of the ranges, and those are bounded by what the
document shows. The font above asks 32 768 questions.

The test counts the questions, so it does not depend on the machine.

## Not taken

- **A limit on ranges or codes.** Past it a document would lose characters it can keep.
