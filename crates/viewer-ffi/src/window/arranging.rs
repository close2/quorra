//! `e`'s mode in a `quorra_window`: an annotation already on the page held, moved, resized and
//! deleted by `viewer_host::Annotating`, the gesture every other window keeps (ADRs 8389, 8398).
//!
//! **The window carries the gesture out rather than handing it back.** A caller of the window
//! ABI has no entry point that sends `viewer_core::Edit::Move`, `Edit::Resize` or `Edit::Delete`,
//! and giving it three would hand it the state machine as well: which press holds, which drag
//! moves, which corner a resize keeps. Kept here, the decisions are the three toolkit windows'
//! own, and what a caller does is what it already does for §12.9's traced path — draw a mark it
//! reads on a repaint whose marks changed, `quorra_window_held_annotation`, with its handles in
//! the platform's own colours.

use viewer_host::native_window::NativeWindow as _;

use super::Window;
use crate::Status;

impl Window {
    /// `e`: start taking hold of annotations, or stop.
    pub(super) fn toggle_arranging(&mut self) {
        let said = self.state.showing.annotating.toggle_arranging();
        self.say(said);
        self.repaint();
    }

    /// Delete: the held annotation's `Edit::Delete`, or the sentence that nothing is held.
    pub(super) fn delete_held(&mut self) {
        viewer_host::annotating::delete_the_held(self);
        self.repaint();
    }

    /// Escape while holding: let go and leave the mode, said. `false` where the mode was not on,
    /// so that the key keeps its other meanings.
    pub(super) fn let_go(&mut self) -> bool {
        if !self.state.showing.annotating.let_go() {
            return false;
        }
        self.say("the page's annotations are let go");
        self.repaint();
        true
    }

    /// The annotation a person holds in `e`'s mode, and its outline in device pixels of the
    /// viewport — where it is, or while a drag lasts, where the drag would put it — for the caller
    /// to draw with a square of side twice `GRIP` at each corner.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where nothing is held, or what is held is on no page now placed — nor is
    /// it while the tab that was chosen waits for a page's read, the page shown being another's.
    pub fn held_annotation(&self) -> Result<((u32, u16), [f32; 8]), Status> {
        let held = self.state.showing.annotating.held();
        match (held, viewer_host::annotating::held_outline(&self.state)) {
            (Some(object), Some(quad)) => Ok(((object.number, object.generation), quad)),
            _ => Err(Status::NoAnswer),
        }
    }
}
