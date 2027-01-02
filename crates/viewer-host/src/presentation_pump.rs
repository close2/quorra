//! §12.4.4's presentation pump: the page's `/Dur` and its transition's frames as one host tick,
//! parked while the window is hidden or another document comes to the front (ADR 2300).
//!
//! # What every window's timer was asked
//!
//! [`crate::Clock`] decides how often a presentation is ticked, what a tick carries and when
//! Table 164's `/D` has run out; [`crate::script_timers::Ticker`] decides the same for a document's
//! script timers. What is left between them is the *turn*: drop §12.6.4.15's clock once it is
//! spent, ask which clock carries the time, tell the core, react to what it said only where it said
//! anything, and rasterise the frame of a transition in flight. None of that is a toolkit's
//! question, and a window that wrote it for itself would be the copy where windows stop agreeing,
//! which is the test [`crate`] states for what belongs here — the C window's caller among them,
//! which has no toolkit's timer of its own to hang the turn on and is handed it through
//! `quorra_window_tick`.
//!
//! So a toolkit supplies a timer and no decision: one shot armed for
//! [`PresentationPump::presentation_wait`] after every command, because the wait changes whenever
//! a transition starts or ends or a script sets a timer, and a call to
//! [`PresentationPump::turn_the_presentation`] when it fires. What the turn answers is
//! [`Turned`]: nothing to show, a frame to show, or a page the core already moved to.
//!
//! # Parked
//!
//! Two states stop the pump without stopping the presentation, and both are a window's.
//!
//! - **The window is hidden** — minimised, unmapped, not exposed. §12.4.4.1's `/Dur` is "the
//!   maximum length of time, in seconds, that the page shall be displayed before the presentation
//!   automatically advances to the next page", and a page in a window nobody can see is not
//!   displayed, so the time it is hidden is not told to the core: [`PresentationPump::window_shown`]
//!   parks the clock and [`crate::Clock::resume`] counts from the moment it comes back. A window
//!   that woke ten times a second to count time for a page no one sees would be spending a
//!   processor on nothing, which `CLAUDE.md`'s principle 2 forbids.
//! - **Another document comes to the front.** A presentation is the front document's: each
//!   document's [`crate::Presenting`] waits beside its tab while it is behind (ADR 2200), and
//!   [`PresentationPump::bring_the_presentation_forward`] is what every window does when its tab
//!   changes — the clock, the face and the armed transition of the document left are dropped, the
//!   arriving document's presentation is restored, and once the queue has settled
//!   [`PresentationPump::synchronize_if_owed`] tells the core its mode and the window its chrome.
//!   A document opened *behind* takes the front for a moment and gives it back, and that round
//!   trip keeps the front document's clock (ADR 1303).
//!
//! # Held
//!
//! Table 29's `FullScreen` is "\[f\]ull-screen mode, with no menu bar, window controls, or any other
//! window visible", and a dialogue is another window. So a question a document raises while the
//! window presents — `CLAUDE.md`'s *ask* level over a restriction, a link or a submission, a
//! script's `app.alert`, §7.6.4.1's password prompt — is not put up over the presentation:
//! [`PresentationPump::put_up`] holds it, says on the terminal that it waits, and
//! [`PresentationPump::put_up_what_was_held`] puts it up once the window has left full screen, in
//! the order it was asked (ADR 2309). The queue it waits in is [`crate::question_queue`]'s, where a
//! question also waits for the answer to the one before it (ADR 9741). A script's question the core
//! withdraws while it is held is taken out of the hold and said withdrawn, as one on the screen
//! would be.
//!
//! # One after another
//!
//! A document can meet each answer with its next question: a script that alerts without end, or a worker
//! that is no longer the document's reader. A dialogue is modal, so the window counts the ones a document
//! puts between two acts of the person, and after [`crate::question_queue::MOST_IN_A_ROW`] asks first
//! whether it may go on ([`InARow`], ADR 10445). What the person does in the document begins the count
//! again ([`PresentationPump::the_person_acted`]); a key held down is one act.
//!
//! # What is chosen rather than derived
//!
//! - **Hidden time is not display time.** A reading of "shall be displayed"; the alternative, a
//!   slide show advancing in a minimised window, is a presentation shown to nobody.
//! - **A transition in flight when the window is hidden ends on its page**, because Table 164
//!   states a visual effect and no frame of it was seen; the window comes back to the page the
//!   effect was moving to, which is the effect's own end state.
//! - **A held question waits for the reader, however long the presentation runs.** Leaving full
//!   screen is the reader's act, and Escape is always theirs; a question answered for them, or
//!   refused, while they watch a slide would be an answer nobody gave. The windows a reader's own
//!   key opens — a print dialogue, a file chooser, ISO 19005's chooser — are not held, because the
//!   reader asked for that window in front of the presentation.
//! - **A document's script timers run while the window is hidden.** `app.setInterval` is not
//!   display, and nothing in the reference ties a timer to a window being seen; while the
//!   presentation is parked its clock tells the core nothing, so the script ticker carries the time
//!   and there is still one clock per window.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use pdf_render::{Raster, Rasterizer, TargetSpec, Transform};
use render_cpu::CpuRasterizer;
use viewer_core::{Command, DocumentId};

use crate::native_window::{Asked, NativeWindow};
use crate::question_queue::{
    Held, InARow, Kind, MOST_WAITING, NOW_STOPPED, QuestionQueue, STOPPED, TOO_MANY, Turn,
};
use crate::trace::Topic;

/// The pump's own state, one per window, beside the clock it turns
/// ([`crate::native_window::WindowState::clock`]).
#[derive(Debug, Default)]
pub struct Pump {
    /// The clock of a document's script timers, which stands down while a presentation carries
    /// the time (ADR 1702).
    scripts: crate::script_timers::Ticker,
    /// Whether the window is hidden, which parks the presentation's clock.
    hidden: bool,
    /// Whether a change of the document in front owes the core its mode and the window its chrome
    /// once the queue has settled.
    synchronizing: bool,
    /// What a transition's frames are rasterised with, made at the first frame: a window that never
    /// presents never makes one (`CLAUDE.md` principle 2's "nothing eager").
    rasterizer: Option<CpuRasterizer>,
    /// The dialogues documents raised and this window has not put up yet.
    held: QuestionQueue,
    /// Which file stands in each tab, by which a question is known to be about one that has gone
    /// (ADR 9837).
    files: crate::asker::Files,
    /// The script questions put up and not answered, by document: a script waits for its answer, so
    /// a document has one at a time.
    script_up: BTreeMap<DocumentId, viewer_core::QuestionNumber>,
    /// The dialogues each document has put since the person last did something in it.
    in_a_row: BTreeMap<DocumentId, InARow>,
    /// The documents the person is being asked about, whose next dialogues wait for that answer.
    asked_first: BTreeSet<DocumentId>,
    /// The dialogues that are not put, with the reason, while they are answered.
    never_put: VecDeque<(Held, &'static str)>,
    /// Whether that is under way: an answer may bring the next one.
    answering: bool,
}

impl Pump {
    /// Whether the window is hidden and the presentation's clock parked.
    #[must_use]
    pub const fn hidden(&self) -> bool {
        self.hidden
    }

    /// Whether a document change still owes its synchronisation.
    #[must_use]
    pub const fn synchronizing(&self) -> bool {
        self.synchronizing
    }

    /// Owes the synchronisation, for a window whose document in front has just obeyed its
    /// catalog — which may have asked for full screen — or has just been replaced.
    pub const fn owe_synchronizing(&mut self) {
        self.synchronizing = true;
    }

    /// Takes the owed synchronisation, answering whether one was owed.
    pub const fn take_synchronizing(&mut self) -> bool {
        let owed = self.synchronizing;
        self.synchronizing = false;
        owed
    }

    /// How many dialogues wait: for the presentation to end, or for the answer to the one up.
    #[must_use]
    pub fn held(&self) -> usize {
        self.held.len()
    }

    /// Takes a waiting script question of `document`'s out of the queue, answering whether there
    /// was one: the core withdrew it before anybody saw it.
    pub fn withdraw_held_script(&mut self, document: DocumentId) -> bool {
        self.held.withdraw_script(document)
    }

    /// Which file stands in each tab.
    #[must_use]
    pub const fn files(&self) -> &crate::asker::Files {
        &self.files
    }

    /// Takes down the script question of `document`'s that is up, answering its number.
    pub fn take_script_up(&mut self, document: DocumentId) -> Option<viewer_core::QuestionNumber> {
        self.script_up.remove(&document)
    }

    /// The person did something in `document`, which its next question may be about.
    pub(crate) fn the_person_acted(&mut self, document: DocumentId) {
        if let Some(row) = self.in_a_row.get_mut(&document) {
            row.acted();
        }
    }

    /// Follows `event`, and where a file has gone with it takes that file's waiting questions out
    /// of the queue: the document, and how many they were.
    fn follow(&mut self, event: &viewer_core::Event) -> Option<(DocumentId, usize)> {
        if let viewer_core::Event::Closed(document) = event {
            self.in_a_row.remove(document);
            self.asked_first.remove(document);
        }
        let document = self.files.follow(event)?;
        let files = &self.files;
        let withdrawn = self.held.withdraw(|held| match held {
            Held::Question { about, .. } => about.lost_its_asker(files),
            Held::Script { document: asks, .. } => *asks == document,
            // About a file that has not opened, so no file that has gone raised it.
            Held::Password { .. } => false,
        });
        Some((document, withdrawn))
    }
}

/// What one turn of the pump leaves for the toolkit to do.
#[derive(Debug)]
pub enum Turned {
    /// Nothing on the screen changed: a still page, a tick too soon to carry a millisecond, a
    /// core that had nothing to say, or a parked window.
    Still,
    /// A transition's frame is due: `Some` is the frame, rasterised for the whole viewport, and
    /// `None` is the effect ended or refused, after which the window shows the page again.
    Frame(Option<Raster>),
    /// The core was told that time passed, and what it said has been reacted to and drained.
    Advanced,
}

/// The pump, as every native window turns it; implemented for each one and overridden by none.
pub trait PresentationPump: NativeWindow {
    /// How long the window may sleep before [`Self::turn_the_presentation`], or `None` for a
    /// window that arms nothing: no presentation, no transition, no script timer, or a hidden
    /// window whose documents hold no timer.
    ///
    /// Drops §12.6.4.15's clock once its effect is spent, which is what leaves a window that is not
    /// presenting with no timer armed at all (ADR 1216). Armed and not yet begun is not spent: the
    /// effect is drawn when the page it moves *to* arrives, one render request away.
    fn presentation_wait(&mut self, now: Instant) -> Option<Duration> {
        let state = self.state_mut();
        if state.arming.is_none() && state.clock.as_ref().is_some_and(crate::Clock::spent) {
            state.clock = None;
            state.shown = None;
        }
        match state.clock.as_ref() {
            Some(clock) if !state.pump.hidden => {
                // The presentation's clock carries the time, and a second clock counting from its
                // own last tick would tell the core twice the time that passed (ADR 1702).
                state.pump.scripts.stand_down();
                Some(clock.interval())
            }
            _ => state.pump.scripts.wake(&state.viewer, now),
        }
    }

    /// One turn of §12.4.4.1's clock, or of the script timers while nothing presents: tell the core
    /// how much time passed, and say what is due on the screen.
    ///
    /// **A tick the core says nothing about repaints nothing.** A page stating no `/Dur` — "the
    /// page shall not advance automatically" — swallows every tick, so the window wakes ten times a
    /// second, adds a number and goes back to sleep without touching a pixel; repainting a still
    /// page at that rate would copy a page's worth of samples for a picture that has not changed.
    fn turn_the_presentation(&mut self, now: Instant) -> Turned {
        let state = self.state_mut();
        let presenting = !state.pump.hidden && state.clock.is_some();
        let millis = if presenting {
            if state.arming.is_none() && state.clock.as_ref().is_some_and(crate::Clock::spent) {
                state.clock = None;
                state.shown = None;
                return Turned::Still;
            }
            state.pump.scripts.stand_down();
            let Some(clock) = state.clock.as_mut() else {
                return Turned::Still;
            };
            let animating = clock.animating();
            match clock.tick(now) {
                Some(millis) => millis,
                // Held: a transition is being drawn, and §12.4.4.1's EXAMPLE puts that before the
                // page is displayed. What is due is a frame.
                None if animating => return Turned::Frame(transition_frame(self, now)),
                None => return Turned::Still,
            }
        } else {
            match state.pump.scripts.tick(now) {
                Some(millis) => millis,
                None => return Turned::Still,
            }
        };
        // Through the one place a window hands the viewer a command, because §12.4.4.1's `/Dur`
        // turns the page inside a tick and its read leaves the toolkit's thread as a key's does; a
        // tick that comes while a turn's read is out waits behind it (ADR 2360).
        let Some(events) = self.through_the_viewer(Command::Tick { millis }) else {
            return Turned::Still;
        };
        if events.is_empty() {
            return Turned::Still;
        }
        let mut queue = VecDeque::new();
        for event in events {
            self.react(event, &mut queue);
        }
        self.drain(queue);
        Turned::Advanced
    }

    /// The window was hidden or shown again: parks the presentation's clock, or counts from `now`
    /// again, answering whether anything changed. A host whose window is hidden drops the
    /// transition frame it holds; the effect ends on its page ([`crate::Clock::resume`]).
    fn window_shown(&mut self, shown: bool, now: Instant) -> bool {
        let state = self.state_mut();
        if state.pump.hidden != shown {
            return false;
        }
        state.pump.hidden = !shown;
        if let Some(clock) = state.clock.as_mut() {
            clock.resume(now);
        }
        let (window, clock) = if shown {
            ("shown", "turns again")
        } else {
            ("hidden", "is parked")
        };
        // exact words: for a trace, which no window shows.
        let held = if state.clock.is_some() {
            "§12.4.4.1's clock"
        } else {
            "no clock, and nothing"
        };
        state.trace.say(
            Topic::Frames,
            format_args!("PRESENTATION the window is {window}: {held} {clock}"),
        );
        true
    }

    /// Stops the presentation's clock and takes the face and the armed transition with it, so a
    /// window that is not presenting has nothing to advance and no timer to arm.
    fn drop_the_clock(&mut self) {
        let state = self.state_mut();
        state.clock = None;
        state.arming = None;
        state.shown = None;
    }

    /// Restores the presentation of the document now in front, after
    /// [`crate::native_window::WindowState::park_presentation`] kept the one left: the clock, the
    /// face and the armed transition of the document left are dropped unless the change is
    /// `temporary` — a document opened behind, taking the front only to give it back — and the
    /// synchronisation is owed for [`Self::synchronize_if_owed`].
    fn bring_the_presentation_forward(&mut self, temporary: bool) {
        if !temporary {
            self.drop_the_clock();
        }
        let state = self.state_mut();
        state.restore_presentation();
        state.pump.synchronizing = true;
    }

    /// Once `queue` has settled after a document change, tells the core the mode of the
    /// presentation now in front and the window the chrome it may show; starts the clock where
    /// that presentation is full screen.
    ///
    /// After the queue rather than at the change, because the core settles the change's own
    /// commands first, and a render event among them may already have handed the arriving page's
    /// face over (ADR 2200).
    fn synchronize_if_owed(&mut self, queue: &mut VecDeque<Command>) {
        if !queue.is_empty() {
            return;
        }
        // Every way out of full screen ends in a settled queue here — Escape, `p`, a tab whose
        // document is not presenting — so this is where what was held is put up.
        self.put_up_what_was_held();
        if !self.state_mut().pump.take_synchronizing() {
            return;
        }
        if self.state().presenting.full_screen() {
            self.start_the_clock();
        }
        let mode = self.state().presenting.mode();
        queue.push_back(Command::Present(mode));
        self.apply_the_chrome();
    }

    /// Puts `dialogue` in front of the person, or holds it and says that it waits: while the window
    /// presents full screen (Table 29, ADR 2309), and behind a dialogue of its own kind that is
    /// already up, whose answer would otherwise be spent on this one (ADR 9741). Said on a status
    /// line full screen would hide, because an `ask` held unseen is an `ask` the reader never knew
    /// was waiting (ADR 3981).
    fn put_up(&mut self, dialogue: Held) {
        let presenting = self.state().presenting.full_screen();
        if self.state().pump.held.len() >= MOST_WAITING {
            never_put(self, dialogue, TOO_MANY);
            return;
        }
        let standing = standing(self);
        if let Some(waits) = self
            .state_mut()
            .pump
            .held
            .raise(dialogue, presenting, standing)
        {
            self.tell(waits);
        }
        self.put_up_what_was_held();
    }

    /// Puts up what waits, in the order it was raised, once the window is out of full screen — one
    /// at a time where the toolkit has one dialogue for a kind and one of it is up, the rest
    /// following the answer ([`NativeWindow::answer_the_question`]).
    fn put_up_what_was_held(&mut self) {
        loop {
            let presenting = self.state().presenting.full_screen();
            let standing = standing(self);
            let pump = &mut self.state_mut().pump;
            let asked_first = &pump.asked_first;
            let Some(dialogue) = pump.held.take_next_but(presenting, |held| {
                standing(held.kind())
                    || counted(held).is_some_and(|document| asked_first.contains(&document))
            }) else {
                return;
            };
            let Some(document) = counted(&dialogue) else {
                show(self, dialogue);
                continue;
            };
            match pump
                .in_a_row
                .entry(document)
                .or_default()
                .next(dialogue.kind())
            {
                Turn::Put => show(self, dialogue),
                Turn::Stopped => never_put(self, dialogue, STOPPED),
                Turn::AskFirst => {
                    pump.held.put_back(dialogue);
                    if standing(Kind::Question) {
                        // The answer to the one that is up brings the window back here.
                        return;
                    }
                    pump.asked_first.insert(document);
                    let name = self.state().documents.label_of(document);
                    self.put_the_question(
                        Asked::InARow { document },
                        &crate::question_queue::may_go_on(&name),
                    );
                }
            }
        }
    }

    /// The person did something in the document in front, which its next question may be about. A key that
    /// is held down goes on being the one act it was ([`NativeWindow::a_key_repeats`]).
    fn the_person_acted(&mut self) {
        if self.a_key_repeats() {
            return;
        }
        let state = self.state_mut();
        let front = state.documents.focused();
        state.pump.the_person_acted(front);
    }
}

impl<W: NativeWindow + ?Sized> PresentationPump for W {}

/// Follows `event` for every window before it is reacted to: a file that has gone from its tab
/// takes the questions it raised with it, said where the reader was owed one (ADR 9837).
///
/// A question already on the screen stays there, since its words are still true of what was asked;
/// a yes to it is refused where it is carried out ([`NativeWindow::answer_the_question`]). A
/// script's is taken down, because the script that waited for it is gone too.
pub(crate) fn follow_the_files<W: NativeWindow + ?Sized>(
    window: &mut W,
    event: &viewer_core::Event,
    queue: &mut VecDeque<Command>,
) {
    let state = window.state_mut();
    let Some((document, withdrawn)) = state.pump.follow(event) else {
        return;
    };
    state.submitter.file_gone(document);
    if state.fresh_copy_for == Some(document) {
        state.fresh_copy_for = None;
    }
    state.copy_to.take_if(|copy| copy.document == document);
    if state
        .smaller
        .take_if(|making| making.document() == document)
        .is_some()
    {
        window.show_smaller();
    }
    if matches!(event, viewer_core::Event::Opened { .. }) {
        // What waited behind a page's read was given for the file that stood here (ADR 9993).
        let waited = crate::kept_edits::take_what_waits_for_the_last_file(queue, document);
        if let Some(said) = crate::kept_edits::not_done(&waited, crate::kept_edits::ANOTHER_OPENED)
        {
            window.say(&said);
        }
    }
    let state = window.state_mut();
    let script_up = state.pump.take_script_up(document).is_some();
    if withdrawn > 0 {
        window.tell(&crate::asker::withdrawn(withdrawn));
    }
    if script_up {
        window.withdraw_script_question(document);
    }
}

/// Which kinds of dialogue `window` has up in a place a second of the kind would take. A password
/// prompt never is: it is put about a document that is opening, and the documents open one at a
/// time ([`crate::Arrivals`]).
fn standing<W: NativeWindow + ?Sized>(window: &W) -> impl Fn(Kind) -> bool + use<W> {
    let question = window.question_waiting();
    let script = window.script_question_waiting();
    move |kind| match kind {
        Kind::Question => question,
        Kind::Script => script,
        Kind::Password => false,
    }
}

/// The document whose questions in a row `dialogue` is one of: none for what the person asked for, and
/// for a password prompt, which has an end of its own ([`crate::password::ATTEMPTS`]).
fn counted(dialogue: &Held) -> Option<DocumentId> {
    match dialogue {
        Held::Question { about, .. } => about.asker().map(super::asker::Asker::document),
        Held::Script { document, .. } => Some(*document),
        Held::Password { .. } => None,
    }
}

/// The person said whether `document` may go on asking. A no answers everything of its that waits.
pub(crate) fn may_go_on<W: NativeWindow + ?Sized>(
    window: &mut W,
    document: DocumentId,
    proceed: bool,
) {
    let pump = &mut window.state_mut().pump;
    if !pump.asked_first.remove(&document) {
        // It closed while the question stood.
        return;
    }
    pump.in_a_row.entry(document).or_default().answered(proceed);
    if proceed {
        return;
    }
    for dialogue in pump.held.take_all(|held| counted(held) == Some(document)) {
        never_put(window, dialogue, STOPPED);
    }
    window.tell(NOW_STOPPED);
}

/// `dialogue` is not put, and `why` is said: it is answered as if the person had closed it.
///
/// One at a time, whatever the answer brings: a document that asks again at each no is not followed deeper.
fn never_put<W: NativeWindow + ?Sized>(window: &mut W, dialogue: Held, why: &'static str) {
    let pump = &mut window.state_mut().pump;
    pump.never_put.push_back((dialogue, why));
    if std::mem::replace(&mut pump.answering, true) {
        return;
    }
    while let Some((dialogue, why)) = window.state_mut().pump.never_put.pop_front() {
        window.tell(why);
        match dialogue {
            Held::Question { about, .. } => window.answer_the_question(about, false),
            Held::Script {
                document,
                question,
                number,
            } => {
                let answer = viewer_core::ScriptAnswer::dismissed(&question);
                window.dispatch(Command::AnswerScript { document, answer }.in_answer_to(number));
            }
            Held::Password { document } => window.cancelled(document),
        }
    }
    window.state_mut().pump.answering = false;
}

/// The toolkit's own dialogue for `dialogue`.
fn show<W: NativeWindow + ?Sized>(window: &mut W, dialogue: Held) {
    match dialogue {
        Held::Question { about, words } => window.put_the_question(about, &words),
        Held::Script {
            document,
            question,
            number,
        } => {
            window.state_mut().pump.script_up.insert(document, number);
            window.ask_for_a_script(document, question);
        }
        Held::Password { document } => window.password_required(document),
    }
}

/// The frame of the transition in flight, rasterised for the whole viewport, or `None` where it
/// has ended — or would not draw, which is said rather than swallowed.
fn transition_frame<W: NativeWindow + ?Sized>(window: &mut W, now: Instant) -> Option<Raster> {
    let viewport = window.viewport_rect();
    let shaped = window
        .state_mut()
        .clock
        .as_mut()
        .map(|clock| clock.frame(viewport, now));
    let list = match shaped {
        Some(Ok(Some(list))) => list,
        Some(Err(problem)) => {
            // Not reachable from a frame — the largest one adds four clips — and said for the
            // reason every refusal in this tree is.
            window.say(&format!("transition: this frame would not draw: {problem}"));
            return None;
        }
        None | Some(Ok(None)) => return None,
    };
    let state = window.state_mut();
    let target = TargetSpec {
        width: state.viewport.0,
        height: state.viewport.1,
        transform: Transform::IDENTITY,
    };
    let rasterized = state
        .pump
        .rasterizer
        .get_or_insert_with(CpuRasterizer::new)
        .rasterize(&list, target);
    match rasterized {
        Ok(raster) => Some(raster),
        Err(error) => {
            window.say(&format!(
                "transition: this frame would not rasterise: {error}"
            ));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Pump;

    /// A pump nobody has touched is shown, owes nothing and has made no rasteriser; a taken
    /// synchronisation is taken once.
    #[test]
    fn a_new_pump_is_shown_owes_nothing_and_made_nothing() {
        let mut pump = Pump::default();
        assert!(!pump.hidden());
        assert!(!pump.take_synchronizing());
        assert!(pump.rasterizer.is_none(), "nothing eager");
        pump.synchronizing = true;
        assert!(pump.synchronizing());
        assert!(pump.take_synchronizing());
        assert!(!pump.take_synchronizing(), "taken once");
    }
}
