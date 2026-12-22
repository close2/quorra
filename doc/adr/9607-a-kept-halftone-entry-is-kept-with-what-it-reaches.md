# 9607 — A kept halftone entry is kept with what it reaches

Status: accepted. Session 3188. Amends ADR 9447 and ADR 2693. Answers review 3185's L01. Clauses: ISO 32000-2
§7.3.10, §10.6.5.1. Code: `file_for` in `crates/pdf-archive-convert/src/halftones.rs`, `graphics_entry` in
`crates/pdf-archive-convert/src/statement.rs`.

## Context

An entry's value may be an indirect reference. A halftone stating `/HalftoneName 7 0 R` had its name removed, and
the file that keeps the name held the text `7 0 R`, the history record "a value that is neither a string nor a
name", and the statement page the reference again. The report said the name was kept. In a file of its own, and
in an archive whose objects are numbered afresh, `7 0 R` names nothing.

## Decision

1. **The name row's file is written as the other two rows' are**: the entry as stated, then every object it
   reaches. A name written directly gives the file ADR 9447 describes, byte for byte.
2. **The history record names the halftone by the resolved value.**
3. **The statement page states a removed entry the same way**, for each row whose entry goes. The row whose `HT`
   is written `Default` still states the reference: what it reaches is a screen's data, which its own file holds.
4. **Names past the file's bound are not removed**, in words of their own.

## Consequences

One reader of kept entries instead of two. A statement page whose removed entry reaches more than the page's
64 KiB of text is refused, as one stating it directly was.
