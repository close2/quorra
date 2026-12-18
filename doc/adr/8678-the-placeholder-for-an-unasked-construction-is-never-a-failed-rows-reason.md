# 8678 — The placeholder for an unasked construction is never a failed row's reason

Session 3060. Status: **accepted**. Rows: `metadata/xmp-packets-well-formed` and its two siblings
(ISO 19005-2 section 6.6.2.1), the identification schema's rows, and
`file-structure/document-information-dictionary-needs-piece-info` (ISO 19005-4 section 6.1.3).
Context: ADRs 1269, 2358, 8653.

## Context

`NOT_ASKED_FOR` says no failed requirement asked for a construction, and its comment says it is never
reported, because `decide` reads a preparation's reason only for a requirement answered with that
preparation's rewrite. ADR 8653 found two describing editors returning it for a row that had failed.
Three other preparations still return it: the fresh packet, the packet itself, and the information
dictionary.

## Decision

- **The fresh packet's return is unreachable where its reason is read.** `pdf_archive`'s three packet
  rows judge exactly the streams `metadata_streams` names, through the same decoding and the same
  `packet_faults` judgement the preparation asks again, so a failed row leaves one stream to respell
  or replace.
- **The packet's return is unreachable where its reason is read.** Only the identification schema's
  rewrite reads it, and a requirement answered with that rewrite makes the recording's `schema` true.
- **The information dictionary's return was reachable.** Section 6.1.3's row fails on any value the
  trailer states under `/Info`; a value that is neither a dictionary nor null was refused with the
  placeholder. It now names its cause: ISO 32000-2 Table 15 makes the entry a reference to a
  dictionary, a value of another type states nothing the packet could take, and what its producer
  meant is not in the file. Each unreachable return carries its argument in a comment.

## Consequences

- A part 4 source whose trailer's `/Info` refers to an integer is refused with that sentence under
  both shipped profiles, and the test fails on the old source with the placeholder's.
- Whether such a value could simply be dropped is left open: nothing in the file says it carried
  nothing.
