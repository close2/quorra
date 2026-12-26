# 10286 — A date a document states is kept for what it says

Status: accepted, 2026-12-26. Context: ISO 32000-2 §7.9.4 with Issue #251, §7.11.4.1 (Table 45), §14.3.3 (Table 349) and §14.13.2; ISO 16684-1's Date;
ADRs 2820, 4145, 9487, 10225; finding 3340-C03. Amends ADRs 9487 and 10225. Code: `crates/pdf-archive-convert/src/attach/dated.rs`. Tests:
`tests/archive/the_date_of_a_kept_file.rs`, `a_packet_date_nobody_can_read_does_not_date_a_kept_file` in `tests/archive.rs`.

## The question

A file kept in the archive carries the document's latest modification date (§14.13.2). ADR 9487 took it from the document only where the entry could
hold it exactly, and ADR 10225 put the file system's date in every other case, with the words "the source states no modification date". A document
that states its date to the half second, or without a zone, got the time its copy was written to a disk, and a
false sentence about itself, for good.

## The mitigations

| | the date | what it costs |
|---|---|---|
| 1 | the document's, as far as the entry holds it, and what was left behind said beside it | a fraction of a second; for a date without a zone, up to fourteen hours, and the record says so |
| 2 | the file system's, and the document's own words in the record | the date is that of a copy, which can be years later |
| 3 | nothing is attached | what the file would have kept |

## Decision

**1, then 2.** The document's date is asked in both its places, and the first that can be read is taken:

- **A fraction of a second is dropped.** §7.9.4 has no field for one.
- **A date without a zone is written without one.** ISO 16684-1 leaves the zone unknown, and a reader of §7.9.4 takes Greenwich time. The fields are
  the producer's, and the record says that no zone was named. ADR 4145 stands for the question it answers, whether two dates are the same instant.
- **A `/ModDate` nobody can read no longer hides the packet's date.** ADR 9487 stopped there because the choice was then a refusal.
- A day its month does not have is no date.

Only where neither place can be read does the file system's date stand. "The source states no modification date" is written alone of a source that
states none; of any other the record goes on with what it does state, in its own spelling, or that its packet cannot be read. The history, the report
and its JSON (`date_note`) carry one sentence between them.

## Not taken

- **The file system's date where the zone is missing.** It is an instant, but of the copy.
- **Reading a malformed `/ModDate` for the date it may have meant**, as one in XMP's form or without its `D:`. `doc/questions/A48` has the converter
  state an interpretation the standard defines and fill in nothing else. The record repeats the text, so a person can still read it.
- **A key for it.** Nothing here costs a document anything another answer keeps.
