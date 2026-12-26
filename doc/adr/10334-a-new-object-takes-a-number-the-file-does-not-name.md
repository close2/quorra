# 10334 — A new object takes a number the file does not name

Status: accepted, 2026-12-26. ISO 32000-2 §7.3.10, §7.5.4, §7.5.5 (Table 15). Extends ADR 2362. Code: `crates/pdf-syntax/src/document/numbering.rs`,
`XrefTable::past_every_stated_number` in `crates/pdf-syntax/src/xref.rs`, `ViewState::next_number` in `crates/pdf-model/src/view.rs`.
Tests: the module's own, `crates/pdf-syntax/tests/update_numbering.rs`, `crates/viewer-core/tests/fresh_copy.rs`,
`crates/pdf-archive-convert/tests/archive/reader_resources.rs`.

## Context

§7.3.10 makes a reference to an undefined object a reference to null, and no error. A writer took the number after the highest one an entry, a free entry or
`/Size` states, which says nothing about the numbers the objects name. A file cut short names the objects it lost, and the first of them has the number after
the last one kept. So the first thing a person added became the lost page, the lost `/AcroForm`, or a part of the page's content: an annotation's
appearance was drawn as the producer's text (3350-C01).

## Decision

**A new number is above every number the file defines, frees, states by `/Size` or names by a reference.** The names are read once for each document, at the
first number asked for: the tokens of every object found by its header, whole or damaged, of every object stream, and of the trailer. No object is built.

**Which files are searched.** Every file whose table was rebuilt or whose `/Size` is not past what its sections state, and every file up to 1 MiB whatever its table
says. A longer file with a sound table is trusted at its `/Size`. A writer that reads the whole file anyway (the archive conversion, the redactor, the
transforms' updates) searches at any length.

**What it costs.** Measured in a release build over 214 documents, the best of three on a loaded machine: 154 ms on ISO 32000-2's own file (19 MB,
101 318 objects), 226 ms on the older edition's, and at most 42 ms on one of 1 MiB or less. It is paid at the first edit and never at an open.
Of the 170 or so longer than 1 MiB, none names a number past its `/Size`. Of the 919 pdf.js test files that open on a sound table, 65 do, nearly all of them
short files cut down by hand, which is why the short ones are searched.

**What bounds a hostile name.** One reference to `8388607 0 R` may not push the numbers past what a table holds (`MAX_XREF_ENTRIES`). The number is the first with a
million unnamed after it. Where the file leaves no such row at the end, it is the first of a row that is free further down. The object streams are decoded up to
the budget a recovery has; where that ends the search, a million numbers are left out as well.

**The cross-reference stream of an update is an object too** (§7.5.8), and takes its number by the same rule.

**Split, merge and optimise need none of it.** They number the whole output, and a reference to an undefined object is written there as null.

## What is left

A file longer than 1 MiB with a sound table and a `/Size` that is right about what it defines may name a number past it. An addition can then take that number. No
such file is known. Searching it would cost the first note on a large file up to a quarter of a second.

## Rejected

- Mending each reference instead: the producer's objects would be written again for every note.
- Always starting far out. `/Size` would say a million, and the reader of a classic table reads an entry for each number stated.
