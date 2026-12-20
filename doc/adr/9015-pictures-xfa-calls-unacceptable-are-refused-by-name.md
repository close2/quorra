# 9015 — The pictures XFA 3.3 calls unacceptable are refused by name

Session 3102. Status: **accepted, built** (`xfa-form`'s `picture.rs`: `tokens`,
`acceptable_number`, `date`). Findings 2318-X17 (a, c) and 2318-X18. Clauses: XFA 3.3 pages 1152,
1157, 1171 and 1181.

## The question

The picture reader already refused a repeated kind of date symbol (page 1171) and an `8` left of
the radix for output (page 1181). The audit found the rest of those pages' rules unread: page
1181's three requirements on an acceptable number picture, and page 1171's `YYMD`, "unacceptably
ambiguous". It also found a quoted `}` closing a clause (page 1157 lets a brace be a literal in
quotes) and `char::is_whitespace` standing for page 1152's "break space".

## The decision

- **Page 1181**, for output and input alike, since the requirements are on the picture: parentheses
  one pair, left before right, around every `9`, `z` and `Z`; no `9`, `z` or `Z` after `%`; no `8`
  beside a `9` or a `Z` right of the radix. Each is an `Err` naming page 1181, as the reader's
  other refusals are. The `E` requirement needs no check, `E` being unread.
- **Page 1171's adjacent one-letter date symbols** are refused for parsing. Its heading calls them
  "unacceptably ambiguous" rather than saying a processor shall refuse them, so this is a choice:
  the alternative is choosing one of the dates the picture does not determine, and the reader
  already refuses the repeated kinds printed beside them. For output, where page 1171 accepts
  conflicting symbols, the picture still writes.
- **A month beside a day of the year** (`YYYY-MM-JJJ`): page 1171 names only `JJJ` with `DD`, so
  the picture is not refused; the stated month must be the ordinal's own, as a stated weekday must
  be its date's, and otherwise the input is no value of the picture.
- **Page 1157's quoted brace**: a clause closes at the first `}` outside single quotes.
- **Page 1152's whitespace** is Unicode's space separators less the three no-break ones (U+00A0,
  U+2007, U+202F); a tab or a line feed is a control character, not a break space.
