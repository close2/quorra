# Q2772 — May an update that adds validation data also declare its extension and date the document?

Status: open. Asked by session 3271. Nothing waits on it.

## The question

A document can be certified so that no change is permitted. ISO 32000-2 §12.8.2.2.2 makes one exception: an update that
holds "only the data necessary" to add a document security store or a document timestamp is not a change.

Many programs write two more things in that same update:

- `/Extensions` in the catalog, which declares that the file uses the store, for readers of PDF 1.7;
- a new modification date, in the information dictionary or in the metadata.

Should this program treat such an update as no change, or as a change nobody can rank?

## What it does today

It says that the update holds something it cannot place, at every level. ADR 9797 decided that for `/Extensions`: the entry
is optional, so it is not *necessary*. About 85 of the 1345 signed files in the census add a store and `/Extensions`
together.

## The choices

1. **Keep it as it is.** It is the letter of the standard. An honest file archived by a common program is told that it
   was changed in a way that cannot be ranked.
2. **Admit `/Extensions` alone**, where it gains entries and loses none. It shows nothing and does nothing.
3. **Admit both.** The date and the metadata are shown to a person, in the properties window, and an attacker could write a
   title or an author there.

## Recommendation

The second. A declaration that the store is there is about the store and nothing else, and no reader shows it. Metadata is
something a person reads, so a change of it should be said.
