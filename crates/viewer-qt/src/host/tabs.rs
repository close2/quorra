//! The strip of open documents (ADR 1264): the order and the state are this host's, the `QTabBar`
//! is the C++ side's, and nothing here calls a Qt object. A document on its way to a tab arrives
//! through `viewer_host::Arrivals` (filed here by ADR 1908).

use std::path::PathBuf;

use viewer_core::{Command, DocumentId};
use viewer_host::PresentationPump as _;
use viewer_host::native_window::{GivesBack, NativeWindow};

use super::{Host, Showing};

impl Host {
    /// What each tab says, in the order the strip shows them.
    ///
    /// **And the machine is asked for a face for any character of them the compiled-in face lacks**
    /// (ADR 1406) — the question `quorra`'s chrome asks of the same strings (ADR 1382), answered on
    /// `viewer_host::machine_faces`' thread and taken by [`Host::take_face`] when it lands.
    pub(crate) fn documents(&self) -> Vec<String> {
        let labels: Vec<String> = self
            .state
            .documents
            .iter()
            .map(|(_, label)| label.to_owned())
            .collect();
        for label in &labels {
            self.ask_machine(label);
        }
        labels
    }

    /// Which of them is in front.
    pub(crate) fn focused_document(&self) -> usize {
        self.state.documents.focused_index()
    }

    /// A person chose a tab, by its place in the strip.
    pub(crate) fn choose_document(&mut self, index: usize) {
        if self.holds_for_the_print() {
            return;
        }
        let Some(id) = self.state.documents.id_at(index) else {
            return;
        };
        self.show_document(id);
    }

    /// Whether a standing print job holds a change of the document in front, said where it does
    /// (ADR 4363, 4379).
    ///
    /// The job prints the document in front, and Qt's standing preview lets the window's loop run
    /// while it stands, so the tab strip is the one input of a person's that could change what
    /// prints: a tab chosen, the next document, a close. Each is refused while
    /// `WindowState::printing` stands, and the strip is told to show the focused tab again
    /// (`QtUpdate::documents`), since `QTabWidget` moved its own current tab before it asked.
    pub(super) fn holds_for_the_print(&mut self) -> bool {
        if self.state.printing.is_none() {
            return false;
        }
        self.say(viewer_host::printing::HELD);
        self.documents_moved = true;
        true
    }

    /// Brings one of the open documents to the front.
    ///
    /// Two things move together and neither may move without the other: what this window holds
    /// about the document ([`Showing`]), and the document scope of the restriction menu — which
    /// `viewer_core` already keeps beside the document it is about (ADR 1145).
    ///
    /// The fields of the document a person leaves are finished with first, while the core still
    /// has it in front (ADR 9752).
    pub(super) fn show_document(&mut self, id: DocumentId) {
        if id != self.state.documents.focused() {
            self.leave_the_fields();
        }
        if self.take_the_front(id, false) {
            self.state.panels.owe_every();
            self.dispatch(Command::Focus(id));
        }
    }

    /// The half of [`Host::show_document`] that sends nothing.
    ///
    /// Its own function because a document opened *beside* the one showing arrives while the core
    /// is already settling the command that opened it: the core has moved its own focus by then,
    /// so what is left is this window's own swap and a nested `pump` would be a second command
    /// loop inside the first. Answers whether anything moved.
    ///
    /// **And the presentation**: the one left waits beside its tab, and the arriving document's is
    /// brought forward by `viewer_host::presentation_pump` — `temporary` for a document opened
    /// behind, which takes the front only to give it back and keeps the front's clock (ADR 2300).
    pub(super) fn take_the_front(&mut self, id: DocumentId, temporary: bool) -> bool {
        self.state.park_presentation(temporary);
        self.state.showing.departures = self.state.restrictions.document();
        if !self.state.documents.focus(id, &mut self.state.showing) {
            return false;
        }
        self.state
            .restrictions
            .depart(self.state.showing.departures);
        if !temporary && self.playing.take().is_some() {
            self.update.frame = true;
        }
        self.bring_the_presentation_forward(temporary);
        // §12.7's controls and §12.5.6.14's windows are **not** taken down here. Each is rebuilt
        // from the answer that follows `Command::Focus`, and both rebuilds are guarded by a
        // comparison against what is on the screen.
        self.documents_moved = true;
        self.update.title = true;
        self.update.controls = true;
        self.update.popups = true;
        true
    }

    /// A document opened beside the one that was showing, under the name this window offered.
    ///
    /// A document a *reader* named arrives here too, under the name `viewer_host::Arrivals` reserved
    /// for it; what comes back is the tab to put in front again, for one named behind the first.
    pub(super) fn opened_beside(&mut self, id: DocumentId) -> Option<GivesBack> {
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
        if self.state.documents.index_of(id).is_some() {
            self.state.documents.relabel(id, label);
            if id == self.state.documents.focused() {
                self.state.showing = Showing::new(path, bytes, None);
                self.playing = None;
                self.bring_the_presentation_forward(false);
            }
            self.documents_moved = true;
            self.update.title = true;
            return None;
        }
        self.state
            .documents
            .add(id, label.clone(), Showing::new(path, bytes, None));
        // `Documents::focus` is what swaps this window's fields; the core has moved its own focus
        // already, so nothing is sent from inside the settling of the command that opened it.
        if self.take_the_front(id, behind.is_some()) {
            self.build_panels();
        }
        self.say(&viewer_host::documents::opened_beside(
            &label,
            self.state.documents.len(),
        ));
        behind
    }

    /// The file a person chose in the `QFileDialog` Ctrl + O put on the screen, which goes to the
    /// front when it opens: they asked to read it.
    ///
    /// The dialogue decides nothing — it spells a path, which is ADR 1240's rule for the other
    /// chooser in this window — and what the path becomes is `viewer_host::open_chosen`'s, asked
    /// when its turn comes in `viewer_host::Arrivals` (ADR 1275).
    pub(crate) fn open_chosen(&mut self, path: &str) {
        if path.is_empty() {
            return;
        }
        self.state
            .arrivals
            .wait(viewer_host::Named::file(PathBuf::from(path)), false);
        self.open_the_next();
    }

    /// Where the chooser opens: the directory of the document in front, or nothing for Qt's own —
    /// which is also what a path named relative to the working directory has for a parent.
    pub(crate) fn chooser_directory(&self) -> String {
        self.state
            .showing
            .path
            .parent()
            .map_or_default(|directory| directory.to_string_lossy().into_owned())
    }

    /// The C++ side's answer to [`Host::arrival_due`]: what the document in front owes once a
    /// frame of it is on the screen, and then the next document, whichever is due.
    pub(crate) fn arrive(&mut self) {
        // A tab whose page was drawn while it was behind reaches its first frame in `painted`
        // and not through the viewer's answer for a page, so what it owes is asked here, from
        // Qt's loop, if it is still the one in front (ADR 2544).
        if let Some(document) = self.owes_its_report.take()
            && self.state.documents.focused() == document
            && self.state.showing.report_due.after_a_frame()
        {
            self.pump(viewer_host::report::owed().into());
            self.first_page_seen();
        }
        if std::mem::take(&mut self.next_due) {
            self.open_the_next();
        }
    }

    /// [`Self::open_the_next`], from Qt's loop rather than from inside the event being answered.
    ///
    /// Every place a document settles is inside a `pump`, and opening the next from there would be
    /// a second command loop inside the first; so this is a flag the C++ side reads at the end of
    /// every update and answers with a zero-length `QTimer` and a call to [`Self::arrive`], which is
    /// `update.password`'s shape. Not a field of `QtUpdate`, because the first frame's `painted`
    /// raises it from inside the update that has already been taken.
    pub(super) fn later_open_the_next(&mut self) {
        self.next_due = true;
        self.arrival_due = true;
    }

    /// Whether [`Self::arrive`] is owed a call, taken so that it is answered once.
    pub(crate) fn arrival_due(&mut self) -> bool {
        std::mem::take(&mut self.arrival_due)
    }

    /// Closes the document in front, once the person has said what becomes of work in no file.
    pub(super) fn close_document(&mut self) {
        if !self.holds_for_the_print() && self.may_close(viewer_host::unsaved::Closing::Tab) {
            self.close_the_front();
        }
    }

    /// Closes the document in front, or the window where it is the only one.
    ///
    /// `viewer_host::documents::Close::Last` is where the two part, and the second half is the
    /// C++ side's: closing a window is `QWidget::close` and Rust never calls a Qt object, so it
    /// goes out as [`Host::closing_the_window`] on the next update (ADR 1264).
    pub(super) fn close_the_front(&mut self) {
        if self.holds_for_the_print() {
            return;
        }
        let closing = self.state.documents.focused();
        // The menu's document scope goes into the state that is about to be swapped, exactly as
        // it does on a switch.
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
                let label = viewer_host::documents::label(&state.path);
                drop(state);
                self.state.kept.forget(closing);
                self.documents_moved = true;
                self.state.panels.owe_every();
                self.pump(vec![Command::Close(closing), Command::Focus(focused)]);
                self.update.title = true;
                self.update.controls = true;
                self.update.popups = true;
                self.say(&viewer_host::documents::closed(
                    &label,
                    self.state.documents.len(),
                ));
            }
        }
    }

    /// The window goes, and its sounds with it (ADR 3329), at C++'s next look.
    pub(super) fn close_the_window(&mut self) {
        self.state.sounds.end();
        self.state.pictures.end();
        self.closing = true;
    }

    /// The window's close button: whether it closes now, or a question about work that is in no
    /// file is put first, in any tab (ADR 10054).
    pub(crate) fn may_close_the_window(&mut self) -> bool {
        self.closing || self.may_close(viewer_host::unsaved::Closing::Window)
    }

    /// Whether the window should close, because the last document in it was closed or the person
    /// answered that the work in it is not to be saved.
    ///
    /// A flag read by C++ rather than a call into it, which is this bridge's own rule:
    /// `QWidget::close` is a Qt object's method and Rust never calls one.
    pub(crate) fn closing_the_window(&self) -> bool {
        self.closing
    }
}
