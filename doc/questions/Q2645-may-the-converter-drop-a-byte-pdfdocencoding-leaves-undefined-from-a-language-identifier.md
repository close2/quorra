# Q2645 — May the converter drop a byte PDFDocEncoding leaves undefined from a language identifier?

Source: round 3145; ADRs 2066, 2067; `crates/pdf-archive/src/table/document_level.rs`
(`element_language_identifiers`, `catalog_language_identifier`), `doc/pdf-a-mitigations.md` § 10.
Status: **open** — answered when `A2645-may-the-converter-drop-a-byte-pdfdocencoding-leaves-undefined-from-a-language-identifier.md`
exists beside this file.

## What the round found

`logical-structure/element-and-property-list-language-identifiers` is the next site the archive ranking reaches at
PDF/A-2a after the ones Q2608 holds (16 documents over pdf.js and `doc/corpora`, 20 in the veraPDF corpus). Most of
its witnesses are one producer's files (`embedded_video_avi.pdf`, `fileAttachment.pdf`, `text_only_*.pdf`,
`webCapture.pdf`, `050734.pdf`): beside a valid `/Lang (<FEFF>EN-GB)` they state `/Lang (EN-GB\000)`, the tag
followed by byte 0.

The judge reads them right. ISO 32000-2 §7.9.2.2 reads a text string without the Unicode prefix through
PDFDocEncoding, and Annex D's Table D.3 assigns no character to byte 0, so the value is `EN-GB` and a byte with no
character; RFC 3066, the grammar ISO 19005-2 section 6.7.4 names, admits letters, digits and hyphens only. So the value
is not a language identifier, and every shipped profile answers the row with `discard`, which writes §14.9.2.2's
empty identifier ("the language is unknown"), or with the operator's `supply`.

## The ask

Where a `/Lang` fails only because it holds bytes Table D.3 leaves undefined, and those bytes taken out leave an RFC
3066 tag, may the converter write that tag instead of the empty identifier?

1. **Yes, named as a rewrite** (recommended). Every character the value keeps is the producer's, in the order written;
   what goes is a byte no character stands for, so no language is decided by the converter (A48's forbidden half is
   untouched). The report and `xmpMM:History` name each restated entry; a value with any other fault is answered as
   now. The screen reader keeps the language the producer stated instead of falling back on its own default.
2. No, as now: a malformed value is answered by `discard` or `supply`, whatever made it malformed.
3. Yes, but only behind a profile key, so a profile chooses between the producer's tag and the empty identifier.
