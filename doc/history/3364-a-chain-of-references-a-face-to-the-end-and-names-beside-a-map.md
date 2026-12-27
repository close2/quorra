# 3364 — A chain of references, a face asked for to the end, and names beside a map

2026-12-26, `pdf-viewer-lane5`, `round-3364` at `eec0f36d7`. ADRs [10388](../adr/10388-the-converter-makes-every-reference-name-the-object-that-holds-the-value.md) to
[10391](../adr/10391-a-count-is-no-word-about-a-code-the-file-says-nothing-of.md). Mends `3365-C01`, `3365-C03` and `3241-S03`.

- **A chain of references.** An object may be only a reference to another. The converter took one step in 261 places and the validator in 85. The
  converter now makes every reference name the object that holds the value, once, before anything is decided; the validator asks one helper.
- **How it is held.** One small file for each rule, converted under each of the eight shipped profiles as it is and with every reference a chain. Before,
  67 to 84 of 174 came out otherwise, and the validator judged 71 otherwise. The same comparison over 4127 files the two crates' tests build, at
  three profiles, leaves one difference: a page that prints the length of the source. One more file was not compared; its conversion did not end (below).
- **A face asked for to the end.** A font this machine draws nothing of was refused before the operator's face or the pack was asked, and five more
  steps ended the search early. Each now goes on to the last answer the profile allows. The 257th refused font no longer refuses the document.
- **Names beside a map.** A removed `/Encoding` lost its names, unsaid, where the font's own map was damaged, past a bound, or held one count that could
  not be written again. They go in beside what was read, or into the producer's own map.
- **A count that is no word of the file** no longer keeps a font from being redrawn.
- **A layer configuration** written directly in a `/Configs` array that is an object of its own is repaired like any other.
- **Found on the way, not mended.** A form of 758 bytes that invokes itself twice is drawn to the reader's nesting bound along every path. A
  conversion that takes pictures of its page ran past 80 minutes. The viewer's structure tree takes a link for the object it leads to.

**Gates.** Final tree on `eec0f36d7`, the crates changed and all that depend on them. Green (exit 0): fmt, the script engine, the fuzz check, `dotnet-check`,
the validator's corpus, text extraction, the page corpus, `raster_golden`, both archive corpora, the counted `launch_path`. Two documents moved, neither
in its outcome: `noembed-identity.pdf` and `noembed-identity-2.pdf` stay refused under `as-shown` at `fonts/font-programs-embedded`, now with the reason no picture
answers. Red, every one in a file this round did not touch: `nextest` 13 220 of 13 221, `viewer-core`'s `a_page_of_what_is_open_is_asked_for_one_way`
over `view/writing.rs`; conformance 599 of 602, the repair census (`numbering.rs`, `xref.rs`), an uncited quotation in `what_an_added_page_is.rs` (`6d87f11da`)
and the teaching stamps; rustdoc, one link in `structure/hierarchy.rs`; the Windows lint and Clippy under denied warnings, `pdfua/filing.rs`,
`view/writing.rs`, `view/writing/unheld.rs`, `redact/traces.rs`, `reference_chains.rs`; all from `7809b31fc` but the quotation and `xref.rs` (`83bec5871`). The crates changed here give no warning
of their own, on Linux or for Windows. The `turn_path` gate was not run.
