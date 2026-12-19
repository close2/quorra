//! A caller's count is its word, and four entry points that take arrays of it reserve nothing on
//! that word before an element is read (review 2501's I09, ADR 8829).
//!
//! The instrument is this binary's own allocator, which records the largest single request made
//! on the calling thread. A count that names more elements than the caller holds, with the first
//! element refused, must cost an allocation no larger than the refusal needs; and a count past
//! what one array can be (`isize::MAX` bytes) is answered `QUORRA_OUT_OF_RANGE`, never an abort
//! inside `extern "C"`.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ffi::c_char;

use viewer_ffi::{Events, Session, Status};

/// The system allocator, with the largest request this thread made since [`largest_during`] began.
struct Counting;

thread_local! {
    static LARGEST: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: every call is forwarded to `System` unchanged; the only addition is a read and a write
// of a thread-local `Cell` initialised by a constant, which allocates nothing.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LARGEST.with(|largest| largest.set(largest.get().max(layout.size())));
        // SAFETY: the caller's contract for `alloc` is passed through to `System` as it came.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: `pointer` came from `System.alloc` with `layout`, through `alloc` above.
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The status `call` answered, and the largest single allocation it requested on this thread.
fn largest_during(call: impl FnOnce() -> i32) -> (i32, usize) {
    LARGEST.with(|largest| largest.set(0));
    let status = call();
    (status, LARGEST.with(Cell::get))
}

/// A count the caller does not hold, with its first element null: a million entries claimed.
const CLAIMED: usize = 1 << 20;

/// Frees what a call allocated, if it allocated anything.
fn free(events: *mut Events) {
    // SAFETY: `events` is null or what one entry point allocated, freed once here.
    unsafe { viewer_ffi::abi::quorra_events_free(events) };
}

/// One array entry point under test: `(session, pointers, lengths, names, count, events)`.
type Supply = unsafe extern "C" fn(
    *mut Session,
    *const *const u8,
    *const usize,
    *const *const c_char,
    usize,
    *mut *mut Events,
) -> i32;

/// `quorra_trust_anchors` with an empty source, no instant and the first kind.
unsafe extern "C" fn anchors(
    session: *mut Session,
    pointers: *const *const u8,
    lengths: *const usize,
    names: *const *const c_char,
    count: usize,
    events: *mut *mut Events,
) -> i32 {
    // SAFETY: the arguments are passed through as the caller of this shim gave them.
    unsafe {
        viewer_ffi::abi::quorra_trust_anchors(
            session,
            pointers,
            lengths,
            names,
            count,
            std::ptr::null(),
            0,
            0,
            events,
        )
    }
}

/// `quorra_trusted_lists` with an empty source and no instant.
unsafe extern "C" fn lists(
    session: *mut Session,
    pointers: *const *const u8,
    lengths: *const usize,
    names: *const *const c_char,
    count: usize,
    events: *mut *mut Events,
) -> i32 {
    // SAFETY: the arguments are passed through as the caller of this shim gave them.
    unsafe {
        viewer_ffi::abi::quorra_trusted_lists(
            session,
            pointers,
            lengths,
            names,
            count,
            std::ptr::null(),
            0,
            events,
        )
    }
}

/// `quorra_reference_files` with an empty source.
unsafe extern "C" fn files(
    session: *mut Session,
    pointers: *const *const u8,
    lengths: *const usize,
    names: *const *const c_char,
    count: usize,
    events: *mut *mut Events,
) -> i32 {
    // SAFETY: the arguments are passed through as the caller of this shim gave them.
    unsafe {
        viewer_ffi::abi::quorra_reference_files(
            session,
            pointers,
            lengths,
            names,
            count,
            std::ptr::null(),
            events,
        )
    }
}

/// The three entry points that take a byte array per element, by name.
const SUPPLIES: [(&str, Supply); 3] = [
    ("quorra_trust_anchors", anchors),
    ("quorra_trusted_lists", lists),
    ("quorra_reference_files", files),
];

/// Calls `supply` over arrays of one element each, claiming `count` of them.
fn supply_with(supply: Supply, pointer: *const u8, length: usize, count: usize) -> (i32, usize) {
    let mut session = Session::new(800, 1000, 1.0);
    let pointers = [pointer];
    let lengths = [length];
    let names: [*const c_char; 1] = [c"one".as_ptr()];
    let mut events: *mut Events = std::ptr::null_mut();
    let answer = largest_during(|| {
        // SAFETY: the arrays hold one element; every count used here is either refused before
        // an element is read or meets a null first element, so no index past 0 is read.
        unsafe {
            supply(
                &raw mut session,
                pointers.as_ptr(),
                lengths.as_ptr(),
                names.as_ptr(),
                count,
                &raw mut events,
            )
        }
    });
    free(events);
    answer
}

#[test]
fn a_claimed_count_reserves_nothing_before_the_first_element_is_refused() {
    for (name, supply) in SUPPLIES {
        let (status, largest) = supply_with(supply, std::ptr::null(), 0, CLAIMED);
        assert_eq!(status, Status::NullArgument.code(), "{name}");
        // One element of what is held is at least a pointer and a length: a reservation on the
        // claimed count is that many times larger, and nothing the refusal needs comes near it.
        assert!(
            largest < CLAIMED,
            "{name} requested {largest} bytes at once for a count of {CLAIMED} it never read"
        );
    }
}

#[test]
fn a_count_no_array_can_hold_is_out_of_range() {
    let byte = 0_u8;
    for count in [usize::MAX, isize::MAX.unsigned_abs() / 8 + 1] {
        for (name, supply) in SUPPLIES {
            let (status, _) = supply_with(supply, &raw const byte, 1, count);
            assert_eq!(status, Status::OutOfRange.code(), "{name}, count {count}");
        }
    }
}

#[test]
fn a_length_no_array_can_hold_is_out_of_range() {
    let byte = 0_u8;
    for (name, supply) in SUPPLIES {
        let (status, _) = supply_with(supply, &raw const byte, usize::MAX, 1);
        assert_eq!(status, Status::OutOfRange.code(), "{name}");
    }
}

#[test]
fn the_audience_reserves_nothing_on_a_claimed_count_and_refuses_one_no_array_holds() {
    let call = |names: *const *const c_char, count: usize| {
        let mut session = Session::new(800, 1000, 1.0);
        let mut events: *mut Events = std::ptr::null_mut();
        let answer = largest_during(|| {
            // SAFETY: `names` holds one element; the count is refused before an element is read
            // or meets a null first element, so no index past 0 is read.
            unsafe {
                viewer_ffi::abi::quorra_audience(
                    &raw mut session,
                    names,
                    count,
                    std::ptr::null(),
                    0,
                    std::ptr::null(),
                    0,
                    std::ptr::null(),
                    &raw mut events,
                )
            }
        });
        free(events);
        answer
    };
    let null_first: [*const c_char; 1] = [std::ptr::null()];
    let (status, largest) = call(null_first.as_ptr(), CLAIMED);
    assert_eq!(status, Status::NullArgument.code());
    assert!(largest < CLAIMED, "{largest} bytes requested at once");
    let named: [*const c_char; 1] = [c"one".as_ptr()];
    for count in [usize::MAX, isize::MAX.unsigned_abs() / 8 + 1] {
        assert_eq!(call(named.as_ptr(), count).0, Status::OutOfRange.code());
    }
}
