# 7077 — An embedded PDF/A file is judged by the parts its container admits

Session 2859. Status: **accepted**, built in `crates/pdf-archive/src/table/document_level.rs` (`admitted`,
`judge_embedded`), the part read by `declared_part` in `crates/pdf-archive/src/table/metadata.rs`; the converter's
in-place rejudging (`InPlace::holder` in `crates/pdf-archive-convert/src/sites.rs`) now passes the target. Context:
ADR 2278 (a file declaring no part fails), ADR 5614 (the verdict memo), ADR 3847 (in-place specifications),
`doc/questions/A17` (part 1 is not a target) and `A60` (part 3 is not held). Clauses: ISO 19005-2 sections 6.8 and
6.6.4; ISO 19005-4 sections 6.9 and 6.7.3. ISO 19005 is cited and paraphrased (`doc/third-party-data.md`).

## The question

`embedded-files/embedded-file-is-itself-pdfa` held an embedded PDF to whichever part it declared, so a PDF/A-4 file
inside a PDF/A-2 document was held to part 4 and passed. The row's own comment called the part list unimplemented.
Round 2853's converter wrote 22 PDF/A-2b files with embedded PDF/A-4 files; veraPDF failed 11 of them on 6.8 alone.

## The reading

- Part 2 section 6.8 lets a file specification carry `/EF`, and a name dictionary `/EmbeddedFiles`, on the condition
  that the embedded file complies with ISO 19005-1 or with part 2. Part 4 section 6.9 requires every embedded file
  to conform with part 1, 2 or 4. Part 3 is on neither list.
- Each part requires a conforming file to state its own part number (part 2 section 6.6.4, part 4 section 6.7.3).
  A file whose `pdfaid:part` names a part off the container's list therefore conforms to no part on it: the
  verdict follows from the part number alone, without holding the file to anything else.
- A file on the list is held to its own part as before; part 1, on both lists, is still passed over (A17); a file
  naming no part still fails (ADR 2278).

## What changed

- The verdict is a function of the enclosing part too, so the memo key is (stream, depth, part).
- `pdf_archive::table::embedded_file_fails` takes the target, and the converter passes the report's.
- Part 3's own section 6.8 is not read: the text is not held (A60), and part 3 is not a target.

## The converter

Nothing new: the converter already answers this row by taking out the failing embedded file and naming the loss,
and a file it had passed it now takes out the same way.

## Evidence

Run on round 2853's 22 outputs at 2b: 11 conform, 11 fail on this row alone, the same 11 veraPDF fails on 6.8.
That agreement raises confidence in the reading; it does not define it (principle 5).
