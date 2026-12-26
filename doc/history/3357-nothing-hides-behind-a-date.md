# 3357 — Nothing hides behind a date

2026-12-26. ADRs 10356 to 10360. Findings 3356-C01, C03, C04, C05 and C06.

An update could write a signed document's information dictionary over its metadata stream, or the other way round, and be told as a save
that only dates the document. What was erased with it was not mentioned. One object named in both places is now a change at every level.

Then every admission of the comparison was asked the same question: can the object be reached another way, can two become one, can its type
change. A page added from a template could draw something else: its stream could name an external file, be divided at another octet, or carry
its neighbour's filter, and it could hang under a node it was not compared under. All four are changes now, and so is a page count that does
not grow by the pages added.

A document that was signed, archived with a store under its declared extension and signed again is permitted: the declaration is
judged in the update that wrote it. A packet with tens of thousands of namespace declarations on one element is read in one lookup for each,
where it took 35 seconds in a development build and now takes a quarter of a second.

In the applicability report, a revocation list whose signature this program cannot check is reported as that and no longer left out, and a
certificate planted under the issuer's name does not hide a genuine list, since an issuer is known by the signature its key verifies.

Left: 3356-C02 waits for the owner (Q2855). [Review 3357](../reviews/3357-what-the-signature-mends-left.md) files what was found and not mended.

Files: `crates/pdf-signature/src/revision.rs`, `revision/dates.rs`, `revision/declared.rs`, `revision/packet.rs`, `revocation.rs`,
`signature.rs`, `verdict/applicability.rs`, `crates/viewer-core/src/notes.rs`, and their tests.

**Gates.** No gate ran (0 of 0): the train's clerk runs them. Tests by name, through the shared slot: the library tests of `pdf-signature`,
and `notes::` of `viewer-core`.
