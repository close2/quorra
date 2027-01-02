//! The dialogue that is a list: the ticks of *Save a Clean Copy…* (ADR 11330), the states of
//! *Earlier States…* (ADR 11332) and the lines of *Save a Copy with a Password…* (ADR 11375), the people of
//! *Save a Copy for Certain People…* (ADR 11547), and the files of *Open Recent…* (ADR 11402). Its words are `viewer_host::list_dialogue`'s.

use std::path::PathBuf;
use std::rc::Rc;

use gtk4::prelude::*;
use viewer_host::clean::Copying;
use viewer_host::for_people::{ENDINGS, FILES_TITLE, Next};
use viewer_host::list_dialogue::{ListAnswer, ListAsked, ListOf, ListRow, Role, Typed};
use viewer_host::native_window::{NativeWindow, saves};

use super::{Host, with};

/// The least room the list has, and the most it takes before it scrolls.
const TALLEST: i32 = 360;

impl Host {
    /// *Earlier States…*: the list of them, from which one is opened.
    pub(super) fn ask_for_an_earlier_state(&self) {
        self.ask_a_list(ListOf::EarlierStates);
    }

    /// Puts the dialogue up. Its answer is for the file in front now and for no other that took the
    /// front while it was up (ADR 9993).
    pub(super) fn ask_a_list(&self, of: ListOf) {
        let me = self.me.clone();
        let sitting = self.state.showing.sitting();
        let _closing_it_asks_nothing = list_dialogue(
            self.ui.window.upcast_ref(),
            self.list_asked(&of),
            move |answer| {
                with(&me, |host| {
                    if host.state.showing.sitting() != sitting {
                        host.say(viewer_host::asker::ASKER_GONE);
                        return;
                    }
                    if let ListOf::ForPeople(choosing) = &of {
                        host.go_on_with_the_people(choosing.answered(&answer));
                    } else if let Some(copying) = of.copying(&answer) {
                        host.choose_a_made_copy(copying);
                    } else if let ListOf::Recent(listed) = &of {
                        host.recent_chosen(listed, &answer);
                    } else if let ListOf::Next(written) = &of {
                        host.next_chosen(written, &answer);
                    } else if let ListOf::PageRange(pages) = &of {
                        viewer_host::page_choice::in_a_window::range_chosen(host, pages, &answer);
                    } else if of == ListOf::EarlierStates {
                        host.earlier_state_chosen(&answer);
                    }
                });
            },
        );
    }

    /// *Save a Copy with a Password…*, or where `without` the one that leaves it out: nothing is asked
    /// where the document is not to be changed, which has then been said.
    pub(super) fn ask_for_a_lock(&mut self, without: bool) {
        if let Some(of) = self.locked_copy_of_the_front(without) {
            self.ask_a_list(of);
        }
    }

    /// *Save a Copy for Certain People…*: nothing is asked where the document is not to be changed, which
    /// has then been said.
    pub(super) fn ask_for_the_people(&mut self) {
        if let Some(of) = self.copy_for_people_of_the_front() {
            self.ask_a_list(of);
        }
    }

    /// What comes after an answer in that dialogue: its next step, the files of certificates, or the
    /// place.
    fn go_on_with_the_people(&self, next: Next) {
        match next {
            Next::Ask(choosing) => self.ask_a_list(ListOf::ForPeople(Box::new(choosing))),
            Next::Place(copying) => self.choose_a_made_copy(copying),
            Next::Files(mut choosing) => {
                let me = self.me.clone();
                let sitting = self.state.showing.sitting();
                choose_certificates(self.ui.window.upcast_ref(), move |chosen| {
                    with(&me, |host| {
                        if host.state.showing.sitting() != sitting {
                            host.say(viewer_host::asker::ASKER_GONE);
                            return;
                        }
                        choosing.add(&chosen);
                        host.ask_a_list(ListOf::ForPeople(Box::new(choosing)));
                    });
                });
            }
        }
    }

    /// Where the copy goes that the worker makes, which `gtk4::FileDialog` asks.
    pub(super) fn choose_a_made_copy(&self, copying: Copying) {
        let me = self.me.clone();
        let sitting = self.state.showing.sitting();
        super::annotating::choose_a_place(
            self.over_which_window(),
            copying.place_title(),
            copying.begins(&self.state.showing.path),
            move |chosen| {
                with(&me, |host| match chosen {
                    Ok(path) if host.state.showing.sitting() == sitting => {
                        host.save_a_made_copy(path, copying);
                    }
                    Ok(_) => host.say(saves::COPY_OF_ANOTHER),
                    Err(said) => host.say(&said),
                });
            },
        );
    }
}

/// `gtk4::FileDialog` for files of certificates, any number of them. Dismissed it has chosen none, and
/// `chosen` is called all the same.
fn choose_certificates(parent: &gtk4::Window, chosen: impl FnOnce(Vec<PathBuf>) + 'static) {
    let dialog = gtk4::FileDialog::new();
    dialog.set_title(FILES_TITLE);
    dialog.set_modal(true);
    let certificates = gtk4::FileFilter::new();
    certificates.set_name(Some("Certificates"));
    for ending in ENDINGS {
        certificates.add_suffix(ending);
    }
    let every = gtk4::FileFilter::new();
    every.set_name(Some("All files"));
    every.add_pattern("*");
    let filters = gtk4::gio::ListStore::new::<gtk4::FileFilter>();
    filters.append(&certificates);
    filters.append(&every);
    dialog.set_filters(Some(&filters));
    dialog.open_multiple(
        Some(parent),
        None::<&gtk4::gio::Cancellable>,
        move |answered| {
            let files = answered.map_or_default(|files| {
                (0..files.n_items())
                    .filter_map(|at| files.item(at)?.downcast::<gtk4::gio::File>().ok()?.path())
                    .collect()
            });
            chosen(files);
        },
    );
}

/// The rows of the dialogue that take an answer.
#[derive(Clone)]
struct Rows {
    list: gtk4::ListBox,
    ticks: Vec<gtk4::CheckButton>,
    lines: Vec<gtk4::Entry>,
}

impl Rows {
    /// What stands in them now.
    fn answer(&self) -> ListAnswer {
        let row = self
            .list
            .selected_row()
            .and_then(|row| usize::try_from(row.index()).ok());
        ListAnswer {
            ticked: self.ticks.iter().map(CheckButtonExt::is_active).collect(),
            row: row.unwrap_or(0),
            typed: Typed(
                self.lines
                    .iter()
                    .map(|line| {
                        let mut typed = viewer_core::Secret::new();
                        typed.push_str(&line.text());
                        typed
                    })
                    .collect(),
            ),
            other: false,
        }
    }

    /// The rows of `asked`, put into `column`; those out of sight at first are behind their *More*.
    fn of(asked: &ListAsked, column: &gtk4::Box) -> Self {
        let mut rows = Self {
            list: gtk4::ListBox::new(),
            ticks: Vec::new(),
            lines: Vec::new(),
        };
        let further = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        let mut shows = None;
        for row in &asked.rows {
            let into = if row.further { &further } else { column };
            match row.role {
                Role::Choice => rows.list.append(&words_of(row)),
                Role::Gone => {
                    let words = words_of(row);
                    words.add_css_class("dim-label");
                    rows.list.append(&words);
                }
                Role::Tick(ticked) => {
                    let tick = gtk4::CheckButton::new();
                    tick.set_active(ticked);
                    tick.set_child(Some(&words_of(row)));
                    into.append(&tick);
                    rows.ticks.push(tick);
                }
                Role::Shows => {
                    let tick = gtk4::CheckButton::with_label(&row.title);
                    into.append(&tick);
                    shows = Some(tick);
                }
                Role::More => {
                    let more = gtk4::Expander::new(Some(&row.title));
                    further.set_margin_top(12);
                    more.set_child(Some(&further));
                    into.append(&more);
                }
                Role::Password | Role::Line => {
                    let words = words_of(row);
                    let line = if row.role == Role::Line {
                        plain_line()
                    } else {
                        password_line()
                    };
                    let named = gtk4::accessible::Property::Label(&row.title);
                    line.update_property(&[named]);
                    words.append(&line);
                    into.append(&words);
                    rows.lines.push(line);
                }
            }
        }
        if let Some(shows) = shows {
            let lines = rows.lines.clone();
            shows.connect_toggled(move |shows| {
                for line in &lines {
                    line.set_visibility(shows.is_active());
                }
            });
        }
        rows
    }
}

/// A line a password is typed in, in memory of GTK's that is not written to the disk and is wiped.
fn password_line() -> gtk4::Entry {
    let line = gtk4::Entry::with_buffer(&gtk4::PasswordEntryBuffer::new());
    line.set_visibility(false);
    line.set_input_purpose(gtk4::InputPurpose::Password);
    line.set_activates_default(true);
    line
}

/// A line something is typed in that everybody may read.
fn plain_line() -> gtk4::Entry {
    let line = gtk4::Entry::new();
    line.set_activates_default(true);
    line
}

/// A row's name and the sentence under it.
fn words_of(row: &ListRow) -> gtk4::Box {
    let words = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    let title = sentence(&row.title);
    title.add_css_class("heading");
    words.append(&title);
    if !row.sentence.is_empty() {
        let below = sentence(&row.sentence);
        below.add_css_class("dim-label");
        words.append(&below);
    }
    words
}

/// A sentence on lines of its own, as wide as the dialogue.
fn sentence(words: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(words));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label
}

/// `list` with its first row chosen, as tall as it needs to be up to [`TALLEST`].
fn chosen_from(list: &gtk4::ListBox) -> gtk4::ScrolledWindow {
    list.set_selection_mode(gtk4::SelectionMode::Browse);
    list.select_row(list.row_at_index(0).as_ref());
    scrolling(list)
}

/// `rows`, as tall as they need to be up to [`TALLEST`].
fn scrolling(rows: &impl IsA<gtk4::Widget>) -> gtk4::ScrolledWindow {
    let scrolled = gtk4::ScrolledWindow::new();
    scrolled.set_hscrollbar_policy(gtk4::PolicyType::Never);
    scrolled.set_propagate_natural_height(true);
    scrolled.set_max_content_height(TALLEST);
    scrolled.set_child(Some(rows));
    scrolled
}

/// The dialogue over `parent`. `answered` is called once it was answered; Escape and *Cancel* answer
/// nothing. It is handed back for whoever has to know that it was closed.
#[expect(
    clippy::too_many_lines,
    reason = "one dialogue, from its top to its foot"
)]
pub(crate) fn list_dialogue(
    parent: &gtk4::Window,
    asked: ListAsked,
    answered: impl Fn(ListAnswer) + 'static,
) -> gtk4::Window {
    let dialog = gtk4::Window::new();
    dialog.set_title(Some(&asked.title));
    dialog.set_modal(true);
    dialog.set_transient_for(Some(parent));
    // A window narrower than this has the dialogue narrower too.
    dialog.set_default_size(parent.width().clamp(280, 520), -1);
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    column.set_margin_top(12);
    column.set_margin_bottom(12);
    column.set_margin_start(12);
    column.set_margin_end(12);
    for words in &asked.about {
        column.append(&sentence(words));
    }

    // As many as there are people scroll, with the sentences over them and the buttons under them in
    // sight.
    let rows = if asked.people.is_some() && !asked.is_a_choice() {
        let into = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        let rows = Rows::of(&asked, &into);
        column.append(&scrolling(&into));
        rows
    } else {
        Rows::of(&asked, &column)
    };
    if asked.is_a_choice() {
        column.append(&chosen_from(&rows.list));
    }
    let says = sentence("");
    says.set_visible(asked.says_something());
    column.append(&says);

    let other = asked.other.clone();
    let asked = Rc::new(asked);
    let answered = Rc::new(answered);
    let on_go: Rc<dyn Fn()> = {
        let (dialogue, rows, asked) = (dialog.clone(), rows.clone(), Rc::clone(&asked));
        let answered = Rc::clone(&answered);
        Rc::new(move || {
            let answer = rows.answer();
            if asked.judged(&answer).good {
                dialogue.close();
                answered(answer);
            }
        })
    };
    let on_row = Rc::clone(&on_go);
    rows.list.connect_row_activated(move |_, _| on_row());

    let buttons = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    buttons.set_halign(gtk4::Align::End);
    let cancel = gtk4::Button::with_label("Cancel");
    let dialogue = dialog.clone();
    cancel.connect_clicked(move |_| dialogue.close());
    let go = gtk4::Button::with_label(&asked.go);
    go.add_css_class("suggested-action");
    let on_button = Rc::clone(&on_go);
    go.connect_clicked(move |_| on_button());
    buttons.append(&cancel);
    if let Some(says) = &other {
        let other = gtk4::Button::with_label(says);
        let (dialogue, rows) = (dialog.clone(), rows.clone());
        other.connect_clicked(move |_| {
            dialogue.close();
            answered(ListAnswer {
                other: true,
                ..rows.answer()
            });
        });
        buttons.append(&other);
    }
    buttons.append(&go);
    column.append(&buttons);
    dialog.set_child(Some(&column));
    dialog.set_default_widget(Some(&go));

    // What stands in the dialogue is judged at every key: the sentence under the rows is about it.
    let judge: Rc<dyn Fn()> = {
        let (rows, go) = (rows.clone(), go.clone());
        Rc::new(move || {
            let judged = asked.judged(&rows.answer());
            says.set_text(&judged.says);
            go.set_sensitive(judged.good);
        })
    };
    for line in &rows.lines {
        let judge = Rc::clone(&judge);
        line.connect_changed(move |_| judge());
    }
    for tick in &rows.ticks {
        let judge = Rc::clone(&judge);
        tick.connect_toggled(move |_| judge());
    }
    let judged = Rc::clone(&judge);
    rows.list.connect_row_selected(move |_, _| judged());
    judge();

    keys(&dialog, on_go);
    super::pressed_at::guard(&dialog, parent);
    dialog.present();
    if let Some(line) = rows.lines.first() {
        line.grab_focus();
    } else if let Some(tick) = rows.ticks.first() {
        tick.grab_focus();
    } else if let Some(row) = rows.list.selected_row() {
        row.grab_focus();
    } else {
        go.grab_focus();
    }
    dialog
}

/// Enter and Escape in `dialog`: the one goes on by `on_go`, the other closes it.
fn keys(dialog: &gtk4::Window, on_go: Rc<dyn Fn()>) {
    // Before the widgets: a tick with the keyboard takes Enter for itself, where the space bar is
    // what sets it and Enter goes on, as in the other windows.
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let dialogue = dialog.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        let enter = matches!(key, gtk4::gdk::Key::Return | gtk4::gdk::Key::KP_Enter);
        let on_a_tick =
            GtkWindowExt::focus(&dialogue).is_some_and(|at| at.is::<gtk4::CheckButton>());
        if enter && on_a_tick {
            on_go();
            return gtk4::glib::Propagation::Stop;
        }
        if key == gtk4::gdk::Key::Escape {
            dialogue.close();
            return gtk4::glib::Propagation::Stop;
        }
        gtk4::glib::Propagation::Proceed
    });
    dialog.add_controller(keys);
}
