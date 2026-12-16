# Q2486 — Does the ring's copy out of the shared mapping stay a plain copy under a stated argument, or become a volatile or atomic one?

Source: round 2985, on finding 2485-O09; ADR 3515.
Status: **open** — answered when `A2486-does-the-rings-copy-stay-a-plain-copy-under-a-stated-argument-or-become-volatile.md` exists beside this file.

## What the round found

`inherited_descriptors::shared_mapping::Reader::copy_out` copies a slot out of a mapping the confined
worker writes, with `std::ptr::copy_nonoverlapping`. ADR 3515 argues it on two grounds: the host
forms no reference into the mapping, and `u8` has no invalid value, so a racing write changes only
which bytes arrive. Neither is an argument that the copy is *race-free*. A non-atomic, non-volatile
read of memory another party writes at the same time is a data race in Rust's abstract machine,
whatever the element type, and the copy is neither an atomic nor a volatile access. Round 2985 wrote
that into the module's comment and left the code as it was.

What the copy stands on today is a position, not a proof: the writer is another process, so the
compiler sees none of its stores and has no code to reorder against; it can only fail to assume the
source stable, and it makes no second read of the source.

## The ask

**Does the copy stay a plain `copy_nonoverlapping` under that stated position, or does it become a
copy the abstract machine defines (a volatile read of each word or byte, or an atomic byte view)?**
Stay / change.

*Recommendation: stay, with the position stated in the module as now.* The two differ in what the
abstract machine promises, not in an instruction any compiler emits for one call whose source is
not read again; a volatile or atomic copy gives up `memcpy`'s width on every slot of every stream,
and its cost has not been measured. Against it: "the compiler cannot see it" is a position about
today's compilers, and the host side is the one that reads what an untrusted process writes.

## Meanwhile

Nothing in behaviour changes. A *change* is a new ADR beside 3515, the copy replaced, a measurement of
the ring's throughput before and after, and `confined-transport`'s ring tests as the regression
check; Miri does not model another process, so no test can show the race either way.
