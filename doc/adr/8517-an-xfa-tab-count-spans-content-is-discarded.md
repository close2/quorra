# 8517 — What an `xfa-tab-count` span contains is discarded

Session 3039. Status: **accepted**; it reverses the third choice of ADR 1649 section 5. Context:
`xfa_issue13597`'s line 1 and line 2 overlapped. Line 2's draw (`WagesTips`, `w="127mm"`,
`h="5.292mm"`, `vAlign="bottom"`) ends in a span styled `xfa-tab-count:1` whose stop is at 5in,
the draw's own width, and the span holds nine characters, no-break spaces and spaces alternating.
Kept after the advance, they did not fit after the stop, broke onto a second line, and bottom
alignment raised the first line over line 1. All 23 of the template's tab spans hold such filler.

## What the text states

Page 1206: "A span element with a style attribute of xfa-tab-count may be used to advance by a
specific number of tab-stops relative to the current position. The span element is recommended to
be empty, as any text or markup that is contained within the span may be discarded by an XFA
processing application."

## Decision

The span advances where it opens, as before, and **its content — text and markup — is
discarded**. Both readings are the chapter's to allow; ADR 1649 kept the content, and that choice
is reversed by argument, not by the picture: the chapter tells a producer not to count on the
content being shown, so a form whose look rests on it is not one the chapter lets a producer write,
while keeping it lets content the producer was told may vanish set text after the stop. Only a
`span` is so read, the element the page names; its own attributes (its style, an `xfa:embed`) are
still read, being the element's and not what it contains.

## Consequences

`rich_text::markup` ignores a tab span's content as it ignores an element chapter 27 does not name.
`xfa_issue13597`'s lines 1 to 15 now stand each on its row with their leaders.
