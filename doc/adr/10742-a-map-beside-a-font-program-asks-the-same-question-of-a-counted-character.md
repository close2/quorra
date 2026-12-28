# 10742 — A map beside a font program asks the same question of a counted character

Status: accepted. Session 3456. Clauses: ISO 32000-2 §9.10.2, §9.10.3; ISO 19005-2 sections 6.2.11.4.1 and 6.2.11.7.2. Follows ADRs 10514 and 10626.

## Context

Two rounds met in one tree. ADR 10514 writes a `/ToUnicode` beside two more fonts: a `TrueType` font over a CFF program written as `Type1`, and
a face embedded for a font that states no encoding. A code this reader counted on to a character for lost it there, as `unknown-character`.
ADR 10626 gives such a character a loss of its own, `counted-character`, and has one function answer for every way text goes into an archive.
It was written on a tree without those two maps.

## Decision

1. Both maps ask `Counting::writes` too. So `fonts/font-programs-filed-by-their-format` and `fonts/font-programs-embedded` can cost
   `counted-character` or `unknown-character`, and with neither accepted the refusal names the first.
2. A producer's own map that stays with entries put in beside it is held to the same: a counted character of a code an encoding names is
   written as an entry, and U+FFFD stands there only where the loss is refused.
3. The profiles that take `counted-character` at the four rows about characters take it at these two: `keep-everything`, `no-data-loss` and
   `only-metadata-loss` name it at both, and `as-shown` names it before `unknown-character` in its list for embedded programs.
4. The report's line for each of these maps says how many codes hold a character this reader counted on to.

## Not chosen

*Leaving the two rows at `unknown-character`.* One document would keep its words or lose them by which of its fonts showed them.

Tests: `truetype_over_cff::a_counted_character_the_type1_encoding_answers_for_is_a_loss_that_is_asked`, `profiles`.
