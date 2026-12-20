# 9014 — Capital `Z` reads a digit, a space or nothing, where XFA 3.3 contradicts itself

Session 3102. Status: **accepted, built** (`xfa-form`'s `picture.rs`: `num_symbol`'s `Z` arm,
`num_digit_choices`). Finding 2318-X17 (b). Clauses: XFA 3.3 pages 1177 and 1179.

## The question

The audit read page 1177's numeric table, which gives `Z` the input parsing "a single digit or a
space" and `z` "a single digit or nothing", and asked that `Z` stop reading nothing: `ZZ9` read
`5`, which by page 1177 it should refuse.

## What the standard says

Page 1179, under *Uppercase Picture Symbols versus Lowercase Picture Symbols*: "There are two
differences between the uppercase Z picture symbol and the lowercase z picture symbol. The
differences do not affect the parsing of input, only the formatting of output." By that sentence
`ZZ9` reads `5` exactly as `zz9` does. The two pages cannot both be followed: one makes the symbols
parse differently, the other says they parse alike. No erratum we can find settles it.

## The decision

Both sentences are honoured as far as each can be: `Z` reads a digit, a space or nothing. Where
page 1179 asks that `Z` read as `z` does — a digit, or nothing — it does; where page 1177 asks that
it read a space, it does, which is also what makes a value `Z` formatted with page 1179's leading
spaces read back. What is refused by neither page is not refused here. The choice is written beside
the `Z` arm and pinned by `capital_z_reads_a_space_and_reads_as_lowercase_z_does`, which tests both
halves; it is a choice under a contradiction, not a reading of either page alone.
