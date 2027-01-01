# 11651 — An attached PDF is converted and stays a file

Status: accepted, 2027-01-01. Built in `crates/pdf-archive-convert/src/attached_pdfs.rs`. Finding 3248-M04, its part inside the archive.
Clauses: ISO 19005-2 section 6.8, ISO 19005-4 section 6.9, ISO 32000-2 §7.7.4, §12.5.6.15 and §14.13. Tests: `tests/archive/attached_pdfs.rs`.

## The problem

An archive at 2b or 2u may hold an attached file that is itself PDF/A. A PDF attached to a document seldom is. The shipped profiles laid
its pages out at the end of the archive, and what was a file of its own, with a name, an outline and a text to search, was pages behind the document.

## Decision

`attached-pdf = "convert"`, at the two embedded-file rows that lay files out as pages. Before they do, each attached PDF is converted by this same
converter with the same profile, to PDF/A-2b for a part 2 target and plain PDF/A-4 for a part 4 one, and written where the original
was: same name, same place in the document, same annotation. The report and the archive's history name each, with the part and with what its conversion lost.

**Where the inner conversion refuses, the row answers as it did**: pages, then its `on-failure`. The same holds for a file that states
related files beside it (§7.11.4.2), and for one the archive would not name any more: a file whose one reference is an annotation with a flag
that hides it would leave with the annotation.

**What bounds it.** One level: the PDF's own attachments are not converted for it. 64 PDFs. Together they hold no more bytes than one stream may, what is written is
charged to the budget the derived files share, and all inner conversions share one count of decisions. There is no clock, because two machines
would then write two archives of one document.

The four profiles that lay attachments out take the key. `keep-everything` names a program for these rows and is unchanged. At PDF/A-4f the original
stays as it is, since that level admits any file.

## What was not chosen

- **The key always on.** A profile that wants the pages seen with the document has a reason, so each profile says.
- **The original kept beside the converted one.** These targets do not admit it. The command line's file beside the archive is another question and is not built here.

## Cost

The attached file's own bytes are not in the archive. A signature on it does not hold any more, and its conversion names that loss.
A PDF that refuses is converted twice, as a file and for its pages, out of the same bounds.
