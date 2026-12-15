# 7776 — Rich text is fuzzed through a document, not through a seam

Session 2946. Status: **accepted**. Answers 2366-Z02. Context: ISO 32000-2 Table 228 and Table 177,
which hand rich text to XFA 3.3; `pdf_model::rich_text` (private); `fuzz/fuzz_targets/variable_text.rs`.

## Decision

The finding offered a `#[doc(hidden)] pub` seam or a document. **A document**: the module stays
private, the fuzzer reaches it by the routes a file does, and no public item exists only for a
harness (principle 4). `rich_text` writes the input, split at its first NUL, as a multi-line rich
text field's `/V` (a value that is itself markup is drawn as rich text, ADR 1197) and `/DS`, and as
a free text annotation's `/RC` and `/DS`, neither with an appearance stream, and interprets the page.
Hexadecimal strings keep the bytes from closing the dictionary around them.

The finding's second property — the laid-out runs' characters a subsequence of the markup's text —
needs the layout's runs, which only the seam would hand out; it is not asserted, and the record
says so. Seeds: `fuzz/seed_rich_text.py` writes the markup and the `/DS` strings
`crates/pdf-model/tests/rich_text.rs` states, alone and paired.
