# 3383 — A report costs what its document says, and what goes with an annotation goes with it

2026-12-26. ADRs 10466 to 10472. Findings 3382-C01 to C10, and 3387-C01 to C06 on the first part of this round.

A window asks for a document's report right after page one. That report no longer reads the whole file of a document nobody signed: a
file is looked through for revisions that nothing leads to only where it shows that it may hold one, or names a signature, on a thread
beside the window, once and up to a bound. An unsigned file of any length is asked for a few kilobytes. A certification is found where an
update hid it by leaving out its own `%%EOF`, or by writing the signature's object and not the catalog.

What many fields share is asked once, so a small file can no longer make a comparison run for minutes.

After a signature a person is now told of an action or a button shown otherwise whatever the signature is, and of a set of radio buttons
that has a value and shows none. Permitted besides, each from the level that permits what it belongs to: an attached file deleted with
its annotation, a link's action written again, a field's value that is an object of its own, the other of two items with one export value,
a text typed into a list that takes one. A store that a later one replaced is no change to the document, however often either was written.

Left: the words a text field shows are not compared with its value (3378-N01), and a list's `/I` that is an
object of its own and is written again in place is still refused (3383-N01).

Files: `crates/pdf-signature/src/signature.rs`, `signature/earlier_tests.rs` (new), `revision.rs`, `revision/filling.rs`, `part.rs`, `reach.rs`,
`claim.rs` and their tests, `tests/what_goes_with_an_annotation.rs` (new); `crates/viewer-core/src/notes.rs`, `open.rs`, `open/deferred.rs`,
`viewer/{anticipation,authorizing,navigation,signed_revision}.rs`, `tests/report_beside_the_document.rs`.

**Gates.** No gate ran (0 of 0): the build round runs them. Tests by name, through the shared slot: the library tests of `pdf-signature`
and `viewer-core`, and `viewer-core --test report_beside_the_document`.
