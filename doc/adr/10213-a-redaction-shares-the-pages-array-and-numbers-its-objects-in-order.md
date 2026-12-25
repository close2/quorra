# 10213 — A redaction shares the page's array and numbers its objects in order

Status: accepted. Session 3327. Answers 3284-C11 of
[review 3284](../reviews/3284-one-reader-for-the-signed-revision-audit.md).
Code: `ParentTree` in `crates/pdf-model/src/structure.rs`; `taken_reading` in
`crates/pdf-transform/src/redact/annotations.rs`; `written` in `redact/traces.rs`; `clear_images` in `redact.rs`.
Clauses: ISO 32000-2 §12.5.6.23, §14.7.5.4.

## What was found

A redaction interprets each annotation of a page alone (ADR 9975). The finding named two things read again each time.

- **The fonts were shared already**, by one cache for the page's annotations. It is counted now: fifty annotations in one
  font load it once.
- **The structure was not.** The structure tree's root is one lookup. The page's own array under §14.7.5.4, an entry for each
  marked-content sequence, was copied each time. A thousand annotations on a page of 20 000 sequences took 255 ms, and
  76 ms on one of 1 000.

## Decision

**The array is the document's, held by reference.** A parsed array is already shared by all who hold it, so reading it is
one count and the number of sequences no longer matters. There is no cache to keep, and a page that is only drawn
gains the same.

**Nothing can survive a redaction through either.** A document does not change once it is open, and the array is
only read. The font cache is made for one reading of one page and dropped with it. What leaves that reading is which
annotations go, the words to look for elsewhere, and a count. No font and no array is written from it.

**One document gives one file.** The comparison of whole outputs could not be made at first: one program wrote two
files from one document. The elements a removal emptied and the images it cleared were numbered in the order of a
hashed set, which changes with every run. They are numbered in the order of the tree and of the source's object
numbers.

## The comparison

400 held files, 189 of them tagged, were given two `/Redact` regions on up to two pages, the first over an annotation.
Each was redacted with the array copied and with it shared, both with the numbering in order. All 400 outputs and
all 400 reports are the same to the byte.

## What stays

A font larger than the whole of the font cache, 4 MiB, is not kept by it, and is loaded for each annotation that shows
it. That bound is the cache's own and holds wherever a page is drawn.
