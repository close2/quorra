# 10279 — A character a part 4 map leaves out is a loss that is said

Status: accepted, 2026-12-26. Context: ISO 19005-4 section 6.2.10.7, ISO 32000-2 §9.10.2 and §9.10.3; ADRs 10021, 10150, 10218, 10278; review
3340, finding C01. Extends ADR 10021 to part 4. Code: `crates/pdf-archive-convert/src/to_unicode/unknown.rs`, `to_unicode.rs`,
`prepare.rs`, `report.rs`. Tests: `tests/archive/maps_written_again.rs`.

> **Extended by ADR 10302 to an encoding given and a font redrawn**.

## The question

Part 4 only recommends a character for each code, so a map there leaves a code out where the file states none, and loses nothing by it. One
kind of code is different: one past the last a range defines, which this reader counts on to. Where the written map cannot keep the count
(ADR 10278), text that was found in the source is not found in the archive.

## Decision

1. **It is the loss `unknown-character`, at part 4 as at part 2.** The profile's rule for that loss is asked, and a profile that does not
   take it stops the document.
2. **The report, its JSON and the statement page name the font and how many of its shown codes**, and say that the map leaves them out
   (`left_out`) where part 2's holds U+FFFD.
3. **The file's own history names it too.** ADR 10021 writes no entry for part 2, because the map says U+FFFD at each such code. A code
   that is left out says nothing, so the reason does not hold here. A packet that takes no entry does not stop the document; the
   report names the rewrite as one the history does not (ADR 9818).
4. **Only what was read is counted.** A code no source named and no range counted on to was unknown before and is no loss. Neither is a
   code shown only under an `/ActualText` (ADR 10150), nor one whose character a glyph's name or the font program gives.

## Not taken

- **U+FFFD in a part 4 map.** The clause lets the code be left out, and the note beside the rule asks a map to hold no placeholder.
