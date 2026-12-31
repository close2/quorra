# 11479 — A word is what its letters and digits make

Status: accepted, 2026-12-31. Builds the first two switches of point 1 of ADR 10982. Clauses: ISO 32000-2 §14.8.2.6.2, §8.11. Code: `crates/viewer-core/src/select.rs`, `crates/viewer-core/src/command.rs`.

## The question

A reader who looks for *art* does not want *part*, *start* and *article*, and one who looks for *Rose* does not want every *rose*. The find bar gets two switches, *Whole words* and *Same capitals*. What is a
word, and how do the bar, the marks on the page and the list come to mean the same one?

## Decision

1. **The standard leaves it to us.** §14.8.2.6.2 says that a word is "defined by script and context" and asks of a file only that the spaces are there. So this is a choice and is called one.
2. **Letters, digits, marks and the low line make a word. All else ends one**, an apostrophe and a hyphen too. *Miller* is found in *Miller's* and *eau* in *l'eau*. The other choice hides more finds than it
   spares, and a find that is hidden is not missed by anybody.
3. **Where a script sets no spaces, every find counts**: Han, Hiragana, Katakana, Thai, Lao, Myanmar and Khmer. No mark on the page says where such a word ends, and a dictionary would guess.
4. **A word divided at the end of a line is one word**, and what the layers hide is not beside anything. Both are as the search itself has them.
5. **The two switches are the viewer's state** (`viewer_core::Matching`), as the words looked for are. The mark on the page, *Find Next*, the number and the list ask the same function with the same state,
   so none of them can differ from another.
6. **Without *Same capitals* a mark left out is forgiven as before** (ADR 1477): the switch is for capitals and for nothing else.
7. **A switch pressed searches again at once from where one stands**, and it lasts as long as the window. It is not kept: a person who opens the next file and finds nothing would not think of it.

## Not chosen

- ***Pattern*.** What is searched is not a string but a readback with parts the layers hide, words divided at line ends, and lines that run from the right. A matcher from
  outside knows nothing of them, and one over the plain string would find what is not on the page and miss what is. It comes when a matcher walks the readback as the search does; ADR 10955 needs it as well.
- **The word segmentation of Unicode's Annex 29.** It keeps *Miller's* together, and in the scripts of point 3 it breaks at every character or needs a dictionary.
