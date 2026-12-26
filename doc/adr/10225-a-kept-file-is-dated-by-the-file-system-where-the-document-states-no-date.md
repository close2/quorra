# 10225 — A kept file is dated by the file system where the document states no date

> **Amended by ADR 10286**: the document's own date is taken wherever it can be read, and "states no modification date" is said of a document that states none.

Status: accepted, 2026-12-25. Context: ISO 32000-2 §7.11.4.1 (Table 45) and §14.13.2; ADRs 2820, 9166, 9431, 9447, 9471, 9487; finding 3233-S02. Amends
ADR 2820. Code: `crates/pdf-archive-convert/src/attach.rs`, `crates/pdf-transform/src/confined.rs`. Tests:
`tests/archive/a_destination_profile_drawn_through.rs`, `crates/pdf-transform/src/confined.rs`.

## The question

PDF/A-4f and 4e hold a file unchanged, and several mitigations keep what they take out of a document as such a file: a packet, a form's XFA, a
transfer function, the signed original. Table 45 requires a `/ModDate` of an associated file, and §14.13.2 makes it "the latest modification date of
the source file". Any document may state no date. The document then lost the mitigation, and most profiles refused it.

A date nobody can defend is not invented. So whose date can be defended?

## The mitigations

| | the date | what it costs |
|---|---|---|
| 1 | the document's `/ModDate`, then its `xmp:ModifyDate` (ADR 9487) | nothing; the document says it |
| 2 | when the file system says the source was last written | nothing of the document; the date can be that of a copy or a download |
| 3 | the document's `/CreationDate` | says a creation was a modification, and a later change is denied |
| 4 | the instant of the conversion | denies that the document is older; the history states that instant already, as what it is |
| 5 | a date the operator names | nothing; somebody has to know it |
| 6 | attach nothing and take the row's next step | what the file would have kept |

## Decision

**2 follows 1, in every profile.** It is the clause's own subject: the source of the kept bytes is the file being converted, and the file system
is who says when it was last modified. It is a statement somebody made, it can be checked against the file, and it takes nothing from the
document, so no profile has a reason to prefer a refusal and there is no key for it. The file's `xmpMM:History` and the report say that the
date is the file system's, because the document states none.

6 stays the answer where no file system was asked: bytes from memory, or a file system that keeps no such time. 5 is not built: `touch`
gives the operator the same. 3 and 4 are not taken, because each would state a thing of the document that is not known to be true.

## How it gets there

`ArchivePlan::source_modified` carries it, so a conversion stays a function of what it is handed (ADR 2306). The command line's confined worker
may not ask the file system anything about a file; it asks its broker, which answers for the documents the command line names and for nothing
else, in whole seconds.
