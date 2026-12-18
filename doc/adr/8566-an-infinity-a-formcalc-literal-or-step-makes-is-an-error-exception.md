# 8566 — An infinity a FormCalc literal or a `for` step makes is an error exception

Session 3045. Status: **accepted**. Context: review 2480's F01; XFA 3.3 chapter 25, pages 1057 and
1062.

Page 1057 says of IEEE 754's special values that "FormCalc does not support these; currently, any
intermediate expression that evaluates to NaN, +Inf, or -Inf results in an error exception which is
propagated in the remainder of the expression", and page 1062 that FormCalc terminates when an
exception is raised. The operators and `Sum` already passed their results through `finite`. Two sites
did not: a number literal past the largest double (`1e999`), which the lexer's `str::parse` reads as
an infinity, and the `for` loop's step sum, `current + step` or `current - step`.

Both now go through `finite`: the literal where the evaluator takes its value (`operand`), so that
`x = 1e999` raises before anything is assigned, and the step sum before the loop variable is given
it. The lexer still accepts the literal's spelling, because production 11 admits it; it is the value
that the page refuses.

Tests: `chapter_25`'s `an_overflowing_literal_raises_an_error_exception` and
`a_for_step_that_overflows_raises_an_error_exception`.
