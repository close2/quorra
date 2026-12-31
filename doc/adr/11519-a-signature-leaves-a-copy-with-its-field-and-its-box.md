# 11519 — A signature leaves a copy with its field and its box

Status: accepted, 2026-12-31. Builds ADR [10926](10926-before-a-signed-document-is-changed-the-person-learns-what-that-does-to-the-signatures.md) point 4 for the copies a window makes. Amends ADR 4236 for them. Clauses: ISO 32000-2
§12.7.3, §12.7.4.1, §12.7.5.5, §12.8.1, §14.7.5.3. Code: `pdf_transform::unsigned`, `pdf_model::view::released_from_structure`, `viewer_host::message_line::about`.

## Context

ADR 4236 has every writer of a whole file take a signature's value and leave its field. The field's box is left with it, and §12.7.5.5 has the box drawn at the time of signing: a name, a date, often a written signature. The copy therefore showed
a signature that it did not hold, to somebody who may have no other file to compare it with.

## Decision

1. **In a clean copy, a copy with a password or without one, and the new file without what was marked, a signed field goes whole.** It leaves `/Fields` or its parent's `/Kids`, the order of calculation, the pages' lists and the structure tree. A
   parent that held nothing else goes too. A box the form never named goes as well, since a person sees it like any other.
2. **`/SigFlags` say what is left.** Neither bit without a signature field; the first alone where a field still waits for a signature.
3. **What refers to it from elsewhere finds null** (§7.3.10), so that no action brings the signature back into the file.
4. **A field that waits for a signature stays**, with its box. It shows nothing that is not so, and the copy may be meant for signing.
5. **It is said before and after.** Before: the copy has no signatures, and their boxes are left out too. After: how many went, and that this document keeps them.

## Not chosen

*The box kept and marked as no longer signed*: that would be words of this program's on a producer's page. *The same for every verb of the batch tool*: its split, merge and optimise serve programs that look a field up by name, each names every
signature it leaves out, and ADR 4236 stands for them. *Unlocking what the signature had locked*: nothing in the file says which fields were read-only before it.
