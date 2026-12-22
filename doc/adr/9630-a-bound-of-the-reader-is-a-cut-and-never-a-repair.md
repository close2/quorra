# 9630 — A bound of the reader is a cut, and never a repair

Status: accepted. Session 3192. Review 3172 finding V25. Finishes what ADR 4393 left "as sites are touched"; the reading
is `doc/questions/A1746`'s. Clauses: ISO 19005-2 section 5.1, ISO 32000-2 §7.3.10, §7.7.3.2, §7.8.2, §9.10.3.

## Context

Five classes of the repair log named bounds of this reader: content, the page tree and a `/ToUnicode` past a bound, a
reference chain too deep, a scan the process had no room for. The validator mapped them to no row and printed none, so a
file read in part could be called conforming with nothing said.

## Decision

1. **The five are `BoundClass`es, split where one name held several bounds**: `syntax/reference-chain-depth`,
   `syntax/whole-file-scan-bytes`, `model/page-tree-depth` and `-nodes`, `model/content-stream-bytes`,
   `-token-bytes`, `-object-depth` and `-array-elements`, `model/inline-image-lookahead` and `-value`,
   `font/to-unicode-singles`, `-ranges` and `-operands`. Each records what was asked and the figure.
2. **An `/Encoding` CMap's four bounds are cuts too** (`font/cmap-*`); only the page report said them.
3. **A content reader keeps its cuts as it keeps its repairs**, and whoever reads a nested stream records both. The
   survey also records a form refused for its decoded size, which it used to pass over.
4. **A chain of references that returns to itself is `syntax/reference-cycle`**, the file's fault. The resolver gave
   both cases the bound's name.
5. `model/page-label-past-a-bound` stays a class with no row: a label past it is written another way, and nothing of the
   file is unread.

**A limit of zero** is written for the scan: the refusal is the process's, which names no figure.

The finding's own example, a `TJ` array of 65 537 elements, is not cut: an operator's array is read whole, and the
element bound is that of an array inside a property list. The test uses one.

Tests: `pdf-archive`'s `file_structure_rows`: `a_bound_of_the_content_reader_is_a_cut`,
`a_long_reference_chain_is_a_cut_and_a_cycle_is_not`, `a_to_unicode_past_its_bound_is_a_cut`; `pdf-syntax`'s
`hostile_shapes`; `pdf-model`'s `hostile_budgets`; conformance's `every_bound_is_read_by_the_validator_as_not_fully_read`.
