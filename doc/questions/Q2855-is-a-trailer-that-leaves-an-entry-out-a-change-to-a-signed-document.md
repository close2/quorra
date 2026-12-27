# Q2855 — Is a trailer that leaves an entry out a change to a signed document?

Source: round 3356, 2026-12-26, finding 3356-C02; ADRs 9466 and 9701.
Status: **open** — answered when `A2855-is-a-trailer-that-leaves-an-entry-out-a-change-to-a-signed-document.md` exists beside this file. No
merge waits for it.

## The situation

A PDF file ends with a trailer, which names the dictionary holding the title and the author (`/Info`). Every later save adds a new trailer.
ISO 32000-2 §7.5.6 says it "shall contain all the entries except the Prev entry (if present) from the previous trailer, whether modified or
not."

Some saves leave an entry out. This program then takes it from the older trailer, and says that it repaired the file. A program that goes by
the last trailer alone finds no title and no author.

After a signature, a trailer that names *another* dictionary is reported as a change (ADR 9701). One that names *none* is not: the person
reads that nothing changed after the signature. The same holds for the entry that says the file is encrypted.

## What can be done

| | a person sees | the cost |
|---|---|---|
| 1 | the change named, and no verdict on it: "a later save left out the entry that names the title and the author" | a signed file from a careless program is no longer called valid without remark |
| 2 | the change counted as one the author does not permit | the same file is called changed against the author's word, though nothing it shows here is different |
| 3 | nothing beside the general sentence about the repair, as today | the sentence "nothing changed after that signature" is not true of the file |

How many signed files leave the entry out has not been counted; the round that builds this would count them first.

Round 3357 counted them: of 347 signed files updated after their first signature, none leaves out `/Info` or `/Encrypt`.

## The same question for a store that is emptied

A signed document may carry a store of certificates and revocation data (§12.8.4.3). A later save may add to it, and that is no change to the
document (§12.8.2.2.2). Such a save can also take entries out, and today that is set aside at every level without a word (finding
3357-N01). Of 37 files that hold a store in two revisions, 4 lose entries, all of them honest renewals. So a loss cannot be refused; it can be
said. The ways above are the same three, and the recommendation is the same: way 1.

## The ask

1. **Way 1** (recommended). The standard forbids the omission, and what it does depends on the reader, so it is said and not ranked.
2. **Way 2.**
3. **Way 3, as it is.**

## What the tree does meanwhile

Way 3.
