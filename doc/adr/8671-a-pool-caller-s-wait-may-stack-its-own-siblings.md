# 8671 — A pool caller's wait in `own_threads::map` may stack its own outer siblings, never an item

Session 3059. Status: **accepted**; corrects ADR 3941's claim. Finding 2387-Y07. Context: ADR 3941; ADR 0793 (the depth bound is a
bound on stack); `tools/conformance/tests/parallel_walks.rs`.

ADR 3941 says what a pool thread waiting in `map` can find is "nested work or another caller's wait, never an item, so what stacks on
it is small frames". The first half holds — `map`'s items are all on the threads it starts, which `no_item_runs_on_the_pool`
pins — but the second does not. Where `map`'s caller is itself an item of an outer `par_iter`, `rayon::yield_now` takes the next half
of that loop from this thread's deque and runs it on the waiting frame; that outer item may call `map` and wait in turn, so as many
outer items stack on the one thread as the loop queued there, each with its own frames up to its call. A run now confirms it:
`a_pool_caller_s_wait_stacks_its_own_siblings_and_never_an_item` sees more than one outer item active on a one-thread pool.

**Decision: the claim is corrected, the code is kept.** `rayon` has no wait that runs injected work and leaves the local deque alone,
and blocking deadlocks a pool every thread of which is in `map`, since the items' nested work is queued on that pool. What the
stacking costs is the outer item's own frames, not an interpretation's: `MAX_FORM_DEPTH`'s argument still holds for every
interpretation run through `map`. An outer loop whose items do deep work before they reach `map` is therefore made with `map` and not
with `par_iter`, which `parallel_walks` already enforces for the walks; `corpus-classes`' one `par_iter` is held there with its reason
(`classify` opens a document and counts its pages: nothing that interprets or waits in `map`).
