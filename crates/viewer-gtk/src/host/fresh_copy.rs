//! The save chooser a refused update puts up: write a whole copy under the document's own handler,
//! write one at revision 6 under new passwords, or leave the document unsaved (ADRs 4172, 4219
//! and 4331).

use gtk4::prelude::*;

use super::questions::{closes_on_escape, taken_from};
use super::{Host, with};

/// The four entries of the chooser's revision 6 answer, in the order they are typed.
#[derive(Clone)]
struct NewPasswords {
    user: gtk4::PasswordEntry,
    user_again: gtk4::PasswordEntry,
    owner: gtk4::PasswordEntry,
    owner_again: gtk4::PasswordEntry,
}

impl NewPasswords {
    /// Four empty entries, laid out with their labels in `grid`.
    fn in_grid(grid: &gtk4::Grid) -> Self {
        let entry = |row: i32, label: &str| {
            let words = gtk4::Label::new(Some(label));
            words.set_xalign(0.0);
            let entry = gtk4::PasswordEntry::new();
            entry.set_show_peek_icon(true);
            entry.set_hexpand(true);
            grid.attach(&words, 0, row, 1, 1);
            grid.attach(&entry, 1, row, 1, 1);
            entry
        };
        Self {
            user: entry(0, "User password"),
            user_again: entry(1, "User password again"),
            owner: entry(2, "Owner password"),
            owner_again: entry(3, "Owner password again"),
        }
    }

    /// [`viewer_host::saving::revision6_refusal`] of what the entries hold.
    fn refusal(&self) -> Option<&'static str> {
        viewer_host::saving::revision6_refusal(
            &self.user.text(),
            &self.user_again.text(),
            &self.owner.text(),
            &self.owner_again.text(),
        )
    }

    fn each(&self) -> [&gtk4::PasswordEntry; 4] {
        [&self.user, &self.user_again, &self.owner, &self.owner_again]
    }
}

impl Host {
    /// The dialogue [`viewer_host::native_window::NativeWindow::offer_fresh_copy`] asks for:
    /// `question`'s words and its two answers, each a button. The copy under the document's own
    /// handler is the default and has the focus, so one press writes it; its label names the
    /// document's cipher and calls it weak where ISO 32000-2 deprecates it. The revision 6 copy
    /// is enabled once its four entries pass [`viewer_host::saving::revision6_refusal`], and the
    /// reason it is not is shown beneath them. "Cancel", Escape and the close button leave the
    /// document unsaved and its edits in the window.
    pub(super) fn put_up_the_fresh_copy_chooser(
        &mut self,
        question: &viewer_host::saving::FreshCopyQuestion,
    ) {
        let (me, me_too) = (self.me.clone(), self.me.clone());
        fresh_copy_chooser(
            self.ui.window.upcast_ref(),
            question,
            move || with(&me, Self::fresh_copy_from_the_chooser),
            move |user, owner| {
                with(&me_too, |host| {
                    host.fresh_copy_at_revision6_from_the_chooser(user, owner);
                });
            },
        );
    }

    /// The chooser's copy under the document's own handler, answered as every window answers it.
    pub(super) fn fresh_copy_from_the_chooser(&mut self) {
        use viewer_host::native_window::NativeWindow;
        self.fresh_copy_chosen();
    }

    /// The chooser's copy at revision 6, answered as every window answers it.
    pub(super) fn fresh_copy_at_revision6_from_the_chooser(
        &mut self,
        user: viewer_core::Secret,
        owner: viewer_core::Secret,
    ) {
        use viewer_host::native_window::NativeWindow;
        self.fresh_copy_at_revision6_chosen(user, owner);
    }
}

/// The chooser itself, over `parent`, for both GTK windows: `carried` is called for the copy under
/// the document's own handler and `revision6` with the two passwords typed for the other, each
/// after the dialogue has closed; "Cancel", Escape and the close button call neither. The confined
/// window puts the same dialogue for the worker's offer (ADR 5414).
pub(crate) fn fresh_copy_chooser(
    parent: &gtk4::Window,
    question: &viewer_host::saving::FreshCopyQuestion,
    carried_chosen: impl Fn() + 'static,
    revision6_chosen: impl Fn(viewer_core::Secret, viewer_core::Secret) + 'static,
) {
    let dialog = gtk4::Window::new();
    dialog.set_title(Some("This file cannot take an update"));
    dialog.set_modal(true);
    dialog.set_transient_for(Some(parent));
    dialog.set_default_size(480, -1);
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    column.set_margin_top(12);
    column.set_margin_bottom(12);
    column.set_margin_start(12);
    column.set_margin_end(12);
    let words = gtk4::Label::new(Some(&question.words));
    words.set_wrap(true);
    words.set_xalign(0.0);
    words.set_max_width_chars(64);
    column.append(&words);
    let carried = gtk4::Button::with_label(&question.carried);
    carried.add_css_class("suggested-action");
    column.append(&carried);

    let grid = gtk4::Grid::new();
    grid.set_row_spacing(4);
    grid.set_column_spacing(8);
    let passwords = NewPasswords::in_grid(&grid);
    column.append(&grid);
    let why_not = gtk4::Label::new(passwords.refusal());
    why_not.set_xalign(0.0);
    why_not.add_css_class("dim-label");
    column.append(&why_not);
    let revision6 = gtk4::Button::with_label(&question.revision6);
    revision6.set_sensitive(false);
    column.append(&revision6);

    let cancel = gtk4::Button::with_label("Cancel");
    cancel.set_halign(gtk4::Align::End);
    column.append(&cancel);
    dialog.set_child(Some(&column));

    for entry in passwords.each() {
        let typed = passwords.clone();
        let why_not = why_not.clone();
        let revision6 = revision6.clone();
        entry.connect_changed(move |_| {
            let refusal = typed.refusal();
            why_not.set_text(refusal.unwrap_or(""));
            revision6.set_sensitive(refusal.is_none());
        });
    }
    {
        let dialogue = dialog.clone();
        cancel.connect_clicked(move |_| dialogue.close());
    }
    {
        let dialogue = dialog.clone();
        carried.connect_clicked(move |_| {
            dialogue.close();
            carried_chosen();
        });
    }
    {
        let dialogue = dialog.clone();
        let typed = passwords.clone();
        revision6.connect_clicked(move |_| {
            if typed.refusal().is_some() {
                return;
            }
            let user = taken_from(&typed.user);
            let owner = taken_from(&typed.owner);
            typed.user_again.set_text("");
            typed.owner_again.set_text("");
            dialogue.close();
            revision6_chosen(user, owner);
        });
    }
    closes_on_escape(&dialog);
    super::pressed_at::guard(&dialog, parent);
    dialog.present();
    carried.grab_focus();
}
