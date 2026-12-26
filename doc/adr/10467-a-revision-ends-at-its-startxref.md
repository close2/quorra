# 10467 — A revision ends at its `startxref`

Status: accepted. Session 3383. Findings 3382-C02 and 3387-C05. Clauses: ISO 32000-2 §7.5.2, §7.5.5, §7.5.6, §7.5.8.
Amends ADR 10439.

## Context

Revisions that the chain passes by were found by their end-of-file markers, and where the file's offsets count from was guessed from the
last marker. An update that left its own `%%EOF` out so made the signed revision's marker the last one, the guess wrong, and the signed
revision "known". A certified document read as one nobody signed.

## Decision

1. **What ends a revision is the keyword `startxref` and an offset at which this file has a section**, be it a table (§7.5.4) or a
   stream (§7.5.8). It is what a reader opens a file by. The `%%EOF` that §7.5.5 has after it is taken along where it is there. A
   comment beside the offset is read as the reader of a file's last section reads it.
2. **Offsets count from the header** (§7.5.2), and the document knows where that is; nothing is guessed.
3. **What a later update writes or leaves out changes neither.** The end of a signed revision is among the octets its signer covered,
   and an update that touched them has broken the digest, which is said.

4. **A revision of the chain ends so too** (`signature::revision_end`): the first end after its section is its own, so one without a
   marker is not opened as the revision after it.

Tests: `notes::tests::a_certification_behind_an_update_that_leads_back_to_nothing_is_reported`, eight ways to end the update;
`signature::earlier_tests::a_revision_without_its_marker_is_read_as_it_ended`.
