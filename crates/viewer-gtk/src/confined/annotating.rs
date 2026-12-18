//! §12.5.6.6's free text and §12.5.6.15's file attachment in the confined window: drawn, typed into
//! and placed by the gesture the in-process windows use (ADR 4148), over the worker's answers
//! (ADR 8429).
//!
//! **One gesture, not a second copy of it.** `viewer_host::Annotating` keeps the state — `t` arms
//! the rectangle, a chosen file is carried to the next press, a press on a free text annotation
//! this session added is the way back into it — and it asks an `Answering`, which [`Heard`] is.
//! The editor and the file chooser are the in-process GTK window's own dialogues
//! (`crate::host::annotating`). What this side adds is only what the pipe makes necessary:
//! `Query::FreeTextAt` is put to the worker with an exchange ([`Batch::free_texts`]) — at the
//! middle of a rectangle once the edit that draws it has crossed, and at the pointer's point once
//! this window has made one — and a press whose point the worker has not yet been asked about,
//! while there is free text to type into again, waits for the answer, as a press in `e`'s mode does.
//!
//! **The file is read here and its bytes are given to the worker.** The chooser is this process's,
//! the broker's, and `viewer_host::attaching::read_to_attach` reads the file a person chose under
//! the in-process window's limit; what crosses is `Edit::Attach` with the bytes whole. The worker
//! never names a path (CLAUDE.md principle 3, `doc/questions/A24`).
//!
//! **Where the attachment is asked for.** The in-process windows offer "Attach a file to a page…"
//! in their Edit menu and bind no key to it (ADR 4147). This window has no menu bar, so the same
//! two entries, by the same labels, are offered on the page's secondary press (ADR 8429).
//!
//! [`Heard`]: super::Heard
//! [`Batch::free_texts`]: super::courier::Batch::free_texts

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use gtk4::prelude::*;
use pdf_syntax::ObjectId;
use viewer_core::PointerAction;
use viewer_host::attaching::{self, Files};
use viewer_host::{Placed, annotating};

use super::ConfinedWindow;

/// What the confined window keeps of the free text and attachment gestures beside the shared
/// state, which is `Arranging::annotating`'s.
#[derive(Debug, Default)]
pub(super) struct Typing {
    /// This window has drawn a free text annotation, so a press may be the way back into one and
    /// the pointer's point is asked about.
    wrote: bool,
    /// The middle of a rectangle just drawn: the editor is owed on the annotation the worker
    /// answers there.
    editor_owed_at: Option<(f32, f32)>,
    /// A press at a point not yet asked about, in device and logical pixels, and whether its
    /// release has come too: played once the answer crosses.
    press_waiting: Option<Waiting>,
}

/// A press waiting for an answer: its point in device and logical pixels, and whether its release
/// came while it waited.
type Waiting = ((f32, f32), (f64, f64), bool);

impl ConfinedWindow {
    /// `t`: arm the free text rectangle, or put down whatever is armed, said.
    pub(super) fn toggle_free_text(&mut self) {
        let said = self.arranging.annotating.toggle_free_text();
        // `t` from `e`'s mode leaves it: nothing is held, and no press waits for a holding answer.
        self.arranging.press_waiting = None;
        self.say(said);
        self.mark();
    }

    /// The points `Query::FreeTextAt` is asked about with the next exchange.
    pub(super) fn free_texts_asked(&self) -> Vec<(f32, f32)> {
        let pointer = self.pointer.filter(|_| self.arranging.typing.wrote);
        self.arranging
            .typing
            .editor_owed_at
            .into_iter()
            .chain(pointer)
            .collect()
    }

    /// One pointer event outside `e`'s mode, offered to the gesture first: `true` where the
    /// gesture took it, or a press is waiting for the worker's answer about its point.
    pub(super) fn annotate(
        &mut self,
        at: (f32, f32),
        logical: (f64, f64),
        action: PointerAction,
    ) -> bool {
        if let Some((_, _, released)) = &mut self.arranging.typing.press_waiting {
            *released |= action == PointerAction::Released;
            return true;
        }
        if action == PointerAction::Pressed
            && self.arranging.typing.wrote
            && !self.arranging.annotating.is_armed()
            && !self.heard.asked_free_text_at(at)
        {
            self.pointer = Some(at);
            self.arranging.typing.press_waiting = Some((at, logical, false));
            self.reask = true;
            self.send_held();
            return true;
        }
        self.gesture_of(at, action)
    }

    /// What the gesture decided about one event, carried out: `false` where the event is the page's.
    fn gesture_of(&mut self, at: (f32, f32), action: PointerAction) -> bool {
        match self.arranging.annotating.pointer(&self.heard, at, action) {
            Placed::Page => false,
            Placed::Taken | Placed::Arranged(_) => true,
            Placed::FreeTextDrawn { command, middle } => {
                self.arranging.typing.wrote = true;
                self.arranging.typing.editor_owed_at = Some(middle);
                self.dispatch(command);
                true
            }
            Placed::Attached(command) => {
                self.dispatch(command);
                true
            }
            Placed::Retype { annotation, text } => {
                self.edit_free_text(annotation, &text);
                true
            }
        }
    }

    /// What an exchange answered that the gesture waited for: the editor owed on a rectangle just
    /// drawn, and a press that waited for its point's answer.
    pub(super) fn after_the_answers(&mut self) {
        if let Some(middle) = self.arranging.typing.editor_owed_at
            && self.heard.asked_free_text_at(middle)
        {
            self.arranging.typing.editor_owed_at = None;
            match annotating::free_text_at(&self.heard, middle) {
                Some((annotation, text)) => self.edit_free_text(annotation, &text),
                None => self.say(annotating::NO_FREE_TEXT),
            }
        }
        let Some((at, logical, released)) = self.arranging.typing.press_waiting else {
            return;
        };
        if !self.heard.asked_free_text_at(at) {
            return;
        }
        self.arranging.typing.press_waiting = None;
        for action in std::iter::once(PointerAction::Pressed)
            .chain(released.then_some(PointerAction::Released))
        {
            if !self.gesture_of(at, action) {
                self.give_the_page(at, logical, action);
            }
        }
    }

    /// The shared editor on what `annotation` says now; accepted, its text is
    /// `Edit::SetFreeText`.
    fn edit_free_text(&mut self, annotation: ObjectId, text: &str) {
        let me = self.me.clone();
        crate::host::annotating::free_text_editor(self.window.upcast_ref(), text, move |typed| {
            if let Some(this) = me.upgrade()
                && let Ok(mut this) = this.try_borrow_mut()
            {
                this.dispatch(annotating::set_free_text(annotation, &typed));
            }
        });
    }

    /// One of the two attach entries chosen: the shared chooser, opening beside the document.
    fn choose_a_file_to_attach(&self, to_page: bool) {
        let me = self.me.clone();
        crate::host::annotating::choose_a_file_to_attach(
            self.window.upcast_ref(),
            to_page,
            self.path.parent(),
            move |path| {
                if let Some(this) = me.upgrade()
                    && let Ok(mut this) = this.try_borrow_mut()
                {
                    this.attach_chosen(&path, to_page);
                }
            },
        );
    }

    /// The file a person chose, read on this side: into the document, or carried to the next
    /// press on the page where `to_page`; only its bytes cross.
    pub(super) fn attach_chosen(&mut self, path: &Path, to_page: bool) {
        match attaching::read_to_attach(path) {
            Err(refused) => self.say(&refused),
            Ok(chosen) if to_page => {
                let said = self.arranging.annotating.carry(chosen);
                self.arranging.press_waiting = None;
                self.say(&said);
                self.mark();
            }
            Ok(chosen) => self.dispatch(chosen.into_command(viewer_core::AttachHome::Document)),
        }
    }

    /// The page's secondary press offers the two attach entries, by the labels the in-process
    /// windows' Edit menu gives them (ADR 4147).
    pub(super) fn offer_files(this: &Rc<RefCell<Self>>, area: &gtk4::DrawingArea) {
        let popover = gtk4::Popover::new();
        popover.set_parent(area);
        popover.set_has_arrow(false);
        let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        for (files, to_page) in [
            (Files::AttachToDocument, false),
            (Files::AttachToPage, true),
        ] {
            let label = viewer_host::menu::ENTRIES
                .iter()
                .find(|entry| entry.does == viewer_host::menu::Does::Files(files))
                .map_or(files.title(), |entry| entry.label);
            let button = gtk4::Button::with_label(label);
            button.add_css_class("flat");
            let (me, shown) = (Rc::downgrade(this), popover.clone());
            button.connect_clicked(move |_| {
                shown.popdown();
                if let Some(this) = me.upgrade()
                    && let Ok(this) = this.try_borrow()
                {
                    this.choose_a_file_to_attach(to_page);
                }
            });
            column.append(&button);
        }
        popover.set_child(Some(&column));
        let secondary = gtk4::GestureClick::new();
        secondary.set_button(gtk4::gdk::BUTTON_SECONDARY);
        secondary.connect_pressed(move |_, _, x, y| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a pointer position inside a window is far inside i32's range"
            )]
            let at = gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1);
            popover.set_pointing_to(Some(&at));
            popover.popup();
        });
        area.add_controller(secondary);
    }
}
