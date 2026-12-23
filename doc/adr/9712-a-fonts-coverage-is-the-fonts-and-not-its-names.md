# 9712 — What a font drew is counted for the font and not for its name

Status: accepted. Session 3214. Review 3203 finding F07. Clauses: ISO 32000-2 §7.8.3, §8.10.1. Follows ADR 0115.

## Context

The page says so when a font it shows text through draws nothing. The count was kept under the resource name. §7.8.3 scopes
a name to the dictionary that defines it and §8.10.1 gives a form its own, so a page's `/F1` and a form's `/F1` shared one
count: the page's glyphs hid that the form's font drew none. ADR 0115 keyed the font cache by object for the same reason.

## Decision

- **The count is kept under the object the font is**, or the null entry's substitute, and carries the name of its first
  show for the sentence. One font under two names is one count.
- **A font a resource dictionary states directly is known by the name and by what it states.** It has no identity, and it is
  loaded again at each `Tf`, so its address is not one either.
- **A font that Table 57's `/Font` selects is named by its object** in these sentences. It was named by whichever `Tf` came last.
- **Two shows' counts add whole.** A cyclic composite glyph found by a later show was dropped.

## Consequences

- No mark moves. A page can gain a sentence that a font drew nothing, and lose one where the same font drew under another
  name; a page with a new sentence is left out of the oracle's comparison.
- A show string costs one lookup of a small key in place of one of a string, and allocates nothing. A saved graphics state
  is one word and a key larger.
