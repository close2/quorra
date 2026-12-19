# 8743 — A DICT's real walk is counted

Session 3068. Status: **accepted** and **built**. Amends the test of ADR 5929. Context: Adobe
Technical Note #5176 section 4 (the real operand's nibbles); ADR 7885; review 2492 finding U08.
Code: `crates/pdf-font/src/cff_reals.rs` (`TOKENS_READ`, test-only, in `read_reals`; the nibble
meanings at `states_a_digit`).
Test: `pdf-font` `cff::reals::tests::a_dict_of_many_reals_before_one_operator_is_read_in_one_pass`.

## Decision

U08 is fixed by ADR 5929, but its test bounded the DICT's reading by two seconds of wall time. `read_reals`
now raises a thread-local count, compiled only under `cfg(test)`, by the tokens it walks. The test plants
2^18 digitless reals `1e ff` before one operator and bounds the walk at the Private DICT's tokens plus
sixteen for the Top DICT. Searching forward from each real was 2^35 steps. TN 5176's nibble meanings are
cited where `states_a_digit` reads them.
