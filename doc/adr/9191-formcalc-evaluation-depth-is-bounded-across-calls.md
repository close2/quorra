# 9191 — FormCalc's evaluation depth is bounded across calls

Session 3124. Status: **accepted, built** (`pdf-formcalc`'s `eval.rs`: `MAX_EVALUATION_DEPTH`,
`Evaluator::enter`/`leave`; test `chapter_25::a_recursive_call_under_a_deep_tree_is_refused_by_name_and_never_overflows_the_stack`).
Review 2480's F04. Context: ADRs 2482, 8719.

## The question

The parser bounds one syntax tree (`MAX_NESTING` 64, `MAX_OPERATOR_DEPTH` 200), and ADR 2482 showed
one such tree walks safely on a 256 KiB thread. `Budget::calls` lets sixteen user-function calls stand
open, and each may stand at the bottom of a tree as deep as the parser admits. The review called the
product unmeasured. Measured: a recursive function whose call is the deepest operand of a 190-operator
chain, called sixteen deep, **overflowed the 256 KiB thread and aborted the process** (SIGABRT).

## The decision

- **The evaluator counts its own depth**: each `expression` and each operand evaluated inside another
  is one level, across every call in progress, and past `MAX_EVALUATION_DEPTH` the script stops with
  `Stop::Exceeded("evaluation depth")`, by name like the other ceilings.
- **The value is a choice: twice the deepest single tree the parser admits**, `2 × (200 + 64)` = 528.
  A script that calls nothing still runs whatever the parser admitted; a walk just inside the bound
  (three calls under 160-operator chains) runs on the 256 KiB thread in the test.
- A constant rather than a `Budget` field: the bound is the evaluator's stack, a property of this
  implementation, not a host's policy.
