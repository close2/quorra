//! The list of every comment of a document, called from C (ADR 11422).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{caller_array, copy_out, hand_over, owned_text};
use crate::status::Status;
use crate::window::{
    Comment, CommentActKind, CommentTextKind, Comments, CommentsTextKind, Run, Window,
};
use core::ffi::{c_char, c_int};

/// A colour as one number, opaque, red above green above blue; 0 for none.
fn argb(colour: Option<[u8; 3]>) -> u32 {
    colour.map_or(0, |[red, green, blue]| {
        u32::from_be_bytes([0xFF, red, green, blue])
    })
}

/// The list is on the caller's screen, or is no longer.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_comments_in_sight(
    window: *mut Window,
    in_sight: bool,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.comments_in_sight(in_sight);
    Status::Ok.code()
}

/// The list as it is now, and what moved of its rows since it was last read.
///
/// # Safety
///
/// See the module documentation. `read` receives an owning handle to be freed with
/// [`quorra_comments_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_comments_read(
    window: *mut Window,
    anew: bool,
    typing: bool,
    read: *mut *mut Comments,
) -> c_int {
    let (Some(window), Some(read)) = (window.as_mut(), read.as_mut()) else {
        return Status::NullArgument.code();
    };
    hand_over(Ok(window.comments(anew, typing)), read)
}

/// Releases the list. A null pointer is ignored.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_comments_free(read: *mut Comments) {
    if !read.is_null() {
        drop(Box::from_raw(read));
    }
}

/// How many rows there are, whether the caller takes them all anew, and how many changes, runs of chosen rows,
/// ways to go on with the search and acts it has.
///
/// # Safety
///
/// See the module documentation. Every pointer but `read` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_comments_shape(
    read: *const Comments,
    rows: *mut usize,
    anew: *mut bool,
    changes: *mut usize,
    chosen: *mut usize,
    offers: *mut usize,
    acts: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    for (out, count) in [
        (rows, read.rows),
        (changes, read.changes.len()),
        (chosen, read.chosen.len()),
        (offers, read.offers()),
        (acts, read.acts.len()),
    ] {
        if let Some(out) = out.as_mut() {
            *out = count;
        }
    }
    if let Some(anew) = anew.as_mut() {
        *anew = read.anew;
    }
    Status::Ok.code()
}

/// The row the keyboard is on and the row to bring to the top now, each -1 for none, and the two switches.
///
/// # Safety
///
/// See the module documentation. Every pointer but `read` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_comments_stands(
    read: *const Comments,
    current: *mut i64,
    top: *mut i64,
    pinned: *mut bool,
    pale: *mut bool,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    for (out, row) in [(current, read.current), (top, read.top)] {
        if let Some(out) = out.as_mut() {
            *out = row.and_then(|row| i64::try_from(row).ok()).unwrap_or(-1);
        }
    }
    for (out, on) in [(pinned, read.pinned), (pale, read.pale)] {
        if let Some(out) = out.as_mut() {
            *out = on;
        }
    }
    Status::Ok.code()
}

/// A change of the caller's rows: at `at`, `removed` go and `added` come.
///
/// # Safety
///
/// See the module documentation. `at`, `removed` and `added` are writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_comments_change(
    read: *const Comments,
    index: usize,
    at: *mut usize,
    removed: *mut usize,
    added: *mut usize,
) -> c_int {
    let (Some(read), Some(at), Some(removed), Some(added)) =
        (read.as_ref(), at.as_mut(), removed.as_mut(), added.as_mut())
    else {
        return Status::NullArgument.code();
    };
    let Some(change) = read.changes.get(index) else {
        return Status::OutOfRange.code();
    };
    *at = change.at;
    *removed = change.removed;
    *added = change.added;
    Status::Ok.code()
}

/// Chosen rows next to each other: `many` from `first` on.
///
/// # Safety
///
/// See the module documentation. `first` and `many` are writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_comments_chosen(
    read: *const Comments,
    index: usize,
    first: *mut usize,
    many: *mut usize,
) -> c_int {
    let (Some(read), Some(first), Some(many)) = (read.as_ref(), first.as_mut(), many.as_mut())
    else {
        return Status::NullArgument.code();
    };
    let Some(run) = read.chosen.get(index) else {
        return Status::OutOfRange.code();
    };
    *first = run.first;
    *many = run.many;
    Status::Ok.code()
}

/// An act: which, a `QUORRA_COMMENT_ACT_*`, whether it can do something now, whether it is a tick, whether
/// that is on, and the colour it gives.
///
/// # Safety
///
/// See the module documentation. `which` is writable; `enabled`, `ticks`, `on` and `colour`
/// are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_comments_act(
    read: *const Comments,
    index: usize,
    which: *mut u32,
    enabled: *mut bool,
    ticks: *mut bool,
    on: *mut bool,
    colour: *mut u32,
) -> c_int {
    let (Some(read), Some(which)) = (read.as_ref(), which.as_mut()) else {
        return Status::NullArgument.code();
    };
    let Some(act) = read.acts.get(index) else {
        return Status::OutOfRange.code();
    };
    *which = act.which as u32;
    for (out, is) in [
        (enabled, act.enabled),
        (ticks, act.on.is_some()),
        (on, act.on == Some(true)),
    ] {
        if let Some(out) = out.as_mut() {
            *out = is;
        }
    }
    if let Some(colour) = colour.as_mut() {
        *colour = argb(act.colour);
    }
    Status::Ok.code()
}

/// A text of the list, `part` a `QUORRA_COMMENTS_*`; `index` is read for a way to go on's and an act's.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_comments_text(
    read: *const Comments,
    part: u32,
    index: usize,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some(part) = CommentsTextKind::from_code(part) else {
        return Status::WrongKind.code();
    };
    match read.text(part, index) {
        Ok(text) => copy_out(&text, out, cap, needed),
        Err(status) => status.code(),
    }
}

/// The row at `row`; `QUORRA_OUT_OF_RANGE` past them.
///
/// # Safety
///
/// See the module documentation. `read` receives an owning handle to be freed with
/// [`quorra_comment_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_comment_read(
    window: *const Window,
    row: usize,
    read: *mut *mut Comment,
) -> c_int {
    let (Some(window), Some(read)) = (window.as_ref(), read.as_mut()) else {
        return Status::NullArgument.code();
    };
    hand_over(window.comment(row), read)
}

/// Releases a row. A null pointer is ignored.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_comment_free(read: *mut Comment) {
    if !read.is_null() {
        drop(Box::from_raw(read));
    }
}

/// Whether the row is a page's name, whether it is chosen, and the colour of its strip.
///
/// # Safety
///
/// See the module documentation. Every pointer but `read` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_comment_shape(
    read: *const Comment,
    heading: *mut bool,
    chosen: *mut bool,
    colour: *mut u32,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    for (out, is) in [(heading, read.is_heading()), (chosen, read.is_chosen())] {
        if let Some(out) = out.as_mut() {
            *out = is;
        }
    }
    if let Some(colour) = colour.as_mut() {
        *colour = argb(read.colour());
    }
    Status::Ok.code()
}

/// A text of the row, `part` a `QUORRA_COMMENT_*`.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_comment_text(
    read: *const Comment,
    part: u32,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    match CommentTextKind::from_code(part) {
        Some(part) => copy_out(&read.text(part), out, cap, needed),
        None => Status::WrongKind.code(),
    }
}

/// What is typed in the search.
///
/// # Safety
///
/// See the module documentation. `text` is a string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_comments_seek(
    window: *mut Window,
    text: *const c_char,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    match owned_text(text) {
        Ok(Some(text)) => {
            window.comments_seek(&text);
            Status::Ok.code()
        }
        Ok(None) => Status::NullArgument.code(),
        Err(()) => Status::NotUtf8.code(),
    }
}

/// The switch that holds the list still.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_comments_pin(window: *mut Window, on: bool) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.comments_pin(on);
    Status::Ok.code()
}

/// The switch for what the page draws pale.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_comments_pale(window: *mut Window, on: bool) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.comments_pale(on);
    Status::Ok.code()
}

/// The rows a person chose: `count` runs, each its first row and how many.
///
/// # Safety
///
/// See the module documentation. `runs` is readable for twice `count` numbers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_comments_choose(
    window: *mut Window,
    runs: *const usize,
    count: usize,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    match caller_array(runs.cast::<[usize; 2]>(), count) {
        Ok(runs) => {
            let runs: Vec<Run> = runs
                .iter()
                .map(|&[first, many]| Run { first, many })
                .collect();
            window.comments_choose(&runs);
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// The keyboard goes `by` comments on, and `row` is where it is then; `QUORRA_NO_ANSWER` in a list without
/// a comment.
///
/// # Safety
///
/// See the module documentation. `row` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_comments_step(
    window: *mut Window,
    by: i32,
    extends: bool,
    row: *mut usize,
) -> c_int {
    let (Some(window), Some(row)) = (window.as_mut(), row.as_mut()) else {
        return Status::NullArgument.code();
    };
    match window.comments_step(by, extends) {
        Some(at) => {
            *row = at;
            Status::Ok.code()
        }
        None => Status::NoAnswer.code(),
    }
}

/// An act done to the chosen comments; `QUORRA_WRONG_KIND` for none of the `QUORRA_COMMENT_ACT_*`.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_comments_act(window: *mut Window, which: u32) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    let Some(which) = CommentActKind::from_code(which) else {
        return Status::WrongKind.code();
    };
    window.comments_act(which);
    Status::Ok.code()
}

/// The box of the comment the keyboard is on.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_comments_open(window: *mut Window) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.comments_open();
    Status::Ok.code()
}

/// The outline of the comment just gone to, while it is ringed; `QUORRA_NO_ANSWER` at every other time.
///
/// # Safety
///
/// See the module documentation. `quad` is writable for eight numbers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_comment_ring(
    window: *const Window,
    quad: *mut f32,
) -> c_int {
    let (Some(window), Some(quad)) = (window.as_ref(), quad.cast::<[f32; 8]>().as_mut()) else {
        return Status::NullArgument.code();
    };
    match window.comment_ring() {
        Ok(ring) => {
            *quad = ring;
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}
