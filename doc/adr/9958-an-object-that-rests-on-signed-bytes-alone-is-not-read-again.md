# 9958 — An object that rests on signed bytes alone is not read again

> **Amended by ADR 10092**: the one parse of the file this ADR keeps is now bounded at four times
> the file, and an object the pass did not come to is read in both states instead.

Status: accepted. Session 3269. Clauses: ISO 32000-2 §7.5.6, §7.5.7, §7.3.8.2. Amends ADR 9969.

## Context

ADR 9969 reads every object that did not move in both states, for every signature. A file signed forty times was so read
forty times over: 34 059 million instructions for a made file of 20 000 objects, where the program before it took 12 141.

## Decision

**`Document::is_read_within` says of an object whether what it reads as rests on nothing past an offset.** The current file is
parsed once, and one number is kept for each object: the last byte the parse looked at. Where that lies in the signed
bytes and both tables place the object alike, the two states answer the same, and neither is read.

It answers "no" where it cannot tell, and the object is then read in both states as before:

- the entry does not lead to the object, which a header then places;
- a stream's `/Length` is a reference;
- the object stream's own dictionary refers to an object;
- the document is encrypted.

## Measured

Millions of instructions for one whole comparison, before ADR 9969, with it, and with this:

| file | before | 9969 | this |
|---|---|---|---|
| made, 20 000 objects, 40 signatures | 12 141 | 34 059 | 13 821 |
| made, 20 000 objects, 2 signatures | 356 | 923 | 544 |
| DSS-1330-1, 6 signatures | 41 | 63 | 49 |
| PDFBOX-1123-0 | 158 | 311 | 197 |

## Consequences

One parse of the file for all its signatures, and a number for each object. The parse stands beside `Document::get` and may
part from it. It is therefore used to leave work out only where the object is found at its place under its own number.
