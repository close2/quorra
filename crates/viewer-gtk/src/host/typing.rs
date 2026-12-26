//! The language question: put once, at the first save that would state the language the person
//! types in (`doc/questions/A2092`, ADR 5125). Which save that is and what the answer does are
//! `viewer_host`'s; this is GTK's dialogue for it.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;

use super::questions::closes_on_escape;
use super::{Host, with};

impl Host {
    /// The dialogue [`viewer_host::native_window::NativeWindow::ask_typing_language`] asks for
    /// ([`typing_question`]), its answers given back to this window.
    pub(super) fn put_up_the_typing_question(&mut self, question: &viewer_host::typing::Question) {
        let me = self.me.clone();
        let answered = move |text: String| {
            with(&me, |host| {
                use viewer_host::native_window::NativeWindow;
                host.typing_language_answered(&text);
            });
        };
        let me = self.me.clone();
        let withdrawn = move || {
            with(&me, |host| {
                use viewer_host::native_window::NativeWindow;
                host.typing_language_withdrawn();
            });
        };
        typing_question(self.ui.window.upcast_ref(), question, answered, withdrawn);
    }
}

/// The language question over `parent`, the in-process window's and the confined window's one
/// dialogue (ADRs 5125, 5167): the question, an entry holding `question.offered`, the refusal
/// beside it where the last answer was not a tag, and two answers, each given to `answered`. Enter
/// in the entry presses the first; Escape and the close button withdraw the question, which is
/// `withdrawn`, and the held save is not made.
pub(crate) fn typing_question(
    parent: &gtk4::Window,
    question: &viewer_host::typing::Question,
    answered: impl Fn(String) + 'static,
    withdrawn: impl Fn() + 'static,
) {
    use viewer_host::typing::{QUESTION, QUESTION_TITLE, STATE_IT, STATE_NONE};
    let dialog = gtk4::Window::new();
    dialog.set_title(Some(QUESTION_TITLE));
    dialog.set_modal(true);
    dialog.set_transient_for(Some(parent));
    dialog.set_default_size(440, -1);
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    column.set_margin_top(12);
    column.set_margin_bottom(12);
    column.set_margin_start(12);
    column.set_margin_end(12);
    let words = gtk4::Label::new(Some(QUESTION));
    words.set_wrap(true);
    words.set_xalign(0.0);
    words.set_max_width_chars(60);
    column.append(&words);
    let entry = gtk4::Entry::new();
    entry.set_text(&question.offered);
    entry.update_relation(&[gtk4::accessible::Relation::LabelledBy(
        &[words.upcast_ref()],
    )]);
    column.append(&entry);
    if !question.refused.is_empty() {
        let refused = gtk4::Label::new(Some(&question.refused));
        refused.set_wrap(true);
        refused.set_xalign(0.0);
        refused.add_css_class("error");
        column.append(&refused);
    }
    let answers = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    answers.set_halign(gtk4::Align::End);
    let none = gtk4::Button::with_label(STATE_NONE);
    let state = gtk4::Button::with_label(STATE_IT);
    state.add_css_class("suggested-action");
    answers.append(&none);
    answers.append(&state);
    column.append(&answers);
    dialog.set_child(Some(&column));

    // Closing the dialogue is an answer of its own — the question withdrawn — so a close
    // that follows a pressed answer must not give it as well.
    let was_answered = Rc::new(Cell::new(false));
    let answer = {
        let dialogue = dialog.clone();
        let was_answered = Rc::clone(&was_answered);
        let answered = Rc::new(answered);
        move |text: String| {
            was_answered.set(true);
            dialogue.close();
            answered(text);
        }
    };
    {
        let answer = answer.clone();
        let entry = entry.clone();
        state.connect_clicked(move |_| answer(entry.text().to_string()));
    }
    {
        let answer = answer.clone();
        none.connect_clicked(move |_| answer(String::new()));
    }
    entry.connect_activate(move |entry| answer(entry.text().to_string()));
    dialog.connect_close_request(move |_| {
        if !was_answered.get() {
            withdrawn();
        }
        gtk4::glib::Propagation::Proceed
    });
    closes_on_escape(&dialog);
    super::pressed_at::guard(&dialog, parent);
    dialog.present();
    entry.grab_focus();
}
