//! What a key or a click waits for, because it is made out of what the viewer holds.
//!
//! A window that has a page's read out keeps the commands that must wait for it
//! ([`crate::loading::waits`]), and until they are carried out the viewer answers as it stood before
//! them. A key on a check box, a letter typed into a field and a click on a control are each made into a
//! command *out of* such an answer: the box's value now, the field's text now, what stands under the
//! pointer now. Made too early, the command undoes what waits, or does its work on whatever has taken the
//! control's place. So a window that is about to make one has what waits done first, and asks here whether
//! this is such a key and whether what it was meant for is still there afterwards (ADR 10192).

use std::collections::VecDeque;

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, PageGeometry, Query, Viewer};

use crate::{Key, Modifiers};

/// What a window says of a key or a press that was made for something which is no longer there once what
/// came before it was carried out.
pub const NOT_THERE_ANY_MORE: &str = "what this was meant for is no longer there, because the page \
                                      moved on first; nothing was done";

/// The annotation §12.5.1's focus is on.
#[must_use]
pub fn focus(viewer: &Viewer) -> Option<ObjectId> {
    match viewer.query(Query::Focus) {
        Answer::Focus { object, .. } => Some(object),
        _ => None,
    }
}

/// The control `key` operates as the viewer stands, by the annotation the focus is on.
#[must_use]
pub fn operates(viewer: &Viewer, key: Key, held: Modifiers) -> Option<ObjectId> {
    crate::pressed(viewer, key, held).and_then(|_| focus(viewer))
}

/// Whether what waits, `behind`, is done before `key` is decided ([`crate::decide`]): the key operates
/// the control the focus is on, or moves the focus, or something waits that may change which it is.
///
/// A key that names its own work — a page turned, a letter of the key table — waits in its turn instead
/// and holds nothing up.
#[must_use]
pub fn key_waits(viewer: &Viewer, key: Key, held: Modifiers, behind: &VecDeque<Command>) -> bool {
    if behind.is_empty() {
        return false;
    }
    let may_operate = !held.ctrl
        && matches!(
            key,
            Key::Space | Key::Enter | Key::Up | Key::Down | Key::Left | Key::Right
        );
    key == Key::Tab
        || operates(viewer, key, held).is_some()
        || (may_operate && crate::loading::holds_an_edit_up(behind))
}

/// The page under a point of the viewport and where it stands, which is what a person who presses there
/// is looking at. Where this has changed once what waits is done, the press was meant for something else.
#[must_use]
pub fn standing_at(viewer: &Viewer, at: (f32, f32)) -> Option<(usize, PageGeometry)> {
    let Answer::Count(pages) = viewer.query(Query::PageCount) else {
        return None;
    };
    (0..pages).find_map(|page| match viewer.query(Query::PageGeometry(page)) {
        Answer::Geometry(placed) => {
            let (x, y) = (at.0 - placed.origin.0, at.1 - placed.origin.1);
            #[expect(
                clippy::cast_precision_loss,
                reason = "a page's raster in device pixels, which is thousands"
            )]
            let within =
                x >= 0.0 && y >= 0.0 && x < placed.width as f32 && y < placed.height as f32;
            within.then_some((page, placed))
        }
        _ => None,
    })
}
