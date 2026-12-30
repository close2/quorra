//! The documents a confined window holds, each in a worker of its own, as a strip of tabs (ADR
//! 5166).
//!
//! **One document, one worker.** The in-process window holds every document in one
//! `viewer_core::Viewer` and names each with a `DocumentId`; this window holds every document in
//! a [`ConfinedWindow`] of its own, with its own `pdf-view-worker`, its own courier and its own
//! descriptor. A document's bytes, its commands and its answers travel only on its own pipe, so
//! no document reaches another's worker, and a document that breaches its worker's bounds takes
//! only its own worker with it ([`viewer_confined::Resuming`] restarts that one). The cost is a
//! process per open document, which is the confinement's price stated once more: a worker is the
//! unit the operating system bounds.
//!
//! **The strip is the in-process window's**: a `GtkNotebook` whose tabs show only while there is
//! more than one, Ctrl+O choosing a document to open beside the one in front, Ctrl+Tab the next
//! tab and Ctrl+W closing the front one or the window where it is the last — the three rows of
//! [`viewer_host::keys::ctrl_meaning`] every window reads, and the sentences
//! [`viewer_host::documents::opened_beside`] and [`viewer_host::documents::closed`] every window
//! says. Documents named after the first on the command line open behind it once its first page
//! is on the screen, as the in-process window's do (ADR 1275).
//!
//! **The graphics device is the front tab's.** Only the document in front is drawn, so the
//! device's read-back lane goes with the front: handed over at a switch, and its pages not yet
//! drawn are asked for again by the document that gains it.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use viewer_device::renderer::ReadBack;
use viewer_host::trace::Trace;
use viewer_host::unsaved::Closing;

use super::{ConfinedWindow, Confining, Draw};

/// The toplevel, its strip of tabs, and the documents in them in the strip's order.
pub(crate) struct Strip {
    /// The toplevel.
    pub(super) window: gtk4::ApplicationWindow,
    /// The tabs, one page per document.
    notebook: gtk4::Notebook,
    /// The documents, in the strip's order, held here for as long as their tab is open.
    pub(super) documents: RefCell<Vec<Rc<RefCell<ConfinedWindow>>>>,
    /// The device's lane while no document holds it: before the first tab, and between a front
    /// tab's close and the next front.
    pub(super) spare: RefCell<Option<ReadBack<Draw>>>,
    /// The documents named on the command line after the first, opened behind it once its first
    /// page is on the screen.
    behind: RefCell<Vec<viewer_host::Named>>,
    /// The window's words, which every document in it is opened under.
    pub(super) confining: RefCell<Confining>,
    /// What `--trace` asked to hear.
    trace: Trace,
    /// The window has closed: no document is opened into it any more.
    pub(super) closed: Cell<bool>,
    /// The language the person types in, as their word stated it or their answer gave it: the
    /// window's for its life, whichever of its documents asked (ADRs 5125, 5167).
    pub(super) typing: RefCell<viewer_host::typing::Typing>,
    /// ISO 19005's target and profile, as `--archive` stated them or the chooser gave them: the
    /// window's for its life, whichever of its documents is converted (ADRs 1966, 5413).
    pub(super) archive: RefCell<Option<viewer_core::Archiving>>,
    /// The questions the window's documents raised, one on the screen at a time.
    pub(super) questions: super::asking::Questions,
    /// Where the size the person gives the window is kept: on this side, which has the filesystem
    /// (ADR 11240).
    pub(super) keeper: RefCell<viewer_host::kept_settings::Keeper>,
    /// The dialogue of settings while it is up, which is the window's and no document's.
    pub(super) settings: RefCell<Option<crate::settings::Dialogue>>,
    /// Whether this window listens for what another one changes of the settings.
    pub(super) hears_settings: Cell<bool>,
    /// Where *Save* writes, for each of the window's documents (ADR 11288).
    pub(super) save: Cell<viewer_host::saving::SaveTo>,
}

/// Not derived: each document holds its strip, so a derived form would print the strip inside
/// itself without end.
impl std::fmt::Debug for Strip {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Strip")
            .field("documents", &self.len())
            .field("closed", &self.closed.get())
            .finish_non_exhaustive()
    }
}

impl Strip {
    /// A toplevel with an empty strip, under `confining`'s words.
    pub(super) fn new(app: &gtk4::Application, confining: Confining, trace: Trace) -> Rc<Self> {
        let notebook = gtk4::Notebook::new();
        notebook.set_show_tabs(false);
        notebook.set_show_border(false);
        notebook.set_scrollable(true);
        let window = gtk4::ApplicationWindow::new(app);
        // not a repair: a size the person never gave is the one delivered.
        let (width, height) = confining
            .reader
            .look
            .window_size
            .unwrap_or(super::DELIVERED.window_size);
        window.set_default_size(width.cast_signed(), height.cast_signed());
        window.set_child(Some(&notebook));
        crate::host::pressed_at::watch(&window);
        let strip = Rc::new(Self {
            window,
            notebook,
            documents: RefCell::new(Vec::new()),
            spare: RefCell::new(None),
            behind: RefCell::new(Vec::new()),
            typing: RefCell::new(confining.reader.typing_language.clone()),
            archive: RefCell::new(confining.reader.archive.clone()),
            questions: super::asking::Questions::default(),
            keeper: RefCell::default(),
            save: Cell::new(confining.reader.look.save),
            confining: RefCell::new(confining),
            settings: RefCell::new(None),
            hears_settings: Cell::new(false),
            trace,
            closed: Cell::new(false),
        });
        strip.connect();
        strip
    }

    /// The toplevel's signals, each holding the strip weakly.
    fn connect(self: &Rc<Self>) {
        let keys = gtk4::EventControllerKey::new();
        let me = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            let Some(strip) = me.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if strip.pressed(key, modifiers) {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        self.window.add_controller(keys);
        let me = Rc::downgrade(self);
        // After GTK has finished the switch, and outside whatever caused it — a close among them,
        // which holds a document.
        self.notebook.connect_switch_page(move |_, _, _| {
            let me = me.clone();
            glib::idle_add_local_once(move || {
                if let Some(strip) = me.upgrade() {
                    strip.front_changed();
                }
            });
        });
        let me = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            if let Some(strip) = me.upgrade() {
                strip.leaves_the_size();
                strip.closed.set(true);
                // Each courier's end let go: every worker is killed and reaped as its thread ends,
                // and the documents with them, which held the strip.
                let documents = std::mem::take(&mut *strip.documents.borrow_mut());
                let mut lanes = vec![strip.spare.borrow_mut().take()];
                for document in documents {
                    if let Ok(mut document) = document.try_borrow_mut() {
                        document.closes(Closing::Window);
                        lanes.push(document.lose_the_front());
                    }
                }
                // The device's lane is let go here, at the close, rather than whenever the last
                // `Rc` of its document is: dropping it joins the device's thread, and the device
                // joins the warm-up thread compiling its compute lane. A process that leaves
                // `main` with that thread still inside the driver runs Mesa's exit handlers under
                // it and dies of `SIGSEGV` (ADR 5245).
                drop(lanes);
            }
            glib::Propagation::Proceed
        });
    }

    /// The window's size when it is neither maximised nor full screen, as GTK keeps it.
    fn window_size(&self) -> Option<(u32, u32)> {
        let (width, height) = self.window.default_size();
        Some((width.try_into().ok()?, height.try_into().ok()?))
    }

    /// The window has the size it came up with, which no person gave it.
    pub(super) fn takes_the_size(&self) {
        if let Some(size) = self.window_size() {
            self.keeper.borrow_mut().sized(size);
        }
    }

    /// The size the window goes with is kept for the next one, where the person gave it
    /// (ADR 11240).
    fn leaves_the_size(&self) {
        let said = self
            .window_size()
            .and_then(|size| self.keeper.borrow_mut().closes_at(size));
        if let Some(said) = said {
            viewer_host::say!("note: {said}");
        }
    }

    /// A key on the toplevel: the strip's three rows of the shared table, and every other key the
    /// front document's.
    pub(super) fn pressed(
        self: &Rc<Self>,
        key: gtk4::gdk::Key,
        modifiers: gtk4::gdk::ModifierType,
    ) -> bool {
        if modifiers.contains(gtk4::gdk::ModifierType::CONTROL_MASK)
            && let Some(stated) = crate::host::key_pressed(key)
        {
            let act = viewer_host::meaning(
                crate::host::SYSTEM,
                stated,
                crate::host::modifiers(modifiers),
                viewer_host::Mode::Reading,
                viewer_host::Waiting::Nothing,
            );
            if matches!(
                act,
                Some(viewer_host::keys::Meaning::Window(
                    viewer_host::WindowAct::OpenDocument
                        | viewer_host::WindowAct::NextDocument
                        | viewer_host::WindowAct::CloseDocument
                ))
            ) && self.held_by_the_front()
            {
                return true;
            }
            match act {
                Some(viewer_host::keys::Meaning::Window(viewer_host::WindowAct::OpenDocument)) => {
                    self.choose_a_document();
                    return true;
                }
                Some(viewer_host::keys::Meaning::Window(viewer_host::WindowAct::NextDocument)) => {
                    self.next_document();
                    return true;
                }
                Some(viewer_host::keys::Meaning::Window(viewer_host::WindowAct::CloseDocument)) => {
                    self.close_the_front();
                    return true;
                }
                _ => {}
            }
        }
        let Some(front) = self.front() else {
            return false;
        };
        let Ok(mut front) = front.try_borrow_mut() else {
            return false;
        };
        front.pressed(key, modifiers)
    }

    /// Whether the front document holds every key but the one that stops it — a print job, or a
    /// synchronous movie or sound (ADRs 4351, 3343) — which it then says.
    fn held_by_the_front(&self) -> bool {
        let Some(front) = self.front() else {
            return false;
        };
        let Ok(mut front) = front.try_borrow_mut() else {
            return false;
        };
        let Some(held) = front.keys_held_by() else {
            return false;
        };
        front.say(held);
        true
    }

    /// The tab whose page is `page` shows another file than it did, called `name`.
    pub(super) fn rename(&self, page: &gtk4::Box, name: &str) {
        self.notebook
            .set_tab_label_text(page, &viewer_host::terminal::line(format_args!("{name}")));
    }

    /// The document in front, where there is one.
    pub(super) fn front(&self) -> Option<Rc<RefCell<ConfinedWindow>>> {
        let index = usize::try_from(self.notebook.current_page()?).ok()?;
        self.documents.borrow().get(index).cloned()
    }

    /// Whether `page` is the front tab's widget.
    pub(super) fn is_front(&self, page: &gtk4::Widget) -> bool {
        self.notebook
            .current_page()
            .and_then(|index| self.notebook.nth_page(Some(index)))
            .is_some_and(|front| front == *page)
    }

    /// How many documents the strip holds.
    pub(super) fn len(&self) -> usize {
        self.documents.borrow().len()
    }

    /// Opens `path` in a worker of its own, in a tab of its own: in front, or behind the front
    /// where `behind`. `fragment` is Annex O's, which only this open follows.
    pub(super) fn open(
        self: &Rc<Self>,
        path: &Path,
        fragment: Option<String>,
        behind: bool,
    ) -> Rc<RefCell<ConfinedWindow>> {
        let named = viewer_host::Named {
            path: path.to_owned(),
            fragment,
        };
        self.open_held(&named, None, behind)
    }

    /// Opens `named` as [`Self::open`] does, from `embedded` where the document came out of
    /// another one by §O.2.1's `ef` and has no file of its own (ADR 5318).
    pub(super) fn open_held(
        self: &Rc<Self>,
        named: &viewer_host::Named,
        embedded: Option<Arc<[u8]>>,
        behind: bool,
    ) -> Rc<RefCell<ConfinedWindow>> {
        let confining = Confining {
            fragment: named.fragment.clone(),
            ..self.confining.borrow().clone()
        };
        let document = ConfinedWindow::in_a_tab(self, &named.path, embedded, confining, self.trace);
        let (column, name) = {
            let document = document.borrow();
            (document.column.clone(), document.file.name().to_owned())
        };
        self.documents.borrow_mut().push(Rc::clone(&document));
        let label = gtk4::Label::new(Some(&viewer_host::terminal::line(format_args!("{name}"))));
        let index = self.notebook.append_page(&column, Some(&label));
        self.notebook.set_tab_reorderable(&column, false);
        let open = self.len();
        self.notebook.set_show_tabs(open > 1);
        if open > 1 {
            let said = viewer_host::documents::opened_beside(&name, open);
            if let Some(front) = self.front()
                && let Ok(mut front) = front.try_borrow_mut()
            {
                front.say(&said);
            } else {
                viewer_host::say!("note: {said}");
            }
        }
        if !behind {
            self.notebook.set_current_page(Some(index));
        }
        if open == 1 {
            // The first tab is in front without a switch: it takes the device now.
            self.front_changed();
        }
        document
    }

    /// Documents to open behind the first once its first page is on the screen.
    pub(super) fn open_behind(&self, named: Vec<viewer_host::Named>) {
        self.behind.borrow_mut().extend(named);
    }

    /// The front document showed a page: what waited for that opens behind it, from an idle,
    /// since the document showing it is borrowed.
    pub(super) fn a_page_is_shown(self: &Rc<Self>) {
        if self.behind.borrow().is_empty() {
            return;
        }
        let me = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            let Some(strip) = me.upgrade() else {
                return;
            };
            let named = std::mem::take(&mut *strip.behind.borrow_mut());
            for named in named {
                if strip.closed.get() {
                    return;
                }
                let _ = strip.open(&named.path, named.fragment, true);
            }
        });
    }

    /// A person asked for a document: `gtk4::FileDialog`, and the file it answers opens in front,
    /// beside the one showing (`Host::choose_a_document`'s dialogue). The path is the reader's;
    /// the file is opened on this side and crosses to its own worker as a descriptor.
    pub(super) fn choose_a_document(self: &Rc<Self>) {
        let dialog = gtk4::FileDialog::new();
        dialog.set_title("Open a document beside this one");
        dialog.set_modal(true);
        let me = Rc::downgrade(self);
        dialog.open(Some(&self.window), gio::Cancellable::NONE, move |chosen| {
            // A dismissed chooser asked for nothing.
            if let Ok(file) = chosen
                && let Some(path) = file.path()
                && let Some(strip) = me.upgrade()
            {
                strip.chose(&path);
            }
        });
    }

    /// A file a person chose, which goes to the front: they asked to read it.
    fn chose(self: &Rc<Self>, path: &Path) {
        if !self.closed.get() {
            let _ = self.open(path, None, false);
        }
    }

    /// The next tab to the front, round to the first after the last.
    fn next_document(&self) {
        let open = self.notebook.n_pages();
        if open < 2 {
            return;
        }
        let next = self.notebook.current_page().map_or(0, |index| {
            index.saturating_add(1).checked_rem(open).unwrap_or(0)
        });
        self.notebook.set_current_page(Some(next));
    }

    /// Ctrl+W: the front document closed and its worker with it, or the window where it is the
    /// last.
    pub(super) fn close_the_front(self: &Rc<Self>) {
        if self.len() < 2 {
            self.window.close();
            return;
        }
        let Some(index) = self.notebook.current_page() else {
            return;
        };
        let Ok(at) = usize::try_from(index) else {
            return;
        };
        let closing = self.documents.borrow_mut().remove(at);
        let (name, lane) = match closing.try_borrow_mut() {
            Ok(mut closing) => {
                closing.closes(Closing::Tab);
                (closing.file.name().to_owned(), closing.lose_the_front())
            }
            Err(_) => (String::new(), None),
        };
        if lane.is_some() {
            *self.spare.borrow_mut() = lane;
        }
        self.notebook.remove_page(Some(index));
        let open = self.len();
        self.notebook.set_show_tabs(open > 1);
        let said = viewer_host::documents::closed(&name, open);
        if let Some(front) = self.front()
            && let Ok(mut front) = front.try_borrow_mut()
        {
            front.say(&said);
        }
    }

    /// Stops the sound of every document but the one whose page is `keeping`: one window plays one
    /// sound in place of whatever sounds, as the in-process window's single player does (ADR
    /// 5334). A document borrowed is the one asking.
    pub(super) fn hush_all_but(&self, keeping: &gtk4::Box) {
        for document in self.documents.borrow().iter() {
            if let Ok(mut document) = document.try_borrow_mut()
                && document.column != *keeping
                && document.sounds.stop()
            {
                document.retitle();
            }
        }
    }

    /// The front changed: the device's lane goes to the document now in front, from the one
    /// that held it, and that document's title is the window's.
    pub(super) fn front_changed(&self) {
        let Some(front) = self.front() else {
            return;
        };
        let mut lane = self.spare.borrow_mut().take();
        for document in self.documents.borrow().iter() {
            if Rc::ptr_eq(document, &front) {
                continue;
            }
            if let Ok(mut document) = document.try_borrow_mut()
                && let Some(held) = document.lose_the_front()
            {
                lane = Some(held);
            }
        }
        match front.try_borrow_mut() {
            Ok(mut front) => front.gain_the_front(lane),
            Err(_) => *self.spare.borrow_mut() = lane,
        }
    }
}
