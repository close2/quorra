//! Interpretations run in parallel, each on a thread of its own rather than on `rayon`'s pool.
//!
//! **Why not the pool.** [`crate::content`]'s `MAX_FORM_DEPTH` is a bound on stack, argued for
//! *one* interpretation, and the rasterisation after it, on a thread of [`STACK`]. A thread of
//! `rayon`'s pool that waits on a nested region does not block: it runs queued jobs on top of the
//! waiting frame (rayon-core's `wait_until_cold`, and `rayon::yield_now` where this crate calls it
//! on purpose — the DCT decode's bands and the divided read's `hear`). Where an interpretation is
//! itself one item of a pool's `par_iter`, every nested region inside it is a point where the next
//! item's whole interpretation can be stacked above it, and that one can do the same: nothing
//! bounds the count but the items queued. Sixty-four pages of sixty forms each, ending in a JPEG,
//! were stacked 18 MB deep on one thread of a two-thread pool and overflowed one of 2 MiB
//! (`pdf-transform`'s `tests/nested_pools.rs`, review 2317's C01, ADR 3941).
//!
//! **What a thread of its own changes.** A nested region entered from a thread that is not one of
//! the pool's hands its work to the pool and *blocks* until it is done — `rayon` injects it and
//! waits on a latch, and the crate's own waits ask `rayon::current_thread_index` and block where
//! it is `None`. So a thread made here holds exactly one item at a time, and the depth argument
//! holds on it as written. The pool's threads still do every nested region's work.
//!
//! **What it costs.** One thread started per [`map`] call and per thread asked for — tens of
//! microseconds each, against items that are whole pages or whole documents. The viewer's own
//! render thread is not a pool thread and does not come here.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The stack each thread is given, stated rather than defaulted: the standard library's own
/// default for a spawned thread, which is the stack `MAX_FORM_DEPTH`'s argument is made for, and
/// which a `RUST_MIN_STACK` in the environment would otherwise change under it.
pub const STACK: usize = 2 << 20;

/// `work` over every item of `items`, on up to `threads` threads of [`STACK`] started for the
/// call, each with its own state from `init`; the answers in the items' order.
///
/// Each thread takes the next item not yet taken, so a slow item holds one thread and not a share
/// of the list. Where one thread is all that is wanted and the caller is not one of `rayon`'s
/// threads, the items run on the caller, which already blocks where a pool thread would not.
///
/// A caller that is one of `rayon`'s threads does not block while the items run: it runs the
/// pool's queued work, as a nested region would, because the items' own nested work is queued on
/// that pool. What it finds there is never one of *this call's* items — they are all on the threads
/// started here — but it may be a sibling of the caller's own: where the caller is an item of an
/// outer `par_iter`, `rayon::yield_now` takes the next half of that loop off this thread's deque
/// and runs it on the waiting frame, and that outer item may wait in this function in turn. So as
/// many outer items can stack on one pool thread as that loop queued there, each holding its own
/// frames up to its call of this function (ADR 8671). The depth argument for an interpretation
/// still holds, because no interpretation run through here is on that thread; what an outer item
/// does on its own frames before it gets here is not bounded by this function, which is why an
/// outer loop over documents is made with this function and not with a `par_iter`.
///
/// # Errors
///
/// The operating system's, where not one thread could be started. Threads past the first that
/// cannot be started are done without: the started ones take their items.
///
/// # Panics
///
/// Where `work` or `init` panicked on one of the threads: the scope joins every thread and then
/// panics on the calling thread.
pub fn map<T, State, Answer, Init, Work>(
    items: &[T],
    threads: usize,
    init: Init,
    work: Work,
) -> std::io::Result<Vec<Answer>>
where
    T: Sync,
    Answer: Send,
    Init: Fn() -> State + Sync,
    Work: Fn(&mut State, usize, &T) -> Answer + Sync,
{
    // not a repair: a thread count the caller asked for, not a value the file states.
    let wanted = threads.clamp(1, items.len().max(1));
    if wanted == 1 && rayon::current_thread_index().is_none() {
        let mut state = init();
        return Ok(items
            .iter()
            .enumerate()
            .map(|(at, item)| work(&mut state, at, item))
            .collect());
    }
    let next = AtomicUsize::new(0);
    let answered: Mutex<Vec<(usize, Answer)>> = Mutex::new(Vec::with_capacity(items.len()));
    let ended = AtomicUsize::new(0);
    let take = || {
        // Counted on the way out, a panic's included, so that a pool thread waiting below for
        // every thread to end is not left waiting for one that unwound.
        let _ending = Ending(&ended);
        let mut state = init();
        let mut mine = Vec::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(at) else { break };
            mine.push((at, work(&mut state, at, item)));
        }
        answered
            .lock()
            // not a repair: a poisoned lock of this call's own threads, whose panic the scope
            // re-raises below.
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .extend(mine);
    };
    std::thread::scope(|scope| {
        let mut started = 0_usize;
        let mut refused = None;
        for _ in 0..wanted {
            // Unnamed, as `rayon`'s own threads are: naming a thread is a `prctl` the confined
            // workers' system-call filter kills the process for, and these threads are started
            // inside that confinement.
            match std::thread::Builder::new()
                .stack_size(STACK)
                .spawn_scoped(scope, take)
            {
                Ok(_) => started = started.saturating_add(1),
                Err(error) => refused = Some(error),
            }
        }
        if started == 0 {
            return refused.map_or(Ok(()), Err);
        }
        // A caller on a pool thread runs the pool's work until its threads are done, rather than
        // blocking: their nested work is queued on this pool, and a pool every thread of which
        // blocked here would have nobody to run it. What this thread may run meanwhile is nested
        // work, or a sibling of an outer `par_iter` this caller is an item of, never one of this
        // call's items: those are all on the threads started above. `rayon` offers no wait that
        // runs injected work and leaves the local deque alone, so the sibling is the price of not
        // deadlocking (ADR 8671).
        if rayon::current_thread_index().is_some() {
            while ended.load(Ordering::Acquire) < started {
                if rayon::yield_now() != Some(rayon::Yield::Executed) {
                    std::thread::sleep(std::time::Duration::from_micros(200));
                }
            }
        }
        Ok(())
    })?;
    let mut answered = answered
        .into_inner()
        // not a repair: as above.
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    answered.sort_unstable_by_key(|&(at, _)| at);
    Ok(answered.into_iter().map(|(_, answer)| answer).collect())
}

/// Counts a thread of [`map`]'s as ended when it is dropped, however the thread ends.
struct Ending<'a>(&'a AtomicUsize);

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::map;

    /// The answers come back in the items' order whatever order the threads finished in.
    #[test]
    fn answers_keep_the_items_order() {
        let items: Vec<usize> = (0..200).collect();
        let answers = map(
            &items,
            4,
            || 0_usize,
            |seen, at, item| {
                *seen += 1;
                assert_eq!(at, *item);
                item * 2
            },
        )
        .expect("threads start");
        assert_eq!(
            answers,
            items.iter().map(|item| item * 2).collect::<Vec<_>>()
        );
    }

    /// No item runs on a thread of `rayon`'s pool, even where the call is made from one.
    #[test]
    fn no_item_runs_on_the_pool() {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .expect("a pool");
        let items = [0_u8; 16];
        let on_the_pool = pool.install(|| {
            map(
                &items,
                1,
                || (),
                |(), _, _| rayon::current_thread_index().is_some(),
            )
            .expect("threads start")
        });
        assert!(on_the_pool.iter().all(|on| !on));
    }

    /// A caller that is the pool's only thread, and items whose nested work needs that pool: the
    /// caller runs the nested work while it waits, where blocking would never end.
    #[test]
    fn a_pool_caller_runs_the_items_nested_work() {
        use rayon::iter::{IntoParallelIterator as _, ParallelIterator as _};
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .expect("a pool");
        let items = [10_u64, 20, 30, 40];
        let sums = pool.install(|| {
            map(
                &items,
                4,
                || (),
                |(), _, &item| pool.install(|| (0..item).into_par_iter().sum::<u64>()),
            )
            .expect("threads start")
        });
        assert_eq!(sums, [45, 190, 435, 780]);
    }

    /// What a pool caller's wait does stack (ADR 8671): where `map`'s caller is itself an item of
    /// an outer `par_iter` on a one-thread pool, the wait runs that loop's other items on its own
    /// frame, so more than one outer item is in progress on the one thread at once. None of the
    /// inner items runs on the pool, which is what the depth argument for an interpretation needs.
    #[test]
    fn a_pool_caller_s_wait_stacks_its_own_siblings_and_never_an_item() {
        use rayon::iter::{IntoParallelIterator as _, ParallelIterator as _};
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .expect("a pool");
        let active = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        let on_the_pool = AtomicBool::new(false);
        pool.install(|| {
            (0..64_u32).into_par_iter().for_each(|_| {
                let now = active.fetch_add(1, Ordering::SeqCst).saturating_add(1);
                peak.fetch_max(now, Ordering::SeqCst);
                map(
                    &[0_u8; 2],
                    2,
                    || (),
                    |(), _, _| {
                        if rayon::current_thread_index().is_some() {
                            on_the_pool.store(true, Ordering::SeqCst);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(2));
                    },
                )
                .expect("threads start");
                active.fetch_sub(1, Ordering::SeqCst);
            });
        });
        assert!(
            !on_the_pool.load(Ordering::SeqCst),
            "an item ran on the pool"
        );
        assert!(
            peak.load(Ordering::SeqCst) > 1,
            "the one pool thread's wait ran a sibling outer item on its frame"
        );
    }

    /// No items, no threads, no answers.
    #[test]
    fn nothing_to_do_is_nothing() {
        let items: [u8; 0] = [];
        let answers = map(&items, 8, || (), |(), _, item| *item).expect("nothing to start");
        assert_eq!(answers, Vec::<u8>::new());
    }
}
