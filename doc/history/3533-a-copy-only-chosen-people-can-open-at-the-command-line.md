# 3533 — A copy only chosen people can open, at the command line

2026-12-31, `pdf-viewer-lane3`, branch `round-3533` from the seventh train's 397fb3529.

- **The writer** ([ADR 11543](../adr/11543-a-copy-for-certain-people-is-written-as-the-one-form-the-standard-does-not-deprecate.md)). §7.6.5's handler is written in one form: `adbe.pkcs7.s5`, AES with 256 bits, one list for each set of permissions.
- **Whom it can be made for** ([ADR 11544](../adr/11544-whom-a-copy-can-be-made-for-is-the-certificates-to-say.md)). RSA keys and keys on the six curves are served. A key that only signs, a certificate whose usage forbids it and one with an unknown condition are refused by name. One that has run out is not: its owner's key opens the copy all the same, and the person is told.
- **The copy is opened again** without anybody's key ([ADR 11545](../adr/11545-the-copy-for-certain-people-is-opened-again-without-anybodys-key.md)), and whoever makes it is warned where they did not say that they are among the people.
- **The terminal** ([ADR 11546](../adr/11546-people-are-named-on-the-command-line-by-the-files-of-their-certificates.md)): `protect --for anna.cer --for ben.cer --forbid copy --for-me me.cer`.
- **Seen by others.** pyHanko opens a copy as each of its people, with their permissions, and not as somebody else; `openssl cms` opens each list with the keys of the people in it and with no other.
- The fuzz target `crypt` opens documents by a certificate's key too, and both it and `enveloped` start from what the writer makes.

Stages of the teaching walks read again: sixteen, of which two sentences changed, both in the signature walk's stage 2 (`der.rs` writes a few values beside reading them). Of their diagrams and lists of files only the lines that name a changed file were read.

No window offers it yet; that is the second round.

**Gates.** The five crates `pdf-pki`, `pdf-syntax`, `pdf-signature`, `pdf-transform` and `quorra-transform`: 2760 run, 2760 passed. The units of `viewer-host` and `pdf-model`: 2220 run, 2213 passed; the seven that start a worker found one built from another tree, and passed once it was built (20 of 20). `pdf-model`'s tests of saving and of whole copies: 28 of 28.
`cargo fmt`, clippy over the whole workspace, rustdoc of the seven changed crates and the Windows lint: exit 0. Fuzzed ten minutes each, from what the writer makes: `enveloped` 4 485 664 runs, `crypt` 258 544 runs, both exit 0. Conformance: 613 run, 611 passed; the two were this paragraph and stamps not yet written, and pass since.
Not run: the walks over the corpus, `launch_path` and `turn_path`: nothing a page or an opening without a certificate reads is changed.
