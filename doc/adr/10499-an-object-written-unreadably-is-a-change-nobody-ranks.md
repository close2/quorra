# 10499 — An object an update wrote unreadably is a change nobody ranks

Status: accepted. Session 3391. Finding 3390-C03, and what stood beside it. Clauses: ISO 32000-2 §7.3.9, §7.3.10, §7.5.7, §12.8.2.2.2.
Completes ADR 9959; amends ADRs 10440 and 10470.

## Context

This reader has two answers for an object it cannot read where the table files it: the last writing of that object whose header it can
read, or null. The comparison took either for what the update says:

- an action written again as a script in a damaged dictionary read as null, and so as an action taken away, permitted at level 3. A value
  passed so at level 2, and an appearance as one that is not there;
- where the signed object has a header of its own, that one was read in its place, and the update counted as having written it again
  unchanged, permitted at every level. A page object could be replaced so.

A program that repairs what this one gives up on shows what the update wrote. ADR 9959 has this rule for an object no table moved.

## Decision

1. **An object the updates wrote and this reader could not read is one nobody can rank**, at every level, and the report says that a
   later update wrote it in a way this program cannot read.
2. It is so where the reader finds the object nowhere, and where what it finds is an older writing than the one the entry is for: it stands
   in the signed bytes although the entry points past them; or the entry leads to a header of that number whose object does not parse; or a
   header of that number whose object does not parse stands after the one found. It makes no difference which kind of object it is: a page's
   content may be an array and a note's text a string (`revision/unread.rs`). `Document::found_at` answers where an object was found, and is
   asked only of a changed object that reads as null or was not found at its entry.
3. **An entry that is some bytes off its own object leads to it all the same**: the object found stands among the updates.
4. **An object of an object stream is written where its stream is** (§7.5.7). Where the stream of an update does not parse or does not decode,
   and the reader answers with an older stream of that number, none of its objects can be ranked.
5. An object that nothing leads to stays outside the document, readable or not (ADR 9957).

## Not chosen

*Asking the log of repairs.* It holds a bounded number of sites, and says that an object did not parse once and not which writing.

## Consequences

An honest update refused by this is one whose program wrote a broken object, or an entry for an object that it never wrote and that the
document names. Nothing can be said of what such an update did. An object damaged when it was signed, and left as it was, is no change.

**The syntax says what is a header.** Text like `7 0 obj` in a string (§7.3.4.2) or a comment (§7.2.4) begins no object. So every object of the
updates is read, not only those of the numbers asked for, and what looks like a header inside one that was read to its end, or in a comment after it, is
known as such: in the object that was found, whatever kind it is, it is part of what was compared; in another object or a comment it counts only
where the entry leads at least as near to it as to the object found, because a program that looks for the header about the entry then finds it. Two
things hide nothing: a stream, whose `/Length` may reach over what stands after it, and a value cut by the end of the bytes, as a string that
nothing closes is.

What is left: a program that rebuilds a file by searching it for lines like `7 0 obj` takes one in a string too. An update that gives it such a
line in another object, and an entry some bytes off, is told as no change. By the standard it is none, and the string itself is compared wherever
the document names it. The other way round, looking for headers can still refuse a sound update, where two things meet: the entry of an object is off, and
after the object stands something in the data of a stream that looks like a header of its number and does not parse. Where every entry is right
nothing is looked for.

The search reads the updates' bytes once, and only where an object was found away from its entry. A header is read to the next one, and over the
rest of the file only from an allowance of the file's length; past that it counts as unread.

Tests, in `what_reads_otherwise`: `an_object_an_update_wrote_unreadably_is_not_taken_away`,
`a_signed_object_read_in_place_of_a_damaged_one_is_changed`, `an_older_array_or_string_read_in_place_of_a_damaged_one_is_changed`,
`members_of_an_older_stream_read_in_place_of_a_damaged_one_are_changed`, `what_looks_like_a_header_after_an_object_is_no_newer_writing`,
`what_looks_like_a_header_in_any_string_or_comment_is_no_writing` and
`a_damaged_writing_after_an_open_string_or_where_the_entry_leads_is_a_change`.
