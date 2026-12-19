# 8847 — The annotations are read together, ahead of every number `Spare` hands out after them

Session 3081. Status: **accepted, built** (`pdf-archive-convert`'s `prepare.rs`: `AnnotationReads`).
Todo 74 section 16; ADRs 8768 and 8789 (the phases before it, whose shape it follows); ADRs 1286
(the shipped CMaps), 1412 (the transcodes), 2536, 6149, 6574 (what reads the removal).

## The decision

After `PacketEdits::of`, `Prepared::of` prepared the section 6.3 removals — the forbidden
annotations, the hidden ones, the flagless ones — and then, between them and the rest of what reads
the annotations, the shipped CMaps and the transcodes, which take object numbers from `Spare`. The
extra appearance states, the automatic states and the embedded files followed those, and the
relocation by default and the held clips came some two hundred lines later still, among the pages
and attachments.

None of those eight takes a number from `Spare`: each reads the document, the plan, the report or
the removal and returns a value. They are now one struct, `AnnotationReads`, whose `of` prepares
them in the order they were prepared before, and `Prepared::of` calls it straight after
`PacketEdits::of` and destructures it there, so every later step reads the local names it read
before. The CMaps and the transcodes now come after all eight; nothing that takes a number moved
relative to anything else that does, so no object number moves. `as_pages`, read only by the
embedded files, moved with them. `Prepared::of` goes from 1 208 lines to 1 157 and keeps its
`too_many_lines` expectation.

Not taken in: the interactive form and the XFA keys, which read the form dictionary rather than an
annotation; the histories (`unselected_history`, `hover_history`), which are sentences in the
packet's history beside the other histories rather than readings; and the section 6.3.3
construction, which takes `Spare`.

## Proved unchanged

`quorra-transform archive` built from `main`'s `prepare.rs` and from the change, each arm in a
directory of its own with its own `quorra-transform-worker` (ADR 8789's trap), over the 38 pdf.js
files to 2b and 4 and the veraPDF corpus's `PDF_A-2b` (986) and `PDF_A-4` (487) directories to their
targets: 1 549 conversions, 1 165 written and 384 refused with exit 4 in every arm. All 2 714 outputs
and messages are identical once dates and identifiers are masked, and the 74 that differ raw are
the same 74 in which two runs of one build differ. Callgrind ran `convert` in process over
`rotated_freetexts.pdf`, `calrgb.pdf` and `franz_2.pdf` to 2b, five runs an arm interleaved: median
651 348 822 instructions before and 651 372 012 after (+0.004%), each arm's runs spread 0.016%.
