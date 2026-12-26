//! `e`'s mode in the confined window: an annotation already on the page held, moved, resized and
//! deleted by the gesture the in-process windows use (ADR 8389), over the worker's answers
//! (ADR 8397).
//!
//! **One gesture, not a second copy of it.** `viewer_host::Annotating` keeps the state and decides
//! what a press, a drag and a release come to; it asks an `Answering`, and [`Heard`] is one, so the
//! decisions are the in-process window's own. What this side adds is only what the pipe makes
//! necessary: the questions `Query::Annotation` asks are put to the worker with each exchange while
//! the mode is on ([`Batch::holding`]), and a press off the held annotation at a point the worker
//! has not yet answered about waits for that answer rather than being taken for a press on nothing.
//!
//! **The pointer is not the page's while the mode is on.** No `Command::Pointer` crosses: a press
//! on a link would follow it and a drag over text would select it, and the press here is the
//! gesture's. A move asks again about the new point instead, as a move outside the mode does.
//!
//! [`Heard`]: super::Heard
//! [`Batch::holding`]: super::courier::Batch::holding

use gtk4::prelude::*;
use viewer_core::PointerAction;
use viewer_host::Placed;

use super::ConfinedWindow;
use super::courier::Hold;

/// `e`'s mode as the confined window keeps it.
#[derive(Debug, Default)]
pub(super) struct Arranging {
    /// Which of the documents that have stood here all of this is about
    /// (`viewer_host::kept_edits::KeptEdits::standing`): an object held, a point asked about and a
    /// file carried to the page mean something else in the next one.
    of: u64,
    /// The annotation held, in the state the in-process windows keep it in, asked of the
    /// window's `Heard`.
    pub(super) annotating: viewer_host::Annotating,
    /// A press at a point the worker has not yet been asked about, and whether its release has
    /// come too: played to the gesture once the answer crosses.
    pub(super) press_waiting: Option<((f32, f32), bool)>,
    /// The free text and attachment gestures' waits on the worker, beside the same shared state
    /// (ADR 8429).
    pub(super) typing: super::annotating::Typing,
}

impl ConfinedWindow {
    /// `e`: start taking hold of annotations, or stop; the worker is asked about the pointer's
    /// point at once, so that the first press finds its answer waiting.
    pub(super) fn toggle_arranging(&mut self) {
        self.gestures_of_this_document();
        let said = self.arranging.annotating.toggle_arranging();
        self.arranging.press_waiting = None;
        self.say(said);
        self.ask_again();
        self.mark();
    }

    /// Delete: the held annotation's `Edit::Delete`, or the sentence that nothing is held.
    pub(super) fn delete_held(&mut self) {
        self.gestures_of_this_document();
        match self.arranging.annotating.delete_held(&self.heard) {
            Some(command) => self.dispatch(command),
            None => self.say(viewer_host::annotating::NOTHING_HELD),
        }
        self.mark();
    }

    /// Escape, or another file in this tab: let go and leave the mode. `false` where the mode was
    /// not on, so that the key keeps its other meanings.
    pub(super) fn let_go(&mut self) -> bool {
        self.arranging.press_waiting = None;
        let arranging = self.arranging.annotating.let_go();
        if arranging {
            self.mark();
        }
        arranging
    }

    /// Puts down whatever was held, armed, carried or waited for in a document that no longer stands
    /// here, before anything is made of it in this one (ADR 10348).
    pub(super) fn gestures_of_this_document(&mut self) {
        let of = self.kept.standing();
        if self.arranging.of != of {
            self.arranging = Arranging {
                of,
                ..Arranging::default()
            };
            self.mark();
        }
    }

    /// The worker's answers are another file's: what waited for them was meant for the one before, which
    /// is counted as gone only once its `Event::Opened` is read (ADR 10376).
    pub(super) fn let_the_gestures_go(&mut self) {
        self.arranging = Arranging {
            of: self.arranging.of,
            ..Arranging::default()
        };
        self.mark();
    }

    /// What each batch asks about holding: nothing outside the mode, and in it, the annotation
    /// held, if one is.
    pub(super) const fn holding(&self) -> Hold {
        if self.arranging.annotating.is_arranging() {
            Hold::On(self.arranging.annotating.held())
        } else {
            Hold::Off
        }
    }

    /// The point the next exchange asks the pointer's questions about: a waiting press's, where
    /// one waits, else the pointer's (ADR 8495).
    ///
    /// **A waiting press owns its question.** The press waits until the worker has answered about
    /// its point, and the display may send the page area a leave meanwhile — another window opening
    /// over this one, a pointer grab — which forgets the pointer's point. Asking about the pointer
    /// then asks about nothing, and the press would wait until the next motion over the page; a
    /// press's point is where the person pressed whatever the display did after.
    pub(super) fn asked_point(&self) -> Option<(f32, f32)> {
        self.arranging
            .press_waiting
            .map(|(at, _)| at)
            .or_else(|| self.typing_press_waiting())
            .or(self.pointer)
    }

    /// One pointer event in `e`'s mode, at `at` in device pixels of the viewport.
    pub(super) fn arrange(&mut self, at: (f32, f32), action: PointerAction) {
        self.gestures_of_this_document();
        if let Some((_, released)) = &mut self.arranging.press_waiting {
            // The press is still waiting for its answer: its release is kept for it, and the
            // drag between is not news, since the press has not yet taken anything to drag.
            *released |= action == PointerAction::Released;
            return;
        }
        self.pointer = Some(at);
        if action == PointerAction::Pressed {
            self.area.grab_focus();
            let answered = self.arranging.annotating.grips(&self.heard, at)
                || self.heard.asked_what_is_held_at(at);
            if !answered {
                self.arranging.press_waiting = Some((at, false));
                self.ask_again();
                return;
            }
        }
        self.gesture(at, action);
        if action == PointerAction::Moved {
            self.ask_again();
        }
    }

    /// The press that was waiting, played to the gesture once an exchange answered about its
    /// point, with its release where that came while it waited.
    pub(super) fn play_the_waiting_press(&mut self) {
        self.gestures_of_this_document();
        let Some((at, released)) = self.arranging.press_waiting else {
            return;
        };
        if !self.heard.asked_what_is_held_at(at) {
            return;
        }
        self.arranging.press_waiting = None;
        self.gesture(at, PointerAction::Pressed);
        if released {
            self.gesture(at, PointerAction::Released);
        }
    }

    /// The gesture's decision about one event, carried out: the edit sent where there is one, and
    /// the outline drawn again.
    fn gesture(&mut self, at: (f32, f32), action: PointerAction) {
        if let Placed::Arranged(Some(command)) =
            self.arranging.annotating.pointer(&self.heard, at, action)
        {
            self.dispatch(command);
        }
        self.mark();
    }

    /// The questions owed again without a command, for a point or a held annotation that changed.
    fn ask_again(&mut self) {
        self.reask = true;
        self.send_held();
    }
}
