# Q2770 — Is a form filled in on a certified document still "filled in" when the save also dates the document?

Status: open. Asked by session 3269. Nothing waits on it.

## The question

A certified document says what may be changed after it: nothing (level 1), forms filled in and signed (level 2), or
annotations too (level 3). ISO 32000-2 Table 257 lists what each level permits and ends: "other changes shall invalidate
the signature".

A program that saves a filled form usually writes one thing more. It sets the modification date, in the information
dictionary (§14.3.3), in the metadata stream (§14.3.2), or in both. Neither is in Table 257's lists.

Should such a save be reported as what the person did, or as a change nobody can rank?

## What the standard says

- Table 257 names no metadata at any level, and its lists are closed.
- §14.3.3 calls the modification date "The date and time the document was most recently modified". A program that saves and
  leaves it alone writes a false date. Table 349 requires it where the page-piece dictionary is used.
- The working group was asked whether an update "can … include an updated Metadata stream", in a comment on its issue 131,
  which has no answer. Its issue 132 is parked. The one agreed erratum to Table 257 is about the type of `/P`.

So the standard leaves two of its own sentences against each other, and I found nothing that settles it.

## What it does today

The update is reported as holding something that cannot be placed, at every level, and the objects are counted.

Of 1345 signed files, 1576 signatures in 1250 files could be compared with the whole file:

| what the comparison could not place | signatures | files |
|---|---|---|
| the metadata stream, alone or with other things | 171 | 153 |
| the information dictionary, alone or with other things | 224 | 183 |
| these two and nothing else | 83 | 64 |
| these two and the catalog that names them | 126 | 101 |

Few of them carry a certification: of 255 certified files, 9 have an update that touches either (level 1: one, level 2:
seven, level 3: one). The others are ordinary signatures, where no level is stated and the report only says what moved.

## The choices

1. **Keep it as it is.** The letter of Table 257. An honest form filled in by a common program is told that it holds a
   change nobody can rank.
2. **Admit the dates alone at levels 2 and 3**: `/ModDate` in the information dictionary, and in the metadata the properties
   `xmp:ModifyDate` and `xmp:MetadataDate`, where nothing else of either reads otherwise. Any other property stays a change.
3. **Admit both objects whole at levels 2 and 3.** Simple, and it lets a later hand change the title and the author of a
   certified document unsaid.
4. **Keep the verdict and say it better**: name the metadata as its own kind of change, "the document's date and properties",
   and leave it to the reader.

Level 1 stays as it is under every choice: there nothing may change, and Q2772 asks about the one exception it has.

## Recommendation

The second. The date is what the standard has a saving program write, it says nothing about the content, and every other
property is still reported. It costs one comparison of two metadata packets, property by property.
