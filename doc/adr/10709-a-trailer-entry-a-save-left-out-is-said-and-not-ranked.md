# 10709 — A trailer entry a save left out is said and not ranked

Status: accepted. Session 3444. Puts `doc/questions/A2855` into code, its way 1; stands beside ADR 9466.
Clause: ISO 32000-2 §7.5.6. Code: `crates/pdf-signature/src/revision/left_out.rs`,
`crates/viewer-core/src/notes.rs`.

## Context

§7.5.6 has each added trailer contain "all the entries except the Prev entry (if present) from the previous
trailer, whether modified or not". Some programs leave one out. This reader takes it from the older trailer (ADR
9466), so nothing it shows is different, and the report said that nothing in the document changed. Another program
goes by the last trailer alone, and shows no title, or cannot open the file. The owner agreed to say this and
to rank nothing by it.

## Decision

1. **Named: `/Root`, `/Encrypt`, `/ID`, `/Info`**, the entries whose loss a person can see in another program.
   `/ID` only in an encrypted file, whose key is computed with it. A choice.
2. **An entry is left out where the newest trailer of the signed revision states it, the newest trailer of the
   file does not, and this reader still has it.** One that a later save put back is missing for nobody. One that
   this reader has from no trailer is a change, and was ranked before.
3. **It moves no verdict.** The sentence stands beside the judgement and says so. "Nothing in this document
   changed" becomes "no object of this document changed", since the first is not true of such a file.

## Consequences

A file that leaves nothing out pays a comparison of four keys; the chain is walked again only for one that does.
Over the 1345 files of the signature census, no change was ranked otherwise than before, and none leaves an entry out.
