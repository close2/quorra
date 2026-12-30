//! The dialogue that is a list: the ticks of *Save a Clean Copy…* (ADR 11330) and the states of
//! *Earlier States…* (ADR 11332). Its words are `viewer_host::list_dialogue`'s.

use std::rc::Rc;

use gtk4::prelude::*;
use viewer_host::clean::Without;
use viewer_host::list_dialogue::{ListAnswer, ListAsked, ListOf};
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
        list_dialogue(
            self.ui.window.upcast_ref(),
            &self.list_asked(of),
            move |answer| {
                with(&me, |host| {
                    if host.state.showing.sitting() != sitting {
                        host.say(viewer_host::asker::ASKER_GONE);
                        return;
                    }
                    match of {
                        ListOf::CleanCopy(choosing) => {
                            host.choose_a_clean_copy(choosing.answered(&answer));
                        }
                        ListOf::EarlierStates => host.earlier_state_chosen(&answer),
                    }
                });
            },
        );
    }

    /// Where the clean copy goes, which `gtk4::FileDialog` asks.
    fn choose_a_clean_copy(&self, without: Without) {
        let me = self.me.clone();
        let sitting = self.state.showing.sitting();
        super::annotating::choose_a_place(
            self.ui.window.upcast_ref(),
            viewer_host::clean::PLACE_TITLE,
            viewer_host::clean::begins(&self.state.showing.path),
            move |chosen| {
                with(&me, |host| match chosen {
                    Ok(path) if host.state.showing.sitting() == sitting => {
                        host.save_a_clean_copy(path, without);
                    }
                    Ok(_) => host.say(saves::COPY_OF_ANOTHER),
                    Err(said) => host.say(&said),
                });
            },
        );
    }
}

/// A sentence on lines of its own, as wide as the dialogue.
fn sentence(words: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(words));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label
}

/// The dialogue over `parent`. `answered` is called once it was answered; Escape and *Cancel* answer
/// nothing.
fn list_dialogue(
    parent: &gtk4::Window,
    asked: &ListAsked,
    answered: impl Fn(ListAnswer) + 'static,
) {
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

    let list = gtk4::ListBox::new();
    let mut ticks = Vec::new();
    for row in &asked.rows {
        let words = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        let title = sentence(&row.title);
        title.add_css_class("heading");
        let below = sentence(&row.sentence);
        below.add_css_class("dim-label");
        words.append(&title);
        words.append(&below);
        match row.ticked {
            Some(ticked) => {
                let tick = gtk4::CheckButton::new();
                tick.set_active(ticked);
                tick.set_child(Some(&words));
                column.append(&tick);
                ticks.push(tick);
            }
            None => list.append(&words),
        }
    }
    let is_ticks = asked.is_ticks();
    if !is_ticks {
        list.set_selection_mode(gtk4::SelectionMode::Browse);
        list.select_row(list.row_at_index(0).as_ref());
        let scrolled = gtk4::ScrolledWindow::new();
        scrolled.set_hscrollbar_policy(gtk4::PolicyType::Never);
        scrolled.set_propagate_natural_height(true);
        scrolled.set_max_content_height(TALLEST);
        scrolled.set_child(Some(&list));
        column.append(&scrolled);
    }

    let on_go: Rc<dyn Fn()> = {
        let (dialogue, ticks, list) = (dialog.clone(), ticks.clone(), list.clone());
        Rc::new(move || {
            let row = list
                .selected_row()
                .and_then(|row| usize::try_from(row.index()).ok());
            let answer = ListAnswer {
                ticked: ticks.iter().map(CheckButtonExt::is_active).collect(),
                row: row.unwrap_or(0),
            };
            dialogue.close();
            answered(answer);
        })
    };
    let on_row = Rc::clone(&on_go);
    list.connect_row_activated(move |_, _| on_row());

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
    buttons.append(&go);
    column.append(&buttons);
    dialog.set_child(Some(&column));
    dialog.set_default_widget(Some(&go));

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
    super::pressed_at::guard(&dialog, parent);
    dialog.present();
    match (ticks.first(), list.selected_row()) {
        (Some(tick), _) => tick.grab_focus(),
        (None, Some(row)) => row.grab_focus(),
        (None, None) => go.grab_focus(),
    };
}
