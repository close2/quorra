# 9487 — A kept file is dated by the packet's `xmp:ModifyDate` where the dictionary states none

> **Amended by ADR 10286**: a date the entry cannot hold whole is taken for what it says, and a `/ModDate` nobody can read does not hide the packet's.

Status: accepted. Session 3161. Reopens ADR 2820 section 2, as ADR 2820 and ADR 9166 said it would be. Clauses:
ISO 32000-2 §7.11.4.1 Table 45, §14.13.2, §14.3.3 Table 349, §7.9.4; ISO 16684-1's Date.

## Context

Every file the archive conversion keeps (`attach.rs`) is associated with the catalog, so Table 45's `/ModDate`
— "( Optional, required in the case of an embedded file stream used as an associated file )" — is required of
its stream, and §14.13.2 makes it "the latest modification date of the source file". The source of the bytes
is the document being converted. ADR 2820 took that date from Table 349's `/ModDate` alone and refused every
attachment where the document information dictionary states none. With the remedy sites answered and
not carried out all held by owner questions (Q2654, Q2659, Q2645), an operator's `supply` value, or the clause 13
exclusion, that refusal is what stops the halftone files of ADRs 9447 and 9471 and the signed original of ADR
9166 on most of their witnesses.

## What the held texts say

Table 349's `/ModDate` row ends with its own note: "NOTE 8 The xmp:ModifyDate entry in the document's metadata
stream can be used to represent the date and time the document was most recently modified." So the standard
names a second place where the document states the very date §14.13.2 asks for, and a packet stating it is the
producer's statement as much as the dictionary is. Neither text lets a converter take the date from a clock or
from the file system; nothing does.

## Decision

**The packet's `xmp:ModifyDate` dates the kept file where the dictionary has no `/ModDate` entry.** It is read
with the converter's existing XMP date reader (`prepare/metadata.rs`'s `xmp_date`, ADR 4145) and written in
§7.9.4's form; every field is the producer's.

**Only a date naming an instant is taken.** ISO 16684-1 leaves a time stating no zone unknown, and §7.9.4 (Errata
Collection 3, Issue #251) reads the same fields as Greenwich time, so writing one would state an instant the
producer did not; a fraction of a second other than zero names no whole second and is refused already by the
reader. Such a document stays refused, and the refusal now names both places looked in.

**A dictionary entry that is present and is not a date is not passed over.** The producer wrote a date there; the
packet is not read in its place, since choosing between two statements is not a reading of either.

**What is lost.** Nothing the producer wrote: Table 45's entry states the instant the packet states, in the
dictionary's grammar, to the second.

## Consequences

Under `keep-everything`, veraPDF `6-2-5-t03-fail-a` (its `PDF_A-2b` and `PDF_A-4` copies), `6-2-5-t04-fail-a`
(both copies) and `PDF_A-4`'s `6-2-5-t01-fail-b` were refused at their halftone rows by Table 45 at 4f and 4e;
each states `xmp:ModifyDate` with a zone, and each now converts at both, veraPDF passing all ten. `reserve3.pdf`
and `ESUjulyaugust2002.pdf` state no packet and stay refused. A document stating a packet date without a zone
stays refused (`a_packet_date_naming_no_instant_does_not_date_a_kept_file`).
