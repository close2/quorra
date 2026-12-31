# 11496 — The copy of a marked word is marked with it, and a slanted word lets its neighbours stay

Status: accepted, 2026-12-31. Narrows point 2 of ADR 11449. Clauses: ISO 32000-2 §12.5.6.23. Code: `crates/viewer-core/src/redaction/places.rs`, `crates/viewer-core/src/redaction.rs`.

## The measurement

A word drawn twice, the second time a little further on, is how many programs make it bold or give it a shadow. With one of the two marked, the removal took every letter of the copy that the mark reached. From 1.5 points at a
size of 12 the last narrow letter of the copy was left: of *all*, an *l*; from 4 points of *came*, an *e*. The edge of the mark had given way to it as to any letter nobody marked.

On a line at 45 degrees one letter of the next word went with the marked one. The upright boxes of slanted letters reach over each other's middles there, and the edge had to keep the middle.

## Decision

1. **The same letters drawn again where the marked ones stand are marked too.** They are a copy where they read the same, have the same shape, and are all moved by one way that is less than half of the marked run along the
   line and less than half of its height across. The box covers both. §12.5.6.23 asks to "remove all traces of the specified content", and a person sees one word there.
2. **The next word that reads the same is no copy.** It stands at least the word's own length away, and the one on the next line stands further than half a line, also where lines nearly touch.
3. ***Black Out Every Place…* counts a word and its copy as one place.** The box over either is the same.
4. **An edge at a slanted letter may go past its middle, as long as a quarter of its upright box stays marked** in each direction. The letter goes whole however little of its box is marked.

## What it costs

- A shadow further off than half the word's height is another word, and stays until it is marked itself. The new file is searched for the word, so the line above the page says that it is still there (ADR 11452).
- A copy in another size or another shape is not recognised either; the same search finds it.
- Between closely set lines near 45 degrees one large letter of another line can still go. With 15 % in place of the quarter other angles lost it, so the number is not the cure: that would be a removal that asks the
  slanted shape itself, and its promise is made for every mark, whoever drew it.

## Not chosen

- **Every letter that overlaps a marked one by much.** Letters set closely overlap too, and the *l* after a marked *l* would go.
