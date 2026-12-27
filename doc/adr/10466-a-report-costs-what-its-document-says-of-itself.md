# 10466 — A report costs what its document says of itself

Status: accepted. Session 3383. Findings 3382-C01, 3387-C01 and C03. Clauses: ISO 32000-2 §7.5.5,
§7.5.6, §12.8.6, §F.3.4, Tables 225 and 263. Amends ADRs 10232, 10384 and 10439.

## Context

Every window asks for a document's report by itself, right after page one. ADR 10439 had that report read the whole file for revisions
that the cross-reference chain passes by, whether or not anything was signed, and an unsigned document's report was made on the thread
that draws. `CLAUDE.md` principle 2 has a 500-page document reach its first page no slower than a 5-page one; a window that then stands
still for as long as its file is long has not kept to it.

## Decision

1. **A file that names no signature is looked through only where it shows that it holds a revision its chain does not come to.** What
   shows it:
   - the chain names a section and does not reach it, or the table was rebuilt by scanning, which the parser met;
   - the document says that it is signed and no signature is found by what says it: an entry of `/Perms` (Table 263), or bit 2 of the
     form's `/SigFlags` (Table 225). The catalog names a signature by reference, so an update that writes only the signature's object
     takes it out and leaves the catalog as it stood;
   - a `startxref` with the offset of a section that the chain does not know (§7.5.5) stands in the last 2 KiB of the file, or in the
     2 KiB before the newest section, or in those before an object by which a document names its signatures: the catalog, `/Perms`
     and what it names, the form, and the signature fields that the form lists itself, 24 places at the most.
   **A file that names a signature is looked through whatever it shows.** Its report is made beside the window as it is, and digests
   every octet signed.
2. **The chain's own earlier revisions are read where it has any**: a section that `/Prev` leads to and that stands before the one
   naming it (§7.5.6). A linearised file's two sections are one revision's.
3. **Either is read beside the document**, on the thread ADR 10232 has for a signed one. Until it lands nothing is said, since nothing
   says that the document was signed. A document with neither has its report made where it is asked for, as before.
4. **Once, and bounded.** What the earlier revisions name is a function of the file, so it is kept beside the document and a change of
   the reader's trust does not look again. The last 256 MiB are looked through; past them the report says that a signature may be missing.

An unsigned file of one revision is so asked for at most 48 KiB more than its report needs, and mostly 6, next to what opening it read,
whatever its length.

## Not chosen

*Looking through every file, beside the document.* It would still read a gigabyte from a slow disk after each open, for a page turn to
wait behind, and almost no file has anything to find.

*Looking only where a person opens the signatures.* That a certification was taken out is what a person has to be told in order to ask.
What they open (`Query::Signatures`) asks the same kept answer, so the two lists agree.

*A trailer without `/Prev`, or an `/ID` whose halves differ, as a sign.* The first is every file of one revision, and the second is
every file a program has saved twice.

## Consequences

An update made to hide a revision can keep clear of the signs: one that leaves the document naming no signature at all, and has 2 KiB of
anything before each object it wrote for that. Telling that file from one of a single revision takes reading every octet of every file,
and where no other signature stands the same hand could write the document anew and leave no trace. The report is no promise that a file
was never signed, and nothing in it says so.

A title names the check only where the person was told of one (`Viewer::checks_signatures`). A host that answers in turns waits for every
report still to be said (`Viewer::report_waits`).

Tests: `viewer-core`'s `report_beside_the_document::an_unsigned_files_report_reads_no_more_of_a_longer_file` counts the octets read;
`notes::tests::a_certification_behind_an_update_that_leads_back_to_nothing_is_reported`,
`::a_signature_taken_out_beside_the_catalog_is_reported` and `::a_certification_taken_out_behind_an_approval_is_reported`;
`pdf-signature`'s `signature::earlier_tests` for the bounds.
