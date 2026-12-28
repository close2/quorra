# 3409 — The readable part of a map is kept

2026-12-27, `pdf-viewer-audit3409`, `round-3409` at `f70d0fdbc`. A reading-and-fixing round over
[review 3408](../reviews/3408-chains-inks-and-signed-changes-audit.md) and what round 3395 left.

- **3408-C01, C03, 3395-N02.** A producer's `/ToUnicode` that was not read whole refuses no file. What was read is written, the producer's
  map stays where it can, a code nothing names is U+FFFD, and the report says which part was not read. One reader of a chain of maps
  (`to_unicode/chain.rs`) serves every route and reads a chain once for a file. ADRs 10514 and 10390.
- **3408-C05, 3395-N04.** The source written whole is read back like the update is, and what the source's judgement names is named by the
  copy's numbers. Found beside it: an `/Info` that the trailer reaches through a link was lost in the copy. ADR 10388.
- **3408-C02.** A newer writing that does not parse is known as damaged whatever kind of object it is, and an object stream with it. ADR 10499.
- **3408-C06.** The report says whose profile stands in the place of an unread one, and when the marks decided its family. ADRs 10527 and 10528.
- **3408-C04.** What an intent decides of a space is remembered beside the space. ADR 10523.
- **3395-N01.** A character only counted on to is asked as the loss `unknown-character` at the two rows that name glyphs. Three profiles take it.
- **3395-N03.** A font shown only in mode 3, drawn from a face of the machine, is described by the shipped face of its family.
- **3395-N06.** The codes a map written again leaves out are not left to the names of the `Type1` encoding.
- **For round 3392.** The hunks in `prepare.rs` and `sites.rs`, which are that round's files, are a patch of their own.
- **Question.** None. ADRs 10586 to 10593 and Q2904 are unused.

**Gates.** None ran, because the brief gives this round one compile slot and no gate. What ran by name, and what a build round has to run, is
in the round's draft notes.
On the tree that joins the waiting trains (round 3456): clippy over the workspace with warnings as errors exit 0, the Windows
lint exit 0, the fuzz targets exit 0; the tests of eighteen crates, 13 956 run, three red ones mended there and green, and the 226 of GTK that want a
display green under one. No walk ran there.
