# 11463 — Each changed place has a flag in the strip

Status: accepted, 2026-12-31. Builds ADR 11102, points 2, 3 and 9, and the card of its point 5 without the pictures. Clauses: ISO 32000-2 §12.8.1, §12.8.2.2, §7.5.6. Code:
`crates/viewer-core/src/place_in_the_file.rs`, `crates/viewer-host/src/signature_strip/flags.rs`, `crates/viewer-host/src/native_window/changes_since.rs`, `crates/viewer-host/src/signed_changes.rs`.

## The question

What was changed after a signature is found in a process of its own and graded (ADRs 11435 to 11437, 11440), page after page and not in the order of the pages. The strip (ADR 11427) has room for one more kind of plate.
When does a window ask, what stands beside the page while more is still being found, and what if the window's pages are no longer those of the file?

## Decision

1. **The window asks once the check of the signatures is done**, and only for a document somebody signed. That is after page one. The pages in view go first, and are told again as a person turns. After a save the same
   question is asked of the bytes just written. A document closed ends its process.
2. **A loud change and one that is told have a flag at their height**, with a frame round the place and a line between. A flag has square corners and a pole at its left, a signature's plate has round ones. The three
   grades differ in shape and in words, not in colour alone: a flag with a mark in it and *Not as signed*; a square with an *i* and *For information*; a ring and *Nothing unusual*. What nobody can see at its place
   has a dashed frame.
3. **The quiet changes share one flag at the foot**, and their places are framed while its card is up. ADR 11105 has them in the card only: a form filled in by leave stays a calm page, and still everything that was
   found can be looked at.
4. **At the foot**, too: what is on no page, one flag for each; and for each page not on the screen one flag that says how many places it has, whose press goes there.
5. **Signatures have their room first.** Where flags would push a plate out, the flags near one another become one, which says how many it is and is as loud as its loudest.
6. **A change keeps its number while more are found.** A card stays the card of its change, and a flag moves only for the room.
7. **A press on changed words, a picture or a drawing opens the card**, and so does the flag. A changed field, a comment and a whole page keep the press they had: they are there to be used.
8. **The card** says what was changed, after whose signatures and before whose, and *Signed was* and *Now* as words, after *The document says*. *Show What Was Signed* opens that version at this place.
9. **Pages put in or taken out and not yet saved hide the flags.** The places are counted in the file's pages. One flag at the foot says so and what to do: save, and they are there again.
10. **A screen reader is told of what is new once**, in one sentence however many came, and finds every flag in the strip's list with its page. F6 and the arrows go through the flags as through the plates.

## What this does not do

- **No picture of what was signed**, neither on the flag nor on the card. The words are there, and the version itself opens at the place. A picture would need the comparison's process to send pixels, which its answers do not carry
  (ADR 11437).
- The keys of ADR 11102, point 6, and the mark on the small pages.
- The confined windows, the C interface and with it the Windows window start no comparison: they show no strip, and their commands stay dimmed with the reason (ADR 11427).

## Not chosen

*A flag for each quiet change*: a form of forty fields would have forty flags that say nothing is wrong. *Counting the places over to the pages as they stand now*: possible where pages were only put in at the end, and wrong
without a word as soon as pages can be moved. *Waiting until everything is found*: a person reads page one meanwhile.
