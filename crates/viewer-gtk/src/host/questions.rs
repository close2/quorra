//! The questions this window puts to a person: the ask level's dialogue, §7.6.4.1's password, and a script's questions.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use viewer_core::{Command, DocumentId};
use viewer_host::native_window::{Asked, NativeWindow};

use super::window::named;
use super::{Answered, Host, with};

impl Host {
    /// RFC 0008 section 4.2's `app.alert` and `app.response`, as a dialogue titled with the
    /// document that asks: the script's text, the buttons its alert asked for or an entry holding
    /// its response's default, and a close answered as [`viewer_core::ScriptAnswer::dismissed`]
    /// (ADR 1628).
    ///
    /// Answered from GTK's event loop like every other question here, so the window's thread
    /// never waits on a person; the script waits in its worker.
    pub(super) fn ask_for_a_script(
        &mut self,
        document: DocumentId,
        question: &viewer_core::ScriptQuestion,
    ) {
        use viewer_core::{ScriptAnswer, ScriptQuestion};
        use viewer_host::script_asks;
        let name = self.state.documents.label_of(document);
        self.say(&script_asks::put(&name, question));
        let password = matches!(question, ScriptQuestion::Response { password: true, .. });
        let me = self.me.clone();
        let (dialog, answered) = script_window(
            &self.ui.window,
            &name,
            question,
            Rc::new(move |answer: ScriptAnswer| {
                with(&me, |host| {
                    host.script_dialogue = None;
                    host.say(&script_asks::answered(&answer, password));
                    host.answer_the_script(document, answer);
                });
            }),
        );
        // A tick of no time when the wait runs out is the command after which the viewer asks
        // whether the question was withdrawn, so a dialogue nobody answers comes down on time
        // rather than at the person's next action (ADR 1643).
        let me = self.me.clone();
        let settled = Rc::clone(&answered);
        glib::timeout_add_local_once(script_asks::wake_after(), move || {
            look_for_the_withdrawal(me, settled);
        });
        self.script_dialogue = Some((document, dialog, answered));
    }

    /// [`Event::Beep`](viewer_core::Event::Beep): the display's one system sound, and the line that says which of the
    /// reference's five was asked for — or, with no display, the line that says none was played
    /// (ADR 1702).
    pub(super) fn beep(&self, document: DocumentId, sound: pdf_model::view::Sound) {
        self.say(&beep(&self.state.documents.label_of(document), sound));
    }

    /// [`Event::ScriptQuestionWithdrawn`](viewer_core::Event::ScriptQuestionWithdrawn): the dialogue of that document's question comes down,
    /// marked answered first so that closing it does not answer the script again (ADR 1643).
    pub(super) fn withdraw_script_question(&mut self, document: DocumentId) {
        if let Some((asked, dialogue, answered)) = self.script_dialogue.take() {
            if asked == document {
                answered.set(true);
                dialogue.close();
            } else {
                self.script_dialogue = Some((asked, dialogue, answered));
            }
        }
        let name = self.state.documents.label_of(document);
        self.say(&viewer_host::script_asks::withdrawn(&name));
    }

    /// `CLAUDE.md`'s *ask* level, in a window of its own titled by what the question is about.
    ///
    /// Every subject is the same kind of question — this program holding something until a person
    /// says a word — so every one is the same dialogue, and what the answer does is
    /// `viewer_host::native_window`'s for every window (ADR 2105). The question is held beside the
    /// dialogue and taken by the first answer, so a window answered and then closed answers once.
    pub(super) fn put_the_question(&mut self, about: Asked, words: &viewer_host::Question) {
        let subject = about.subject();
        let held = Rc::new(Cell::new(Some(about)));
        let (me, also, taken) = (self.me.clone(), self.me.clone(), Rc::clone(&held));
        question_window_with(
            &self.ui.window,
            subject.title(),
            words,
            subject.answers(),
            Rc::new(move |proceed| {
                with(&me, |host| {
                    if let Some(about) = held.take() {
                        host.answer_the_question(about, proceed);
                    }
                });
            }),
            Rc::new(move || {
                with(&also, |host| {
                    if let Some(about) = taken.take() {
                        host.answer_the_question_instead(about);
                    }
                });
            }),
        );
    }

    /// One question under its title, two buttons, and whatever the person pressed handed to `answer`: the
    /// dialogue [`question_window`] puts up over this window, answered on this host.
    pub(super) fn put_a_question(
        &mut self,
        (title, answers): (&str, viewer_host::restriction::Answers),
        words: &viewer_host::Question,
        answer: Answered,
    ) {
        let me = self.me.clone();
        question_window(
            &self.ui.window,
            title,
            words,
            answers,
            Rc::new(move |proceed| with(&me, |host| answer(host, proceed))),
        );
    }

    /// §7.6.4.1's prompt, in a window of the platform's own: [`password_window`] over this
    /// window, about the document the event named, and its answer handed to the shared policy.
    pub(super) fn ask_for_a_password(&mut self, document: DocumentId, attempt: u32, of: u32) {
        let asked_about = match self.state.arrivals.named_mut(document) {
            Some(arriving) => viewer_host::documents::label(&arriving.named.path),
            None => named(&self.state.showing.path),
        };
        let me = self.me.clone();
        password_window(
            &self.ui.window,
            &asked_about,
            attempt,
            of,
            Rc::new(move |typed| {
                with(&me, |host| {
                    if let Some(password) = typed {
                        host.password_supplied(document, password);
                    } else {
                        host.say(viewer_host::password::CANCELLED);
                        host.cancelled(document);
                    }
                });
            }),
        );
    }
}

/// §7.6.4.1's password out of the entry it was typed into, and out of the entry.
///
/// The widget is emptied on the way past. GTK's own buffer is not this program's to clear — a
/// `GtkPasswordEntry` holds a `GtkEntryBuffer` whose storage is glib's — so what this buys is that
/// the *live* widget stops holding it, which is the part a host can reach; the rest is
/// [`viewer_core::Secret`]'s and is documented there as best effort.
pub(super) fn taken_from(entry: &gtk4::PasswordEntry) -> viewer_core::Secret {
    let password = viewer_core::Secret::from(entry.text().to_string());
    entry.set_text("");
    password
}

/// Binds Escape to closing a dialogue, which a plain `GtkWindow` does not, as the password prompt
/// binds it by hand.
pub(crate) fn closes_on_escape(dialog: &gtk4::Window) {
    let keys = gtk4::EventControllerKey::new();
    let dialogue = dialog.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk4::gdk::Key::Escape {
            dialogue.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    dialog.add_controller(keys);
}

/// `app.beep` sounded on the display GTK holds, and the line that says which of the reference's
/// five was asked for — or, with no display, the line that says none was played (ADR 1702). Both
/// windows sound a script's beep here, the confined one for the worker's viewer (ADR 5445).
pub(crate) fn beep(document: &str, sound: pdf_model::view::Sound) -> String {
    if let Some(display) = gtk4::gdk::Display::default() {
        display.beep();
        viewer_host::script_timers::played(document, sound, "GDK")
    } else {
        viewer_host::script_timers::unplayed(
            document,
            sound,
            "this system has no display to \
             sound a bell on",
        )
    }
}

/// Sends the tick of no time after which the viewer asks whether the script's question was
/// withdrawn, and again a while later for as long as it stands: the runner may be late to withdraw
/// it (ADR 11124). `settled` is the dialogue's own answer cell, set by an answer and a withdrawal.
fn look_for_the_withdrawal(me: std::rc::Weak<std::cell::RefCell<Host>>, settled: Rc<Cell<bool>>) {
    if settled.get() {
        return;
    }
    with(&me, |host| host.dispatch(Command::Tick { millis: 0 }));
    glib::timeout_add_local_once(viewer_host::script_asks::LOOK_AGAIN, move || {
        look_for_the_withdrawal(me, settled);
    });
}

/// A script's question in a dialogue titled with the document that asks, presented: the script's
/// text, the buttons its alert asked for or an entry holding its response's default, and a close
/// answered as [`viewer_core::ScriptAnswer::dismissed`] (ADR 1628). `answer` is called once, with
/// whatever the person gave; the flag answered beside the window is what a withdrawal sets before
/// it closes the window, so that the close does not answer again (ADR 1643).
///
/// A free function rather than [`Host`]'s, because the confined window puts a script's question
/// that its worker's viewer raised (ADR 5398): one dialogue, whichever window asks.
pub(crate) fn script_window(
    parent: &impl IsA<gtk4::Window>,
    name: &str,
    question: &viewer_core::ScriptQuestion,
    answer: Rc<dyn Fn(viewer_core::ScriptAnswer)>,
) -> (gtk4::Window, Rc<Cell<bool>>) {
    use viewer_core::{ScriptAnswer, ScriptQuestion};
    use viewer_host::script_asks;
    let dialog = gtk4::Window::new();
    dialog.set_title(Some(&script_asks::title(name, question)));
    dialog.set_modal(true);
    dialog.set_transient_for(Some(parent));
    dialog.set_default_size(420, -1);
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    column.set_margin_top(12);
    column.set_margin_bottom(12);
    column.set_margin_start(12);
    column.set_margin_end(12);
    let text = words_of(&script_asks::text(question));
    column.append(&no_taller_than_a_window(&text));
    let password = matches!(question, ScriptQuestion::Response { password: true, .. });
    // Whether it was answered lives beside the dialogue, for `put_a_question`'s reason.
    let answered = Rc::new(Cell::new(false));
    let buttons = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    buttons.set_halign(gtk4::Align::End);
    let (choices, entered) = script_choices(&column, question, password);
    let last = choices.len().saturating_sub(1);
    for (index, (label, chosen)) in choices.into_iter().enumerate() {
        let button = gtk4::Button::with_label(&label);
        if index == last {
            button.add_css_class("suggested-action");
            dialog.set_default_widget(Some(&button));
        }
        let dialogue = dialog.clone();
        let done = Rc::clone(&answered);
        let said = Rc::clone(&answer);
        button.connect_clicked(move |_| {
            done.set(true);
            dialogue.close();
            said(chosen());
        });
        buttons.append(&button);
    }
    column.append(&buttons);
    dialog.set_child(Some(&column));
    // A dialogue closed without a press is the closed dialogue's answer, never silence: the
    // script is waiting on it (trap 5).
    let closed: ScriptAnswer = ScriptAnswer::dismissed(question);
    let done = Rc::clone(&answered);
    dialog.connect_close_request(move |_| {
        if !done.get() {
            done.set(true);
            answer(closed.clone());
        }
        glib::Propagation::Proceed
    });
    closes_on_escape(&dialog);
    super::pressed_at::guard(&dialog, parent);
    dialog.present();
    if let Some(entry) = entered {
        entry.grab_focus();
    }
    (dialog, answered)
}

/// A dialogue's words, wrapped at its width: inside a word too, since an address is one word of any
/// length and a label asks for the width of its longest.
fn words_of(text: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_wrap_mode(pango::WrapMode::WordChar);
    label
}

/// `words`, a document's, as tall as they are up to a height that leaves what stands under them on
/// any screen, and scrolled past it: the sentence that says what an answer does and the buttons are
/// this program's, and no document may push them out of sight.
fn no_taller_than_a_window(words: &gtk4::Label) -> gtk4::ScrolledWindow {
    const TALLEST: i32 = 320;
    gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(TALLEST)
        .child(words)
        .build()
}

/// One button of a script's dialogue: its label, and the answer it gives when pressed.
type Choice = (String, Rc<dyn Fn() -> viewer_core::ScriptAnswer>);

/// What a script's dialogue offers under its text: an alert's icon as a word and its buttons, or a
/// response's label, its entry holding the default, and Cancel and OK — each in the order laid out,
/// the affirming one last (ADR 1628).
fn script_choices(
    column: &gtk4::Box,
    question: &viewer_core::ScriptQuestion,
    password: bool,
) -> (Vec<Choice>, Option<gtk4::Entry>) {
    use viewer_core::{AlertButton, ScriptAnswer, ScriptQuestion};
    use viewer_host::script_asks;
    let dim = |words: &str| {
        let label = words_of(words);
        label.add_css_class("dim-label");
        label
    };
    match question {
        ScriptQuestion::Alert { icon, buttons, .. } => {
            column.prepend(&dim(icon.word()));
            let choices = buttons
                .buttons()
                .iter()
                .map(|button| {
                    let button = *button;
                    let pressed: Rc<dyn Fn() -> ScriptAnswer> =
                        Rc::new(move || ScriptAnswer::Pressed(button));
                    (button.label().to_owned(), pressed)
                })
                .collect();
            (choices, None)
        }
        ScriptQuestion::Response { default, label, .. } => {
            if let Some(label) = label {
                let label = viewer_host::question_queue::readable(label, script_asks::TEXT_BYTES);
                column.append(&no_taller_than_a_window(&dim(&label)));
            }
            let entry = gtk4::Entry::new();
            entry.set_text(default);
            entry.set_visibility(!password);
            entry.set_activates_default(true);
            column.append(&entry);
            let typed_from = entry.clone();
            let typed: Rc<dyn Fn() -> ScriptAnswer> =
                Rc::new(move || ScriptAnswer::Typed(Some(typed_from.text().to_string())));
            let cancelled: Rc<dyn Fn() -> ScriptAnswer> = Rc::new(|| ScriptAnswer::Typed(None));
            (
                vec![
                    (AlertButton::Cancel.label().to_owned(), cancelled),
                    (AlertButton::Ok.label().to_owned(), typed),
                ],
                Some(entry),
            )
        }
    }
}

/// One question, two buttons, and whatever the person pressed handed to `answer`.
///
/// **The modal shape §7.6.4.1's password already had**, and deliberately the same one: both
/// are this program holding something until a person says a word, and a reader who has met one
/// of them has met the other. What is different is the answer — two buttons rather than a
/// text field — and what a dismissed window means, which is [`viewer_host::restriction::DO_NOT`] for the
/// reason `viewer_host::restriction` records: going ahead on a question nobody answered would
/// be the *off* level under another name.
///
/// A free function rather than [`Host`]'s, because the confined window puts the same question
/// about a §12.6.4.8 link (ADR 5102): one dialogue, whichever window asks.
pub(crate) fn question_window(
    parent: &impl IsA<gtk4::Window>,
    title: &str,
    words: &viewer_host::Question,
    answers: viewer_host::restriction::Answers,
    answer: Rc<dyn Fn(bool)>,
) {
    let nothing: Rc<dyn Fn()> = Rc::new(|| {});
    question_window_with(parent, title, words, answers, answer, nothing);
}

/// [`question_window`], where a question that has a third button hands it to `instead`.
pub(crate) fn question_window_with(
    parent: &impl IsA<gtk4::Window>,
    title: &str,
    words: &viewer_host::Question,
    answers: viewer_host::restriction::Answers,
    answer: Rc<dyn Fn(bool)>,
    instead: Rc<dyn Fn()>,
) {
    let dialog = gtk4::Window::new();
    dialog.set_title(Some(title));
    dialog.set_modal(true);
    dialog.set_transient_for(Some(parent));
    dialog.set_default_size(420, -1);
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    column.set_margin_top(12);
    column.set_margin_bottom(12);
    column.set_margin_start(12);
    column.set_margin_end(12);
    for (text, dim) in [(&words.reasons, false), (&words.choice, true)] {
        let label = words_of(text);
        if dim {
            label.add_css_class("dim-label");
            column.append(&label);
        } else {
            column.append(&no_taller_than_a_window(&label));
        }
    }
    let buttons = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    buttons.set_halign(gtk4::Align::End);
    // Whether it was answered lives beside the dialogue rather than on the host, for
    // `ask_for_a_password`'s reason: `GtkWindow::close` fires `close-request` synchronously,
    // so a flag the host set afterwards would still be false when the close handler read it.
    let answered = Rc::new(Cell::new(false));
    let decided = |proceed: bool| -> Rc<dyn Fn()> {
        let said = Rc::clone(&answer);
        Rc::new(move || said(proceed))
    };
    for (label, does) in [
        Some((answers.no, decided(false))),
        answers.instead.map(|label| (label, instead)),
        Some((answers.yes, decided(true))),
    ]
    .into_iter()
    .flatten()
    {
        let button = gtk4::Button::with_label(label);
        if label == answers.yes {
            button.add_css_class("suggested-action");
        }
        let dialogue = dialog.clone();
        let done = Rc::clone(&answered);
        button.connect_clicked(move |_| {
            done.set(true);
            dialogue.close();
            does();
        });
        buttons.append(&button);
    }
    column.append(&buttons);
    dialog.set_child(Some(&column));
    // Closing without pressing anything is a decline rather than silence — trap 5, in a window
    // a person walked away from — and it has to reach the core, which is holding the edit.
    dialog.connect_close_request(move |_| {
        if !answered.get() {
            answer(false);
        }
        glib::Propagation::Proceed
    });
    // A plain `GtkWindow` binds nothing, so Escape is bound by hand, exactly as the password
    // prompt binds it.
    let keys = gtk4::EventControllerKey::new();
    let dialogue = dialog.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk4::gdk::Key::Escape {
            dialogue.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    dialog.add_controller(keys);
    super::pressed_at::guard(&dialog, parent);
    dialog.present();
}

/// §7.6.4.1's prompt, in a window of the platform's own, over `parent`, about the document
/// called `asked_about`; `answer` is given what was typed, or `None` for a prompt closed without
/// it. The window is returned so that its caller can hold it.
///
/// The words are [`viewer_host::password`]'s so that three hosts ask the same question; the
/// `gtk4::PasswordEntry` is this toolkit's answer to *what a password entry is* and is the
/// whole of what this function adds. A free function rather than [`Host`]'s, because the confined
/// window puts the same prompt (ADR 5103).
pub(crate) fn password_window(
    parent: &impl IsA<gtk4::Window>,
    asked_about: &str,
    attempt: u32,
    of: u32,
    answer: Rc<dyn Fn(Option<viewer_core::Secret>)>,
) -> gtk4::Window {
    let dialog = gtk4::Window::new();
    dialog.set_title(Some("Password"));
    dialog.set_modal(true);
    dialog.set_transient_for(Some(parent));
    dialog.set_default_size(360, -1);
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    column.set_margin_top(12);
    column.set_margin_bottom(12);
    column.set_margin_start(12);
    column.set_margin_end(12);
    let words = viewer_host::password::prompt(asked_about, attempt, of);
    let label = gtk4::Label::new(Some(&words.question));
    label.set_xalign(0.0);
    label.set_wrap(true);
    column.append(&label);
    let entry = gtk4::PasswordEntry::new();
    entry.set_show_peek_icon(true);
    entry.set_activates_default(true);
    column.append(&entry);
    let count = gtk4::Label::new(Some(&words.counted));
    count.set_xalign(0.0);
    count.add_css_class("dim-label");
    column.append(&count);
    let open = gtk4::Button::with_label("Open");
    open.add_css_class("suggested-action");
    column.append(&open);
    dialog.set_child(Some(&column));

    // **Whether the prompt was answered lives beside the dialogue rather than on the host**,
    // and that is not a style choice: `GtkWindow::close` fires `close-request`
    // *synchronously*, so a flag set inside the handler that runs after it is still false when
    // the close handler reads it — which is what happened here first time, and every password
    // supplied was reported as a decline.
    let answered = Rc::new(Cell::new(false));

    let dialogue = dialog.clone();
    let typed = entry.clone();
    let done = Rc::clone(&answered);
    let said = Rc::clone(&answer);
    open.connect_clicked(move |_| {
        let password = taken_from(&typed);
        done.set(true);
        dialogue.close();
        said(Some(password));
    });
    let dialogue = dialog.clone();
    let done = Rc::clone(&answered);
    let said = Rc::clone(&answer);
    entry.connect_activate(move |typed| {
        let password = taken_from(typed);
        done.set(true);
        dialogue.close();
        said(Some(password));
    });
    // Escape is the platform's own way out of a modal window, and closing it without typing has
    // to be a *decline* rather than silence — trap 5, in a window a person walked away from.
    // `close-request` fires for the button and for the key alike, so it answers only where
    // nothing was supplied through the two handlers above.
    dialog.connect_close_request(move |_| {
        if !answered.get() {
            answer(None);
        }
        glib::Propagation::Proceed
    });
    // **Escape closes it, and this is the toolkit's own gap rather than an extra.** A
    // `GtkDialog` binds that key and is deprecated in the release this crate targets; a plain
    // `GtkWindow` binds nothing, so without this controller the only way out of the prompt is
    // the window manager's close button — and a reader with a keyboard could not decline at
    // all. Driven under `Xvfb`, where there is no window manager to have hidden it: the other
    // two hosts declined on Escape and this one did nothing.
    let dialogue = dialog.clone();
    let keys = gtk4::EventControllerKey::new();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk4::gdk::Key::Escape {
            dialogue.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    dialog.add_controller(keys);
    super::pressed_at::guard(&dialog, parent);
    dialog.present();
    dialog
}
