# 11112 — An object is at its entry only where its first digit is, and only by an entry that every program reads alike

Status: accepted. Session 3465. Review 3455, C01 to C09. Clauses: ISO 32000-2 §7.5.4, §7.5.3, §7.5.7, §7.3.7, §7.3.10, §7.2.4.
Amends ADR 10499: its decisions 2 and 5, and what its consequences say of the scan.

## Context

ADR 10499 has one list of the places where an update may have written an object, and one rule for leaving it. The list held. What let six files
through was the question before it: whether the list is asked. *Read at its entry* was taken for more than it says, three times, and three
ways off the list were wider than the syntax.

## Decision

**The list is asked for every object unless its entry is certain to be right.** That is where all of this holds:

1. **Each update states one entry for it that is read.** An entry declared and not read, one of two that differ in one section, and one in a
   subsection whose numbers this reader corrected are no entries that agree with the signed one: nothing is compared, and the object is one nobody
   can rank (`XrefTable::stated_in_doubt_from`). Both entries of such a pair may lead into the signed bytes, to an older writing,
   so it would not do to ask the list.
2. **The entry leads to the first digit of the object's number.** §7.5.4 has it count the bytes to the beginning of the object. White-space
   and comments before it are passed over by the parser, and a program that looks for a header there finds what stands in the comment.
   `Document::found_at` answers with the digit's place. An entry a line end early, as many honest files have it, is by itself no change: the list
   is asked, and holds nothing.
3. **A member of an object stream is held by that stream.** That is known when it is decoded, so a member is asked after where the list names it.

**The rule of the nearer place goes by the entry wherever it leads**, into the signed bytes too.

**A place leaves the list only by the syntax of a sound object**:

4. The scan takes one value in an object, where two numbers and `R` are one, and none between the objects but the dictionary of a trailer.
   A string anywhere else ends it.
5. What does not parse has no known end. It is searched for `stream` up to the next header only where nothing in it may open a string or a comment that holds
   that header, and else to the end of the file. A dictionary that says it is an object stream and has no data may hold any object.
6. An object stream that states a key twice is one that was not read (§7.3.7 has no rule for which of the two counts).

## Consequences

An honest update is refused by this where one section states two entries for a number that differ, or leaves one unread, and that number is
an object of the signed file. Of the entry off by some bytes, ADR 10499's price stands. The census over signed files was not run again.

The list is made where an entry is not certain, so for each file with object streams: one pass over the updates' bytes. The counted tests of
`what_a_change_costs` hold as they stood.

Tests: in `what_reads_otherwise`, `an_entry_an_update_stated_and_nobody_read_is_a_change`,
`an_entry_that_leads_ahead_of_the_header_is_not_at_it`, `a_later_writing_of_an_object_signed_a_line_end_after_its_entry_is_a_change`,
`a_place_leaves_the_list_only_by_the_syntax_of_a_sound_object`, `an_entry_leads_to_a_header_a_comment_parts` and
`a_later_writing_of_a_member_the_signed_stream_lacks_is_a_change`; `pdf-syntax/tests/stated_in_doubt.rs`; `pdf-syntax/tests/packed_at.rs`.
