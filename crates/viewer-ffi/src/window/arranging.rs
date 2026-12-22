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

use viewer_core::PointerAction;
use viewer_host::Placed;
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
        match self
            .state
            .showing
            .annotating
            .delete_held(&self.state.viewer)
        {
            Some(command) => self.dispatch(command),
            None => self.say(viewer_host::annotating::NOTHING_HELD),
        }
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

    /// One pointer event in `e`'s mode, `at` in device pixels of the viewport: the gesture's, and
    /// never the page's, since a press here holds rather than follows a link or selects text.
    pub(super) fn arrange(&mut self, at: (f32, f32), action: PointerAction) {
        if let Placed::Arranged(Some(command)) =
            self.state
                .showing
                .annotating
                .pointer(&self.state.viewer, at, action)
        {
            self.dispatch(command);
        }
        self.repaint();
    }

    /// The annotation a person holds in `e`'s mode, and its outline in device pixels of the
    /// viewport — where it is, or while a drag lasts, where the drag would put it — for the caller
    /// to draw with a square of side twice `GRIP` at each corner.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where nothing is held, or what is held is on no page now placed.
    pub fn held_annotation(&self) -> Result<((u32, u16), [f32; 8]), Status> {
        let annotating = &self.state.showing.annotating;
        match (annotating.held(), annotating.outline(&self.state.viewer)) {
            (Some(object), Some(quad)) => Ok(((object.number, object.generation), quad)),
            _ => Err(Status::NoAnswer),
        }
    }
}
