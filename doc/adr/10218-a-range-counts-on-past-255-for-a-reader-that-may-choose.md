# 10218 — A range counts on past 255 for a reader that may choose

> **Amended by ADR 10278**: a map written again keeps the count. The example range below, `<2338> <23FC> <B204>`, ends at U+B2C8 and passes
> no bound; `<251E> <25C6> <B2C8>`, from `bug1627427_reduced.pdf`, passes U+B2FF.

Status: accepted, 2026-12-25. Context: ISO 32000-2 §9.10.2 and §9.10.3; ADRs 8799, 10001, 10098; `doc/questions/A2586`.
Amends ADR 8799 for text extraction. Code: `crates/pdf-font/src/tounicode.rs`, `loading/codes.rs`, `loading/substitution.rs`,
`crates/pdf-model/src/type3.rs`. Tests: `crates/pdf-model/tests/text_ranges_past_255.rs`.

## The question

§9.10.3 defines what a `bfrange` with one destination string means while the last byte of the destination stays at or below 255.
Of the codes past that it says "otherwise, the result of mapping is undefined". ADR 8799 stopped the range there, so such a code read
back as nothing. Producers of Korean files write such ranges, `<2338> <23FC> <B204>` for one, and count on. Two corpus files lost
words by it, and `text_extraction` was red on `main` from that change on.

## Decision

The codes past the bound keep having no character *of the file's*. §9.10.2 ends with what a processor may do then: where its methods
give no character, it may choose one. **A reader of text chooses the character the range counts on to**, one scalar value for one code,
where that is a scalar value. It is asked after every source that states a character, and before the code's own number.

The two answers stay apart in the type. `ToUnicode::append` and `ToUnicode::states` answer as before, so the PDF/A checker still holds
such a code to map to nothing (A2586), and the converter does not write the choice into an archive's map, where it would read as the
producer's word (ADR 10001). `append_carried` and `carried_char` answer for the window, for a search and for a face that stands in for one
the file does not embed, which is asked for a glyph by character.

## Not taken

- **Carrying the byte into the next one as the defined meaning.** The clause says the result is undefined.
- **Leaving the code empty.** The clause permits it. A search for a word the page shows then fails.

## What it changes

The word-box check judges 13 more documents than its floor was set by, none of them by this change alone: words that ran together stand
apart since ADRs 7822 and 7823. Both floors are raised to what is counted, with the reason above each.
