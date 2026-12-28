# 10908 — The signer is the one the certificate names

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3460. Clauses: ISO 32000-2 Table 255, §12.8.3.3; RFC 5280
section 4.1.2.6.

## Context

**Elsewhere.** Firefox shows the certificate's name, also where `/Name` says another (seen on file 11). Okular and Papers show a name [O-code,
P-code]; which one was not found. Acrobat: not found.

**How it goes wrong.** Whoever holds any certificate of a trusted company can type the director's name. The box on the page can show it too.

**Better in a specialised tool.** The EU service shows the certificate, its organisation and whether it is a person's or a seal [D-doc].

**Ours.** `/Name` and nothing else, else *an unnamed signer*, in three places: `crates/viewer-core/src/notes.rs:1912` and `:1616`,
`crates/viewer-core/src/viewer/signed_revision.rs:36`. Finding F2. Table 255 says of `/Name`:

> This value should be used only when it is not possible to extract the name from the signature.

## Decision

1. **The name is the certificate's**: common name, and the organisation behind a comma. Both are in the line, for a name alone is not a person.
2. **Where nothing vouches for the certificate, the name is a claim**: *the certificate says Anna Berg*. Never *Signed by Anna Berg*.
3. **`/Name` appears only where it differs**: *The document calls the signer "The Director, Example Test Company". The certificate says Signer
   Two.* On the card, in amber; the line then has the certificate's.
4. **A seal is said to be one**: *Sealed by Example Ltd*, where the certificate says so.
5. **A pseudonym is said to be one**, where the certificate marks it.
6. **The time likewise**: a proven time stamp first; then the time in the signature, *by the signer's own clock*; then `/M`, *the document says*.
7. Names are cut after 60 characters, characters that turn the writing direction are shown as signs, and two lines never come out of one name.

**Systems.** None. **Beneath.** `pdf-pki` reads the subject already for the listed level's report (`notes.rs:4604`). **Size:** 1 round; it mends
F2.

**Scope.** In scope. **Left to the owner.** F2 ahead of the plan?

## Not chosen

*Both names always*: they are the same in nearly every file. *Refusing the signature where they differ*: the clause makes `/Name` a remark, not a
claim to be checked.
