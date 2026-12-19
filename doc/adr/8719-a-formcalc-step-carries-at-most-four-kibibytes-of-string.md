# 8719 — A FormCalc step carries at most four kibibytes of string, and a declaration shares its body

Session 3065. Status: **accepted**. Context: review 2480's F03, ADR 2482 (the evaluator's subset and
budget), ADR 8565 (held bytes), XFA 3.3 page 380.

Page 380: "It is recommended that the processing application provide some means of identifying and
terminating the execution of seemingly infinite loops." `Budget::steps` was that means, and a step was
one expression — but one expression can copy a value of up to `Budget::string_bytes` (1 MiB), and a
`func` declaration copied its whole syntax tree each time it was evaluated. `while (1) do var b = a
endwhile` with a 1 MiB `a` copied about 25 GB inside the step budget; a loop declaring a 200 KB function
cloned the tree tens of thousands of times. Only the host's per-trigger deadline ended either, by killing
the worker.

The clause asks for a means of ending a loop, not for wall time, so the budget stays a count of work:

- **`BYTES_PER_STEP` (4 096)**: `Evaluator::operand`, the one place every expression's value passes, charges
  its string bytes at a step for each 4 KiB. Every copy, comparison or promotion an operator, a
  declaration or an assignment then makes of a value is a small constant number of passes over bytes
  already charged. `HasValue`'s accessor read, which bypasses `operand`, is charged itself. A value under
  4 KiB costs nothing more than its expression, so no calculation of the census changes its count.
- **`Expr::Func` holds `Rc<[String]>` and `Rc<[Expr]>`**, and the declared `Function` shares them: a
  declaration is one step whatever its size.

Measured (`tests/chapter_25.rs`, test profile): the 1 MiB loop under 10 000 steps now stops after at most
39 turns (991 before); the 200 KB function declared on every turn stops in 0.11 s, against
over 100 s with the tree copied.

Tests: `a_step_is_a_bounded_unit_of_work`, `a_function_declared_on_every_turn_is_one_step_whatever_its_size`.
Both fail with the charge and the sharing removed.
