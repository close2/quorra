//! §12.5.6.6's free text and §7.11.4's files, reached from this window (review 2392-Q08), and a
//! file dropped on it (2392-Q12).
//!
//! What a press means while one is being put on the page is `viewer_host::Annotating`'s, what a
//! chosen file becomes is `viewer_host::attaching`'s, and what a drop names is
//! `viewer_host::dropped`'s, so this window and `viewer-qt` author and open alike. What is GTK's is
//! each dialogue and the drop target.
//!
//! **The free text editor is a dialogue rather than a caret on the page** (ADR 4148): this window
//! shows the page as a picture the core drew, and the core draws the annotation from what it says,
//! so the text is typed into a `GtkTextView` and the page redraws when it is accepted. `quorra`,
//! which draws its own page, lays the text out under a caret as it is typed.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Weak;

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use pdf_syntax::ObjectId;
use viewer_core::PointerAction;
use viewer_host::attaching::{self, Files};
use viewer_host::native_window::NativeWindow;
use viewer_host::{Placed, Topic, annotating};

use super::questions::closes_on_escape;
use super::{Host, with};

impl Host {
    /// A file command chosen from the Edit menu: its dialogue, or the sentence that there is
    /// nothing for one to offer.
    pub(super) fn ask_for_files(&mut self, files: Files) {
        match files {
            Files::AttachToDocument | Files::AttachToPage => {
                self.choose_a_file_to_attach(files == Files::AttachToPage);
            }
            Files::Detach => {
                let names = attaching::detachable(&self.state.viewer);
                if names.is_empty() {
                    self.say(attaching::NOTHING_TO_DETACH);
                } else {
                    self.choose_a_file_to_remove(&names);
                }
            }
        }
    }

    /// `gtk4::FileDialog`, whose file [`Self::attach_chosen`] reads, for the document in front now
    /// and for no other that took the front while the dialogue was up (ADR 9993).
    fn choose_a_file_to_attach(&self, to_page: bool) {
        let me = self.me.clone();
        let sitting = self.state.showing.sitting();
        choose_a_file_to_attach(
            self.ui.window.upcast_ref(),
            to_page,
            self.state.showing.directory.as_deref(),
            move |path| {
                with(&me, |host| {
                    if host.state.showing.sitting() == sitting {
                        host.attach_chosen(&path, to_page);
                    } else {
                        host.say(attaching::ASKED_OF_ANOTHER);
                    }
                });
            },
        );
    }

    /// The file a person chose to attach: into the document, or carried to the next press on the
    /// page where `to_page`.
    pub(super) fn attach_chosen(&mut self, path: &Path, to_page: bool) {
        match attaching::read_to_attach(path) {
            Err(refused) => self.say(&refused),
            Ok(chosen) if to_page => {
                let said = self.state.showing.annotating.carry(chosen);
                self.say(&said);
            }
            Ok(chosen) => {
                self.dispatch(chosen.into_command(viewer_core::AttachHome::Document));
            }
        }
    }

    /// Delete: the held annotation's `Edit::Delete`, or the sentence that nothing is held.
    pub(super) fn delete_held(&mut self) {
        match self
            .state
            .showing
            .annotating
            .delete_held(&self.state.viewer)
        {
            Some(command) => self.dispatch(command),
            None => self.say(annotating::NOTHING_HELD),
        }
    }

    /// [`choose_a_file_to_remove`] over `names`; the choice is `Edit::Detach`, in the file whose
    /// names they are and in no other that took the front while the list was up (ADR 9743).
    fn choose_a_file_to_remove(&self, names: &[String]) {
        let me = self.me.clone();
        let sitting = self.state.showing.sitting();
        choose_a_file_to_remove(self.ui.window.upcast_ref(), names, move |name| {
            with(&me, |host| {
                if host.state.showing.sitting() == sitting {
                    host.dispatch(attaching::detach(&name));
                } else {
                    host.say(attaching::OFFERED_BY_ANOTHER);
                }
            });
        });
    }

    /// One pointer event at `at`, in device pixels, offered to the gesture first: answers whether
    /// the gesture took it.
    pub(super) fn annotating_pointer(&mut self, at: (f32, f32), action: PointerAction) -> bool {
        match self
            .state
            .showing
            .annotating
            .pointer(&self.state.viewer, at, action)
        {
            Placed::Page => false,
            Placed::Taken => true,
            Placed::FreeTextDrawn { command, middle } => {
                self.dispatch(command);
                match annotating::free_text_at(&self.state.viewer, middle) {
                    Some((annotation, text)) => self.edit_free_text(annotation, &text),
                    None => self.say(annotating::NO_FREE_TEXT),
                }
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
            Placed::Arranged(command) => {
                if let Some(command) = command {
                    self.dispatch(command);
                }
                self.refresh_chrome();
                true
            }
        }
    }

    /// [`free_text_editor`] on what `annotation` says now; its text, accepted, is what it says
    /// next.
    fn edit_free_text(&mut self, annotation: ObjectId, text: &str) {
        self.state.trace.say(
            Topic::Events,
            format_args!(
                "typing into the free text annotation {} {}",
                annotation.number, annotation.generation
            ),
        );
        let me = self.me.clone();
        let document = self.state.documents.focused();
        free_text_editor(self.ui.window.upcast_ref(), text, move |typed| {
            with(&me, |host| {
                host.free_text_typed(document, annotation, &typed);
            });
        });
    }

    /// The editor's text, accepted, for `annotation` of `document` — the document in front when
    /// the editor was put up. An arrival can open and take the front while the editor is up, and
    /// `Edit::SetFreeText` edits whichever document is in front, so the text goes in only while
    /// `document` still is; otherwise it is refused by name, and the other document's log is not
    /// touched (review 2473's W02).
    pub(super) fn free_text_typed(
        &mut self,
        document: viewer_core::DocumentId,
        annotation: ObjectId,
        typed: &str,
    ) {
        if self.state.documents.focused() == document {
            self.dispatch(annotating::set_free_text(annotation, typed));
        } else {
            let label = self.state.documents.label_of(document);
            self.say(&format!(
                "the text was not set: it was typed for {label}, which is no longer in front"
            ));
        }
    }

    /// A drop of `uri` on the window: a file on this machine opens beside the document in front,
    /// through `viewer_host::open_chosen` as a chosen one does, and anything else is refused by
    /// name (`viewer_host::dropping`, ADR 4149).
    pub(super) fn dropped(&mut self, uri: &str) {
        match viewer_host::dropped(uri) {
            Ok(path) => self.open_dropped(path),
            Err(refused) => self.say(&refused),
        }
    }

    /// A dropped file, waiting its turn beside the others as a chosen one does.
    fn open_dropped(&mut self, path: PathBuf) {
        self.state
            .arrivals
            .wait(viewer_host::Named::file(path), false);
        // A print job holds it until the job ends, said rather than opened: `open_the_next` lets
        // it wait (ADRs 4351, 4363).
        if let Some(held) = self.holding() {
            self.say(held);
        }
        self.open_the_next();
    }
}

/// The window takes a drop of files: each one's URI goes to [`Host::dropped`].
///
/// `gdk::FileList` is what GTK makes of `text/uri-list`, so a link dragged out of a browser lands
/// here as much as a file from a file manager does, and is refused by name there rather than by a
/// cursor here.
pub(super) fn take_drops(window: &gtk4::ApplicationWindow, me: &Weak<RefCell<Host>>) {
    let target = gtk4::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    let listener = me.clone();
    target.connect_drop(move |_, value, _, _| {
        let Ok(files) = value.get::<gdk::FileList>() else {
            return false;
        };
        let uris: Vec<String> = files.files().iter().map(|file| file.uri().into()).collect();
        // Answered from the main loop rather than inside the drop, because opening a document
        // runs the viewer's command loop and the drag's own signal is still on the stack.
        let me = listener.clone();
        glib::idle_add_local_once(move || {
            with(&me, |host| {
                for uri in &uris {
                    host.dropped(uri);
                }
            });
        });
        true
    });
    window.add_controller(target);
}

/// `gtk4::FileDialog` for a file to attach — to a page where `to_page`, else to the document —
/// opening in `directory` where there is one, and the path a person chose handed to `chosen`.
///
/// The dialogue is this process's in both GTK windows: in the confined one it is the broker's, and
/// the worker is given the file's bytes rather than its path (CLAUDE.md principle 3, ADR 8429).
pub(crate) fn choose_a_file_to_attach(
    parent: &gtk4::Window,
    to_page: bool,
    directory: Option<&Path>,
    chosen: impl FnOnce(PathBuf) + 'static,
) {
    let files = if to_page {
        Files::AttachToPage
    } else {
        Files::AttachToDocument
    };
    let dialog = gtk4::FileDialog::new();
    dialog.set_title(files.title());
    dialog.set_modal(true);
    if let Some(directory) = directory.filter(|directory| !directory.as_os_str().is_empty()) {
        dialog.set_initial_folder(Some(&gio::File::for_path(directory)));
    }
    dialog.open(Some(parent), gio::Cancellable::NONE, move |answer| {
        // A dismissal is `Err` as much as a failure is, and either way there is no file.
        if let Ok(file) = answer
            && let Some(path) = file.path()
        {
            chosen(path);
        }
    });
}

/// A list of `names`, the attached files `viewer_host::attaching::names_of` listed, whose choice
/// is handed to `chosen`, which sends `Edit::Detach` (ADRs 4147, 8493).
///
/// Both GTK windows put up this one: the in-process window over its viewer's list, the confined
/// window over its worker's.
pub(crate) fn choose_a_file_to_remove(
    parent: &gtk4::Window,
    names: &[String],
    chosen: impl Fn(String) + 'static,
) {
    let dialog = gtk4::Window::new();
    dialog.set_title(Some(Files::Detach.title()));
    dialog.set_modal(true);
    dialog.set_transient_for(Some(parent));
    let column = framed();
    let offered: Vec<&str> = names.iter().map(String::as_str).collect();
    let list = gtk4::DropDown::from_strings(&offered);
    column.append(&prompt(&list, "The file to remove:"));
    column.append(&list);
    let names = names.to_vec();
    let remove = gtk4::Button::with_label("Remove");
    let dialogue = dialog.clone();
    remove.connect_clicked(move |_| {
        let name = usize::try_from(list.selected())
            .ok()
            .and_then(|index| names.get(index));
        if let Some(name) = name {
            chosen(name.clone());
        }
        dialogue.close();
    });
    column.append(&buttons(&dialog, &remove));
    dialog.set_child(Some(&column));
    closes_on_escape(&dialog);
    dialog.present();
}

/// A `GtkTextView` on `text`, what a free text annotation says now; what is in it when OK is
/// pressed is handed to `accepted`, which sends `Edit::SetFreeText` (ADR 4148).
pub(crate) fn free_text_editor(
    parent: &gtk4::Window,
    text: &str,
    accepted: impl Fn(String) + 'static,
) {
    let dialog = gtk4::Window::new();
    dialog.set_title(Some("Free text annotation"));
    dialog.set_modal(true);
    dialog.set_transient_for(Some(parent));
    dialog.set_default_size(420, 220);
    let column = framed();
    let view = gtk4::TextView::new();
    column.append(&prompt(&view, "What the annotation says:"));
    view.set_wrap_mode(gtk4::WrapMode::WordChar);
    view.set_vexpand(true);
    view.buffer().set_text(text);
    column.append(&view);
    let accept = gtk4::Button::with_label("OK");
    let (dialogue, typed) = (dialog.clone(), view.buffer());
    accept.connect_clicked(move |_| {
        let (start, end) = typed.bounds();
        accepted(typed.text(&start, &end, false).into());
        dialogue.close();
    });
    column.append(&buttons(&dialog, &accept));
    dialog.set_child(Some(&column));
    closes_on_escape(&dialog);
    dialog.present();
    view.grab_focus();
}

/// The label `words` above `control`, named as the control's label for a screen reader too, as
/// the preferences dialogue names its entries: without the relation AT-SPI announces an unnamed
/// text view or combo box (review 2473, W07).
fn prompt(control: &impl IsA<gtk4::Accessible>, words: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(words));
    control.update_relation(&[gtk4::accessible::Relation::LabelledBy(
        &[label.upcast_ref()],
    )]);
    label
}

/// A dialogue's column, with the margins the other dialogues of this window have.
fn framed() -> gtk4::Box {
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    column.set_margin_top(12);
    column.set_margin_bottom(12);
    column.set_margin_start(12);
    column.set_margin_end(12);
    column
}

/// Cancel and the affirming button, the affirming one last.
fn buttons(dialog: &gtk4::Window, affirm: &gtk4::Button) -> gtk4::Box {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    row.set_halign(gtk4::Align::End);
    let cancel = gtk4::Button::with_label("Cancel");
    let dialogue = dialog.clone();
    cancel.connect_clicked(move |_| dialogue.close());
    affirm.add_css_class("suggested-action");
    row.append(&cancel);
    row.append(affirm);
    row
}
