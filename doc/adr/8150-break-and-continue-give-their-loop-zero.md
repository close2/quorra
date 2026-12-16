# 8150 — `break` and `continue` give their loop zero

Session 2993. Status: **accepted**. Finding 2480-F07. Context: XFA 3.3 pages 1071–1073, `crates/pdf-formcalc/src/eval.rs`.

## The three pages

Page 1071 says "The value of the break expression is always the value zero (0)", and page 1072 says the same of
`continue`. Page 1073 gives `foreach` "The value of the last expression list that was evaluated, or zero(0), if the loop
was never entered"; `while` returns "The result of the list of expressions associated with the do condition", and `for`
states no return of its own. The loops kept the value of the last iteration that ran to its end, so
`foreach x in (1, 2) do if (x == 2) then continue endif x endfor` was 1.

## Decision

The pages agree, and all three govern. An expression list is worth its last expression's value (page 1060); one that ends
in `break` or `continue` was evaluated as far as that expression, whose value is 0. So the last expression list
evaluated is worth 0, and a loop whose last iteration ends in `break` or `continue` is 0. No page gives the previous
iteration's value a reason to survive. All three loops take it, `for` and `while` read by page 1073's rule as the code
already read their never-entered value.

## Test

`chapter_25.rs`'s `break_and_continue_have_the_value_zero`: both of the finding's scripts, a later iteration that
completes, and `while` and `for`.
