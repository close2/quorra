# 3378 — Honest changes to a signed document are permitted, and five ways past the comparison are closed

2026-12-26. ADRs 10434 to 10441. Findings 3375-C01 to C11, and 3363-N01 in part.

A second signer whose program writes the lock of the signature as the standard asks is no longer told that the author's signature is
invalidated. The same holds of several items chosen in a list, a rich text field, a button's new icon, an attached file, a sound and a
link with its action, each from the level that permits the object they belong to. What such an object names is admitted with it by the
table that describes it, and nothing else is.

Closed: a second seal that is only printed or only appears under the pointer; a second seal that leaves out its type or its place; the
script a locked field runs when it is pressed; the form's signature flags changed with nobody signing; and a certification hidden by an
update that leads back to nothing. Closed besides: a note, a page or an action named as a field's appearance.

The report says when a search stopped at its bound, when an annotation came with an action, and when a check box or a radio button shows
another answer than the form holds.

The table of changes now holds each change to the exact level that permits it, so a comparison that refuses an honest change fails it.

Left: the words a text field shows are not compared with its value ([review 3378](../reviews/3378-honest-changes-are-permitted.md)).

Files: `crates/pdf-signature/src/revision.rs`, `revision/part.rs` (new), `revision/filling.rs` (new), `revision/claim.rs`, `declared.rs`,
`form.rs`, `signature.rs`, `xml.rs`, `crates/viewer-core/src/notes.rs`, and their tests.

**Gates.** No gate ran (0 of 0): the build round runs them. Tests by name, through the shared slot: the comparison's library tests of
`pdf-signature` and the signature notes of `viewer-core`.
