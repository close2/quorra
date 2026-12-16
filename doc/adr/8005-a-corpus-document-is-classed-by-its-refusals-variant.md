# 8005 — A corpus document is classed by its refusal's variant, and an unreadable file is unopenable

Session 2975. Status: **accepted**. Findings 2485-O02 and 2485-O03. Context: ADR 0877 (the classes). No ledger
row: `corpus-classes` is an instrument's population, not a clause's reader.

## Decision

`corpus_classes::classify` chooses among `Locked`, `EncryptionUnread` and `Unopenable` by matching
`pdf_syntax::SyntaxError`'s variants, never by searching the error's sentence:

- `PasswordRequired` and `RecipientRequired` are `Locked`. ISO 32000-2 §7.6.5.1's scan of the recipient list
  finding no certificate is the public-key handler's "password required": a person would be asked.
- `UnsupportedEncryption` alone is `EncryptionUnread`: nothing a person supplies would open it.
- Every other refusal is `Unopenable`.

A file whose metadata or bytes cannot be read is `Unopenable` too. Before this it had no class at all, so a
sampled root dropped it (no class is under quota) and a whole root carried a row with nothing to group it by.

The per-root verdicts are collected with rayon's `collect` rather than pushed under a `Mutex`: the collection
keeps the sample's sorted order and has no poisoned state in which a verdict, or a whole root, is dropped
without a word.

## Cost

A reworded `SyntaxError` sentence moves no document between classes; a new variant falls to `Unopenable` until
someone places it, which is the conservative reading. Test: `crates/corpus-classes/tests/classify.rs`.
