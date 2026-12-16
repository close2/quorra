# 7885 — A file-select read is counted on the thread that asked for it

Session 2960. Status: **accepted and built** (`viewer_host::chosen_reads`, read by
`a_typed_path_is_read_once_at_its_commit` in `viewer-host`'s `host_mappings` and by the GTK, Qt and
`viewer-ui` windows' tests of the same rule). Amends ADR 3041's instrument; ADRs 1216, 3021.

## The question

ADR 1216's rule is one read of a typed file-select path when the person finishes with the field,
never one per keystroke (no clause times the read: §12.7.5.3 says only that the text "represents
the pathname of a file whose contents shall be submitted"). ADR 3041 holds it with a count,
`chosen_reads`, which was a process's: one `AtomicUsize` that every call of `read_chosen` raised.

`cargo test` runs a binary's tests on threads of one process. In `host_mappings`,
`table_231_bit_21_makes_a_persons_text_a_file_rather_than_a_value` calls `commit_of` three times
that reach `read_chosen` (a file, an empty value refused as unnamed, a path that names nothing), and
whichever of them landed between `a_typed_path_is_read_once_at_its_commit`'s two readings of the
count was counted as that test's. CI run 49695529403 failed so: 3 where 1 was claimed. The two tests
run alone together fail 154 times in 300, the count reading 1, 2, 3 or 4. Nextest, one process a
test, never showed it. The rule was held; the instrument counted reads it did not own.

## The construction

The count is the calling thread's: a `thread_local!` `Cell<usize>`. It misses none of a thread's
own reads, because every route to `read_chosen` — `commit_of`, `TypedPaths::commit`, and the four
windows above them (GTK, its confined twin, Qt, `viewer-ffi`, `viewer-ui`'s typing) — returns the
bytes it read to its caller, so the read is made on the thread that asked. A window that moved the
read to a worker would have to hand the bytes back across a channel, and its test's count would
then read 0 where 1 is claimed: a failure that says so, not a pass.

## Not done

Serialising the tests that reach `read_chosen` behind a lock in each test file: every new test that
reads a chosen file would owe the lock, and forgetting it is the same flake again.
