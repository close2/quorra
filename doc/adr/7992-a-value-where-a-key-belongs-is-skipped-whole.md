# 7992 — A value where a dictionary key belongs is skipped whole

Session 2973. Status: **accepted and built** (`read_dictionary_body` in
`crates/pdf-syntax/src/parser.rs`; tests `a_value_where_a_key_belongs_is_skipped_whole` and
`a_stray_value_that_does_not_read_refuses_the_dictionary` there). Answers
`doc/reviews/2383-lexer-and-objects-audit` K01.

§7.3.7 makes an entry "a key which is a name". A non-name in key position was skipped one token at
a time, which is right for a token that is a whole value and wrong for `[` and `<<`: the opener was
skipped alone, so `<< /A 1 [ /B 2 ] /C 3 >>` read `/B` as an entry no producer wrote, and
`<< /A 1 << /B 2 >> /C 3 >>` closed at the inner `>>` and lost `/C`.

An array or dictionary opener in key position is now read as the value it opens, by the same reading
every value gets, and dropped; `syntax/key-not-a-name` is logged as before, its sentence now saying
the value was skipped whole. Tokenising stays continuous from the `<<` — ADR 0787's argument for
why a prefix is a subset of the producer's entries — and a stray value that does not itself read
ends the body with its error, as a failing entry value does, rather than resynchronising. Any other
non-name is one token and is skipped as before.
