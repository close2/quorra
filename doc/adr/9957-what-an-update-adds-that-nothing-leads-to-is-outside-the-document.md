# 9957 — What an update adds that nothing leads to is outside the document

Status: accepted. Session 3269. Clauses: ISO 32000-2 §7.7.1, §7.3.10, §7.5.6, §12.8.2.2.2, §12.8.2.3, §12.8.4.
Amends ADRs 9949 and 9961.

## Context

ADR 9949 judges an added object by the ways the signed revision leads to its number. The census of 1345 signed files showed
two classes of honest file that it called changed:

- **A long-term archive that renews its store.** Each update writes a new `/DSS` dictionary and leaves the old one in the
  file, where nothing names it any more. The old one still names the certificates, so they were "named by something that
  is not the store". 34 signatures.
- **A number that was free when a page named it.** Two files state `/P` on their widgets with a reference that names
  nothing, and a later signature was given those numbers. The signature was then "reached as a page".

## Decision

1. **An added object the current trailer leads to by no way is outside the document.** §7.7.1 describes a document as "a
   hierarchy of objects" with the catalog at its root, and what is not in it is shown by nobody. It is a kind of its own,
   permitted at every level, and it does not keep an update from being only validation data. It is said in the notes.
2. Two are never taken for it. **A page object**, because a reader that finds no page in the tree looks for the objects
   that say they are one. And **an object the signed revision defines**, which an earlier hand may have shown.
3. **An entry that names the page something is on gives an object nothing** where the signed revision defines no such
   object: an annotation's `/P` (Table 166) and a structure element's `/Pg` (Tables 355, 357, 358). §7.3.10 has such a
   reference be null, and neither entry shows what it names.
4. Under usage rights (§12.8.2.3) a page that only gained annotations exercises the right to create one, and a page that
   lost some the right to delete one. The page's own `/Annots` has no other reader.

What leads to an object is walked once for each signature that an update follows, over the objects the signed revision did
not already lead to.

## Not chosen

Leaving the old store out by its shape: the next producer leaves another object behind.

Calling every redefined object that nothing leads to outside as well. Where the signed revision led to it, that it is no
longer led to is itself the change.

## Consequences

In the census 27 signatures that could not be ranked are permitted at all three levels, and three more at levels 2 and 3.
