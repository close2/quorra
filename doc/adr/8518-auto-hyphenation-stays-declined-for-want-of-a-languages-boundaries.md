# 8518 — Auto-hyphenation stays declined: page 65 leaves its points to a language

Session 3039. Status: **accepted**; it sharpens ADR 8463, whose decline stands. Context: ADR 8463
declined auto-hyphenation by name and called building it "its own slice". The pages were re-read
whole (56, 65–66, 748–749) to ask whether they define it well enough to build without inventing a
language's hyphenation data.

## What the pages state

Page 65: "It is highly desireable to break the word on an accepted hyphenation boundary. For some
languages it may be possible to find hyphenation boundaries algorithmically. For English, with its
chaotic spelling, the hyphenation boundaries are generally determined using a dictionary (often the
same dictionary used for spell-checking). The XFA processor uses the inferred locale of the text
block to determine what language it is processing." Its six controls (`hyphenate`,
`wordCharacterCount`, `remainCharacterCount`, `pushCharacterCount`, `excludeAllCaps`,
`excludeInitialCap`) "confine hyphenation to a subset of all words and a subset of possible
hyphenation points within those words". Page 66 ranks the points "preferred, normal, and poor" and
uses poor ones "only for emergency hyphenation"; emergency hyphenation discards controls, and only
when even that fails may a processor fall back to "simply wrapping at any location in the word".

## Decision

**The decline stands.** Every rule the pages state selects among points a language supplies: the
counts and the case exclusions narrow them, the quality classes order them, and the fallback to
any location is reached only after hyphenation at those points has failed. The standard states no
boundary for any language and names no dictionary or algorithm, so building it would mean adopting
one language's data as though the standard had given it, the failure principle 5 names. The
decline's message now says why.

## Consequences

A wrapped text whose paragraph enables it is still laid out at its spaces and declined by name. The
trigger to reopen: an owner's choice of hyphenation data per locale, which would be a dependency
argued in its own ADR.
