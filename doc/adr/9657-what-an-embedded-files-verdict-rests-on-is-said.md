# 9657 — What an embedded file's verdict rests on is said

Status: accepted. Session 3196. Review 3172 findings V21 and V22. Clause: ISO 32000-2 §7.11.4.2; ISO 19005-2 section 6.8; ISO 19005-4 section 6.9.

**An embedded report's cuts are the enclosing document's** (V21). The row read the inner report's failures and dropped
its cuts, so a file read in part counted as conforming. Each cut is recorded again with its own bound and figures, at the
embedded file stream. Past two levels of embedding nothing was run and nothing said; that is now the cut
`archive/embedded-document-depth`.

**A file that declares part 1 is noted.** Both parts admit it and this validator does not hold part 1
(`doc/questions/A17`), so the row passes it on its word. A cut would be wrong, since no bound was reached, and a failure
would be a claim nobody made. The row's judgement carries a note, which is printed whether the row is met or failed. A
note was about an erratum's issue number; that number is now optional, `null` in the JSON report.

**A related file is an embedded file** (V22). §7.11.4.2 makes the second element of each pair of an `/RF` array an
embedded file stream. Each is judged as an `/EF` stream is, and named under `RF`. The converter's answer is the row's
own: the specification's files are removed where that loss is authorised. It removes the conforming main file with a
failing related one. Removing only the pair would lose less and is not built.

Tests: `pdf-archive`'s `interaction_document_rows::an_embedded_file_not_judged_whole_is_said_to_be` and
`a_related_file_is_held_to_the_embedded_files_rule`; `pdf-archive-convert`'s
`archive_described_metadata::a_related_file_that_does_not_conform_leaves_only_where_that_is_authorised`.
