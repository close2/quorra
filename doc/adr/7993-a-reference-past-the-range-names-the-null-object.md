# 7993 — A reference past the range names the null object

Session 2973. Status: **accepted and built** (`integer_or_reference` in
`crates/pdf-syntax/src/parser.rs`; `REFERENCE_OUT_OF_RANGE` in `crates/pdf-syntax/src/repair.rs`; test
`a_reference_past_the_range_reads_as_null_and_not_as_its_object_number`). Answers
`doc/reviews/2383-lexer-and-objects-audit` K02.

`N G R` whose generation is past `u16` or whose object number is negative or past `u32` was read as
the integer `N`, its two trailing tokens left to be skipped as non-name keys or to refuse an array:
`/Rotate 90 70000 R` gave `/Rotate` the integer 90.

Errata Collection issue #379's grammar for the two numbers has no upper bound, so the three tokens
are a reference. §7.5.4 says "The maximum generation number is 65,535", so no object is ever defined
past it, and `parse_object_header` already refuses an object number past `u32` or below zero in a
definition, so this reader holds nothing under one. §7.3.10: "An indirect reference to an undefined
object shall not be considered an error by a PDF processor; it shall be treated as a reference to
the null object." The reference now reads as `null` — an absent entry in a dictionary (§7.3.7), a
null element in an array — and `syntax/reference-out-of-range` is still logged, because the numbers
are outside §7.5.4's range; its sentence says what is now read.
