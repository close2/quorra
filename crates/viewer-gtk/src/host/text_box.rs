//! §12.5.6.6's text box typed into where it stands on the page (ADR 11313).
//!
//! The page is a picture the core drew, and the core draws the box from what it says. So the letters are
//! typed into a `GtkTextView` that lies over the box, as a note's editor lies over the note's window
//! ([`super::NoteEditor`]), and every change goes to the document at once: there is nothing to accept and
//! nothing a key or a press elsewhere could lose.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use pdf_syntax::ObjectId;
use viewer_host::answering::NotYet;
use viewer_host::native_window::{NativeWindow as _, Sitting};
use viewer_host::{OpenedOver, Topic, annotating, c_text};

use super::notes::all_of;
use super::window::logical;
use super::{Host, POPUP_PADDING, with};

/// The least the editor is, in logical pixels: a box on a page seen small is smaller than one line of
/// this window's letters, and a person has to read what they type.
const LEAST: (f64, f64) = (160.0, 48.0);

/// The editor's class, by which its colours find it.
const DRESSED: &str = "quorra-text-box";

/// A text box being typed into: which, and the editor over it.
#[derive(Debug)]
pub(super) struct TextBoxEditor {
    /// The annotation `Edit::SetFreeText` names.
    annotation: ObjectId,
    /// The file it is an object of: another may have one of the same number (ADR 9603).
    sitting: Sitting,
    /// The text view in its scroller, in the controls' layer.
    frame: gtk4::ScrolledWindow,
    /// The text view, which takes the keyboard.
    view: gtk4::TextView,
    /// The colours of the page and the box, on the view ([`annotating::colours_of`]).
    dress: gtk4::CssProvider,
    /// The colours it wears, so that a scroll does not have them read again.
    colours: Cell<Option<annotating::Colours>>,
    /// What the box says, which the view shows as [`c_text::shown`] has it.
    text: Rc<RefCell<String>>,
    /// The handler that sends what is typed, held while the view is written into.
    sends: glib::SignalHandlerId,
}

impl TextBoxEditor {
    /// The editor's text, which a test types into as a person's keys would.
    #[cfg(test)]
    pub(super) fn buffer(&self) -> gtk4::TextBuffer {
        self.view.buffer()
    }

    /// The colours the editor wears.
    #[cfg(test)]
    pub(super) fn colours(&self) -> Option<annotating::Colours> {
        self.colours.get()
    }

    /// Whether the keyboard is in the editor.
    pub(super) fn has_the_keyboard(&self, focused: Option<&gtk4::Widget>) -> bool {
        focused.is_some_and(|focused| focused.is_ancestor(&self.frame))
    }

    /// The view in the page's paper and the box's ink, with a caret and marked words seen on it.
    fn wear(&self, colours: annotating::Colours) {
        if self.colours.replace(Some(colours)) == Some(colours) {
            return;
        }
        let named = |[red, green, blue]: [u8; 3]| format!("rgb({red}, {green}, {blue})");
        let (paper, ink, mark) = (
            named(colours.paper),
            named(colours.ink),
            named(colours.mark),
        );
        // Without the window's backdrop state, so that the box does not change as the window is left.
        self.dress.load_from_data(&format!(
            "textview.{DRESSED}, textview.{DRESSED} text {{ background-color: {paper}; \
               background-image: none; color: {ink}; caret-color: {mark}; }}\
             textview.{DRESSED} text selection {{ background-color: {mark}; color: {paper}; }}"
        ));
    }

    /// The view given what the box says now, where that is not what it shows: an undo, a redo, a
    /// refusal. The caret stays as near where it was as the text allows, and nothing is sent.
    fn follow(&self, says: &str) {
        let buffer = self.view.buffer();
        if *self.text.borrow() == says {
            return;
        }
        says.clone_into(&mut self.text.borrow_mut());
        let caret = buffer.cursor_position();
        buffer.block_signal(&self.sends);
        buffer.set_text(&c_text::shown(says));
        buffer.unblock_signal(&self.sends);
        buffer.place_cursor(&buffer.iter_at_offset(caret));
    }
}

impl Host {
    /// Puts the editor over `annotation`, which says `text` now, with the caret at its end.
    pub(super) fn edit_free_text(&mut self, annotation: OpenedOver<ObjectId>, text: &str) {
        self.end_the_text_box();
        let named = *annotation.what();
        self.state.trace.say(
            Topic::Events,
            format_args!(
                "typing into the text box {} {}",
                named.number, named.generation
            ),
        );
        let view = gtk4::TextView::new();
        view.set_wrap_mode(gtk4::WrapMode::WordChar);
        view.add_css_class(DRESSED);
        let dress = gtk4::CssProvider::new();
        gtk4::style_context_add_provider_for_display(
            &view.display(),
            &dress,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        for margin in [
            gtk4::TextView::set_left_margin,
            gtk4::TextView::set_right_margin,
            gtk4::TextView::set_top_margin,
        ] {
            margin(&view, POPUP_PADDING);
        }
        view.update_property(&[gtk4::accessible::Property::Label(
            "What the text box on the page says",
        )]);
        let buffer = view.buffer();
        // Before the handler is connected, so that putting the text in sends no edit.
        buffer.set_text(&c_text::shown(text));
        buffer.place_cursor(&buffer.end_iter());
        let says = Rc::new(RefCell::new(text.to_owned()));
        let (me, held) = (self.me.clone(), Rc::clone(&says));
        let sends = buffer.connect_changed(move |buffer| {
            let now = c_text::typed_over(&held.borrow(), &all_of(buffer));
            held.replace(now.clone());
            with(&me, |host| {
                if let Some(annotation) =
                    annotation.clone().take(host, annotating::TYPED_FOR_ANOTHER)
                {
                    host.dispatch_to_the_shown(annotating::set_free_text(annotation, &now));
                }
            });
        });
        let me = self.me.clone();
        let keys = gtk4::EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key != gtk4::gdk::Key::Escape {
                return glib::Propagation::Proceed;
            }
            let me = me.clone();
            glib::idle_add_local_once(move || with(&me, Host::end_the_text_box));
            glib::Propagation::Stop
        });
        view.add_controller(keys);
        let frame = gtk4::ScrolledWindow::new();
        frame.set_has_frame(true);
        frame.set_child(Some(&view));
        // Not seen before it has its place, and there all the same, since it has the keyboard.
        frame.set_opacity(0.0);
        self.ui.fixed.put(&frame, 0.0, 0.0);
        self.text_box_editor = Some(TextBoxEditor {
            annotation: named,
            sitting: self.state.showing.sitting(),
            frame,
            view: view.clone(),
            dress,
            colours: Cell::new(None),
            text: says,
            sends,
        });
        self.say(annotating::TYPING);
        self.place_the_text_box();
        // From an idle: after GTK's own handling of the press that opened it, which would otherwise
        // move the focus again.
        glib::idle_add_local_once(move || {
            view.grab_focus();
        });
    }

    /// The editor put where its box is now, saying what the box says, or taken away where the pages
    /// shown have the box no longer.
    pub(super) fn place_the_text_box(&mut self) {
        let Some(editor) = self.text_box_editor.as_ref() else {
            return;
        };
        if editor.sitting != self.state.showing.sitting() {
            self.end_the_text_box();
            return;
        }
        // What the viewer answers is another tab's until the one chosen is read.
        if self.state.waits_for_its_document() {
            return;
        }
        let found = match annotating::text_box(&self.state.viewer, editor.annotation) {
            Ok(Some(found)) => found,
            Ok(None) => {
                self.end_the_text_box();
                return;
            }
            // It stays as it is until the viewer has said where its box went.
            Err(NotYet) => return,
        };
        if let Some(colours) = annotating::colours_of(&self.state.viewer, &found) {
            editor.wear(colours);
        }
        if let Some(says) = found.text
            && !self.state.text_box_waits(editor.annotation)
        {
            editor.follow(&says);
        }
        let (left, top, width, height) = found.place;
        let scale = self.scale;
        editor.frame.set_size_request(
            logical((f64::from(width) / scale).max(LEAST.0) * scale, scale),
            logical((f64::from(height) / scale).max(LEAST.1) * scale, scale),
        );
        self.ui.fixed.move_(
            &editor.frame,
            f64::from(left) / scale,
            f64::from(top) / scale,
        );
        editor.frame.set_opacity(1.0);
    }

    /// Takes the editor away and gives the keyboard back to the page. The words are in the document
    /// already.
    pub(super) fn end_the_text_box(&mut self) {
        let Some(editor) = self.text_box_editor.take() else {
            return;
        };
        gtk4::style_context_remove_provider_for_display(&editor.view.display(), &editor.dress);
        self.ui.fixed.remove(&editor.frame);
        self.ui.page_area.grab_focus();
    }
}
