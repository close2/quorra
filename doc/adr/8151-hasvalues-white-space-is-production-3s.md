# 8151 — `HasValue`'s white space is production 3's

Session 2993. Status: **accepted**. Finding 2480-F10. Context: XFA 3.3 pages 1055 and 1117, `crates/pdf-formcalc/src/eval.rs`,
`value.rs`, `lex.rs`.

## Reading

Page 1117: "A non-blank value will contain characters other than white spaces." The chapter's own term is defined once,
by production 3, `WhiteSpace ::= #x9 | #xB | #xC | #x20`, and production 4 defines line terminators apart. `str::trim`
read it as Unicode's `White_Space`, so `HasValue(" ")` was 0.

## Decision

A value is blank when every character is one of production 3's four. NO-BREAK SPACE, the U+2000 spaces, U+3000, NEL and
the line terminators are characters other than white space, so a value of only those has a value. The two sets are
named once in `value.rs` (`is_white_space`, `is_line_terminator`) and read by the lexer's insignificant input, by
number conversion (which trims both, as it did before) and by `HasValue`.

## Test

`chapter_25.rs`'s `has_value_reads_white_space_as_production_3`.
