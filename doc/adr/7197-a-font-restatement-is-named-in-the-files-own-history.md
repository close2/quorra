# 7197 — A font restatement is named in the file's own history

Session 2874. Status: **accepted** and built. Extends ADRs 2246, 3570 and 7157, which named each
restatement in the report alone. Context: `doc/questions/A48` (an interpretation is written on
condition that the file's own history names the clause); ADR 2520 (the restated `cmap`, the same
condition); ADR 2295 (a `ResourceEvent` holds to the 2005 fields); ADR 7110 (the packet's
serialisation). Clauses: ISO 19005-2 section 6.6.2.3, ISO 19005-4 section 6.7.5 (paraphrased,
ADR 0187); ISO 32000-2 Table 115, §I.2. Code: `crates/pdf-archive-convert/src/sites.rs`
(`CidToGidSites::history`), `src/font_maps.rs` (`Restated::history`), `src/prepare/metadata.rs`
(`CID_TO_GID_IDENTITY_ACTION`, `FONT_MAPS_AS_READ_ACTION`, two rows of `recorded_events`),
`src/prepare.rs` (both prepared before the packet, and withdrawn where it will not take them).
Tests: `tests/archive/cid_to_gid_as_read.rs`, `tests/archive/font_as_read.rs`.

## Context

The PDF/A walk's Stage 3 said every remedy that writes something is conditional on the file saying
so, and then named two exceptions: an absent `/CIDToGIDMap` written `Identity` (ADRs 2246, 7157) and
a font's maps written as this reader read them (ADR 3570). Both were prepared after the packet, in
`Owed::of`, so there was nothing to put into it. A48 answers both: each is an interpretation the
standard defines, and the owner allowed such writes on condition that the history names the clause.

## Decision

1. **Both are prepared before the packet**, as the restated `cmap` already is, and handed to
   `Owed::of` through `Already` rather than prepared there.
2. **One entry each**, `stEvt:action` `converted` like every other recorded action, with
   `stEvt:parameters` and `stEvt:when`, the three fields of the 2005 `ResourceEvent` the packet
   already writes (ADR 2295). No new field and no new namespace.
3. **The `/CIDToGIDMap` entry says which reading it is**: ISO 32000-1's default, carried into the
   edition that withdrew it (§I.2 makes the label the describing edition), or the identity this
   reader drew Table 115's silence through, at the loss `cid-to-gid-map-as-read`. A later reader can
   tell the producer's default from this reader's reading. It names the fonts of their own and the
   objects holding direct ones, twenty at most each, counts always whole.
4. **The maps entry names the clauses, the loss and every object written**: the font and encoding
   dictionaries, the streams written again, and the holders of direct fonts.
5. **A packet that will not take the entry withdraws the write**, as for every other recorded
   remedy (`NO_PLACE_TO_RECORD_CID_TO_GID`, `NO_PLACE_TO_RECORD_FONT_MAPS`). This includes ADR
   2246's default, which asks no loss: A48's condition is about interpretations, not losses.

## Consequences

The walk's exception is gone. A file that converted before and whose packet cannot be edited now
refuses at these rows with a sentence naming the condition; the census found no such file.
