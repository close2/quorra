//! *What I Changed*, what undo and redo say they will do, and the fields of *About*, called from C (ADRs
//! 11322 and 11388).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{caller_array, copy_out, hand_over, owned_text};
use crate::answers::Miniature;
use crate::kinds::RowKind;
use crate::menu::MenuTextKind;
use crate::panels::{Panel, StandsKind};
use crate::status::Status;
use crate::window::Window;
use core::ffi::{c_char, c_int};

/// Whether a row of any panel is the name of those after it, which a caller sets apart by its look.
///
/// # Safety
///
/// See the module documentation. `heading` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_panel_heading(
    panel: *const Panel,
    row: usize,
    heading: *mut bool,
) -> c_int {
    let (Some(panel), Some(heading)) = (panel.as_ref(), heading.as_mut()) else {
        return Status::NullArgument.code();
    };
    match panel.heading(row) {
        Ok(is) => {
            *heading = is;
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// What a row of the list is about, `edits` and `acts` for [`quorra_window_change`], and how a line of it
/// stands: `QUORRA_STANDS_*`, and whether the file has it. `QUORRA_NO_ANSWER` for a row that is no line of
/// the list and does nothing in it.
///
/// # Safety
///
/// See the module documentation. The four are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_panel_change(
    panel: *const Panel,
    row: usize,
    edits: *mut u32,
    acts: *mut u32,
    stands: *mut u32,
    saved: *mut bool,
) -> c_int {
    let Some(panel) = panel.as_ref() else {
        return Status::NullArgument.code();
    };
    let change = match panel.change(row) {
        Ok(change) => change,
        Err(status) => return status.code(),
    };
    if let Some(edits) = edits.as_mut() {
        *edits = change.at.edits;
    }
    if let Some(acts) = acts.as_mut() {
        *acts = change.at.acts;
    }
    if let Some(stands) = stands.as_mut() {
        *stands = StandsKind::of(change.stands) as u32;
    }
    if let Some(saved) = saved.as_mut() {
        *saved = change.saved;
    }
    Status::Ok.code()
}

/// Whether the row is a line with room for a small picture of its place beside it, which
/// [`quorra_window_step_picture`] has once it is drawn.
///
/// # Safety
///
/// See the module documentation. `pictured` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_panel_pictured(
    panel: *const Panel,
    row: usize,
    pictured: *mut bool,
) -> c_int {
    let (Some(panel), Some(pictured)) = (panel.as_ref(), pictured.as_mut()) else {
        return Status::NullArgument.code();
    };
    match panel.pictured(row) {
        Ok(is) => {
            *pictured = is;
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// Which lines of the list a person sees now, from the top: `count` of them, each what
/// [`quorra_panel_change`] says it is about, on a screen with `scale` pixels to a logical one. `changed`
/// says whether another picture is there than was, and `again` after how many milliseconds to call this
/// again though nothing was scrolled, 0 for not at all.
///
/// # Safety
///
/// See the module documentation. `edits` and `acts` are readable for `count` elements each; `changed` and
/// `again` are writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_steps_in_sight(
    window: *mut Window,
    edits: *const u32,
    acts: *const u32,
    count: usize,
    scale: f32,
    changed: *mut bool,
    again: *mut u32,
) -> c_int {
    let (Some(window), Some(changed), Some(again)) =
        (window.as_mut(), changed.as_mut(), again.as_mut())
    else {
        return Status::NullArgument.code();
    };
    let (edits, acts) = match (caller_array(edits, count), caller_array(acts, count)) {
        (Ok(edits), Ok(acts)) => (edits, acts),
        (Err(status), _) | (_, Err(status)) => return status.code(),
    };
    let in_sight = edits
        .iter()
        .zip(acts)
        .map(|(&edits, &acts)| viewer_core::Moment { edits, acts })
        .collect();
    let (is_changed, wait) = window.steps_in_sight(in_sight, scale);
    *changed = is_changed;
    *again = wait.map_or(0, |wait| {
        u32::try_from(wait.as_millis()).unwrap_or(u32::MAX)
    });
    Status::Ok.code()
}

/// The small picture beside the line that is about `edits` and `acts`, as
/// [`quorra_thumbnail_read`](super::quorra_thumbnail_read) hands one over and released with
/// [`quorra_thumbnail_free`](super::quorra_thumbnail_free). `QUORRA_NO_ANSWER` while there is none.
///
/// # Safety
///
/// See the module documentation. `picture` receives an owning handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_step_picture(
    window: *const Window,
    edits: u32,
    acts: u32,
    picture: *mut *mut Miniature,
) -> c_int {
    let (Some(window), Some(picture)) = (window.as_ref(), picture.as_mut()) else {
        return Status::NullArgument.code();
    };
    hand_over(
        window.step_picture(viewer_core::Moment { edits, acts }),
        picture,
    )
}

/// The panel of the document's information, which *What I Changed* stands in, is on the screen and turned
/// to, or is no longer. A window whose caller never says so has no such list.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_changes_in_sight(
    window: *mut Window,
    in_sight: bool,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.changes_in_sight(in_sight);
    Status::Ok.code()
}

/// The list of the document's files is on the screen and turned to, or is no longer. While it is, every
/// file the document carries is looked for, its other pages' and its structure's among them, and
/// `QUORRA_OWED_PANELS` names the list again when they are found. A window whose caller never says so
/// lists the document's own files and those of the page in view.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_files_in_sight(
    window: *mut Window,
    in_sight: bool,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.files_in_sight(in_sight);
    Status::Ok.code()
}

/// A row of the list was acted on: `kind` its `QUORRA_ROW_*`, one of the four of this list, and `edits`
/// and `acts` what it is about.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_change(
    window: *mut Window,
    kind: u32,
    edits: u32,
    acts: u32,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    let Some(kind) = RowKind::from_code(kind) else {
        return Status::WrongKind.code();
    };
    match window.act_on_a_change(kind, viewer_core::Moment { edits, acts }) {
        Ok(()) => Status::Ok.code(),
        Err(status) => status.code(),
    }
}

/// The row at `row` of `panel` was acted on, one of `QUORRA_ROW_TYPE`, `QUORRA_ROW_SAY` and
/// `QUORRA_ROW_SAVE_KNOWN`. `typed` is what a person typed into a field, and null for the other two.
///
/// # Safety
///
/// See the module documentation. `panel` is a live handle this window handed over; `typed` is null or
/// NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_panel_act(
    window: *mut Window,
    panel: *const Panel,
    row: usize,
    typed: *const c_char,
) -> c_int {
    let (Some(window), Some(panel)) = (window.as_mut(), panel.as_ref()) else {
        return Status::NullArgument.code();
    };
    let Ok(typed) = owned_text(typed) else {
        return Status::NotUtf8.code();
    };
    match window.act_on_a_row(panel, row, typed.as_deref()) {
        Ok(()) => Status::Ok.code(),
        Err(status) => status.code(),
    }
}

/// [`quorra_menu_text`](super::quorra_menu_text) as the words are now: undo and redo say what they would
/// do. `window` is null while there is none.
///
/// # Safety
///
/// See the module documentation. `window` is null or a handle; `out` is null or writable for `cap` bytes;
/// `needed` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_menu_text(
    window: *const Window,
    index: usize,
    part: u32,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(window) = window.as_ref() else {
        return super::quorra_menu_text(index, part, out, cap, needed);
    };
    let Some(part) = MenuTextKind::from_code(part) else {
        return Status::WrongKind.code();
    };
    match window.menu_text(index, part) {
        Ok(words) => copy_out(&words, out, cap, needed),
        Err(status) => status.code(),
    }
}
