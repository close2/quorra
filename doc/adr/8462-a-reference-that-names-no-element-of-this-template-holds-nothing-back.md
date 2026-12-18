# 8462 — A reference that names no element of this template holds nothing back

Session 3032. Status: **accepted**. Context: ADR 8447 holds the generated page back for every prototype reference the
reading does not follow, because "an element whose reference is not followed therefore lacks properties the form
states". Two census forms (`xfa_bug1718741`, `xfa_issue13213`) reference
`designer__defaultHyphenation.para.hyphenation`, which their templates do not contain at all.

## What the pages state

Page 226: "For a successful reference to occur, the reference must refer to a single element that is located in the
template packet". Page 229: "Where the referencing element does not explicitly provide values for attributes, child
elements, and data content and no such values are inherited from the referenced prototype, application defaults shall
apply."

## Decision

A reference resolved in this document — an `#ID` or a SOM expression — that names no element, read strictly and again
with every `proto` passed through, is still recorded (`Unfollowed::names_nothing`) but does not hold the page back: the
template states no element it could inherit from, so page 229's defaults are what the form specifies. ADR 8447's
reasoning holds for every other unfollowed reference — an ID naming several elements or one of another type, an
expression this reader declines, one reaching its element only through a `proto` (Q2533), an external document, a loop
or the chain bound — each of which may name properties the form states.
