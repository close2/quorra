# 3342 — A kept file's date, and the converter's findings judged again

2026-12-26, `pdf-viewer-lane5`, `round-3342` off `2a718e0fa`. ADRs 10286 to 10289.

- **A date the document states is kept for what it says** (ADR 10286, `3340-C03`). A fraction of a second is left behind and a missing time zone
  is read as §7.9.4 reads it; the report and the history say so. A `/ModDate` nobody can read no longer hides the packet's date. Where neither
  can be read, both are quoted and the file system's date stands. "States no modification date" is written only of a source that states none.
- **A malformed `/ModDate` is not interpreted** (A48), though its form may be the packet's: what it meant is not defined.
- **The file inside an envelope is dated** (ADR 10287, `3340-C04`) by its file system, as Table 45 requires of an associated file. The entry and the
  report state it. The page does not: the ratified boundary closes the list of what that page says, and Q2841 asks the owner.
- **The findings of 3290, 3292, 3296, 3309, 3319 and 3330 were judged on this base** by reading the code each names. All are mended; two
  had something left standing beside the mend, and both parts are mended here. The other half of `3330-C04` is `3340-C01`, which rounds 3339 and
  3341 hold.
- **A picture nobody asked for is said to be unasked** (ADR 10288). Where the count of decisions ended first, the refusal said that no picture
  answers the row, or said nothing.
- **A character the file names is not counted as nameless for its size** (ADR 10289). Text at a size of nothing is unseen, and a replacement over
  more than a hundred ems is laid like any other.
- **The walk compares widths at every generation.** `archive_corpus` asked each object number at generation 0, so a font defined at another was
  never compared (found by round 3346). It asks `Document::defined_id` now, as does the one place of `archive_held_face_corpus` that did the same.
- **Each new test was seen red** with its mend switched off, and no other test failed with it.
- **Not taken.** `fenced/staying.rs` says of an appearance state past its bound on states followed that it "held a fault too", where nobody looked.

**Gates.** fmt, clippy with every target, rustdoc, bins, the Windows lint, the engine run, fuzz, `corpus`, `archive_corpus`, `archive_held_face_corpus`
and `tools/dotnet-check.sh`: exit 0. Nextest over the converter, the crates above it, `pdf-archive` and `conformance`, on software Vulkan: exit 100, 6110 of
6112 passed; the two are the teaching stamps and this record before it had this paragraph. Conformance exit 100 on the teaching stamps alone: every stage
of `how-a-document-becomes-pdfa.md` was stale on the base, as were the other walks named, so none was stamped here. `fixed_documents` exit 101 on the
five documents round 3336 re-centres, and on no other. The two walk tests were edited between the script's stages, at 3346's finding: fmt, clippy of the
converter, the Windows lint, conformance, nextest of the two test binaries and every walk ran after that edit; rustdoc and the full nextest ran before it.
Against 3334's walk `archive_corpus` differs by one document written, `recursiveCompositGlyf.pdf`, which is 3328's mend. `records` alone exits 0. Owed for
the marker: the device tests of the viewer crates on the card.
