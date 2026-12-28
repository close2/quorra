# 10626 — A character counted on to is written, under a loss of its own

Status: accepted. Session 3417. The owner's answer to `Q2839` (`A2839`: "agreed", way 1). Clauses: ISO 32000-2 §9.10.3, §9.10.2;
ISO 19005-2 section 6.2.11.7.2. Follows ADRs 10001, 10021, 10220, 10278, 10302.

## Context

§9.10.3 lets a `bfrange` give consecutive codes consecutive characters by counting in the last byte of the string, which "shall not be
incremented past 255; otherwise, the result of mapping is undefined". Producers write `<0000> <01FF> <B2F0>` all the same, and every reader, this one among them, goes
on counting: code 0100 reads as U+B3F0 in the window, in a search and in a copied text. The checker rightly says that such a code has
no character (A2586). The converter therefore wrote U+FFFD, or stopped, and a person who could search the source could not search
the archive.

## What can be done with such a code

| mitigation | what is lost |
|---|---|
| write the character counted on to | the archive states as the file's what this reader worked out. Where the producer meant another character, the text says a wrong one; nothing drawn changes |
| write U+FFFD | the code reads as "unknown": it can no longer be searched or copied |
| keep the page as a picture with text beneath | the page's content; the text beneath meets the same question |
| leave the code out of the map | not at Level U or A, which ask a character of each; elsewhere the same as U+FFFD without a word |
| stop | the archive |

## Decision

1. The first has a loss of its own, `counted-character`. The report and `xmpMM:History` name the font, how many of its codes were given
   such a character, and how many it shows.
2. Every shipped profile takes it but `refuse-any-loss`, which stops. A configuration can state `unknown-character` in its place, or `stop`.
3. Where neither is accepted the refusal names `counted-character`, the one that keeps more.
4. **One function answers for every way text goes into an archive** (`to_unicode::unknown::Counting::writes`): the map written again,
   the map beside a stated encoding, the map of a font drawn again, the text beneath a picture. None of them can say "only counted on
   to" by itself.
5. The checker is unchanged. A mapping in the archive states the character for that code outright, so the archive conforms by
   the same reading by which its source does not.
6. At Level A a private-use character still asks for a replacement text, counted on to or not.

## Not chosen

*Counting such a character as the file's.* The reader's arithmetic is right in most files and proved in none.

## Consequences

`Losses` grew to 128 bits. ADR 10021's rule stands for a code nothing gives a character.

Tests: `tests/archive/counted_characters.rs`; `maps_written_again.rs`, `characters_of_a_given_encoding.rs`.
