# 10901 — Several signatures are counted, and the line says which one is the trouble

Status: accepted, built by ADR 11338 (`doc/questions/A2948`), in the smaller plan. Session 3460. Clauses: ISO 32000-2 §12.8.1, §12.8.2.2.

## Context

**Elsewhere.** The worst result is the document's result: Firefox by its own source [M-panel], Acrobat, LibreOffice, Okular. Firefox counts how
many are that bad, the others do not.

**How it goes wrong.** Two good and one unknown gives one warning, and the good two are doubted with it. LibreOffice says *the signature is valid*
over three (seen). An empty field makes it say *invalid signature* (seen). Nobody says that the first person's version is whole when a later
signature broke.

**Better in a specialised tool.** The EU service lists each with its result [D-doc]. No single line for all.

**Ours.** One long report after another, no summary (`crates/viewer-core/src/notes.rs:1011`).

## Decision

1. **The mark is the worst one's; the words name it and say what stands.** With our test documents:

| document | mark | words |
|---|---|---|
| three good | green | *Signed by 3 people: Signer One, Signer Two, Signer Three. You see what they signed.* |
| three broken | red | *Do not rely on this document: all 3 signatures are broken.* |
| first good, two broken | red | *2 of 3 signatures are broken. What Signer One signed is whole.* and *Show it* |
| two good, one unknown | amber ? | *Signed by 3. Signer One and Signer Three are confirmed; who the third is cannot be confirmed.* |
| good, then changed | amber ! | *Signed by 3 people. The document was changed after the last signature.* and *Show the last signed version* |
| good, changed, then signed by another | amber ! | *Signer Two signed what you see. Signer One signed another version: 1 place on page 1 is different.* (ADR 11104) |
| certified, filled in, approved | green | *Certified by Signer One, then signed by Signer Two. Only what Signer One allows was changed.* |
| good, one broken, then changed | red | *1 of 2 signatures is broken, and the document was changed afterwards.* |
| signed, fields still empty | the state of the signed ones | *Signed by 1 of 2. A place for a signature is still empty.* |

2. **Order of the marks**: broken or withdrawn; changed since; signer not confirmed; all good. Where two apply, both are said, never more than
   two.
3. **What a later signer did is not a change against the earlier one.** A further signature, a permitted filling in and a time stamp leave the
   line green (10907); a changed page does not.
4. **Up to three names, then a number**: *Signed by Signer One, Signer Two and 5 others.*
5. **A document time stamp is not a person** and is never counted (10914). Finding F3 must be mended first.
6. **A signature somebody took out counts as a trouble** (10915).

**Systems.** None. **Beneath.** 10900's summary. **Size:** 1 round after 10900.

**Scope.** In scope. **Left to the owner.** Whether a broken later signature should leave the whole line red when an earlier one is whole.
Proposed: yes, with the second sentence.

## Not chosen

*The best one's result*: a stranger could hide a broken one. *A colour per signature in the line*: nobody adds up colours. *The last signature
only*: in Firefox's layout the earlier ones become *Sub-signatures*, which reads as lesser ones.
