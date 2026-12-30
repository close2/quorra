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
use viewer_host::answering::NOT_ANSWERED_YET;
use viewer_host::attaching::{self, Files};
use viewer_host::native_window::{NativeWindow, saves};
use viewer_host::{OpenedOver, Pointed, Topic, annotating, c_text};

use super::questions::closes_on_escape;
use super::{Host, with};

impl Host {
    /// A file command chosen from the menus: its dialogue, or the sentence that there is
    /// nothing for one to offer.
    pub(super) fn ask_for_files(&mut self, files: Files) {
        match files {
            Files::AttachToDocument | Files::AttachToPage => {
                self.choose_a_file_to_attach(files == Files::AttachToPage);
            }
            Files::Detach => {
                if self.keep_for_its_document(viewer_host::WindowAct::Files(files)) {
                    return;
                }
                let names = OpenedOver::now(self, |host| attaching::detachable(&host.state.viewer));
                match names.known() {
                    None => self.say(NOT_ANSWERED_YET),
                    Some(names) if names.what().is_empty() => {
                        self.say(attaching::NOTHING_TO_DETACH);
                    }
                    Some(names) => self.choose_a_file_to_remove(names),
                }
            }
        }
    }

    /// *Save a Copy…*: `gtk4::FileDialog`, which asks before a file is written over, for the document
    /// in front now and for no other that took the front while the dialogue was up (ADR 9993).
    pub(super) fn choose_a_copy(&self) {
        let me = self.me.clone();
        let sitting = self.state.showing.sitting();
        choose_a_copy(
            self.ui.window.upcast_ref(),
            &self.state.showing.path,
            move |chosen| {
                with(&me, |host| match chosen {
                    Ok(path) if host.state.showing.sitting() == sitting => host.save_a_copy(path),
                    Ok(_) => host.say(saves::COPY_OF_ANOTHER),
                    Err(said) => host.say(&said),
                });
            },
        );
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

    /// [`choose_a_file_to_remove`] over `names`; the choice is `Edit::Detach`, in the file whose
    /// names they are and in no other that took the front while the list was up (ADR 9743).
    fn choose_a_file_to_remove(&self, names: OpenedOver<Vec<String>>) {
        let me = self.me.clone();
        let offered = names.what().clone();
        choose_a_file_to_remove(self.ui.window.upcast_ref(), &offered, move |name| {
            with(&me, |host| {
                if names
                    .clone()
                    .take(host, attaching::OFFERED_BY_ANOTHER)
                    .is_some()
                {
                    host.dispatch_to_the_shown(attaching::detach(&name));
                }
            });
        });
    }

    /// One pointer event at `at`, in device pixels, offered to the gesture first: answers whether
    /// the gesture took it.
    pub(super) fn annotating_pointer(&mut self, at: (f32, f32), action: PointerAction) -> bool {
        let pointed = annotating::pointed(self, at, action);
        self.after_the_gesture(pointed)
    }

    /// What the gesture made of an event of the pointer, shown; whether it took it.
    pub(super) fn after_the_gesture(&mut self, pointed: Pointed) -> bool {
        match pointed {
            Pointed::Page => return false,
            Pointed::Taken => {}
            Pointed::Arranged => self.refresh_chrome(),
            Pointed::Type(annotation, text) => self.edit_free_text(annotation, &text),
        }
        true
    }

    /// [`free_text_editor`] on what `annotation` says now; its text, accepted, is what it says
    /// next, in the file the editor was put up over: an arrival can open and take the front while
    /// it is up, and then the text goes into neither and the window says so.
    fn edit_free_text(&mut self, annotation: OpenedOver<ObjectId>, text: &str) {
        let named = annotation.what();
        self.state.trace.say(
            Topic::Events,
            format_args!(
                "typing into the text box {} {}",
                named.number, named.generation
            ),
        );
        let me = self.me.clone();
        free_text_editor(self.ui.window.upcast_ref(), text, move |typed| {
            with(&me, |host| {
                if let Some(annotation) =
                    annotation.clone().take(host, annotating::TYPED_FOR_ANOTHER)
                {
                    host.dispatch_to_the_shown(annotating::set_free_text(annotation, &typed));
                }
            });
        });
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

/// `gtk4::FileDialog` for the place of a copy of the document at `path`, starting beside it. The
/// place a person chose is handed to `chosen`, or the sentence that says why it is none here;
/// nothing is where they dismissed it.
pub(crate) fn choose_a_copy(
    parent: &gtk4::Window,
    path: &Path,
    chosen: impl FnOnce(Result<PathBuf, String>) + 'static,
) {
    choose_a_place(parent, saves::COPY_TITLE, saves::copy_begins(path), chosen);
}

/// `gtk4::FileDialog` called `title` for the place of a file to write, starting in the directory and
/// with the name `begins` gives.
pub(super) fn choose_a_place(
    parent: &gtk4::Window,
    title: &str,
    (directory, name): (Option<PathBuf>, String),
    chosen: impl FnOnce(Result<PathBuf, String>) + 'static,
) {
    let dialog = gtk4::FileDialog::new();
    dialog.set_title(title);
    dialog.set_modal(true);
    dialog.set_initial_name(Some(&name));
    if let Some(directory) = directory {
        dialog.set_initial_folder(Some(&gio::File::for_path(directory)));
    }
    dialog.save(Some(parent), gio::Cancellable::NONE, move |answer| {
        if let Some(answer) = crate::controls::chooser_answered(answer).transpose() {
            chosen(answer);
        }
    });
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
    dialog.set_title(Some("Text Box"));
    dialog.set_modal(true);
    dialog.set_transient_for(Some(parent));
    dialog.set_default_size(420, 220);
    let column = framed();
    let view = gtk4::TextView::new();
    column.append(&prompt(&view, "What the annotation says:"));
    view.set_wrap_mode(gtk4::WrapMode::WordChar);
    view.set_vexpand(true);
    view.buffer().set_text(&c_text::shown(text));
    let held = text.to_owned();
    column.append(&view);
    let accept = gtk4::Button::with_label("OK");
    let (dialogue, typed) = (dialog.clone(), view.buffer());
    accept.connect_clicked(move |_| {
        let (start, end) = typed.bounds();
        accepted(c_text::typed_over(&held, &typed.text(&start, &end, false)));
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
