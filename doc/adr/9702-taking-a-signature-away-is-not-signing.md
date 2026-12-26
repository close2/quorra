# 9702 — Taking a signature away is not signing

> **Amended by ADR 10342**: an information dictionary that says another `/ModDate` and nothing else is permitted at levels 2 and 3.

Status: accepted. Session 3210. Review 3201 finding T03. Clauses: ISO 32000-2 §12.8.2.2.2 Table 257, §12.8.2.3 Table 258.

## Context

Every changed signature dictionary or signature field was `Kind::Signing`, which levels 2 and 3 permit: a signature
removed, its value replaced, or an empty signature field added all read as somebody signing.

## Decision

1. **Signing is a signature the signed revision did not hold**, by its value and range, in a new field or in one that
   was an empty signature field and changed only in what filling writes.
2. **`Kind::SignatureUndone`** is a signature the signed revision held, taken away or changed, and
   **`Kind::UnsignedSignatureField`** a signature field added or removed with nothing in it. No level of Table 257
   permits either: its lists name filling in, instantiating, signing and annotating.
3. Table 258 is asked apart. Its `/Signature` `Modify` covers applying a signature *and* clearing one, so both are
   `SignatureModified` there.
4. **An array takes its members' kind only where that is all that happened to it.** `/Fields` loses nothing and gains
   signed fields; `/Annots` gains signed widgets or annotations and loses plain annotations; what stays keeps its order,
   which is the order annotations are painted in. Each member is judged by what it is.
5. A document timestamp's carve-out is a new timestamp in a new or empty signature field whose appearance the update
   added.

## Consequences

An empty signature field prepared for a second signer after a certification at level 2 is now not permitted. Table 257
permits signing and names no adding of fields, so a producer that wants one puts it there before certifying.
