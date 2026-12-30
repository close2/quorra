//! What the window asks of its worker, asked on a thread of its own, and what it does meanwhile.
//!
//! **Every exchange with the worker blocks the thread that makes it for as long as the document
//! takes** — `viewer_confined::Confined` says so of itself, and means it: a page that crosses as
//! pixels is drawn inside the command that asked for it, so on the owner's drawing the window's own
//! thread sat in one `Command::Resize` for the whole of the page's rasterisation and answered no
//! key, no repaint and no Escape until it came back. The other three windows hold their viewer in
//! process and draw on a thread of their own, so their loop was never inside a draw; this one's
//! viewer is a process, and its loop was inside every one.
//!
//! **So the loop's thread makes no exchange that can interpret a page** (ADRs 1827, 9086). An
//! errand — a command and the frame and view it leaves, which field a Tab landed in, a keystroke
//! read against the field's value and sent as its whole, §12.9's path measured — goes to the worker
//! on a thread of its own (the [`viewer_host::Loading`] the open already uses), the loop goes back
//! to its events at once, and the thread wakes it with winit's user event when the answer is in
//! ([`Woken`]). The answer is then handled exactly where and in the order it was when the loop
//! asked for itself: a command's events, then the frame, then the view. A command still out at
//! `WARN` is said in the title, from the figure the worker relays. Two requests stay on the loop's
//! thread, because the worker answers each from what it holds without reading a page: telling it
//! the loop rests (`read_ahead`) and which route a priced page takes (`route`).
//!
//! **What the reader does meanwhile is held, in order, and done once the worker answers.** The
//! worker is one viewer performing one command at a time (`viewer-core`'s rule 4), so a key cannot
//! reach it sooner; what the window can do is take the key at once, say so, and not lose it. Three
//! things are not held, because each is about the wait itself: Escape, which ends the worker with a
//! kill it cannot decline (ADR 0241); `q`, which leaves, where no field can be waiting for the letter
//! (ADR 10318); and the window's close. What a landing
//! causes — the events of the command that came back, and the commands they ask for — goes in front
//! of what the reader did while it was out, because at the commit before this module that is the
//! order it happened in.
//!
//! **Why a key is held as a key and not as the command it would become**: what a key means can
//! depend on a question to the worker — a character typed into a field is sent as the field's
//! whole value, read back first (`typing`'s rule) — and a question asked of a worker that is busy
//! has no answer. A key is therefore decided when it is done, under the modifiers that were held
//! when it was pressed.

use std::time::{Duration, Instant};

use viewer_confined::{Confined, ConfinedError, Reply};
use viewer_core::{Command, Event, Query, Viewing};
use viewer_host::Loading;
use viewer_host::drawing::WARN;
use viewer_host::kept_edits::{ANOTHER_OPENED, Goes, not_done};
use viewer_host::trace::Topic;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::arguments::brief;
use crate::worker::take_what_goes;
use crate::{DOCUMENT, Host};

/// An errand out with the worker on a thread of its own: the worker comes back with what it
/// answered.
pub(crate) type Exchanging = Loading<(Confined, Answer)>;

/// What wakes the loop from a thread of this window's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Woken {
    /// The errand of this serial has its answer: the thread is returning, so joining it now waits
    /// only for the return. The serial is what tells a wake for the errand out now from a late one
    /// for an errand the loop already took in on a tick.
    Answered(u64),
    /// The print panel's thread has its answer — the queues, or the chosen one's route
    /// (`printing`).
    Printing,
    /// Another window changed a setting (`settings`).
    Settings,
}

/// What an errand brought back from the worker.
#[derive(Debug)]
pub(crate) enum Answer {
    /// A command's events, and the frame and view it left where it was answered.
    Commanded(Commanded),
    /// Which annotation §12.5.1's focus is on, and the fields on the pages shown where it is one.
    Focus {
        /// `Query::Focus`'s answer.
        focus: Result<Reply, ConfinedError>,
        /// `Query::Fields`' answer, asked only where something is focused.
        fields: Option<Vec<viewer_core::FormField>>,
    },
    /// What *Undo* and *Redo* would do, for the list of commands (ADR 11283).
    Steps(Result<viewer_confined::Steps, ConfinedError>),
    /// §12.9's path measured through this many points.
    Measured {
        /// The points the path had when it was asked.
        points: usize,
        /// `Query::Measure`'s answer.
        reply: Result<Reply, ConfinedError>,
    },
    /// A keystroke left the field's value as it was, so nothing was sent.
    Unchanged,
    /// A command the errand's thread made out of what the worker answered first, which the loop learns
    /// here: a keystroke as the field's whole value, one end of a click.
    Sent {
        /// The command sent.
        command: Command,
        /// Its answer.
        commanded: Commanded,
        /// What a person is told of it.
        said: Option<String>,
    },
    /// A press on this check box or radio button, which nothing was sent for: the button is turned as
    /// the press comes up over it.
    OnAButton(pdf_syntax::ObjectId),
    /// A keystroke whose field is on no page shown or has lost the worker's focus, so nothing was sent.
    Gone,
    /// A keystroke whose field could not be read, so nothing was sent.
    Unread(ConfinedError),
    /// A print job's hold: every loss on its pages, and the print extents its paper is settled by
    /// (`printing`).
    Counted(Result<(Vec<viewer_confined::PageLoss>, Vec<pdf_render::Size>), ConfinedError>),
    /// A print job's page: the answer to its sheet, where the page had a size to send one by, and
    /// the page's marks and press.
    Printed {
        /// Which page, zero-based.
        index: usize,
        /// `Command::Print(Printing::Paper)`'s answer and the frame it left.
        paper: Option<Commanded>,
        /// `Query::PrintPage`'s answer as it crossed.
        page: Result<Option<viewer_confined::CrossedPage>, ConfinedError>,
    },
}

/// A command's answer: its events,
/// and what the view shows after it.
#[derive(Debug)]
pub(crate) struct Commanded {
    /// The command's events, or the worker's refusal.
    pub(crate) answered: Result<Vec<Event>, ConfinedError>,
    /// The frame and the view, asked only where the command was answered.
    pub(crate) shown: Option<Shown>,
    /// The widget the worker's focus is on, asked after a command that may have moved it.
    pub(crate) focus: Option<pdf_syntax::ObjectId>,
}

/// The frame a command left and where the reader is looking, asked behind it on the errand's
/// thread.
#[derive(Debug)]
pub(crate) struct Shown {
    /// `Query::Frame`'s answer.
    pub(crate) frame: Result<Reply, ConfinedError>,
    /// From the command's sending to the frame's arrival, which prices the device's route (ADR
    /// 2017): taken on the thread, so the loop's own turn is not counted in it.
    pub(crate) crossed_in: Duration,
    /// `Query::View`'s answer, asked only beside a frame. A refusal here is deliberately not a
    /// death: the frame has crossed, and the next command finds a worker that will not answer.
    pub(crate) view: Option<Viewing>,
}

/// Sends `command` and asks for the frame and view it leaves: the errand of every command.
///
/// Everything goes down at once, so that the window waits one time for one command (ADR 11197).
pub(crate) fn commanded(confined: &mut Confined, command: &Command, sent: Instant) -> Commanded {
    let may_leave = viewer_host::kept_edits::may_leave_a_field(command);
    let behind = [Query::Frame, Query::View, Query::Focus];
    let behind = if may_leave { &behind[..] } else { &behind[..2] };
    // A question that could not go down with the command is asked below and refused there.
    let _ = confined.ask_behind(behind);
    let answered = confined.handle(command);
    // A worker that does not answer this is found by the frame's question behind it.
    let focus = if answered.is_ok() && may_leave {
        match confined.query(Query::Focus) {
            Ok(Reply::Focus { object, .. }) => Some(object),
            _ => None,
        }
    } else {
        None
    };
    let shown = answered.is_ok().then(|| shown(confined, sent));
    Commanded {
        answered,
        shown,
        focus,
    }
}

/// Sends `commands` in one exchange, with one frame and view behind them: the edits made again in a
/// new worker (ADR 9821).
fn commanded_all(confined: &mut Confined, commands: &[Command], sent: Instant) -> Commanded {
    let _ = confined.ask_behind(&[Query::Frame, Query::View]);
    let answered = confined.handle_all(commands);
    let shown = answered.is_ok().then(|| shown(confined, sent));
    Commanded {
        answered,
        shown,
        focus: None,
    }
}

/// Asks the frame and, beside a frame, the view.
fn shown(confined: &mut Confined, sent: Instant) -> Shown {
    let frame = confined.query(Query::Frame);
    let crossed_in = sent.elapsed();
    let view = match &frame {
        Ok(Reply::Frame(_)) => match confined.query(Query::View) {
            Ok(Reply::View(view)) => Some(view),
            _ => None,
        },
        _ => None,
    };
    Shown {
        frame,
        crossed_in,
        view,
    }
}

/// What the window took while the worker was busy, to be done once it answers.
#[derive(Debug)]
pub(crate) enum Held {
    /// A command for the worker: a wheel's scroll, a resize, what a landing asked for.
    Command {
        /// The command.
        command: Command,
        /// When the window took it.
        at: Instant,
    },
    /// A key, decided when it is done, under the modifiers held when it was pressed.
    Key {
        /// The key.
        key: Key,
        /// Shift and Control as they were: Shift turns §12.5.1's Tab round.
        modifiers: ModifiersState,
        /// The card it was pressed at, which alone it may answer (ADR 10370).
        card: Option<viewer_host::card_keys::Standing>,
        /// When the window took it.
        at: Instant,
    },
    /// One end of a click on the page, decided when it is done as a key is.
    Click {
        /// The pointer, in the window's device pixels.
        cursor: (f32, f32),
        /// Which end.
        state: winit::event::ElementState,
        /// When the window took it.
        at: Instant,
    },
    /// A press that is one of §12.9's points, where the pointer was.
    Point {
        /// The pointer, in the window's device pixels.
        cursor: (f32, f32),
        /// When the window took it.
        at: Instant,
    },
    /// A command chosen from the list, done as its key would be.
    Chosen {
        /// The command.
        entry: &'static viewer_host::menu::Entry,
        /// When the window took it.
        at: Instant,
    },
    /// The question a Tab asks after its move — which field the keyboard is in now — owed
    /// because the move went out with the worker.
    Focus,
    /// What *Undo* and *Redo* would do, for the list of commands that is up.
    Steps,
    /// A print job's question, owed behind the errand out when the job asked it.
    Print(crate::printing::PrintAsk),
}

/// What the title says about a command the worker has outlasted `WARN` on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Waiting {
    /// The worker is reading a page's contents, with the share read so far.
    Reading(String),
    /// The worker has read what it needed and is drawing.
    Drawing(String),
}

impl Waiting {
    /// What the title shows.
    fn said(&self) -> &str {
        match self {
            Self::Reading(said) | Self::Drawing(said) => said,
        }
    }

    /// Whether `other` is the same kind of wait, which is said once on the way in.
    fn same_kind(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Self::Reading(_), Self::Reading(_)) | (Self::Drawing(_), Self::Drawing(_))
        )
    }
}

impl Host {
    /// Whether the worker is performing something the reader's next act must wait behind: the
    /// open, or a command still out past `WARN`.
    pub(crate) fn busy(&self) -> bool {
        self.opening.is_some() || self.exchanging.is_some()
    }

    /// Whether what the reader does now must be held: the worker is busy, or something taken
    /// while it was is still owed and would otherwise be overtaken.
    pub(crate) fn must_hold(&self) -> bool {
        self.busy() || self.answering || !self.held.is_empty() || self.kept.is_restoring()
    }

    /// Sends the new worker the next of the edits its predecessor was sent, where the worker is
    /// free and some are owed. What the reader does meanwhile is held behind them
    /// ([`Self::must_hold`]).
    pub(crate) fn make_again(&mut self) {
        if self.busy() || self.stopped.is_some() || self.confined.is_none() {
            return;
        }
        let Some(commands) = self
            .kept
            .next_exchange(DOCUMENT, self.restrictions, self.departures)
        else {
            return;
        };
        // A file supplied goes ahead of the edits, and its answer is about it.
        if let Some(last) = commands.last() {
            self.file.sent(last);
        }
        if self.trace.on(Topic::Events) {
            self.trace.say(
                Topic::Events,
                format_args!("-> {} command(s) made again", commands.len()),
            );
        }
        let sent = Instant::now();
        self.sent = Some(sent);
        self.start(move |confined| Answer::Commanded(commanded_all(confined, &commands, sent)));
    }

    /// The events that answer the command last sent, every one of them seen before anything they
    /// cause is sent: an event left is still about that command, and about the file it carried
    /// ([`viewer_host::open_file::OpenFile::sent`]).
    pub(crate) fn the_answers(&mut self, events: Vec<Event>, focus: Option<pdf_syntax::ObjectId>) {
        self.answering = true;
        let kept = self.kept.answered(&events, focus);
        for event in events {
            if self.kept.withholds(&event) {
                viewer_host::say!("note: {}", viewer_host::kept_edits::WITHHELD);
                continue;
            }
            self.event(event);
        }
        self.answering = false;
        self.file.answered();
        if let Some(said) = kept {
            viewer_host::say!("note: {said}");
        }
        if let Some(dirty) = self.kept.moved_mark() {
            self.marked(dirty);
        }
        self.left.changed(&self.kept);
        self.owe_the_steps();
    }

    /// Takes something the reader did while the worker was busy, and says so at once — the line
    /// that tells a trace the loop ran.
    pub(crate) fn hold(&mut self, held: Held) {
        if self.trace.on(Topic::Events) {
            match &held {
                Held::Command { command, .. } => self.trace.say(
                    Topic::Events,
                    format_args!("-> held behind the worker: {}", brief(command)),
                ),
                Held::Key { key, .. } => self.trace.say(
                    Topic::Events,
                    format_args!("-> held behind the worker: key {}", brief(key)),
                ),
                Held::Click { state, .. } => self.trace.say(
                    Topic::Events,
                    format_args!("-> held behind the worker: a button {state:?}"),
                ),
                Held::Point { .. } => self.trace.say(
                    Topic::Events,
                    format_args!("-> held behind the worker: a point"),
                ),
                Held::Chosen { entry, .. } => self.trace.say(
                    Topic::Events,
                    format_args!("-> held behind the worker: {}", entry.label),
                ),
                Held::Focus | Held::Steps | Held::Print(_) => {}
            }
        }
        // A resize states the window's size rather than a step, so only the newest one is owed.
        if let Held::Command {
            command: Command::Resize { .. },
            ..
        } = held
        {
            self.held.retain(|earlier| {
                !matches!(
                    earlier,
                    Held::Command {
                        command: Command::Resize { .. },
                        ..
                    }
                )
            });
        }
        self.held.push_back(held);
    }

    /// Whether a key pressed while the worker is busy acts at once rather than waiting: the
    /// three that are about the wait itself.
    ///
    /// Escape is the abort and `q` the quit only on the page — the card's Escape declines the
    /// prompt, and a field's Escape and `q` are the field's — so a key pressed at a card is not asked
    /// about here, and one for a field is held like any other. **Once the title offers Escape to end a
    /// long wait, it ends the wait whatever has the keyboard**: a field's Escape could only follow an
    /// answer that may never come. **`q` waits as well while it is not known whether a field has the keyboard**:
    /// somebody who clicks in a field and types a word beginning with it has not asked to leave, and
    /// leaving loses what is not saved (ADR 10318). Escape does not wait there. A click may have led to
    /// a page that takes for ever, and Escape is how a person ends that.
    pub(crate) fn acts_at_once(&self, key: &Key) -> bool {
        if self.ends_the_wait(key) {
            return true;
        }
        if self.typing.is_some() {
            return false;
        }
        match key {
            Key::Named(NamedKey::Escape) => true,
            Key::Character(text) => text.as_str() == "q" && !self.may_be_a_fields(),
            _ => false,
        }
    }

    /// Whether `key` is the one the title offers while the worker is out past `WARN`. With Shift it is,
    /// too, while a field has the keyboard; on the page Shift and Escape stop a conversion.
    pub(crate) fn ends_the_wait(&self, key: &Key) -> bool {
        self.waiting.is_some()
            && matches!(key, Key::Named(NamedKey::Escape))
            && (self.typing.is_some() || !self.modifiers.shift_key())
    }

    /// Whether the worker holds a change no save has written, or is out with one, by its own word or
    /// by this window's count of what the person did.
    pub(crate) fn holds_unsaved_work(&self) -> bool {
        self.edits.unsaved() || self.changing || self.kept.a_change_is_unwritten()
    }

    /// Whether a letter pressed now may be meant for a field: which one has the keyboard is still to be
    /// asked or answered, or the one that had it went.
    pub(crate) fn may_be_a_fields(&self) -> bool {
        self.astray
            || self.settling
            || self.asking_focus
            || self
                .held
                .iter()
                .any(|held| matches!(held, Held::Focus | Held::Click { .. }))
    }

    /// Sends one command to the worker on a thread of its own, with the frame and view it leaves
    /// asked behind it there, and goes back to the loop at once.
    pub(crate) fn send(&mut self, command: Command) {
        if self.trace.on(Topic::Events) {
            match self.held_for.take() {
                Some(held) => self.trace.say(
                    Topic::Events,
                    format_args!("-> {} (held {:.2} s)", brief(&command), held.as_secs_f64()),
                ),
                None => self
                    .trace
                    .say(Topic::Events, format_args!("-> {}", brief(&command))),
            }
        }
        self.file.sent(&command);
        if self.confined.is_none() {
            return;
        }
        self.kept.sending(std::slice::from_ref(&command));
        let sent = Instant::now();
        self.sent = Some(sent);
        self.start(move |confined| Answer::Commanded(commanded(confined, &command, sent)));
    }

    /// Starts `errand` with the worker on a thread of its own, which wakes the loop when the answer
    /// is in. Nothing is started where there is no worker to ask: a stopped window, or one whose
    /// worker is out on another errand, which the callers hold behind it.
    pub(crate) fn start(&mut self, errand: impl FnOnce(&mut Confined) -> Answer + Send + 'static) {
        let Some(mut confined) = self.confined.take() else {
            return;
        };
        self.errand = self.errand.wrapping_add(1);
        let (serial, waker) = (self.errand, self.waker.clone());
        self.exchanging = Some(Loading::start_reporting(move |progress| {
            // The worker relays how far a page has got inside the exchange, whatever the errand
            // (ADR 1811); this thread is the one waiting on it now.
            confined.report_progress_to(progress);
            let answer = errand(&mut confined);
            if let Some(waker) = waker {
                // A loop that has closed has nobody to wake.
                let _ = waker.send_event(Woken::Answered(serial));
            }
            (confined, answer)
        }));
    }

    /// The loop was woken by an errand's thread: the errand out now is taken in where the wake is
    /// its own, and a late wake for one already taken in on a tick is nothing.
    pub(crate) fn woken(&mut self, woken: Woken) {
        match woken {
            Woken::Answered(serial) if serial == self.errand => {
                if let Some(exchanging) = self.exchanging.take() {
                    self.answered(exchanging);
                }
            }
            Woken::Answered(_) => {}
            Woken::Printing => {
                self.look_at_the_printing();
            }
            Woken::Settings => self.hear_the_settings(),
        }
    }

    /// Tells the worker the loop rests, once per command answered, so that it reads the page
    /// after the screen's on a thread of its own and has it kept for the turn
    /// (`doc/questions/A1203`, ADR 4244). The worker answers at once; nothing is told while a
    /// command is out or held, or while a worker is being started again.
    pub(crate) fn tell_the_worker_it_rests(&mut self) {
        if self.sent.is_none()
            || self.told_resting == self.sent
            || self.busy()
            || !self.held.is_empty()
            || self.resume.is_some()
        {
            return;
        }
        let Some(confined) = self.confined.as_mut() else {
            return;
        };
        self.told_resting = self.sent;
        match confined.read_ahead() {
            Ok(ahead) => self.trace.say(
                Topic::Frames,
                format_args!("the worker was told the window rests: {ahead:?}"),
            ),
            // The next command finds the worker's state as the exchange does, and says it there.
            Err(problem) => {
                viewer_host::say!("the next page was not read ahead: {problem}");
            }
        }
    }

    /// Takes in what the worker answered: a command's events, then the frame the view now shows;
    /// which field the keyboard is in; a measured path.
    pub(crate) fn answered(&mut self, exchanging: Exchanging) {
        self.changing = false;
        if self.waiting.take().is_some() {
            self.retitle();
        }
        let Ok((confined, answer)) = exchanging.join() else {
            self.stop("the thread performing a command in the worker panicked".to_owned());
            return;
        };
        if self.stopped.is_some() {
            // The reader ended this worker while the errand was out. Dropping the handle reaps
            // the process, which `stop` explains.
            drop(confined);
            return;
        }
        self.confined = Some(confined);
        match answer {
            Answer::Commanded(commanded) => self.take_the_answer(commanded),
            Answer::Sent {
                command,
                commanded,
                said,
            } => {
                if let Some(said) = said {
                    viewer_host::say!("note: {}", crate::events::said_of_the_worker(&said));
                }
                self.kept.sending(&[command]);
                self.take_the_answer(commanded);
            }
            Answer::OnAButton(button) => self.on_button = Some(button),
            Answer::Gone => self.typing_has_gone(),
            Answer::Unread(problem) => {
                viewer_host::say!(
                    "note: the last key or click was not done, because the field could not be read"
                );
                self.died(&problem);
            }
            Answer::Focus { focus, fields } => {
                self.asking_focus = false;
                self.focused(focus, fields);
            }
            Answer::Steps(steps) => self.take_the_steps(steps),
            Answer::Measured { points, reply } => Self::measured(points, reply),
            Answer::Unchanged => {}
            Answer::Counted(Ok((losses, sizes))) => self.print_counted(losses, sizes),
            Answer::Counted(Err(problem)) => self.died(&problem),
            Answer::Printed { index, paper, page } => self.ahead_of_the_held(|host| {
                if let Some(Commanded {
                    answered, shown, ..
                }) = paper
                {
                    match answered {
                        Ok(events) => {
                            host.the_answers(events, None);
                            if let Some(shown) = shown {
                                host.take_frame(shown);
                            }
                        }
                        Err(problem) => {
                            host.died(&problem);
                            return;
                        }
                    }
                }
                match page {
                    Ok(crossed) => host.print_crossed(index, crossed),
                    Err(problem) => host.died(&problem),
                }
            }),
        }
    }

    /// Takes in one command's answer: its events, then its frame, or the worker's end.
    fn take_the_answer(&mut self, commanded: Commanded) {
        let Commanded {
            answered,
            shown,
            focus,
        } = commanded;
        self.ahead_of_the_held(|host| match answered {
            Ok(events) => {
                host.the_answers(events, focus);
                if let Some(shown) = shown {
                    host.take_frame(shown);
                }
            }
            Err(problem) => host.died(&problem),
        });
    }

    /// Runs `work` with what the reader did meanwhile set aside, so that whatever `work` asks of
    /// the worker goes in front of it — a landing's own consequences, an open's first size, a
    /// restart's view.
    pub(crate) fn ahead_of_the_held(&mut self, work: impl FnOnce(&mut Self)) {
        let mut later = std::mem::take(&mut self.held);
        work(self);
        if self.stopped.is_some() {
            self.held.clear();
            return;
        }
        let another_opened = std::mem::take(&mut self.another_opened);
        if another_opened {
            self.on_button = None;
            // What was set aside was done to the document that stood here, and to no other.
            let waited = take_what_goes(&mut later, &mut self.typing, Goes::AllButAnswers);
            if let Some(said) = not_done(&waited, ANOTHER_OPENED) {
                viewer_host::say!("note: {said}");
            }
        }
        self.held.extend(later);
    }

    /// Does what was held, in order, until the worker is busy again or `WARN` of this thread has
    /// gone; what is left waits for the next turn of the loop.
    pub(crate) fn release_held(&mut self) {
        // The edits made again go first: what was held was done to a document that had them.
        if self.kept.is_restoring() {
            return;
        }
        let began = Instant::now();
        let mut owed = std::mem::take(&mut self.held);
        while !self.busy() && self.stopped.is_none() && began.elapsed() < WARN {
            let Some(held) = owed.pop_front() else {
                break;
            };
            match held {
                Held::Command { command, at } => {
                    self.held_for = Some(at.elapsed());
                    self.send(command);
                }
                Held::Key {
                    key,
                    modifiers,
                    card,
                    at,
                } => {
                    self.held_for = Some(at.elapsed());
                    let live = std::mem::replace(&mut self.modifiers, modifiers);
                    self.press_at(&key, card, true);
                    self.modifiers = live;
                }
                Held::Click { cursor, state, at } => {
                    self.held_for = Some(at.elapsed());
                    self.click_at(cursor, state);
                }
                Held::Point { cursor, at } => {
                    self.held_for = Some(at.elapsed());
                    let live = std::mem::replace(&mut self.cursor, cursor);
                    self.measure_at();
                    self.cursor = live;
                }
                Held::Chosen { entry, at } => {
                    self.held_for = Some(at.elapsed());
                    self.do_the_command(entry);
                }
                Held::Focus => self.ask_the_focus(),
                Held::Steps => self.ask_the_steps(),
                Held::Print(ask) => self.ask_print(ask),
            }
            // A held act that sent nothing leaves no annotation behind for the next one.
            self.held_for = None;
        }
        if self.stopped.is_some() {
            self.held.clear();
            return;
        }
        // What the acts just done held in their turn comes before what was still owed, which is
        // the order they would have run in had the worker never been busy.
        self.held.extend(owed);
    }

    /// Looks at the command still out, and takes its answer in if it has come.
    pub(crate) fn mind_the_exchange(&mut self) {
        let Some(exchanging) = self.exchanging.as_ref() else {
            return;
        };
        if exchanging.ended() {
            if let Some(exchanging) = self.exchanging.take() {
                self.answered(exchanging);
            }
            return;
        }
        let Some(reading) = exchanging.showing() else {
            return;
        };
        if self.waiting.is_none() {
            self.trace.say(
                Topic::Events,
                format_args!("the worker is still performing it past the warning"),
            );
        }
        let loses = if self.would_lose_work() {
            viewer_host::status::AND_LOSES
        } else {
            ""
        };
        let waiting = match reading.fraction() {
            Some(fraction) if fraction < 1.0 => {
                let sentence = format!(
                    "{}{}{loses}",
                    viewer_host::loading::reading(reading),
                    viewer_host::status::ESCAPE_ENDS_IT
                );
                Waiting::Reading(match viewer_host::loading::bar(reading, 20) {
                    Some(bar) => format!("{bar} {sentence}"),
                    None => sentence,
                })
            }
            // The unit is the worker's command, which may be a whole view rather than one page.
            _ => {
                let said = viewer_host::status::still_drawing(None);
                Waiting::Drawing(format!("{said}{loses}"))
            }
        };
        if self.waiting.as_ref() == Some(&waiting) {
            return;
        }
        if !self
            .waiting
            .as_ref()
            .is_some_and(|was| was.same_kind(&waiting))
        {
            let said = match &waiting {
                Waiting::Reading(_) => viewer_host::loading::reading(reading),
                Waiting::Drawing(said) => said.clone(),
            };
            viewer_host::tell!("note: {said}");
        }
        self.waiting = Some(waiting);
        self.retitle();
    }

    /// What the title says about the command still out, or nothing.
    pub(crate) fn waiting_said(&self) -> Option<&str> {
        self.waiting.as_ref().map(Waiting::said)
    }

    /// How long the loop may sleep before it must look at the worker again, where it must.
    pub(crate) fn exchange_tick(&self) -> Option<Duration> {
        if !self.busy() && !self.held.is_empty() {
            return Some(viewer_host::drawing::POLL);
        }
        self.exchanging
            .is_some()
            .then_some(viewer_host::loading::TICK)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;
    use std::sync::mpsc::channel;
    use std::time::Instant;

    use viewer_core::{Command, PageTarget};
    use winit::keyboard::{Key, ModifiersState, NamedKey};

    use super::{Held, Woken};
    use crate::{DOCUMENT, Host};

    /// A host with no window and no worker, as `tests::a_host` builds it.
    fn a_host() -> Host {
        let mut host = Host::new(PathBuf::from("held.pdf"), 0, true, false, Instant::now());
        // Somebody who has said where saves go, which a first save asks about.
        host.reader.look.save = viewer_host::saving::SaveTo::Beside;
        host
    }

    /// **Escape ends the wait the title says it ends, whatever has the keyboard** (review 3367's C04).
    /// A letter in a field, and the wheel brings a page that takes for ever: the title offers Escape,
    /// and says what goes with the worker. Before the title offers it, Escape is the field's and waits.
    #[test]
    fn escape_ends_a_long_wait_while_a_field_has_the_keyboard() {
        use super::Waiting;

        let long = |host: &mut Host| {
            host.typing = Some(pdf_model::view::QualifiedName::root("name"));
            host.waiting = Some(Waiting::Drawing("it takes long".to_owned()));
        };
        let mut host = a_host();
        let _open = opening(&mut host);
        host.typing = Some(pdf_model::view::QualifiedName::root("name"));
        host.press(&Key::Named(NamedKey::Escape));
        assert!(host.stopped.is_none(), "control: nothing was offered");
        assert_eq!(host.held.len(), 1);

        for modifiers in [ModifiersState::empty(), ModifiersState::SHIFT] {
            let mut host = a_host();
            let _open = opening(&mut host);
            long(&mut host);
            host.modifiers = modifiers;
            host.press(&Key::Named(NamedKey::Escape));
            assert!(host.stopped.is_some(), "{modifiers:?}");
        }
        // Any other key is still the field's.
        let mut host = a_host();
        let _open = opening(&mut host);
        long(&mut host);
        host.press(&Key::Character("q".into()));
        assert!(host.stopped.is_none() && !host.leaving);
        assert_eq!(host.held.len(), 1);
    }

    /// The title says that what is not saved goes with the worker, where something is not: an edit,
    /// or a letter typed meanwhile for the field that has the keyboard, which is lost with it.
    #[test]
    fn a_long_wait_says_what_escape_loses() {
        let mut host = opened();
        for (dirty, typed, said) in [
            (false, false, false),
            (false, true, true),
            (true, false, true),
        ] {
            let _ = host.edits.told(dirty);
            let (tell, told) = channel::<()>();
            host.start(move |_| {
                let _ = told.recv();
                super::Answer::Unchanged
            });
            let began = Instant::now();
            while host.waiting.is_none() {
                assert!(began.elapsed().as_secs() < 60, "never said to be long");
                host.mind_the_exchange();
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            if typed {
                host.typing = Some(pdf_model::view::QualifiedName::root("name"));
                host.press(&Key::Character("x".into()));
                host.mind_the_exchange();
            }
            let title = host.waiting_said().expect("said").to_owned();
            assert!(title.contains("press Escape"), "{title}");
            assert_eq!(
                title.contains(viewer_host::status::AND_LOSES),
                said,
                "{title}"
            );
            host.held.clear();
            host.typing = None;
            drop(tell);
            turns(&mut host, |host| !host.busy());
            assert!(host.waiting.is_none());
        }
    }

    /// An open that has not finished until the sender is dropped: the worker busy, as on the
    /// owner's drawing, without a worker.
    fn opening(host: &mut Host) -> std::sync::mpsc::Sender<()> {
        let (tell, told) = channel::<()>();
        host.opening = Some(viewer_host::Loading::start(move || {
            let _ = told.recv();
            Err("no worker in a test".to_owned())
        }));
        tell
    }

    /// A key pressed while the worker is busy is taken and kept, in order — the behaviour this
    /// replaces is a window whose loop was inside the exchange and took nothing.
    #[test]
    fn a_key_pressed_while_the_worker_is_busy_is_held_in_order() {
        let mut host = a_host();
        let _open = opening(&mut host);
        host.press(&Key::Named(NamedKey::ArrowRight));
        host.press(&Key::Named(NamedKey::ArrowLeft));
        host.dispatch(Command::GoTo(PageTarget::Last));
        let held: Vec<String> = host.held.iter().map(|held| format!("{held:?}")).collect();
        assert_eq!(held.len(), 3, "all three were taken: {held:?}");
        assert!(held[0].contains("ArrowRight") && held[1].contains("ArrowLeft"));
        assert!(held[2].contains("Last"));
        assert!(host.stopped.is_none());
    }

    /// Escape while the worker is busy is the abort at once, and what was held goes with the
    /// worker: nothing would be left to do it.
    #[test]
    fn escape_while_the_worker_is_busy_aborts_at_once() {
        let mut host = a_host();
        let _open = opening(&mut host);
        host.press(&Key::Named(NamedKey::ArrowRight));
        host.press(&Key::Named(NamedKey::Escape));
        assert!(
            host.stopped
                .as_deref()
                .is_some_and(|said| said.contains("aborted")),
            "the abort did not wait, was {:?}",
            host.stopped
        );
        assert!(host.held.is_empty(), "nothing is owed to an ended worker");
    }

    /// `q` while the worker is busy leaves at once.
    #[test]
    fn q_while_the_worker_is_busy_leaves_at_once() {
        let mut host = a_host();
        let _open = opening(&mut host);
        host.press(&Key::Character("q".into()));
        assert!(host.leaving, "the quit did not wait");
        assert!(host.held.is_empty());
    }

    /// A resize states a size, so only the newest is owed, and it keeps its place behind keys
    /// taken before it.
    #[test]
    fn only_the_newest_resize_is_held() {
        let mut host = a_host();
        let _open = opening(&mut host);
        for width in [100, 200, 300] {
            host.press(&Key::Named(NamedKey::ArrowRight));
            host.dispatch(Command::Resize {
                width,
                height: 10,
                scale: 1.0,
            });
        }
        let resizes: Vec<&Held> = host
            .held
            .iter()
            .filter(|held| {
                matches!(
                    held,
                    Held::Command {
                        command: Command::Resize { .. },
                        ..
                    }
                )
            })
            .collect();
        assert_eq!(resizes.len(), 1, "{:?}", host.held);
        assert!(format!("{:?}", resizes[0]).contains("width: 300"));
        assert_eq!(host.held.len(), 4, "three keys and one size");
    }

    /// What a landing asks for goes in front of what the reader did meanwhile.
    #[test]
    fn a_landings_own_commands_go_in_front_of_the_held() {
        let mut host = a_host();
        let _open = opening(&mut host);
        host.press(&Key::Named(NamedKey::ArrowRight));
        host.ahead_of_the_held(|host| host.dispatch(Command::GoTo(PageTarget::First)));
        let held: Vec<String> = host.held.iter().map(|held| format!("{held:?}")).collect();
        assert!(held[0].contains("First"), "{held:?}");
        assert!(held[1].contains("ArrowRight"), "{held:?}");
    }

    /// Two pages, each its own size, written with a cross-reference table whose offsets are
    /// counted rather than typed (§7.5.4), so that the worker reads it without repair.
    fn two_pages() -> Vec<u8> {
        document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>",
        ])
    }

    /// A classic file of `objects`, numbered from 1 with object 1 its catalogue, under §7.5.4's
    /// cross-reference table.
    pub(crate) fn document(objects: &[&str]) -> Vec<u8> {
        let mut file = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        for (number, object) in (1..).zip(objects.iter()) {
            offsets.push(file.len());
            file.extend_from_slice(format!("{number} 0 obj\n{object}\nendobj\n").as_bytes());
        }
        let table = file.len();
        // The free entry for object 0 and one per object (§7.5.4).
        let size = objects.len().saturating_add(1);
        file.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
        for offset in offsets {
            file.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        file.extend_from_slice(
            format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n")
                .as_bytes(),
        );
        file
    }

    /// A host holding a real confined worker with [`two_pages`] open in it, each errand taken
    /// in as its wake would.
    fn opened() -> Host {
        opened_on(two_pages())
    }

    /// A host holding a real confined worker with `bytes` open in it, each errand taken in as its
    /// wake would.
    pub(crate) fn opened_on(bytes: Vec<u8>) -> Host {
        let mut host = a_host();
        host.confined = Some(crate::start_worker(&host.canceller, false, host.resuming.memory()).expect(
            "`pdf-view-worker` is built beside the tests: cargo build -p viewer-confined --bins",
        ));
        host.send(Command::Resize {
            width: 300,
            height: 400,
            scale: 1.0,
        });
        land(&mut host);
        host.send(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        });
        land(&mut host);
        assert!(host.stopped.is_none(), "{:?}", host.stopped);
        host
    }

    /// The wake of the errand out now, as its thread sends it.
    pub(crate) fn land(host: &mut Host) {
        let errand = host.errand;
        host.woken(Woken::Answered(errand));
    }

    /// A page turn leaves the loop at once — the worker is out with the command when `send`
    /// returns — and the wake takes the turn's events, frame and view in. The behaviour this
    /// replaces waited up to `WARN` inside `send` and then asked the frame and the view on the
    /// loop's thread, so the discriminating assertion is the first: the worker is still out.
    #[test]
    fn a_page_turn_leaves_the_loop_at_once_and_its_wake_takes_the_view_in() {
        let mut host = opened();
        host.send(Command::GoTo(PageTarget::Next));
        assert!(
            host.busy() && host.confined.is_none(),
            "the loop came back with the worker out on the turn"
        );
        // A late wake, for the errand before, takes nothing in.
        host.woken(Woken::Answered(host.errand.wrapping_sub(1)));
        assert!(host.busy(), "a late wake joined the errand out now");
        land(&mut host);
        assert!(!host.busy() && host.stopped.is_none(), "{:?}", host.stopped);
        assert_eq!(host.page, 1, "the turn's events were taken in");
        // The view asked beside the frame on the errand's thread is where a restart goes back to.
        host.died(&viewer_confined::ConfinedError::WorkerDied {
            detail: "a test's".to_owned(),
        });
        assert_eq!(host.resume.map(|reopen| reopen.view.page), Some(1));
    }

    /// A host on a one-field form in a file of its own, `name` holding "Ada", open in a real worker.
    fn a_form_on_disk(stem: &str) -> (Host, PathBuf) {
        let bytes = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /DR << /Font << /F1 5 0 R \
             >> >> /DA (/F1 12 Tf 0 g) >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /F 4 /P 3 0 R \
             /DA (/F1 12 Tf 0 g) /Rect [10 10 210 40] >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        ]);
        on_disk(stem, &bytes)
    }

    /// The document `bytes` are, in a file and open in a host's worker.
    fn on_disk(stem: &str, bytes: &[u8]) -> (Host, PathBuf) {
        let directory =
            std::env::temp_dir().join(format!("quorra-confined-{stem}-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a directory");
        let path = directory.join("form.pdf");
        std::fs::write(&path, bytes).expect("written");
        let mut host = a_host();
        host.file = viewer_host::open_file::OpenFile::at(path, None);
        let handed = host.file.for_a_new_worker().expect("opens");
        host.confined = Some(crate::start_worker(&host.canceller, false, host.resuming.memory()).expect(
            "`pdf-view-worker` is built beside the tests: cargo build -p viewer-confined --bins",
        ));
        for command in [
            Command::Resize {
                width: 300,
                height: 200,
                scale: 1.0,
            },
            Command::Open {
                id: DOCUMENT,
                bytes: handed,
                password: None,
                fragment: None,
            },
        ] {
            host.send(command);
            land(&mut host);
        }
        (host, directory)
    }

    /// The loop's turns, as `about_to_wait` takes them, until nothing is out or owed, or `until`.
    pub(crate) fn turns(host: &mut Host, until: impl Fn(&Host) -> bool) {
        let began = Instant::now();
        loop {
            assert!(began.elapsed().as_secs() < 60, "the worker never answered");
            if until(host) {
                return;
            }
            host.mind_the_exchange();
            if let Some(reopen) = host.resume.take() {
                host.reopen(reopen);
            }
            if !host.busy() && !host.held.is_empty() {
                host.release_held();
            }
            host.make_again();
            if !host.must_hold() && host.resume.is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn fill(host: &mut Host, text: &str) {
        host.dispatch(Command::Edit(viewer_core::Edit::SetField {
            field: pdf_model::view::QualifiedName::root("name"),
            value: viewer_core::Entered::Text(text.to_owned()),
        }));
        turns(host, |_| false);
    }

    /// What the worker says the field holds.
    fn name_holds(host: &mut Host) -> Option<String> {
        let confined = host.confined.as_mut().expect("a worker");
        match confined.query(viewer_core::Query::Fields) {
            Ok(viewer_confined::Reply::Fields(fields)) => {
                fields.into_iter().next()?.value.map(|value| value.text)
            }
            other => panic!("the fields, not {other:?}"),
        }
    }

    fn killed(host: &mut Host) {
        host.died(&viewer_confined::ConfinedError::WorkerDied {
            detail: "killed by signal 9".to_owned(),
        });
    }

    /// **The edits a dead worker had are in the one that replaces it** (review 3170's C06,
    /// `doc/questions/A2670`, ADR 9821), a keystroke typed through the window among them, and the
    /// title says they are unsaved and not lost.
    #[test]
    fn a_new_worker_has_the_edits_the_dead_one_had() {
        let (mut host, directory) = a_form_on_disk("again");
        fill(&mut host, "Grac");
        // The middle of the field, on a page that is the size of the window.
        host.cursor = (110.0, 175.0);
        host.click(winit::event::ElementState::Pressed);
        host.click(winit::event::ElementState::Released);
        host.press(&Key::Character("e".into()));
        turns(&mut host, |_| false);
        assert_eq!(name_holds(&mut host).as_deref(), Some("Grace"), "control");
        killed(&mut host);
        turns(&mut host, |_| false);
        assert!(host.stopped.is_none(), "{:?}", host.stopped);
        assert_eq!(name_holds(&mut host).as_deref(), Some("Grace"));
        let title = host.title();
        assert!(title.starts_with(viewer_host::unsaved::MARK), "{title}");
        assert!(!title.contains(viewer_host::unsaved::LOST), "{title}");
        let _ = std::fs::remove_dir_all(&directory);
    }

    /// **What was typed before a click is one step to undo in the new worker as in the old** (ADR
    /// 9821): a click on the page takes the keyboard from the field and commits it, which makes its
    /// typing one step (ADR 7933), and one in the field does neither. Only the old worker's focus
    /// told the two apart.
    #[test]
    fn a_click_ends_a_step_again_only_where_it_left_the_field() {
        for (stem, at, before) in [
            ("left", (250.0, 50.0), "Ada"),
            ("stayed", (100.0, 175.0), "Grac"),
        ] {
            for dies in [false, true] {
                let (mut host, directory) = a_form_on_disk(stem);
                host.dispatch(Command::Focused(viewer_core::FocusMove::Next));
                turns(&mut host, |_| false);
                fill(&mut host, "Grac");
                fill(&mut host, "Grace");
                for action in [
                    viewer_core::PointerAction::Pressed,
                    viewer_core::PointerAction::Released,
                ] {
                    host.dispatch(Command::Pointer { at, action });
                    turns(&mut host, |_| false);
                }
                if dies {
                    killed(&mut host);
                    turns(&mut host, |_| false);
                }
                assert_eq!(name_holds(&mut host).as_deref(), Some("Grace"), "control");
                host.dispatch(Command::Undo);
                turns(&mut host, |_| false);
                assert_eq!(
                    name_holds(&mut host).as_deref(),
                    Some(before),
                    "{stem}, dies: {dies}"
                );
                let _ = std::fs::remove_dir_all(&directory);
            }
        }
    }

    /// Turns of the loop, the list of what is not saved looked at in each, until `until`.
    fn turns_with_the_list(host: &mut Host, until: impl Fn(&Host) -> bool) {
        let began = Instant::now();
        while !until(host) {
            assert!(began.elapsed().as_secs() < 60, "it never came to that");
            host.look_at_the_list();
            turns(host, |_| false);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// **A window that ends with changes in it leaves them written down, and the next one puts them
    /// back** (ADR 10983), behind what a save put into the file as well (ADR 11293): the document is
    /// then as it was, unsaved, and an undo takes a change out.
    #[test]
    fn what_a_window_that_ended_had_not_saved_is_put_back_by_the_next() {
        use viewer_host::left_unsaved::{Asks, ByQuestion, Shelf};
        for saved_between in [false, true] {
            let (mut host, directory) = a_form_on_disk(&format!("left-{saved_between}"));
            let shelf = Shelf {
                directory: directory.join("state"),
                codec: crate::left_unsaved::CODEC,
            };
            host.left = ByQuestion::on(Some(shelf.clone()));
            host.reader.look.save = viewer_host::saving::SaveTo::IntoTheFile;
            fill(&mut host, "Grace");
            if saved_between {
                host.dispatch(Command::Save);
                turns(&mut host, |_| false);
                assert!(!host.holds_unsaved_work(), "control: saved");
                fill(&mut host, "Hedy");
            }
            let last = if saved_between { "Hedy" } else { "Grace" };
            // No look has written them yet, and a close asks nothing here.
            assert!(host.left.closes(&host.kept, &host.file));
            drop(host);

            let path = directory.join("form.pdf");
            let (mut host, _) = on_disk(
                &format!("left-{saved_between}"),
                &std::fs::read(&path).expect("the form"),
            );
            host.left = ByQuestion::on(Some(shelf));
            host.left.first_page_is_up(&host.file);
            turns_with_the_list(&mut host, |host| host.asked.is_some());
            assert!(matches!(
                host.asked.take(),
                Some(crate::asking::Asked::LeftUnsaved(Asks::PutBack, _))
            ));
            host.left_unsaved_answered(Asks::PutBack, true);
            turns_with_the_list(&mut host, |host| !host.left.is_wanted_back());
            turns(&mut host, |_| false);
            assert_eq!(name_holds(&mut host).as_deref(), Some(last));
            assert!(host.title().starts_with(viewer_host::unsaved::MARK));
            host.dispatch(Command::Undo);
            turns(&mut host, |_| false);
            let before = if saved_between { "Grace" } else { "Ada" };
            assert_eq!(name_holds(&mut host).as_deref(), Some(before));
            assert!(!host.holds_unsaved_work(), "as the file is");
            let _ = std::fs::remove_dir_all(&directory);
        }
    }

    /// **A key pressed over a worker that has died types nothing**: the field cannot be read, and
    /// the key alone is not the field's value. What was typed before is there in the next worker.
    #[test]
    fn a_key_over_a_dead_worker_does_not_become_the_whole_value() {
        let (mut host, directory) = a_form_on_disk("unread");
        fill(&mut host, "Grac");
        let process = host.canceller.process_id().expect("a worker");
        let ended = std::process::Command::new("kill")
            .args(["-KILL", &process.to_string()])
            .status()
            .expect("kill runs");
        assert!(ended.success());
        host.typing = Some(pdf_model::view::QualifiedName::root("name"));
        host.press(&Key::Character("e".into()));
        turns(&mut host, |_| false);
        assert!(host.stopped.is_none(), "{:?}", host.stopped);
        assert_eq!(name_holds(&mut host).as_deref(), Some("Grac"));
        let _ = std::fs::remove_dir_all(&directory);
    }

    /// **A second death while the edits are being made again ends the trying** (ADR 9824): the
    /// third worker has the file as it is, and the title says the loss.
    #[test]
    fn a_second_death_while_making_them_again_is_not_tried_a_third_time() {
        let (mut host, directory) = a_form_on_disk("twice");
        fill(&mut host, "Grace");
        killed(&mut host);
        turns(&mut host, |host| host.kept.is_restoring());
        assert!(host.kept.is_restoring(), "control");
        // The exchange goes with its worker, as one the death answered would.
        drop(host.exchanging.take());
        killed(&mut host);
        turns(&mut host, |_| false);
        assert!(host.stopped.is_none(), "{:?}", host.stopped);
        assert_eq!(name_holds(&mut host).as_deref(), Some("Ada"));
        let title = host.title();
        assert!(title.contains(viewer_host::unsaved::LOST), "{title}");
        let _ = std::fs::remove_dir_all(&directory);
    }

    /// **What waited in the window goes with the edits it was made behind** (review 3263's C10, ADR
    /// 9938): neither an edit nor a key typed into a field reaches a worker that has another file
    /// open, nor one that was not sent the list, and the field no longer has the keyboard.
    #[test]
    fn what_waited_is_not_done_where_the_edits_are_lost() {
        let name = || pdf_model::view::QualifiedName::root("name");
        let waits = |host: &mut Host| {
            host.hold(Held::Command {
                command: Command::Edit(viewer_core::Edit::SetField {
                    field: name(),
                    value: viewer_core::Entered::Text("Hedy".to_owned()),
                }),
                at: Instant::now(),
            });
            host.typing = Some(name());
            host.hold(Held::Key {
                key: Key::Character("e".into()),
                modifiers: ModifiersState::empty(),
                card: None,
                at: Instant::now(),
            });
        };
        let ends = |mut host: Host, directory: PathBuf| {
            turns(&mut host, |_| false);
            assert!(host.stopped.is_none(), "{:?}", host.stopped);
            assert_eq!(name_holds(&mut host).as_deref(), Some("Ada"));
            assert!(host.typing.is_none() && !host.edits.unsaved());
            let _ = std::fs::remove_dir_all(&directory);
        };

        let (mut host, directory) = a_form_on_disk("waiting-changed");
        fill(&mut host, "Grace");
        waits(&mut host);
        let mut other = std::fs::read(host.file.path()).expect("it reads");
        other.extend_from_slice(b"% another program's\n");
        std::fs::write(host.file.path(), other).expect("written");
        killed(&mut host);
        ends(host, directory);

        let (mut host, directory) = a_form_on_disk("waiting-twice");
        fill(&mut host, "Grace");
        killed(&mut host);
        turns(&mut host, |host| host.kept.is_restoring());
        waits(&mut host);
        drop(host.exchanging.take());
        killed(&mut host);
        ends(host, directory);
    }

    /// Ends the worker that has the file at `path` open, as a memory ceiling or a panic would: with no
    /// answer.
    #[cfg(target_os = "linux")]
    fn end_the_worker_of(path: &std::path::Path) {
        let me = std::process::id().to_string();
        let holds = |pid: &str| {
            let status = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
            let parent = status.rsplit(')').next()?.split(' ').nth(2)?;
            let mut open = std::fs::read_dir(format!("/proc/{pid}/fd")).ok()?;
            (parent == me
                && open.any(|entry| {
                    entry
                        .and_then(|entry| std::fs::read_link(entry.path()))
                        .is_ok_and(|held| held == path)
                }))
            .then_some(())
        };
        let pid = std::fs::read_dir("/proc")
            .expect("/proc lists the processes")
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .find(|pid| holds(pid).is_some())
            .expect("a worker holds the file");
        let killed = std::process::Command::new("kill")
            .args(["-9", &pid])
            .status();
        assert!(killed.expect("kill runs").success());
    }

    /// Finding 3367-C05. Page one has a field and the next page takes long to read. The reader fills
    /// the field, makes the page larger, and rests: the worker reads page two ahead, and dies of it.
    /// Nobody is told. The reader scrolls: the scroll finds the worker dead. Another is started; the
    /// field, the magnification and the scroll are all there; and when the window rests again, page
    /// two is not read ahead a second time.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_page_read_ahead_that_ended_a_worker_costs_no_scroll_and_no_second_worker() {
        let long = "1 1 2 2 re f ".repeat(1_500_000);
        let bytes = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /DR << /Font << /F1 5 0 R \
             >> >> /DA (/F1 12 Tf 0 g) >> >>",
            "<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /F 4 /P 3 0 R \
             /DA (/F1 12 Tf 0 g) /Rect [10 10 210 40] >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 7 0 R >>",
            &format!("<< /Length {} >>\nstream\n{long}\nendstream", long.len()),
        ]);
        let (mut host, directory) = on_disk("read-ahead", &bytes);
        fill(&mut host, "Grace");
        host.dispatch(Command::Zoom {
            zoom: viewer_core::Zoom::Scale(2.0),
            at: None,
        });
        turns(&mut host, |_| false);
        let seen = |host: &mut Host| match host
            .confined
            .as_mut()
            .expect("a worker")
            .query(viewer_core::Query::View)
        {
            Ok(viewer_confined::Reply::View(view)) => view,
            other => panic!("a view, not {other:?}"),
        };
        let before = seen(&mut host);
        let reads_ahead = |host: &mut Host| host.confined.as_mut().expect("a worker").read_ahead();
        host.tell_the_worker_it_rests();
        assert_eq!(
            reads_ahead(&mut host).expect("asked"),
            viewer_confined::Ahead::Reading,
            "control: page two is being read"
        );

        end_the_worker_of(&directory.join("form.pdf"));
        host.dispatch(Command::Scroll { dx: 0.0, dy: 30.0 });
        turns(&mut host, |_| false);
        assert!(host.stopped.is_none(), "{:?}", host.stopped);
        let after = seen(&mut host);
        assert_eq!((after.page, after.zoom), (before.page, before.zoom));
        assert!(
            (after.scroll.1 - before.scroll.1 - 30.0).abs() < 0.01,
            "the scroll was lost: {before:?}, {after:?}"
        );
        assert_eq!(name_holds(&mut host).as_deref(), Some("Grace"));
        assert_eq!(
            reads_ahead(&mut host).expect("asked"),
            viewer_confined::Ahead::Nothing,
            "page two is read ahead again"
        );
        drop(host);
        std::fs::remove_dir_all(&directory).expect("removed");
    }

    /// **What waits as another document opens in the window is not done to that one** (ADR 9993):
    /// neither the change, nor the save behind it, nor a key typed into a field, whose keyboard ends.
    /// What the opening itself asks for stays.
    #[test]
    fn what_waits_is_not_done_to_a_document_that_opened_meanwhile() {
        let mut host = a_host();
        let opened = || viewer_core::Event::Opened {
            document: DOCUMENT,
            pages: 1,
        };
        host.the_answers(vec![opened()], None);
        assert!(!host.another_opened, "control: the window's own");
        let _open = opening(&mut host);
        host.dispatch(Command::Edit(viewer_core::Edit::SetField {
            field: pdf_model::view::QualifiedName::root("name"),
            value: viewer_core::Entered::Text("Hedy".to_owned()),
        }));
        host.ask_to_save();
        host.typing = Some(pdf_model::view::QualifiedName::root("name"));
        host.press(&Key::Character("e".into()));
        assert_eq!(host.held.len(), 3, "control: {:?}", host.held);
        host.ahead_of_the_held(|host| {
            host.the_answers(vec![opened()], None);
            host.dispatch(Command::Report);
        });
        let left: Vec<String> = host.held.iter().map(|held| format!("{held:?}")).collect();
        assert!(
            left.len() == 1 && left[0].contains("Report"),
            "the opening's own: {left:?}"
        );
        assert!(host.typing.is_none());
    }

    /// **A key that only moves the reader is done in the document that opened meanwhile** (ADR
    /// 9993), and one that would change it is not.
    #[test]
    fn a_waiting_key_that_moves_the_reader_is_kept_for_the_next_document() {
        let mut host = a_host();
        let opened = || viewer_core::Event::Opened {
            document: DOCUMENT,
            pages: 1,
        };
        host.the_answers(vec![opened()], None);
        let _open = opening(&mut host);
        host.press(&Key::Named(NamedKey::PageDown));
        host.modifiers = ModifiersState::CONTROL;
        host.press(&Key::Character("z".into()));
        host.modifiers = ModifiersState::empty();
        assert_eq!(host.held.len(), 2, "control: {:?}", host.held);
        host.ahead_of_the_held(|host| host.the_answers(vec![opened()], None));
        let left: Vec<String> = host.held.iter().map(|held| format!("{held:?}")).collect();
        assert!(
            left.len() == 1 && left[0].contains("PageDown"),
            "the page is turned and nothing is undone: {left:?}"
        );
    }

    /// **A save the person asked for while the worker that ended was busy is made by the next**, with
    /// the edits made again ahead of it (ADR 9993).
    #[test]
    fn a_save_that_waited_is_made_by_the_new_worker() {
        let (mut host, directory) = a_form_on_disk("save-waited");
        fill(&mut host, "Grace");
        host.send(Command::GoTo(PageTarget::First));
        host.ask_to_save();
        assert_eq!(host.held.len(), 1, "control: it waits");
        drop(host.exchanging.take());
        killed(&mut host);
        turns(&mut host, |_| false);
        assert!(host.stopped.is_none(), "{:?}", host.stopped);
        assert_eq!(name_holds(&mut host).as_deref(), Some("Grace"));
        let files = std::fs::read_dir(&directory).expect("listed").count();
        assert_eq!(files, 2, "the document and the save");
        assert!(!host.edits.unsaved());
        let _ = std::fs::remove_dir_all(&directory);
    }

    /// **A file supplied while the edits are being made again is taken for no later one** (review 3263,
    /// ADR 9940): it answers what the last worker asked, so the new one opens nothing with it, and the
    /// next file that does open is not read as this one.
    #[test]
    fn a_file_supplied_during_the_list_is_taken_for_no_later_one() {
        let (mut host, directory) = a_form_on_disk("supplied");
        fill(&mut host, "Grace");
        killed(&mut host);
        turns(&mut host, |host| host.kept.is_restoring());
        assert!(host.kept.is_restoring(), "control");
        let other = directory.join("other.pdf");
        std::fs::copy(host.file.path(), &other).expect("copied");
        let bytes = pdf_syntax::FileBytes::on_disk(&other).expect("opens");
        host.file.offer(
            viewer_core::Purpose::RemoteDocument,
            other.clone(),
            bytes.clone(),
        );
        host.dispatch(Command::Supply {
            purpose: viewer_core::Purpose::RemoteDocument,
            bytes: Some(std::fs::read(&other).expect("it reads")),
        });
        assert!(host.kept.is_restoring(), "it goes among the edits");
        turns(&mut host, |_| false);
        assert!(host.stopped.is_none(), "{:?}", host.stopped);
        assert_ne!(
            host.file.path(),
            other,
            "nobody in this worker asked for it"
        );
        assert_eq!(name_holds(&mut host).as_deref(), Some("Grace"));
        host.file.sent(&Command::Supply {
            purpose: viewer_core::Purpose::RemoteDocument,
            bytes: Some(b"%PDF-2.0".to_vec()),
        });
        assert!(!host.file.opened(), "the offer went with its exchange");
        let _ = std::fs::remove_dir_all(&directory);
    }

    /// **What was saved is made again too, and is not called unsaved** (ADR 9822): the save is
    /// beside the file and the new worker opens the file, the save is not made twice, and the next
    /// edit puts the mark on although the worker says nothing of it.
    #[test]
    fn a_saved_edit_comes_back_saved() {
        let (mut host, directory) = a_form_on_disk("saved");
        fill(&mut host, "Grace");
        host.ask_to_save();
        turns(&mut host, |_| false);
        assert!(!host.edits.unsaved(), "control");
        killed(&mut host);
        turns(&mut host, |_| false);
        assert_eq!(name_holds(&mut host).as_deref(), Some("Grace"));
        assert!(!host.edits.unsaved(), "it is in the saved file");
        fill(&mut host, "Hedy");
        assert!(host.edits.unsaved(), "this is in no file");
        let files = std::fs::read_dir(&directory).expect("listed").count();
        assert_eq!(files, 2, "the document and the one save");
        let _ = std::fs::remove_dir_all(&directory);
    }

    /// Escape while a turn is out ends the worker at once, and the errand's answer, when it
    /// comes, is dropped with the worker rather than taken in.
    #[test]
    fn an_answer_that_lands_after_the_abort_is_dropped() {
        let mut host = opened();
        host.send(Command::GoTo(PageTarget::Next));
        host.press(&Key::Named(NamedKey::Escape));
        assert!(
            host.stopped.is_some(),
            "the abort did not wait for the turn"
        );
        land(&mut host);
        assert!(host.confined.is_none() && !host.busy());
        assert_eq!(host.page, 0, "nothing of the turn was taken in");
    }

    /// A Tab's question waits behind the move, and the field it lands in is asked on the errand's
    /// thread: a page without fields answers that nothing is typed into.
    #[test]
    fn a_tab_s_focus_is_asked_behind_the_move() {
        let mut host = opened();
        host.press(&Key::Named(NamedKey::Tab));
        assert!(
            host.held.iter().any(|held| matches!(held, Held::Focus)),
            "{:?}",
            host.held
        );
        land(&mut host);
        host.release_held();
        assert!(host.busy(), "the focus went out as an errand of its own");
        land(&mut host);
        assert!(host.typing.is_none() && host.stopped.is_none());
    }
}
