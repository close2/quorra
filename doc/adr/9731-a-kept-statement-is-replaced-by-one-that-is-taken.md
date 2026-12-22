# 9731 — A kept statement is replaced only by one the interpreter takes

Status: accepted. Session 3220. Review 3211 finding I05. Refines ADR 1880 §2's plan. Clauses: ISO 32000-2 §8.4.2, §8.5.4,
§8.6.8 and §7.8.2.

## Context

A piece of a divided stream begins in the state its spine's statements compose. The plan let a statement replace the
earlier one of its operator without looking at its operands, and the interpreter ignores a statement whose operands it
cannot read: after `5 w w` the whole reading has a width of 5 and a later piece had 1. And a clip's path object is kept
as one range of the stream, so a `cm` inside it was kept twice, by itself and in the range, and moved every later piece
twice. Only a page of a mebibyte encoded is divided, so the same marks were right in a small file and wrong in a large one.

## Decision

- **The plan counts what a statement's operands are**, by the interpreter's own `number_at` and `integer_at`: how many
  numbers stand last, whether the last is an integer or a name, whether a `d` is one array of numbers and a phase. A
  statement its operator takes replaces the earlier one. One it does not take is kept in order beside it.
- **A colour is replaced by the next colour of its own form**: a pattern's name, or the same number of components. Whether
  the space in force takes a form is not known to the plan, but two of one form in one space are both taken or both
  refused. A `cs` with a name always selects a space (`DeviceGray` where the name resolves to none), so it clears the forms
  before it and the kept colours stay a handful.
- **A clip's range takes the place of the statements inside it.** They are in its bytes and are run once with it.
- **A `q`, `Q`, `BMC`, `BDC` or `EMC` inside a path that ends in a clip declines the division.** The range would then state
  a level or a section the plan holds elsewhere; the page is read whole.

What it costs is counted under callgrind on a page of 3.6 MB with 60 000 strokes, each with a width and a colour of its own:
726.9 M instructions where it was 677.7 M, 7.3 % more, in the plan's lexing and in `Level::keep`. The display list is the
same, by its digest. The work is on the threads the plan already uses, and a page that is not divided does none of it. Some
of it is a number made an `Object` to be asked of `number_at`, which a reading of the bare number would save.

Tests: `pdf-model`'s `drawn_while_read`: `a_statement_its_operator_cannot_read_does_not_replace_the_one_before_it`,
`a_state_operator_inside_a_clips_path_is_stated_once`.
