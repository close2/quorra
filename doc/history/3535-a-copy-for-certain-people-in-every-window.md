# 3535 — A copy for certain people, in every window

2026-12-31, `pdf-viewer-lane3`, branch `round-3535` from round 3533's ad4ecdec7, with 3532's ac1447fc7 and 3534's f0121f9a4 merged: the eighth train.

- **The dialogue** ([ADR 11547](../adr/11547-whom-a-copy-is-for-is-asked-in-steps-of-the-one-list.md)). *Save a Copy for Certain People…* in *File*: people from files, whoever a copy was made for before, the signer of the document, and oneself, ticked. Which certificate is one's own and what each may do are asked where they are wanted. The steps are `viewer_host::for_people`'s; GTK, Qt, the own window and Windows draw them with the list they have.
- **Who is kept** ([ADR 11548](../adr/11548-the-people-of-a-copy-are-kept-in-a-folder-a-person-can-empty.md)): a bounded folder beside the last files, which follows their setting, read when the dialogue is opened, and which a person can see and empty.
- **The C interface** ([ADR 11549](../adr/11549-the-steps-of-a-list-cross-the-c-interface-as-the-same-act-again.md)) has one act and one part of a list more, and no call.
- **Names** ([ADR 11550](../adr/11550-a-name-in-a-certificate-is-shown-so-that-two-do-not-look-like-one.md)): two people of one name have a number beside them, and a name in two alphabets is said to be one.
- The Windows check goes through it in four looks with the certificates of `crates/pdf-pki/tests/people`, and in the light one saves the copy.

- **Where the three rounds met**: *do not remember files* now takes the small pictures of the last files and the issuers' answers away in one place (`Files::ends`), and *Forget All Files* the people as well, each whatever becomes of the others.

Seen while at it, and left: a document that itself opens with a certificate's key alone cannot be copied by the worker, which is not handed the key.

Teaching walks. Read again whole: the form field walk's stage 2, the signature walk's stage 5, the text walk's stages 3 and 5; one sentence changed, on what is kept of a signer. Of the other stages that were stamped (the form field walk's 3, 5 and 6, the signature walk's 1 to 4, the PDF/A walk's 1, 2 and 5, the last stage of the page walk, and five whole-walk diagrams) only the lines that name a changed file were read, against what changed in it: a line or a switch added in each.

**Gates.** GATES
