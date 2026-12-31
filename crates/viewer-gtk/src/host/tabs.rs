//! The strip of open documents: a tab chosen, a document opened beside or behind this one, the ones arriving, and a document closed.

use std::collections::VecDeque;
use std::path::PathBuf;

use gtk4::prelude::*;

use super::pictures::ShowsPictures;
use gtk4::{gio, glib};
use viewer_core::{Command, DocumentId};
use viewer_host::PresentationPump as _;
use viewer_host::native_window::{GivesBack, NativeWindow};

use super::{Host, Showing, with};

impl Host {
    /// What the tab in front says: §14.3.3's `/Title`, or the file's name
    /// (`viewer_host::documents::titled`).
    pub(super) fn name_the_tab(&mut self, information: &pdf_model::metadata::Information) {
        let label = viewer_host::documents::titled(information, &self.state.showing.path);
        self.state
            .documents
            .relabel(self.state.documents.focused(), label);
        self.show_the_tab_s_name();
    }

    /// The name of the document in front, as the list of open documents has it, on its tab.
    pub(super) fn show_the_tab_s_name(&mut self) {
        let documents = &self.state.documents;
        let label = documents.label_of(documents.focused());
        if let Some(page) = u32::try_from(self.state.documents.focused_index())
            .ok()
            .and_then(|index| self.ui.documents.nth_page(Some(index)))
        {
            self.ui.documents.set_tab_label_text(&page, &label);
        }
    }

    /// A person chose a tab in the strip of open documents.
    ///
    /// Reached from `switch-page` on the idle queue, so it runs after whatever caused the signal
    /// has let go of this host. A tab that is already in front is a switch that moves nothing,
    /// which is what makes this safe to reach from both a click and this host's own
    /// `set_current_page` — the second is a no-op that costs one idle callback (ADR 1264).
    pub(super) fn tab_chosen(&mut self, index: usize) {
        // A switch the idle queue carried past a later one is stale: the notebook's current page is
        // the one last chosen, and answering the older index would swap two tabs back and forth
        // for as long as the loop ran — which is what two documents opened in one pump did.
        if self.ui.documents.current_page() != u32::try_from(index).ok() {
            return;
        }
        // A print job holds the tab strip: the document it prints stays in front, and the strip
        // goes back to it, which comes back here as a switch that moves nothing (ADR 4351).
        if let Some(held) = self.holding() {
            let focused = self.state.documents.focused();
            if let Some(front) = self.state.documents.index_of(focused)
                && front != index
            {
                self.say(held);
                self.ui
                    .documents
                    .set_current_page(u32::try_from(front).ok());
            }
            return;
        }
        let Some(id) = self.state.documents.id_at(index) else {
            return;
        };
        self.go_to_document(id);
    }

    /// A person brought another open document to the front, by its tab or by the key for the next.
    ///
    /// The fields of the one they leave are finished with first, while the core still has it in
    /// front (ADR 9752).
    pub(super) fn go_to_document(&mut self, id: DocumentId) {
        if id != self.state.documents.focused() {
            self.leave_the_fields();
        }
        let mut queue = VecDeque::new();
        self.show_document(id, &mut queue, false);
        if !queue.is_empty() {
            self.pump(queue);
        }
    }

    /// Brings one of the open documents to the front.
    ///
    /// Three things move together and none of them may move without the others: what this window
    /// holds about the document ([`Showing`]), the document scope of the restriction menu — which
    /// `viewer_core` already keeps beside the document it is about (ADR 1145) — and the view
    /// itself, which is one widget tree moved into the notebook page that is now current.
    ///
    /// **And the presentation**: the one left waits beside its tab, and the arriving document's is
    /// brought forward by `viewer_host::presentation_pump` — `temporary` for a document opened
    /// behind, which takes the front only to give it back and keeps the front's clock (ADR 2300).
    pub(super) fn show_document(
        &mut self,
        id: DocumentId,
        queue: &mut VecDeque<Command>,
        temporary: bool,
    ) {
        self.state.park_presentation(temporary);
        self.state.showing.departures = self.state.restrictions.document();
        if !self.state.documents.focus(id, &mut self.state.showing) {
            return;
        }
        self.state
            .restrictions
            .depart(self.state.showing.departures);
        if !temporary {
            self.playing = None;
        }
        self.bring_the_presentation_forward(temporary);
        self.hold_the_view(self.state.documents.focused_index());
        // §12.7's controls and §12.5.6.14's windows are **not** taken down here. Each is rebuilt
        // from the answer that follows `Command::Focus`, whose placement compares the file they
        // were built for with this one's `Showing::sitting` (ADR 9603) — so a document opened
        // behind, which gives the front back before anything is placed, costs nobody their widget.
        // One opened behind is in the viewer's front already, and what gives the front back says to which
        // document (`viewer_host::native_window::GivesBack`).
        if !temporary {
            queue.push_back(Command::Focus(id));
        }
        self.retitle();
        self.state.panels.owe_every();
    }

    /// Calls the tab at `index` by `label`.
    pub(super) fn label_the_tab(&self, index: usize, label: &str) {
        if let Some(page) = u32::try_from(index)
            .ok()
            .and_then(|index| self.ui.documents.nth_page(Some(index)))
        {
            self.ui.documents.set_tab_label_text(&page, label);
        }
    }

    /// Moves the one view this window has into the notebook page that should be showing it.
    ///
    /// The strip is a real [`gtk4::Notebook`] with a page per document and one widget tree between
    /// them; see [`Ui::documents`](super::Ui::documents) for why. It is also the one place `split` may be taken out of a
    /// page, which is what makes a page safe to destroy afterwards.
    fn hold_the_view(&mut self, index: usize) {
        let Ok(index) = u32::try_from(index) else {
            return;
        };
        // This emits `switch-page` synchronously, and the handler defers to the idle queue and
        // comes back here — where the swap has already happened and both guards below answer
        // *nothing to do*. A flag would say the same thing twice.
        self.ui.documents.set_current_page(Some(index));
        let Some(page) = self
            .ui
            .documents
            .nth_page(Some(index))
            .and_downcast::<gtk4::Box>()
        else {
            return;
        };
        if let Some(holder) = self.ui.split.parent().and_downcast::<gtk4::Box>() {
            if holder == page {
                return;
            }
            holder.remove(&self.ui.split);
        }
        page.append(&self.ui.split);
    }

    /// A document opened beside the one that was showing, under the name this window offered.
    ///
    /// The core has already made it the focused document — a person who followed a link asking for
    /// a new window asked to be reading the destination — so what is left here is the tab, the
    /// swap of this window's own per-document state, and the sentence.
    ///
    /// A document a *reader* named arrives here too, under the name `viewer_host::Arrivals` reserved
    /// for it; what comes back is the tab to put in front again, for one named behind the first.
    pub(super) fn opened_beside(
        &mut self,
        id: DocumentId,
        queue: &mut VecDeque<Command>,
    ) -> Option<GivesBack> {
        let Some(arriving) = self.state.arrivals.settle(id) else {
            // The first document, or one the core put in the place of the one in front.
            if id == self.state.documents.focused() {
                self.state.showing.replaced_in_place();
            }
            return None;
        };
        let (path, behind, bytes) = (
            arriving.named.path.clone(),
            arriving.behind.then(|| self.state.gives_back()),
            arriving.bytes(),
        );
        let bytes = match bytes {
            Ok(bytes) => bytes,
            Err(error) => {
                self.say(&format!(
                    "cannot keep {} open for a second attempt: {error}",
                    path.display()
                ));
                return None;
            }
        };
        let label = viewer_host::documents::label(&path);
        // §12.6.4.3's `/NewWindow false`, reached after §7.6.4.1's prompt: the document it was
        // reached from is replaced in its own tab, so the tab and this window's fields become the
        // new file's rather than a second tab being added (ADR 1332).
        if let Some(index) = self.state.documents.index_of(id) {
            self.state.documents.relabel(id, label.clone());
            self.label_the_tab(index, &label);
            if id == self.state.documents.focused() {
                self.state.showing = Showing::new(path, bytes, None);
                self.playing = None;
                self.bring_the_presentation_forward(false);
            }
            return None;
        }
        let holder = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        self.ui
            .documents
            .append_page(&holder, Some(&gtk4::Label::new(Some(&label))));
        self.state
            .documents
            .add(id, label.clone(), Showing::new(path, bytes, None));
        self.show_the_tabs();
        // `Documents::focus` is what swaps this window's fields; the core has moved its own focus
        // already, and `Command::Focus` on a document that is already focused does nothing.
        self.show_document(id, queue, behind.is_some());
        self.say(&viewer_host::documents::opened_beside(
            &label,
            self.state.documents.len(),
        ));
        behind
    }

    /// A person asked for a document: `gtk4::FileDialog`, and the file it answers opens beside the
    /// one showing.
    ///
    /// The dialogue decides nothing — it spells a path, which is ADR 1240's rule for the other
    /// chooser in this window — and what the path becomes is `viewer_host::open_chosen`'s, asked
    /// when its turn comes in `viewer_host::Arrivals` (ADR 1275).
    pub(super) fn choose_a_document(&self) {
        let dialog = gtk4::FileDialog::new();
        dialog.set_title("Open a document beside this one");
        dialog.set_modal(true);
        // Beside the document already showing, which is where a person reaching for a second one
        // most often looks; GTK's own default where this is not a directory.
        // A path named relative to the working directory has an empty parent, which is no folder
        // GIO can list, so that one is left to GTK too.
        if let Some(directory) = self
            .state
            .showing
            .directory
            .as_deref()
            .filter(|directory| !directory.as_os_str().is_empty())
        {
            dialog.set_initial_folder(Some(&gio::File::for_path(directory)));
        }
        let me = self.me.clone();
        dialog.open(
            Some(&self.ui.window),
            gio::Cancellable::NONE,
            move |chosen| match crate::controls::chooser_answered(chosen) {
                Ok(Some(path)) => with(&me, |host| host.chose(path)),
                // A person who dismissed the chooser has asked for nothing.
                Ok(None) => {}
                Err(said) => with(&me, |host| host.say(&said)),
            },
        );
    }

    /// A file a person chose, which goes to the front when it opens: they asked to read it.
    fn chose(&mut self, path: PathBuf) {
        self.state
            .arrivals
            .wait(viewer_host::Named::file(path), false);
        self.open_the_next();
    }

    /// [`Self::open_the_next`], from the main loop rather than from inside the event being answered.
    ///
    /// Every place a document settles is inside a `pump`, and opening the next from there would be
    /// a second command loop inside the first.
    pub(super) fn later_open_the_next(&self) {
        let me = self.me.clone();
        glib::idle_add_local_once(move || with(&me, Self::open_the_next));
    }

    /// What the document in front owes once a frame of it is on the screen
    /// (`viewer_host::report::owed`), from the main loop once this paint has let go.
    ///
    /// The paint that found the frame is the moment for a tab whose page was drawn while it was
    /// behind, which the viewer's answer for a page never reaches (ADR 2544). The document is
    /// named now and checked again then, so a tab switched in between keeps its own report for
    /// its own frame.
    pub(super) fn later_ask_what_it_owes(&self) {
        let me = self.me.clone();
        let document = self.state.documents.focused();
        glib::idle_add_local_once(move || {
            with(&me, |host| {
                if host.state.documents.focused() == document
                    && host.state.showing.report_due.after_a_frame()
                {
                    host.pump(viewer_host::report::owed().into());
                    host.first_page_seen();
                    host.show_the_line();
                }
            });
        });
    }

    /// Closes the document in front, once the person has said what becomes of work in no file.
    pub(super) fn close_document(&mut self) {
        if self.may_close(viewer_host::unsaved::Closing::Tab) {
            self.close_the_front();
        }
    }

    /// Closes the document in front, or the window where it is the only one.
    ///
    /// `viewer_host::documents::Close::Last` is where the two part: a window with one document
    /// left has nothing to show after the close, and closing the window is this toolkit's
    /// `GtkWindow::close` rather than anything on the boundary (ADR 1264).
    pub(super) fn close_the_front(&mut self) {
        let closing = self.state.documents.focused();
        let Some(index) = self.state.documents.index_of(closing) else {
            return;
        };
        // The menu's document scope goes into the state that is about to be swapped, exactly as
        // it does on a switch: the value the menu holds is this document's and the one that comes
        // back belongs to whichever tab takes the front.
        self.state.park_presentation(false);
        self.state.showing.departures = self.state.restrictions.document();
        match self.state.documents.close(closing, &mut self.state.showing) {
            viewer_host::Close::Last => {
                // The window goes with its last document.
                viewer_host::start::the_last_one_closed();
                self.close_the_window();
            }
            viewer_host::Close::Unknown => {}
            viewer_host::Close::Done { state, focused } => {
                self.state
                    .restrictions
                    .depart(self.state.showing.departures);
                // Its sound ends with it; a sound of another document sounds on (ADR 3329).
                self.state.sounds.closed(closing);
                self.state.pictures.closed(closing);
                self.show_the_pictures();
                self.playing = None;
                self.bring_the_presentation_forward(false);
                // **The view leaves the page before the page is destroyed.** A notebook page
                // owns its child, and the page being removed is the one holding the splitter —
                // so removing it first would take the panels and the page area down with it.
                if let Some(holder) = self.ui.split.parent().and_downcast::<gtk4::Box>() {
                    holder.remove(&self.ui.split);
                }
                if let Ok(index) = u32::try_from(index) {
                    self.ui.documents.remove_page(Some(index));
                }
                self.show_the_tabs();
                self.hold_the_view(self.state.documents.focused_index());
                let label = viewer_host::documents::label(&state.path);
                drop(state);
                self.state.kept.forget(closing);
                self.state.panels.owe_every();
                self.pump(VecDeque::from([
                    Command::Close(closing),
                    Command::Focus(focused),
                ]));
                self.retitle();
                self.say(&viewer_host::documents::closed(
                    &label,
                    self.state.documents.len(),
                ));
            }
        }
    }

    /// Closes the window from inside a turn of its own, its sounds ended with it (ADR 3329);
    /// `sounds::end_on_close` sees that turn and lets the close through.
    pub(super) fn close_the_window(&mut self) {
        self.state.sounds.end();
        self.state.pictures.end();
        self.leave_the_size();
        self.ui.window.close();
    }

    /// Shows the strip of document tabs where there is more than one document and Table 29's
    /// `FullScreen` is not asking for "no menu bar, window controls, or any other window visible".
    ///
    /// **A hidden strip also takes no keys**: a `GtkNotebook` whose tab holds the keyboard turns
    /// Left and Right into a change of document, and in a presentation those are the keys that
    /// turn the page (ADR 1303).
    pub(super) fn show_the_tabs(&self) {
        let shown =
            self.state.presenting.chrome().other_windows && !self.state.documents.is_alone();
        self.ui.documents.set_show_tabs(shown);
    }
}
