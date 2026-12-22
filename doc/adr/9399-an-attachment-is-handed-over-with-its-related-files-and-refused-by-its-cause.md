# 9399 — An attachment is handed over with its related files, its size checked, and refused by its cause

> **Amended by ADR 9600**: the set has one byte budget, and `/RF` is the whole set, the named file its first pair, which is not handed over again.

Status: accepted. Answers review 2378's A08, A09 and A10.

## Context

`hand_over` in `viewer-core` is the one place an embedded file's decoded bytes reach a host. Three
statements were missing from it. Every refusal to decode said "states a filter or an encryption this
program cannot undo", including `FilterRefusal::TooLarge` — a stream this program *declined* at its
own budget, which is the opposite statement about the bytes (trap 5). Table 44's `/Size`, "\[t]he size
of the uncompressed embedded file, in bytes", was read and shown but never compared with what came
out. And §7.11.4.2's related files, which `attachment::related` read correctly, were reached by no
viewer path, so the clause's own DCS 1.0 example was saved as one file of its five.

## Decision

1. `refused` words each `pdf_syntax::StreamRefusal` in its own sentence — decryption, an external
   file, a malformed chain, a filter this program does not decode, data the filter could not decode,
   the stream budget with its figure, and the refused-decode cut — and `undecodable` and the media
   clip's refusal both use it.
2. A `/Size` the decoded length does not match is said beside the bytes, with both numbers, as
   `/CheckSum`'s mismatch is: said and not acted on, for the reason Table 45 gives the checksum.
3. `Attachment::related` carries §7.11.4.2's pairs, and `hand_over` hands each to the host as its own
   `Event::Extracted` beside the file, under the name `/RF` gives it; one that will not decode is said
   by its name and its cause. A file a person attached in this session has none.

## Consequences

A host receives up to `MAX_ATTACHMENTS` more events from one extraction of a file that states `/RF`;
the GTK and in-process hosts write each to the directory they write the first to. No corpus document
states `/RF`, so the corpus does not move.
