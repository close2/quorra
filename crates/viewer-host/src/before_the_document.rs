//! What a person asks of the view while the document is still being opened.
//!
//! A window is on the screen before its document is read, and the viewer it holds until then has no
//! document: a page turned or a view zoomed in it is carried out on nothing. The person sees a window that
//! is reading and turns its page as they would in one that shows it, so what they asked waits here and is
//! carried out, in its order, once the document is taken in (ADR 11574). It is the rule a turn pressed during
//! another page's read has ([`crate::loading::waits`], ADR 2344).

use viewer_core::Command;

/// The moves of the view that wait for the document, in the order they were asked for.
#[derive(Debug, Default)]
pub struct BeforeTheDocument {
    kept: Vec<Command>,
}

impl BeforeTheDocument {
    /// Keeps `command` where a document is still `opening` and it is a move of the view, and hands back any other.
    ///
    /// Only what a person does to a document they have not seen yet is kept: a page, a magnification, a
    /// turn of the view, an arrangement of the pages and the walk through the controls. An edit, a save or a
    /// click is made out of what the page shows, and there is none.
    #[must_use]
    pub fn keep(&mut self, command: Command, opening: bool) -> Option<Command> {
        let moves = matches!(
            command,
            Command::GoTo(_)
                | Command::Scroll { .. }
                | Command::Zoom { .. }
                | Command::RotateView(_)
                | Command::Layout(_)
                | Command::Focused(_)
        );
        if opening && moves {
            self.kept.push(command);
            None
        } else {
            Some(command)
        }
    }

    /// What was kept, once the document has been taken in; nothing is kept after it.
    #[must_use]
    pub fn take(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.kept)
    }
}

#[cfg(test)]
mod tests {
    use viewer_core::{Command, PageTarget, RotateView};

    use super::BeforeTheDocument;

    #[test]
    fn a_move_waits_in_its_order_and_anything_else_goes_on() {
        let mut before = BeforeTheDocument::default();
        assert!(before.keep(Command::GoTo(PageTarget::Next), true).is_none());
        assert!(matches!(
            before.keep(Command::Save, true),
            Some(Command::Save)
        ));
        assert!(
            before
                .keep(Command::RotateView(RotateView::Left), true)
                .is_none()
        );
        assert!(matches!(
            before.take().as_slice(),
            [
                Command::GoTo(PageTarget::Next),
                Command::RotateView(RotateView::Left)
            ]
        ));
        assert!(before.take().is_empty(), "each is carried out once");
        let there = before.keep(Command::GoTo(PageTarget::Next), false);
        assert!(there.is_some(), "the document is there");
    }
}
