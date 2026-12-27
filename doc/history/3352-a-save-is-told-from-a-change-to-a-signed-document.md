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

**Gates.** Run by train Y's clerk on the train's merged tree, not by the round. `cargo fmt --all --check`, `clippy --workspace --all-targets -D warnings`, the Windows lint and
`rustdoc -D warnings`: exit 0 after the clerk's mend. The card-free workspace tests: 15530 run, one census of asked page trees red and mended; the crates the mend
touched, run again: 7369 passed. The device workspace tests: 17125 passed. `pdf-signature`'s `signatures` tests: passed. The signed census over
1317 files, against `2c46512b3`: 18 signatures move from unranked to permitted at every level, one more at levels 2 and 3, and six from
refused to permitted at level 2 or 3, all by this round, as it said they would. With round 3363's highs two more move from unranked to refused at levels 2 and 3, and five signatures in three files (`pdf.js-8927-0.pdf`, `DSS-2191-10.pdf`, `sumatrapdf-854-0.pdf`) move from permitted to
refused at levels 2 and 3: a signature's value or appearance that the field also names by `/DV` or `/DR`.
