# 10342 — A date a save wrote is told from a change to the document

Status: accepted. Session 3352. `doc/questions/A2770`. Clauses: ISO 32000-2 §7.9.4, §12.8.2.2.2 Table 257, §14.3.2, §14.3.3
Table 349, §14.3.4; ISO 16684-1. Amends ADR 9702.

## Context

A program that fills a field in a certified document and saves it writes the time of the save beside the field: `/ModDate` in
the information dictionary, `xmp:ModifyDate` and `xmp:MetadataDate` in the metadata stream. Table 257 lists neither, so an
honest form came back as a document changed in a way its author does not permit. The owner's answer: at levels 2 and 3 the
dates alone are admitted, level 1 stays strict, and any other property stays a change.

## Decision

1. **`Kind::ModificationDate`** is an information dictionary or a metadata stream that says another date and nothing else. It
   is permitted at levels 2 and 3 and not at level 1, and Table 258 names no right for it.
2. **The dictionary is compared entry by entry.** `/ModDate` alone may differ, and what it now is has to be a date in
   §7.9.4's form. The trailer may name another object than it did; what is compared is then what the two trailers name.
3. **The packet is compared property by property**, as ISO 16684-1's data model and not as text: a property is known by its
   namespace and not by its prefix, written as an attribute or as an element, and padding is no property. The two dates have
   to be plain values that are dates.
4. **What cannot be read whole is a change.** That is a packet over 1 MiB, one with a comment, a document type, a property
   stated twice, or anything the reader has no meaning for; and a metadata stream whose dictionary differs in more than the
   entries that say how it is encoded, or that keeps its data in another file.
5. **The object has to be that and nothing else.** One that the signed revision or the update also uses in another place, a
   page's font for example, is judged by that place.

## Not chosen

- *Comparing the XMP this program displays.* That reader is lenient, since it is there to show what it can. A property it
  passes over would be a change nobody is told of.
- *Asking that the date be later than the signed one.* The owner's rule is about which property moved, and a clock set wrong
  is not a change to the document. The value is not vouched for, and the report does not say it is.
- *Admitting a date taken away, or a metadata stream where there was none.* Both state more than a new time.

## Consequences

The person is still told: the note on a certified document says how many of the changed objects only give the date of the last
change. An update that holds a store and a new date is not ranked, as before, because Table 257 sets aside an update that
holds *only* the data of the store. A `/ModDate` written in UTF-16 stays a change.

Tests: `revision::tests::what_a_save_says_besides`; `viewer-core`'s `notes`, `what_an_update_held_besides_is_said_where_all_of_it_is_permitted`.
