# 10499 — An object an update wrote unreadably is a change nobody ranks

Status: accepted. Session 3391. Findings 3390-C03, 3446-C01 to C04 and 3454-C01 to C08, and what stood beside them. Clauses: ISO 32000-2 §7.3.9, §7.3.10, §7.5.7, §12.8.2.2.2.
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
2. **Every place in the updates' bytes that this project's own readers could take for a writing of the object is on one list, and there is
   one rule for leaving it** (`revision/unread.rs`). The readers are the parser, the scan for headers, and the rebuild of a table with its
   object streams. Where an object was found away from its entry, or nowhere, each place *after* the one found is a change nobody can rank,
   readable or not, unless the syntax has it inside a string, a comment or a stream's data. One before it, or inside one of those, counts
   where the entry leads at least as near to it as to the one found. It makes no difference which kind of object it is: a page's content may be
   an array and a note's text a string. What is on the list:
   - each header, with its number, whatever follows it. A generation this reader takes for zero, a sign, and a digit that follows a letter make
     no difference. Where the number is past any an object can have, the place may be any object's;
   - each object stream, for each of its members, whether or not a table names it (`Document::packed_at`). Where its members were not read, it
     may hold any object, and so may whatever does not parse and has the word `stream` in it;
   - each `obj` that a comment may part from its numbers, for any object.

   Two more are refused: the object found stands in the signed bytes although its entry points past them, and it stands itself inside
   something else. `Document::found_at` answers where an object was found.
3. **An entry that is some bytes off its own object leads to it all the same**: the object found stands among the updates.
4. **An object of an object stream is written where its stream is** (§7.5.7). Where the stream of an update does not parse or does not decode,
   and the reader answers with an older stream of that number, none of its objects can be ranked. Where the stream is found away from its
   entry, each of its objects is looked for beside it as well.
5. **An object that both states find away from its entry is asked too**, though no table moved it: the entry was wrong when the file was
   signed, so every program looks for the object, and may find what an update wrote without an entry. So is one that both read as null.
6. An object that nothing leads to stays outside the document, readable or not (ADR 9957).

## Not chosen

*Asking the log of repairs.* It holds a bounded number of sites, and says that an object did not parse once and not which writing.

## Consequences

An honest update refused by this is one whose program wrote a broken object, or an entry for an object that it never wrote and that the
document names. Nothing can be said of what such an update did. An object damaged when it was signed, and that no update wrote, is no change.

The 1 345 signed files of the census are judged as before, at every level. That does not price the rule: in none of them is a changed object
read away from its entry.

**The syntax says what is a header, and only the syntax.** Text like `7 0 obj` in a string (§7.3.4.2, §7.3.4.3) or a comment (§7.2.4) begins no
object. Where those stand is asked of the updates' bytes from the end of the signed ones on, token by token, by a scan that repairs nothing
(`revision/hidden.rs`). It is not asked of this reader's objects: each repair of theirs moves the end of something, and so hides what stands after
it. An object without a value takes the next header's number for one; a `<` that nothing closes ends at the `>>` of a damaged dictionary; a stream
inside an array hides its data; and what looks like a header in a stream's data, or in a comment, opens a string that no object has. The scan
stops at the first byte that is not what the syntax has there (it does not look at
what a dictionary's keys are), and nothing from that object on is said to be hidden. A stream is passed over only by the one direct `/Length` of its dictionary with `endstream` where it ends, since two readers may take any other to end in two places. The comment
that the signed bytes end in, `%%EOF`, goes on to the end of its line.

What is hidden so counts only by the rule of the nearer entry: a program that looks for the header about the entry finds it. It makes no
difference that it stands in the object found: a comment was compared with nothing, and an entry led into a string leads elsewhere all the same.

What is left: a program that rebuilds a file by searching it for lines like `7 0 obj` takes one in a string or in an attached file too. An
update that gives it such a line there, and an entry some bytes off, is told as no change. By the standard it is none. Nor is it looked into
whether another program reads fewer or more members out of a sound object stream than its `/N` states. The other way round, looking for
headers can still refuse a sound update, where two things meet: the entry of an object is off, and after the object stands something that looks
like a header of its number, in the data of a stream whose length is another object, or in a string or a comment behind such a stream or a
damaged object; or a damaged object that may be an object stream. Where every entry is right nothing is looked for.

The search is linear in the updates' bytes. They are read for headers, by the scan, and object by object, a stream's dictionary once more by the
scan and an object stream once more by the document. An object is read to the next header, and over the rest of the file only from an
allowance of the file's length; past that it counts as one that does not parse. The object streams are read within the file's length and
16 MiB; past that, or after one that was not read, each may hold any object. The places of one number are walked once for all that ask, an
object stream's members among them; those that may be any object's are searched and never walked.

Tests, in `what_reads_otherwise`: `an_object_an_update_wrote_unreadably_is_not_taken_away`,
`a_signed_object_read_in_place_of_a_damaged_one_is_changed`, `an_older_array_or_string_read_in_place_of_a_damaged_one_is_changed`,
`members_of_an_older_stream_read_in_place_of_a_damaged_one_are_changed`, `what_looks_like_a_header_after_an_object_is_no_newer_writing`,
`what_looks_like_a_header_in_any_string_or_comment_is_no_writing`,
`a_damaged_writing_after_an_open_string_or_where_the_entry_leads_is_a_change`,
`a_writing_the_entry_leads_nearer_to_is_a_change_and_so_is_one_with_an_entry_elsewhere`,
`a_later_place_that_may_be_the_object_is_a_change_wherever_it_stands`, `what_stands_in_a_comment_beside_the_object_was_not_compared`,
`a_later_writing_of_an_object_signed_off_its_entry_is_a_change`, `a_later_writing_of_a_member_of_a_stream_off_its_entry_is_a_change` and
`a_header_in_the_comment_the_signed_bytes_end_in_hides_nothing`; in `what_a_change_costs`,
`places_that_may_be_any_objects_are_not_walked_for_each_object`;
in `revision/hidden.rs`, `the_scan_passes_over_what_the_syntax_has_and_stops_at_the_rest`; in `pdf-syntax/tests/packed_at.rs`,
`an_object_stream_no_table_names_says_which_objects_it_holds`.
