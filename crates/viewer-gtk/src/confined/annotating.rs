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
//! **Where the attachment is asked for.** The in-process windows offer "Attach a File to a Page…"
//! in their menus and bind no key to it (ADR 4147). This window has no menu bar, so the same
//! entries, by the same labels, are offered on the page's secondary press (ADR 8429), and with
//! them the third, "Remove an Attached File…", whose list is the worker's `Query::Attachments`
//! answer named by `viewer_host::attaching::names_of`, as the in-process list is (ADR 8493). The
//! removal is `Edit::Detach`, which takes a file out of §7.7.4's tree; the file §12.5.6.15's
//! annotation in the document carries is refused by name by the worker's core, as in process.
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
    /// A person asked to remove an attached file: `Query::Attachments` goes with every exchange
    /// until one answers it, and the list is put up from that answer (ADR 8493).
    pub(super) removal_owed: bool,
}

/// A press waiting for an answer: its point in device and logical pixels, and whether its release
/// came while it waited.
type Waiting = ((f32, f32), (f64, f64), bool);

impl ConfinedWindow {
    /// `t`: arm the free text rectangle, or put down whatever is armed, said.
    pub(super) fn toggle_free_text(&mut self) {
        self.gestures_of_this_document();
        let said = self.arranging.annotating.toggle_free_text();
        // `t` from `e`'s mode leaves it: nothing is held, and no press waits for a holding answer.
        self.arranging.press_waiting = None;
        self.say(said);
        self.mark();
    }

    /// The point of a press waiting for the worker's answer about it, outside `e`'s mode.
    pub(super) fn typing_press_waiting(&self) -> Option<(f32, f32)> {
        self.arranging.typing.press_waiting.map(|(at, _, _)| at)
    }

    /// The points `Query::FreeTextAt` is asked about with the next exchange: the pointer's is the
    /// waiting press's where one waits, for [`ConfinedWindow::asked_point`]'s reason.
    pub(super) fn free_texts_asked(&self) -> Vec<(f32, f32)> {
        let pointer = self
            .typing_press_waiting()
            .or(self.pointer)
            .filter(|_| self.arranging.typing.wrote);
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
        self.gestures_of_this_document();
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
            // This window never takes the note's tool or *Black Out…* into the hand (ADRs 11354, 11410).
            Placed::Taken | Placed::Arranged(_) | Placed::NoteAt(_) | Placed::BlackedOut(_) => true,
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
        self.gestures_of_this_document();
        if self.arranging.typing.removal_owed
            && let Some(names) = self.heard.detachable()
        {
            self.arranging.typing.removal_owed = false;
            self.choose_a_file_to_remove(&names);
        }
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
    /// `Edit::SetFreeText`, in the document the editor was put up over and in no other.
    fn edit_free_text(&mut self, annotation: ObjectId, text: &str) {
        let me = self.me.clone();
        let standing = self.kept.standing();
        crate::host::annotating::free_text_editor(self.window.upcast_ref(), text, move |typed| {
            if let Some(this) = me.upgrade()
                && let Ok(mut this) = this.try_borrow_mut()
            {
                if this.kept.standing() == standing {
                    this.dispatch(annotating::set_free_text(annotation, &typed));
                } else {
                    this.say(annotating::TYPED_FOR_ANOTHER);
                }
            }
        });
    }

    /// One of the file entries chosen: the shared chooser for the two that attach, the worker's
    /// list for the one that removes.
    pub(super) fn ask_for_files(&mut self, files: Files) {
        match files {
            Files::AttachToDocument | Files::AttachToPage => {
                self.choose_a_file_to_attach(files == Files::AttachToPage);
            }
            Files::Detach => self.ask_for_removal(),
        }
    }

    /// One of the two attach entries chosen: the shared chooser, opening beside the document. The
    /// file is for the document that stands here now, and for none that opens in its place while
    /// the chooser is up (ADR 9993).
    fn choose_a_file_to_attach(&self, to_page: bool) {
        let me = self.me.clone();
        let standing = self.kept.standing();
        crate::host::annotating::choose_a_file_to_attach(
            self.window.upcast_ref(),
            to_page,
            self.file.path().parent(),
            move |path| {
                if let Some(this) = me.upgrade()
                    && let Ok(mut this) = this.try_borrow_mut()
                {
                    if this.kept.standing() == standing {
                        this.attach_chosen(&path, to_page);
                    } else {
                        this.say(attaching::ASKED_OF_ANOTHER);
                    }
                }
            },
        );
    }

    /// "Remove an Attached File…": the worker's list is asked for with the next exchange, which
    /// [`Self::after_the_answers`] puts up.
    pub(super) fn ask_for_removal(&mut self) {
        self.gestures_of_this_document();
        self.arranging.typing.removal_owed = true;
        self.reask = true;
        self.send_held();
    }

    /// The list a removal is chosen from, as the worker answered it: the shared dialogue, whose
    /// choice is `Edit::Detach`, or the in-process window's sentence where there is nothing in it.
    fn choose_a_file_to_remove(&mut self, names: &[String]) {
        if names.is_empty() {
            self.say(attaching::NOTHING_TO_DETACH);
            return;
        }
        let me = self.me.clone();
        let standing = self.kept.standing();
        crate::host::annotating::choose_a_file_to_remove(
            self.window.upcast_ref(),
            names,
            move |name| {
                if let Some(this) = me.upgrade()
                    && let Ok(mut this) = this.try_borrow_mut()
                {
                    if this.kept.standing() == standing {
                        this.dispatch(attaching::detach(&name));
                    } else {
                        this.say(attaching::OFFERED_BY_ANOTHER);
                    }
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
                self.gestures_of_this_document();
                let said = self.arranging.annotating.carry(chosen);
                self.arranging.press_waiting = None;
                self.say(&said);
                self.mark();
            }
            Ok(chosen) => self.dispatch(chosen.into_command(viewer_core::AttachHome::Document)),
        }
    }

    /// The page's secondary press offers the menus' three file entries, by the labels the
    /// in-process windows give them (ADRs 4147, 8493).
    pub(super) fn offer_files(this: &Rc<RefCell<Self>>, area: &gtk4::DrawingArea) {
        let popover = gtk4::Popover::new();
        popover.set_parent(area);
        popover.set_has_arrow(false);
        let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        for files in [Files::AttachToDocument, Files::AttachToPage, Files::Detach] {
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
                    && let Ok(mut this) = this.try_borrow_mut()
                {
                    this.ask_for_files(files);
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
