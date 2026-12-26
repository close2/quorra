# 10466 — A report costs what its document says of itself

Status: accepted. Session 3383. Finding 3382-C01. Clauses: ISO 32000-2 §7.5.5, §7.5.6, §F.3.4. Amends ADRs 10232, 10384 and 10439.

## Context

Every window asks for a document's report by itself, right after page one. ADR 10439 had that report read the whole file for revisions
that the cross-reference chain passes by, whether or not anything was signed, and an unsigned document's report was made on the thread
that draws. `CLAUDE.md` principle 2 has a 500-page document reach its first page no slower than a 5-page one; a window that then stands
still for as long as its file is long has not kept to it.

## Decision

1. **A file is looked through only where it shows that it holds a revision its chain does not come to.** What shows it:
   - the chain names a section and does not reach it, or the table was rebuilt by scanning, which the parser met;
   - a `startxref` with the offset of a section that the chain does not know (§7.5.5) stands in the last 2 KiB of the file, or in the
     2 KiB before the newest section, or in those before the catalog. An update that takes a certification out writes a catalog, so the
     end of the revision before it stands in front of one of the three, unless the update is long and wrote the catalog late.
2. **The chain's own earlier revisions are read where it has any**: a section that `/Prev` leads to and that stands before the one
   naming it (§7.5.6). A linearised file's two sections are one revision's.
3. **Either is read beside the document**, on the thread ADR 10232 has for a signed one. Until it lands nothing is said, since nothing
   says that the document was signed. A document with neither has its report made where it is asked for, as before.
4. **Once, and bounded.** What the earlier revisions name is a function of the file, so it is kept beside the document and a change of
   the reader's trust does not look again. The last 256 MiB are looked through; past them the report says that a signature may be missing.

An unsigned file of one revision is so asked for at most 6 KiB more than its report needs, next to what opening it read, whatever its
length.

## Not chosen

*Looking through every file, beside the document.* It would still read a gigabyte from a slow disk after each open, for a page turn to
wait behind, and almost no file has anything to find.

*Looking only where a person opens the signatures.* That a certification was taken out is what a person has to be told in order to ask.
What they open (`Query::Signatures`) asks the same kept answer, so the two lists agree.

*A trailer without `/Prev`, or an `/ID` whose halves differ, as a sign.* The first is every file of one revision, and the second is
every file a program has saved twice.

## Consequences

An update made to hide a revision can keep clear of the signs: padding before a catalog that it writes last is enough. Telling that file
from one of a single revision takes reading every octet of every file, and the same hand could write the document anew and leave no
trace. The report is no promise that a file was never signed, and nothing in it says so.

`quorra`'s title says "signatures not checked yet" for such a document too while its report is made (`Viewer::report_waits`).

Tests: `viewer-core`'s `report_beside_the_document::an_unsigned_files_report_reads_no_more_of_a_longer_file` counts the octets read;
`notes::tests::a_certification_behind_an_update_that_leads_back_to_nothing_is_reported`.
