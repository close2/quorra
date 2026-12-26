# 3352 — A signed document's save is told from a change to it

2026-12-26. ADRs 10342, 10343, 10344 and 10345. The owner's answers A2770 and A2772.

A certified form that somebody fills in and saves came back as a document its author does not permit, because the program that
saved it also wrote the time. At levels 2 and 3 a new modification date alone, in the information dictionary or in the
metadata stream, is now what it is: a date. The metadata is compared property by property, by a reader made for the question
that refuses whatever it cannot read whole. And a document security store that brings its extension declaration along is a
store, as long as the declaration only gains entries and holds nothing else.

Both are still said to the person: the note on a certified document counts the objects that only give a date, and says that the
update declares an extension.

Two older findings in the same files are mended. An added page is held against the signed templates within the comparison's
allowance, where a file could multiply three of its own counts. And the report's revocation times come only from a list the
certificate's issuer signed, where its key is known.

Files: `crates/pdf-signature/src/revision.rs`, `revision/dates.rs`, `revision/packet.rs`, `revision/declared.rs`,
`revision/reach.rs`, `revocation.rs`, `verdict/applicability.rs`, `policy_rules/canonical_xml.rs`,
`crates/viewer-core/src/notes.rs`, and their tests.
