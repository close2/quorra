# 9814 — A language tag beside bytes with no character keeps its language

Status: accepted, 2026-12-23; the built parts are `crates/pdf-archive-convert/src/languages.rs` (`producers_tag`,
`Restated::costs_nothing`) and `src/lib.rs` (`decided_by_the_file`).
Context: `doc/questions/A2645` (the owner, 2026-12-22: "agreed" to option 1); ADRs 2066, 2067, 9278;
`doc/questions/A48`; ISO 32000-2 §7.9.2.2, Table D.3, §14.9.2.2; ISO 19005-2 section 6.7.4.

## The question

One producer's files state `/Lang (EN-GB\000)` beside a valid `EN-GB`. Without a Unicode prefix the
value is read through `PDFDocEncoding`, and Table D.3 gives byte 0 no character, so the value is no
language identifier. Every profile called the language unknown or stopped, over a byte nobody reads.

## Decision

1. **Such a value is written as its tag** when three things hold: it has no Unicode prefix, it holds at
   least one byte the table leaves undefined, and what is left is a tag by RFC 3066, the grammar ISO
   19005-2 names. A value with any other fault keeps its answer, and so does a Unicode string, whose
   U+0000 *is* a character.
2. **It is no loss.** Every character kept is the producer's, in its order. The row is decided as
   `Mechanical` before any configured answer where every entry it failed at is such a value, so it
   converts under every profile, `refuse-any-loss` with them. Option 3's profile key is not built.
3. **One row, mixed entries.** The answer is per entry: the good tags stay, and the row costs
   `language-identifier` only for the others. An operator's `supply` is written over the others alone.
4. **It is said twice.** The report names each entry with the bytes left out; `xmpMM:History` names each
   tag with its number of entries, and names the loss only where one was taken. A packet that takes no
   entry does not stop the rewrite where every entry keeps its tag (ADR 9818).

## What this changes

`keep-everything` and `no-data-loss`, whose `language = ""` stops, now convert these files at PDF/A-2a, as
do `refuse-any-loss` and, for an element's or a span's value, `only-metadata-loss`. `at-least-a-scan`,
`as-shown` and `state-every-loss` converted them and now keep the language.
