# 10090 — A file reads one way whatever is asked for first

Status: accepted. 2026-12-25. Review 3295, as audited by review 3304 (finding C01). Clauses:
ISO 32000-2 §7.3.10, §7.3.8.2, §7.5.7, §7.5.8.3, §7.6.2.

## Context

Reading an object can need others: an indirect `/Length`, an indirect `/Filter`, or the object
stream a compressed object lives in. A file may point any of those at the object being read. ADR
9959 found one place this bites — an object stream whose `/DecodeParms` is one of its own members
is a cycle when it is reached through that member and none when it is reached through another — and
declined to make the answer one way, leaving the comparison to refuse where it could not tell. The
answer there was a matter of which object was asked for before the other, and not of the file alone.

A second case is encryption. Everything read on the way to a file's key was read from ciphertext,
and anything decoded with a filter is a filter chain's opinion of bytes that were never plaintext.
So
whatever keeps a reading has to drop it once the key exists, each new place such a reading is kept
included.

## Decision

1. **One value, whichever object was asked for first.** An object at an offset that is
   asked for while its thread reads another is read for its value alone and leads to no third
   (`parse_value_at`), since the one kind that
   would lead on — a stream — is no length, name or parameter whatever it holds. So a stream whose
   `/Length` names a stream (§7.3.8.2) is cut at its `endstream` and the repair recorded, however long
   a chain of such streams the file writes. A compressed object is `expand_object_stream`'s to answer or to withhold. What each thread is reading is kept
   per thread (`Reading`), and a count of the object streams under way lets `get` ask which thread
   only while there is one.

2. **A stream that needs itself, or needs one that does, is read with null for everything its
   dictionary names in an object stream** — which is what §7.3.10 gives a reference that leads to no
   object: "An indirect reference to an undefined object shall not be considered an error by a PDF
   processor; it shall be treated as a reference to the null object." Every other stream is read
   with the values the file states. Of what an object stream's
   dictionary names, §7.5.7 keeps the value of its `/Length` alone out of object streams and
   says nothing of the rest, so the null for the rest is a choice built on §7.3.10. Whether a stream
   is one of those is a fact about the file, so its members read one way.

3. **A row of more than `MAX_REFERENCE_DEPTH` object streams, each needed by the one before, is a
   cut and not a cycle**, read the same way (`Needs::TooMany`). The cut is recorded for the first of
   the row (`give_up_the_row`), the only one of which it is known.

4. **A stream or a null read for another object's value is kept apart from what `get` answers**
   (`named_for_a_value`): the stream has no data there, and one past this reader's bound is null when
   it is asked for itself. Every other value is the same either way and is kept in the one cache.

5. **Everything read before the key, or before a rebuilt cross-reference table, is dropped.**
   `Document::forget_what_was_read` clears the object cache, `named_for_a_value` and the expanded
   object streams; after the key the decoded bytes are dropped too. One function serves both the key
   (`encryption.rs`) and the rebuilt table, because in both the thing the objects were read with has
   changed.

6. **The stream an entry of type 2 names (§7.5.8.3, Table 18) is read in the role of an object
   stream** (`StreamRole::Objects`), so that whether a file specification names it as well is not
   asked: that is a pass over every object of the file, the members of this stream among them.

## Not chosen

A record of what is being read shared between threads. It would read an object for its value alone,
for a thread that wants all of it, merely because another thread was reading — a wrong answer
produced by timing, the one kind this program must not have. Two threads that both miss the cache
duplicate the parse instead, and the cache makes that the last time.

## Consequences

`Document::has_circular_object_streams` says whether a document met a stream that needs itself or a
row past the bound, which the comparison of two revisions asks (ADR 10091). This is what
ADR 9959's "Not chosen" section called worth doing and did not wait for. An object read costs one
atomic load and one atomic add beside what it cost, and an object stream a few locks. Tests: `one_reading.rs` —
`a_stream_that_holds_its_own_parameters_reads_one_way`,
`streams_that_hold_each_others_parameters_read_one_way`,
`a_stream_whose_parameters_another_holds_reads_with_them`,
`a_row_of_streams_past_the_bound_reads_one_way`, `a_length_that_is_a_stream_reads_one_way`,
`a_stream_past_the_bound_reads_one_way_as_a_value`,
`a_rebuilt_table_reads_what_was_asked_for_while_it_was_built`;
`hostile_shapes::a_chain_of_indirect_lengths_ends_in_a_repair_not_an_overflow`; and
`encryption_fixtures::a_length_read_before_the_key_is_read_again_after_it` for the drop at the key.

## Still open

A rebuilt table that lists a stream whose own parameters are themselves compressed can carry a wrong
member list; this is as it was before this round and is not closed here. Finding C01
described a signed, encrypted file whose update passes for no change. That file has no test of its
own: the test above holds what it rests on, one reading of a stream before and after the key.
