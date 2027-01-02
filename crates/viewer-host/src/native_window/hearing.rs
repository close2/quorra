//! What a window does with an answer that comes after its question: of a viewer whose documents are read
//! by workers ([`Seat::answers_later`]).
//!
//! A command goes to such a viewer and the window goes on. What it caused is heard at a later turn of the
//! window's loop, and goes through the same reactions as if it had been returned. What is kept here is what
//! would otherwise be settled as the command returns. Of a viewer that answers at once none of it is ever
//! kept.

use std::collections::{BTreeSet, VecDeque};

use pdf_model::progress::Reading;
use pdf_model::restriction::Operation;
use pdf_model::view::QualifiedName;
use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, DocumentId, Edit, Query, RenderRequest};
use viewer_seat::Seat;

use super::{NativeWindow, WindowState, unsaved_changes};
use crate::attaching::Files;
use crate::blackout::Act;
use crate::drawing::WARN;
use crate::in_order::{Behind, Given, Press};
use crate::keeping::OnItsWay;
use crate::keys::WindowAct;
use crate::message_line::about;
use crate::panel::Tab;
use crate::trace::Topic;

/// What a change that is on its way was made in, by what the document calls it.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Typed {
    /// The control over a field.
    Field(QualifiedName),
    /// The window of a text note.
    Note(ObjectId),
    /// The editor over a text box.
    TextBox(ObjectId),
}

impl Typed {
    /// What `command` was made in, where it is one of them.
    fn of(command: &Command) -> Option<Self> {
        if let Command::Edit(Edit::SetFreeText { annotation, .. }) = command.bare() {
            return Some(Self::TextBox(*annotation));
        }
        crate::loading::note_changed_by(command)
            .map(Self::Note)
            .or_else(|| {
                crate::loading::field_changed_by(command)
                    .cloned()
                    .map(Self::Field)
            })
    }
}

/// What a window does once its viewer has been heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Owed {
    /// A file was supplied, and what became of it is heard.
    Supplied,
    /// The keyboard goes where the focus went.
    Keyboard,
    /// What is being measured is said.
    Measure,
    /// The window fits its page.
    Fit,
}

/// What a window has asked its viewer and is still to hear.
#[derive(Debug, Default)]
pub struct ToHear {
    /// The commands that are recorded, and the document each is about, until what came of them is heard.
    recorded: VecDeque<(DocumentId, OnItsWay)>,
    /// What was typed or turned in a control, until the viewer's answers are of after it.
    typed: Vec<Typed>,
    /// What is done once the viewer has been heard.
    owed: BTreeSet<Owed>,
    /// Whether changes of an earlier sitting are on their way into the document, and whether one of them
    /// holds words that are not written down.
    puts_back: Option<bool>,
    /// The page a transition moves to, until it is known where the window shows it.
    face: Option<RenderRequest>,
    /// The signature, by its place in its document, whose version is opened once the signatures are known.
    signed: Option<(DocumentId, usize)>,
    /// The panels that were built while something they show was not known.
    panels: Vec<Tab>,
    /// The documents whose worker is gone for good, which is said once.
    ended: BTreeSet<DocumentId>,
    /// Whether the window has said that a worker takes long, and which key ends it.
    warned: bool,
}

impl ToHear {
    /// `what` is owed from now on, or is not any more, as `waits` says; which is returned.
    fn owes(&mut self, what: Owed, waits: bool) -> bool {
        if waits {
            self.owed.insert(what);
        } else {
            self.owed.remove(&what);
        }
        waits
    }

    /// What came of `recorded`, a command about `document`, is heard later.
    pub(super) fn records(&mut self, document: DocumentId, recorded: OnItsWay) {
        self.recorded.push_back((document, recorded));
    }

    /// What was typed or turned in a control and has still to be heard of.
    pub(super) fn typed(&self) -> &[Typed] {
        &self.typed
    }

    /// The changes of an earlier sitting are in once the viewer has been heard, `hides` saying whether some
    /// of their words are to be typed again.
    pub(super) const fn puts_back(&mut self, hides: bool) {
        self.puts_back = Some(hides);
    }

    /// `tab` was built: once more, when what `viewer` has not said yet of it is known.
    fn is_built(&mut self, tab: Tab, viewer: &Seat) {
        self.panels.retain(|built| *built != tab);
        if !is_known(tab, viewer) {
            self.panels.push(tab);
        }
    }

    /// The panels for which everything is known that was not.
    fn known(&mut self, viewer: &Seat) -> Vec<Tab> {
        let (known, unknown) = std::mem::take(&mut self.panels)
            .into_iter()
            .partition(|tab| is_known(*tab, viewer));
        self.panels = unknown;
        known
    }
}

/// What a panel is built from. The comments, the finds and the small pictures of pages are asked for as
/// they come into sight, and wait for their own answers.
const fn shows(tab: Tab) -> &'static [Query<'static>] {
    match tab {
        Tab::Contents => &[Query::Outline],
        Tab::Pages => &[Query::PageCount],
        Tab::Layers => &[Query::Layers],
        Tab::Files => &[Query::Attachments, Query::ExternalFiles, Query::Collection],
        Tab::Articles => &[Query::Articles],
        Tab::Document => &[Query::Properties, Query::TitleOnThePage],
        Tab::Comments | Tab::Finds => &[],
    }
}

/// Whether everything `tab` is built from has been said, which is asked where it has not.
fn is_known(tab: Tab, viewer: &Seat) -> bool {
    let unknown = shows(tab).iter().filter(|query| !viewer.knows(**query));
    // Each is asked, and not only up to the first that is not known.
    unknown.count() == 0
}

/// Whether the viewer has answered what `act` is made out of, which is asked where it has not: all of it
/// at once, since each question that waits for the one before it costs the person another way to the worker
/// and back.
fn is_answered(act: WindowAct, state: &WindowState) -> bool {
    let viewer = &state.viewer;
    let may_be_copied = || {
        let allowed = viewer.allowed(Operation::Modify).is_ok();
        viewer.knows(Query::Signatures) && allowed
    };
    match act {
        WindowAct::Copy | WindowAct::BlackOut(Act::Mark | Act::EveryPlace) => {
            viewer.knows(Query::Selection)
        }
        WindowAct::BlackOut(Act::TakeOut) => {
            let marked = viewer.marked_pages(state.documents.focused()).is_ok();
            may_be_copied() && marked
        }
        WindowAct::CleanCopy
        | WindowAct::MakeSmaller
        | WindowAct::LockedCopy
        | WindowAct::CopyForPeople
        | WindowAct::UnlockedCopy => may_be_copied(),
        WindowAct::EarlierStates => {
            let _ = viewer.earlier_states(state.documents.focused());
            !viewer.owes_an_answer()
        }
        WindowAct::SignedRevision => viewer.knows(Query::Signatures),
        WindowAct::Files(Files::Detach) => viewer.knows(Query::Attachments),
        WindowAct::TrustedLists => viewer.knows(Query::TrustedListReferences),
        WindowAct::FetchRevocation => viewer.knows(Query::RevocationLocations),
        _ => true,
    }
}

/// [`NativeWindow::keep_until_answered`].
pub(super) fn keep_until_answered(
    window: &mut (impl NativeWindow + ?Sized),
    act: WindowAct,
) -> bool {
    let state = window.state();
    if !state.viewer.answers_later() || is_answered(act, state) {
        return false;
    }
    let given = Given::of_the_tab(&state.viewer, state.documents.focused());
    window.keep_a_press(Press::Act(act), given);
    true
}

/// [`NativeWindow::keep_the_choice`].
pub(super) fn keep_the_choice(window: &mut (impl NativeWindow + ?Sized), index: usize) -> bool {
    let state = window.state();
    let Some(entry) = crate::menu::ENTRIES.get(index) else {
        return false;
    };
    if !state.viewer.answers_later()
        || entry.dimmed(state).is_none()
        || !state.viewer.owes_an_answer()
    {
        return false;
    }
    let given = Given::of_the_tab(&state.viewer, state.documents.focused());
    window.keep_a_press(Press::Chosen(index), given);
    true
}

/// Whether `command` is a save that was kept because the viewer has not answered what the window says or
/// asks before one: whether it would state a language, what is marked to be blacked out, and which earlier
/// text stays in the file. A save on the way while one of them is not known would leave that question out.
pub(super) fn keeps_a_save(window: &mut (impl NativeWindow + ?Sized), command: &Command) -> bool {
    let state = window.state_mut();
    if !matches!(command, Command::Save) || !state.viewer.answers_later() {
        return false;
    }
    let front = state.documents.focused();
    let _ = state.viewer.knows(Query::SaveReadsTypingLanguage);
    let _ = state.viewer.past_count(front);
    let _ = state.viewer.marks(front);
    if !state.viewer.owes_an_answer() {
        return false;
    }
    let waiting = Behind::for_the_tab(Command::Save, &state.viewer, front);
    state.behind_the_turn.push_back(waiting);
    true
}

impl WindowState {
    /// The same state, its documents read by whom `side` says.
    #[must_use]
    pub(super) fn read_by(self, side: &crate::Side) -> Self {
        Self {
            viewer: side.viewer((1, 1)),
            ..self
        }
    }

    /// `command` goes to the viewer. Where that answers later, a control that shows the change already is
    /// written over by no answer from before it.
    pub(super) fn types(&mut self, command: &Command) {
        if self.viewer.answers_later() {
            self.to_hear.typed.extend(Typed::of(command));
        }
    }

    /// How far the first page is that a worker has been reading for [`WARN`] or longer: what a window shows
    /// of a document that opens in this process for as long ([`crate::Loading::showing`]).
    #[must_use]
    pub fn first_page_being_read(&self) -> Option<Reading> {
        let (since, reading) = self.viewer.being_read()?;
        (!self.presented && since.elapsed() >= WARN).then_some(reading)
    }

    /// Whether a window is to look at [`Self::first_page_being_read`] again, because there is or may come to
    /// be something to say.
    #[must_use]
    pub fn first_page_is_read(&self) -> bool {
        !self.presented && self.viewer.being_read().is_some()
    }

    /// Whether the keyboard cannot go where §12.5.1's focus went yet, because the viewer has not said where
    /// that is or what stands there: it is owed from now on ([`Self::keyboard_is_owed`]).
    pub fn keyboard_waits(&mut self) -> bool {
        let viewer = &self.viewer;
        let waits = viewer.answers_later()
            && viewer.ended().is_none()
            && (viewer.waits() || !viewer.knows(Query::Focus) || viewer.owes_an_answer());
        self.to_hear.owes(Owed::Keyboard, waits)
    }

    /// Whether the viewer has still to say where the page is that the window is to be as large as: the window
    /// is then fitted when it has.
    pub fn fit_waits(&mut self) -> bool {
        let viewer = &self.viewer;
        let known = match viewer.ask(Query::View) {
            Ok(Answer::View(view)) => viewer.knows(Query::PageGeometry(view.page)),
            Ok(_) => true,
            Err(_) => false,
        };
        let waits = viewer.answers_later() && viewer.ended().is_none() && !known;
        self.to_hear.owes(Owed::Fit, waits)
    }

    /// Whether the viewer has still to answer what `points` come to, which is then said when it has.
    pub(super) fn measure_waits(&mut self, points: &[[f32; 2]]) -> bool {
        let viewer = &self.viewer;
        let waits = viewer.answers_later()
            && viewer.ended().is_none()
            && !viewer.knows(Query::Measure(points));
        self.to_hear.owes(Owed::Measure, waits)
    }

    /// Whether the viewer has still to say where the page of `request` stands, which a transition is armed to
    /// move to: it begins when that is known, since a face put anywhere else is neither page (ADR 1865).
    pub(super) fn face_waits(&mut self, request: &RenderRequest) -> bool {
        let viewer = &self.viewer;
        let waits = self.arming.is_some()
            && viewer.answers_later()
            && viewer.ended().is_none()
            && !viewer.knows(Query::PageGeometry(request.page));
        self.to_hear.face = waits.then(|| request.clone());
        waits
    }

    /// Whether the viewer has still to say which signatures the document in front carries: the version the one
    /// at `place` signed is then opened when it has.
    pub(super) fn signed_waits(&mut self, place: usize) -> bool {
        let viewer = &self.viewer;
        let waits =
            viewer.answers_later() && viewer.ended().is_none() && !viewer.knows(Query::Signatures);
        self.to_hear.signed = waits.then(|| (self.documents.focused(), place));
        waits
    }

    /// Whether the keyboard is owed to where the focus went: a letter pressed meanwhile is neither a command
    /// nor text ([`crate::in_order::KEYBOARD_NOT_SETTLED`]).
    #[must_use]
    pub fn keyboard_is_owed(&self) -> bool {
        self.to_hear.owed.contains(&Owed::Keyboard)
    }

    /// The toolkit has built `tab`: where the viewer has not said yet what stands in it, it is owed again
    /// when it has.
    pub fn panel_is_built(&mut self, tab: Tab) {
        if self.viewer.answers_later() {
            self.to_hear.is_built(tab, &self.viewer);
        }
    }

    /// Whether the list of contents is left for after the first page: reading it may take longer than the
    /// page, and a worker reads one thing after another.
    #[must_use]
    pub fn outline_waits(&self) -> bool {
        !self.presented && self.viewer.answers_later()
    }

    /// The first page is up: whether something was left for after it, which is owed now.
    pub fn owe_what_waited(&mut self) -> bool {
        let waited = self.viewer.answers_later();
        if waited {
            self.panels.owe(Tab::Contents);
        }
        waited
    }

    /// Owes the panels that were built too early and can be built now.
    pub(super) fn owe_the_panels_known(&mut self) {
        for tab in self.to_hear.known(&self.viewer) {
            self.panels.owe(tab);
        }
    }

    /// A file was supplied, and every event it caused was seen: an offer nothing took is spent. Of a viewer
    /// that answers later, that is so once it has been heard.
    pub fn supplied(&mut self) {
        if self.viewer.waits() {
            self.to_hear.owes(Owed::Supplied, true);
        } else {
            self.arrivals.supplied();
        }
    }
}

/// Keeps a small picture of each page that came drawn, as of one this window drew
/// ([`crate::stand_in::Retained`]), and says what came.
fn keep_what_arrived(state: &mut WindowState) {
    let behind: Vec<usize> = {
        let viewer = &state.viewer;
        let pages = viewer.pages_in_sight().into_iter();
        pages.filter(|page| viewer.is_behind(*page)).collect()
    };
    for came in state.viewer.arrived() {
        let page = came.page.saturating_add(1);
        let (width, height) = (came.raster.width, came.raster.height);
        if let Some(part) = came.part {
            state.trace.say(
                Topic::Frames,
                format_args!(
                    "page {page} crossed as the window shows it, {width}x{height} at {},{} of {}x{}",
                    part.corner.0, part.corner.1, part.page.0, part.page.1
                ),
            );
        } else {
            state.trace.say(
                Topic::Frames,
                format_args!("page {page} rasterised {width}x{height} by its worker"),
            );
        }
        // Another state of the document, whose ink is no word that the document has gone back to it
        // (ADR 10181).
        if !behind.contains(&came.page) && state.retained.arrived(&came) {
            state.trace.say(
                Topic::Frames,
                format_args!("page {page} retained, {} held", state.retained.len()),
            );
        }
    }
}

/// [`NativeWindow::hear_the_viewer`].
pub(super) fn hear(window: &mut (impl NativeWindow + ?Sized), queue: &mut VecDeque<Command>) {
    if !window.state().viewer.answers_later() {
        return;
    }
    let mut events = window.state_mut().viewer.hear();
    if !events.is_empty() {
        window.state().trace.say(
            Topic::Events,
            format_args!("{} event(s) heard", events.len()),
        );
    }
    keep_what_arrived(window.state_mut());
    let settled = !window.state().viewer.waits();
    unsaved_changes::heard(window, settled, &mut events);
    for event in events {
        window.react(event, queue);
    }
    if window.state_mut().to_hear.owed.remove(&Owed::Measure) {
        window.say_what_is_measured();
    }
    if window.state_mut().to_hear.owed.remove(&Owed::Fit)
        && window.state().presenting.owes_placing()
    {
        window.fit_the_window();
    }
    if let Some(request) = window.state_mut().to_hear.face.take() {
        window.face_arrived(&request);
    }
    if let Some((document, place)) = window.state_mut().to_hear.signed.take()
        && document == window.state().documents.focused()
    {
        window.show_as_signed(place);
    }
    crate::blackout::in_a_window::attend(window.state_mut());
    window.prepare_what_waits();
    if settled {
        let state = window.state_mut();
        state.to_hear.typed.clear();
        if state.to_hear.owed.remove(&Owed::Supplied) {
            state.arrivals.supplied();
        }
        if let Some(hides) = state.to_hear.puts_back.take() {
            unsaved_changes::are_back(window, hides);
        }
        // What was kept for an answer is decided again now that there is one, and not at the next look.
        let state = window.state_mut();
        if state.turning.is_none() && !state.viewer.owes_an_answer() {
            state.due.append(&mut state.behind_the_turn);
        }
    }
    for document in window.state_mut().viewer.replaced() {
        say_it_was_read_again(window, document);
    }
    say_what_ended(window);
}

/// What was recorded of `document`'s commands, until it is settled.
pub(super) fn recorded_of(state: &mut WindowState) -> Vec<(DocumentId, OnItsWay)> {
    state.to_hear.recorded.drain(..).collect()
}

/// Tells the person about a worker that has been waited for [`WARN`] or longer, and takes the sentence back
/// when it has answered: [`NativeWindow::mind_a_long_draw`] of a page that is read elsewhere. The wait for
/// the first page has a bar of its own. Whether to look again.
pub(super) fn mind_a_long_read(window: &mut (impl NativeWindow + ?Sized)) -> bool {
    let state = window.state_mut();
    let since = state.viewer.being_read().map(|(since, _)| since);
    let is_long = state.presented && since.is_some_and(|since| since.elapsed() >= WARN);
    if is_long != state.to_hear.warned {
        state.to_hear.warned = is_long;
        let document = state.documents.focused();
        let loses = matches!(state.viewer.query(Query::Dirty), Answer::Dirty(true));
        state
            .messages
            .withdraw(Some(document), crate::message_line::Subject::SlowPage);
        if is_long {
            window.raise(Some(document), about::slow_to_read(loses));
            window.say(&crate::status::still_reading(loses));
        }
    }
    since.is_some()
}

impl WindowState {
    /// Whether the window has said that a worker takes long ([`mind_a_long_read`]).
    pub(super) const fn has_warned_of_a_read(&self) -> bool {
        self.to_hear.warned
    }

    /// Ends the worker the window has warned about.
    pub(super) fn stop_the_long_read(&mut self) {
        if std::mem::take(&mut self.to_hear.warned) {
            self.viewer.stop();
        }
    }
}

/// A worker ended and another has the document open, with what was changed in it.
fn say_it_was_read_again(window: &mut (impl NativeWindow + ?Sized), document: DocumentId) {
    let name = window.state().documents.label_of(document);
    window.say(&format!(
        "the process that reads {name} ended and another took its place; what you changed is still there"
    ));
    if document == window.state().documents.focused() {
        window.state_mut().panels.owe_every();
    }
}

/// Says of each document whose worker is gone for good that it is, and why: one that had not opened did
/// not open.
fn say_what_ended(window: &mut (impl NativeWindow + ?Sized)) {
    let state = window.state_mut();
    let viewer = &state.viewer;
    // One that was opened again since is another that may end.
    state
        .to_hear
        .ended
        .retain(|document| viewer.ended_of(*document).is_some());
    let gone: Vec<(DocumentId, String)> = state
        .documents
        .iter()
        .map(|(document, _)| document)
        .chain(state.arrivals.current().map(|arriving| arriving.id))
        .filter(|document| !state.to_hear.ended.contains(document))
        .filter_map(|document| Some((document, state.viewer.ended_of(document)?.to_string())))
        .collect();
    for (document, reason) in gone {
        window.state_mut().to_hear.ended.insert(document);
        if window.state().viewer.page_of(document).is_none() {
            window.open_failed(document, &reason);
        } else {
            let name = window.state().documents.label_of(document);
            window.say(&format!("{name}: {reason}"));
            window.raise(Some(document), about::no_longer_read(&name, &reason));
        }
    }
}
