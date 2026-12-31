# 11511 — What is listed, marked and taken out is found by one function

Status: accepted, 2026-12-31. Joins ADR 11412 and ADR 11480. Clauses: ISO 32000-2 §12.5.6.23. Code: `crates/viewer-core/src/words.rs`, `crates/viewer-host/src/blackout.rs`,
`crates/viewer-host/src/blackout/every_place.rs`.

## The question

The list of finds and *Black Out Every Place…* were built beside each other, each with a reader of its own. A person who looks at the list, sees nine places and marks *every place* must have marked those nine.
And the find bar has two switches now: do they count when words are to be removed?

## Decision

1. **There is one reader, `viewer_core::WordsReader`, and one search in it, `PageWords::find`.** `WordsReader::places` gives what that finds as the shapes a mark is made of, and nothing else in the program looks for a word to mark it.
2. **The switches count.** Whoever sees *3 of 9* with *Whole words* on and then marks every place gets nine marks. A word the file draws twice on one spot, as some programs make bold, is two finds, since it is there twice to be selected and copied, and one mark, which takes both.
3. **The line says that they did**, since a switch that is on leaves places out, and those stay in the file: *"Miller" as a whole word stands in 9 places on 3 pages.* What a switch leaves out is said behind *What Was Not Looked At*.
4. **What was counted is what is marked.** The switches are taken as they stood when the search began; where the document was changed since, the same word is looked for again in the same way.
5. **The search of the finished file stays as wide as it was** (ADR 11452): it tells of the same words elsewhere in any capitals, whatever the switches say. It is a warning, and a warning may name one place too many.

## Not chosen

- **Marking always the widest reading.** Then *art* blacks out half of every *part*, and the number on the line is another one than the number in the bar.
- **Keeping the pages the list has read for the marking.** The shapes need every letter's place, which the list does not hold; reading again takes what a search takes.
