# 3535 — A copy for certain people, in every window

2026-12-31, `pdf-viewer-lane3`, branch `round-3535` from round 3533's ad4ecdec7, with 3532's ac1447fc7 and 3534's f0121f9a4 merged: the eighth train.

- **The dialogue** ([ADR 11547](../adr/11547-whom-a-copy-is-for-is-asked-in-steps-of-the-one-list.md)). *Save a Copy for Certain People…* in *File*: people from files, whoever a copy was made for before, the signer of the document, and oneself, ticked. Which certificate is one's own and what each may do are asked where they are wanted. The steps are `viewer_host::for_people`'s; GTK, Qt, the own window and Windows draw them with the list they have.
- **Who is kept** ([ADR 11548](../adr/11548-the-people-of-a-copy-are-kept-in-a-folder-a-person-can-empty.md)): a bounded folder beside the last files, which follows their setting, read when the dialogue is opened, and which a person can see and empty.
- **The C interface** ([ADR 11549](../adr/11549-the-steps-of-a-list-cross-the-c-interface-as-the-same-act-again.md)) has one act and one part of a list more, and no call.
- **Names** ([ADR 11550](../adr/11550-a-name-in-a-certificate-is-shown-so-that-two-do-not-look-like-one.md)): two people of one name have a number beside them, and a name in two alphabets is said to be one.
- The Windows check goes through it in four looks with the certificates of `crates/pdf-pki/tests/people`, and in the light one saves the copy.

- **Where the three rounds met**: *do not remember files* now takes the small pictures of the last files and the issuers' answers away in one place (`Files::ends`), and *Forget All Files* the people as well, each whatever becomes of the others.

Seen while at it, and left: a document that itself opens with a certificate's key alone cannot be copied by the worker, which is not handed the key.

Teaching walks. Read again whole: the form field walk's stages 2, 3, 5 and 6, the signature walk's five, the PDF/A walk's stages 1, 2 and 5, the page walk's stage 7, the text walk's stages 3 and 5, and the whole-walk section of each walk whose stamp was owed. Three sentences changed: what is kept of a signer, a copy for certain people beside a copy with a password, and an issuer's answer that is kept.

**Gates.** On the joined tree: `cargo clippy --workspace --all-targets -D warnings`, the Windows lint and `tools/dotnet-check.sh` without a finding; `cargo nextest run` of `viewer-host`, `viewer-ui`, `viewer-gtk`, `viewer-qt`, `viewer-ffi`, `viewer-core`, `pdf-transform` and `quorra-transform`: 4865 passed, 20 skipped; the workspace's documentation without a warning; `launch_path`'s counted rows all in their bands, its clocks not run; the conformance suite whole green. On Windows the check of the join had six findings, mended here and compiled, and not yet seen there. No walk was run.
