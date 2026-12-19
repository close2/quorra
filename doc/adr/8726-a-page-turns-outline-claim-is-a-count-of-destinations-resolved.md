# 8726 — A page turn's outline claim is a count of destinations resolved

Session 3066. Status: **accepted, built** (`pdf_model::destination::destinations_resolved`, read by
`viewer-core`'s `hostile_host_reads`). Context: ADR 4460 (an outline's sections are resolved once),
ADR 7885 (an instrument counted on the thread that asked), ADRs 5021 and 5070.

## The failure

`a_page_turn_names_its_section_without_resolving_the_outline_again` asserted that ten turns took
less wall time than the preparation that resolves the outline. CI failed it: "ten turns took 75.7
ms, the preparation 46.8 ms". The claim is in the name — the outline is not resolved again — and a
ratio of two wall times is a measure of the machine.

## The decision

`Destination::resolve`, the one function both `page_index` and `page_index_with` reach, raises a
thread-local count, read by `destinations_resolved`. The test asserts the preparation resolves
1024 — one per outline item — and the ten turns 0. Thread-local for ADR 7885's reason: `cargo test`
runs a binary's tests on threads of one process. A turn that moved the resolution to a worker would
read 0 where 1024 per turn is the regression, which is the one blind spot; a turn runs on the
thread that handles the command, so none does today.

**Proved discriminating**: with `Open::section_at` changed to call `Outline::section_at_with` on
every turn, the test fails with 10 240 (ten turns of 1024) against 0.

## Not done

A count inside `viewer-core` of calls to `Outline::sections`: a turn that called `section_at_with`
directly would pass it, and the cost being guarded is the destinations, not the call.
