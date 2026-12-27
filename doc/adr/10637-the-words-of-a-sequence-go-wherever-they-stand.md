# 10637 — The words of a sequence go wherever they stand

Status: accepted. Session 3420. Review 3418's C04. Clauses: ISO 32000-2 §14.6.2, §14.9.3 to §14.9.5, §7.8.2, §12.5.6.23. Extends ADR 3725.
Code: `redact/marked.rs`, `redact.rs` (`run_stream_operators`).

## Context

`BDC` takes two operands, the last two before it. In `/Span << /ActualText (…) >> 5 BDC` the list is an operand too many, no reader has a use
for it, and the words in it stayed in the file when the region took what the sequence showed.

## Decision

1. **Everything that stands before `BDC` or `BMC` is asked.** Each dictionary there loses `/ActualText`, `/Alt` and `/E`, at any depth. A
   string or an array that stands there by itself is written as `0`. This is done where the removal took something of the sequence, as before.
2. **A name there may be the list's.** Where the operands are not the two there should be, each name is looked up in `/Properties`, and a
   list with one of the three entries refuses the page, as a list in its right place does.
3. **`true`, `false` and `null` are operands.** The removal's walk took them for operators and forgot what stood before them, while the
   interpreter does not (ADR 2759).

## What it costs

The file loses bytes that no reader reads. What stands before other operators, and in comments, is not asked about (finding 3420-N02).
