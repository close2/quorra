# 3535 — A copy for certain people, in every window

2026-12-31, `pdf-viewer-lane3`, branch `round-3535` from round 3533's ad4ecdec7, with 3534's eb93c5601 and 3532's ac1447fc7 merged.

- **The dialogue** ([ADR 11547](../adr/11547-whom-a-copy-is-for-is-asked-in-steps-of-the-one-list.md)). *Save a Copy for Certain People…* in *File*: people from files, whoever a copy was made for before, the signer of the document, and oneself, ticked. Which certificate is one's own and what each may do are asked where they are wanted. The steps are `viewer_host::for_people`'s; GTK, Qt, the own window and Windows draw them with the list they have.
- **Who is kept** ([ADR 11548](../adr/11548-the-people-of-a-copy-are-kept-in-a-folder-a-person-can-empty.md)): a bounded folder beside the last files, which follows their setting, read when the dialogue is opened, and which a person can see and empty.
- **The C interface** ([ADR 11549](../adr/11549-the-steps-of-a-list-cross-the-c-interface-as-the-same-act-again.md)) has one act and one part of a list more, and no call.
- **Names** ([ADR 11550](../adr/11550-a-name-in-a-certificate-is-shown-so-that-two-do-not-look-like-one.md)): two people of one name have a number beside them, and a name in two alphabets is said to be one.
- The Windows check goes through it in four looks with the certificates of `crates/pdf-pki/tests/people`, and in the light one saves the copy.

Seen while at it, and left: a document that itself opens with a certificate's key alone cannot be copied by the worker, which is not handed the key.

**Gates.** Clippy over the whole workspace, `tools/dotnet-check.sh` and the Windows lint: exit 0; rustdoc of the seven changed crates: exit 0. The tests of `viewer-host`, `viewer-ui`, `viewer-gtk`, `viewer-qt`, `viewer-ffi`, `viewer-core` and `pdf-transform` on the join with 3532: 4740 run, 4739 passed; the one counted the acts of the C interface, and passes since.
