# 3441 — What stays of a word is said with the place

2026-12-27, `pdf-viewer-audit3441`, `round-3441` at `2bd687d66`. A reading-and-fixing round on review 3440, for a build round to gate.

- **C01, C04 and C08, held.** Each word that tells something is looked for, in one table, so the search costs the length of the text. Names are
  asked too. One part of C08 is refuted: an inline picture that is cut never kept an entry beyond Table 91, because the scan leaves it out
  ([ADR 10698](../adr/10698-the-words-of-what-was-marked-are-looked-for.md)).
- **C02, held.** Rectangles are passed over only where neither their grid, their widths and gaps, nor their colours and pictures say anything
  ([ADR 10699](../adr/10699-places-that-tell-nobody-anything.md)).
- **C03, held.** An attachment that spells its words otherwise is read where one character stands for another, and named where it takes a
  reader of its own ([ADR 10700](../adr/10700-an-attachment-that-spells-its-words-otherwise.md)).
- **C05, C06, C07 and C13, held.** A cut picture is charged by what is written, asked once whether it is plain, says that it is less smooth,
  and loses the bytes past its samples ([ADR 10701](../adr/10701-a-cut-picture-is-charged-by-what-is-written.md)).
- **C09 to C12, held.** Stand-ins in the shape of a character, the other separations of a page, one line for many pages, and point data by the
  form's box ([ADR 10702](../adr/10702-stand-ins-and-sources-are-named-once.md)).
- **C14.** The rules without a test have one.
- **Question.** None; Q2933 and ADR 10703 are unused.
- **Left.** The search for a field's value in scripts still asks for the whole value, each value of each script: a find refuses the file.
- **Stale for a reader.** Stage 1 of *How text is selected and copied* reads `redact.rs`.

**Gates.** In the shared slot, on `2bd687d66` with the draft. `pdf-transform`: 144 library tests passed; `redact` 197, `redaction_says_what_stays`
57, `redaction_walk_state` 43, `redaction_leaves_no_trace` 21, `redaction_is_removal` 7, `hostile_redaction` 6,
`redaction_projection_spec_audit` 3, `redaction_reads_arrays_as_the_page` 3 and `inline_images_redaction_audit` 2 passed, 0 failed. Before the mend
10 tests of `redaction_says_what_stays` and 3 of the library failed. Clippy over the library and the changed file of tests, warnings
refused: exit 0. Not run: the raster gate, the full suite, the clause and quotation tests.
