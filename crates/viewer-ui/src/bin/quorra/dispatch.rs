//! Commands into `viewer-core`, events back out, and what this window does about each.
//!
//! The whole of the boundary in one place, which is what makes it readable as a boundary: every
//! command this program sends goes through [`App::pump`] and every event it receives is answered
//! in [`App::react`]. A reader asking "what happens when a page turns" finds the answer here and
//! the work itself in the module the arm names.

use std::collections::VecDeque;
use std::path::Path;

use viewer_core::{Answer, Command, Event, Printing, Purpose, Query};
use viewer_host::in_order::Behind;
use viewer_host::message_line::room;

use crate::app::App;
use crate::trace::{Topic, describe_command, describe_event};

impl App {
    /// Hands a command to the core and deals with everything that comes back.
    ///
    /// A queue rather than recursion, because reacting to an event may produce a command — a
    /// password supplied, a file read — and a chain of those is a loop rather than a stack.
    pub(crate) fn dispatch(&mut self, command: Command) {
        let waits = match command {
            Command::Save => self.asks_about_the_marks() || self.asks_where(),
            Command::Print(Printing::Start(sheet)) => self.is_not_what_was_signed(sheet),
            _ => false,
        };
        if waits {
            return;
        }
        self.pump(VecDeque::from([command]));
    }

    /// A page turn, with the page it brings on read on a thread of its own and drawn while it is
    /// read (ADRs 1871, 2344, 2360).
    ///
    /// The toolkit windows' `NativeWindow::turn`, in this window: the turn is handled with the
    /// read left to this window ([`viewer_core::Viewer::handle_unread`]) and every page it brings
    /// on unread handed out ([`viewer_core::Viewer::read_out`]) to a thread
    /// [`viewer_host::Ahead::read_out`] spawns, the page drawn beside it; this returns at once, so
    /// the loop goes on answering — a key's release, a pointer, a close — while the page is read,
    /// and [`Self::take_the_turn`] takes the read in when the thread wakes the loop. The frame of
    /// the page is finished from that drawing where the request is for that list at that target.
    /// Nothing is drawn ahead until the read has run `GLIMPSE_AFTER`. Where the core hands out no
    /// read — a page holding §12.5.3's replacement — the page is read here as before, beside the
    /// same drawing, and before the window exists the turn is handled whole. A tick, a link
    /// followed or another command that only may turn is a turn where it turned the page —
    /// §12.4.4.1's `/Dur`, §12.3.2's destination — and is otherwise ended at once, as
    /// [`viewer_core::Viewer::handle`] would have (ADR 8342). A scroll, zoom or resize that
    /// uncovers an unread page hands that page's read out as a turn does, and is otherwise ended
    /// at once too (ADR 8365).
    fn turn(&mut self, command: Command) -> Vec<Event> {
        let Some(window) = self.window_now() else {
            return self.viewer.handle(command);
        };
        let uncovering = viewer_host::loading::uncovers(&command);
        let certain = viewer_host::loading::turns_whatever_it_meets(&command);
        let mut events: Vec<Event> = self.viewer.handle_unread(command);
        let turned = certain || viewer_host::loading::turned(&events);
        // A read put off for one round of the loop's other work stays put off while that work is done,
        // of which this is some, unless it brought on a page nobody has seen (ADR 10192).
        if !turned && self.viewer.puts_off_a_read() && !self.viewer.awaits_a_first_read() {
            events.extend(self.viewer.read_the_rest());
            return events;
        }
        // A page uncovered while this command waited behind a read is handed out here too, whatever
        // the command did (ADR 10155).
        if !turned && !uncovering && !self.viewer.awaits_a_read() {
            events.extend(self.viewer.read_the_rest());
            return events;
        }
        // The page this came to may be the one being read ahead: its read goes on, as the read the
        // screen waits for (ADR 10247).
        if self.reading_ahead.is_some()
            && let Some(arrived) = self
                .viewer
                .read_ahead_arrived(window.viewport(), window.scale)
            && let Some(reading) = self.reading_ahead.take()
        {
            self.trace.say(
                Topic::Frames,
                format_args!(
                    "page {} reached {:?} into its read ahead",
                    arrived.page.saturating_add(1),
                    reading.since()
                ),
            );
            let ahead = crate::drawing_ahead();
            ahead.window_is(window);
            let wake = self.when_a_read_ends();
            self.turning = Some(ahead.take_over(reading, arrived, wake));
            self.moved_beside_the_read = uncovering || !turned;
            return events;
        }
        let read_out = self.viewer.read_out(window.viewport(), window.scale);
        if read_out.is_none() && !turned {
            events.extend(self.viewer.read_the_rest());
            return events;
        }
        let ahead = crate::drawing_ahead();
        ahead.window_is(window);
        if let Some(read_out) = read_out {
            self.trace.say(
                Topic::Frames,
                format_args!(
                    "page {} read off the event-loop thread, {} page(s)",
                    read_out.page().saturating_add(1),
                    read_out.pages()
                ),
            );
            // The thread wakes the loop when the read ends, which is when `about_to_wait` takes
            // it in; a loop with no proxy yet has no window to turn a page in.
            self.hand_out(ahead, read_out);
            self.moved_beside_the_read = uncovering || !turned;
            return events;
        }
        events.extend(ahead.anticipate(&mut self.viewer));
        events.extend(self.viewer.read_the_rest());
        if let Some(window) = self.device_window() {
            window.draw_ahead(ahead);
        } else if let Some(composer) = self.composer() {
            composer.draw_ahead(ahead);
        }
        events
    }

    /// Runs `read_out` on a thread of its own, the page drawn beside it in `ahead`, whose end wakes
    /// the loop.
    fn hand_out(&mut self, ahead: viewer_host::Ahead, read_out: viewer_core::ReadOut) {
        let wake = self.when_a_read_ends();
        self.turning = Some(ahead.read_out(read_out, wake));
    }

    /// What a reading thread does when its read ends: wakes this loop, where it still runs.
    fn when_a_read_ends(&self) -> impl FnOnce() + Send + 'static {
        let waker = self.waker.clone();
        move || {
            if let Some(waker) = waker {
                // A loop that has already exited has no read left to take in.
                let _ = waker.send_event(());
            }
        }
    }

    /// Takes in a turn's read once it has ended — [`Self::turn`]'s second half — answers what it
    /// raised, and hands on the commands that waited for it (ADR 2344). The drawing it was drawn
    /// beside goes to the renderer first, so that the request the read raises is finished from it.
    /// Pages the view uncovered while it ran go out in the next read (ADR 10139).
    pub(crate) fn take_the_turn(&mut self) {
        if self
            .turning
            .as_ref()
            .is_some_and(viewer_host::loading::Turning::ended)
        {
            self.land_the_turn();
        }
    }

    /// Hands out the read of a page that stands at its first look, or the read [`Self::land_the_turn`] put
    /// off, now that the loop has done one round of its other work: a step of a search, a script's timer,
    /// a question's deadline, the next document (ADR 10192).
    pub(crate) fn hand_out_what_was_put_off(&mut self) {
        let owed = self.viewer.puts_off_a_read() || self.viewer.shows_a_first_look();
        if self.turning.is_some() || !owed {
            return;
        }
        let window = self.window_now();
        let (events, next) = viewer_host::loading::read_again(&mut self.viewer, window);
        self.hand_on(next);
        let mut queue = VecDeque::new();
        for event in events {
            self.react(event, &mut queue);
        }
        self.pump(queue);
    }

    /// Runs the next read, where there is one, on a thread of its own. What is on the screen has been
    /// read, and goes up beside it.
    fn hand_on(&mut self, next: Option<viewer_core::ReadOut>) {
        if let (Some(next), Some(window)) = (next, self.window_now()) {
            let ahead = crate::drawing_ahead();
            ahead.window_is(window);
            self.hand_out(ahead, next);
            self.moved_beside_the_read = true;
        }
    }

    /// [`Self::take_the_turn`] for a read whose end is waited for where it has not come.
    fn land_the_turn(&mut self) {
        let Some(turning) = self.turning.take() else {
            return;
        };
        let (page, read) = (turning.page(), turning.since());
        let (mut events, ahead) = turning.land(&mut self.viewer);
        let window = self.window_now();
        let waiting = self.behind_the_turn.front().and_then(Behind::command);
        // This loop always has other work: it does nothing but frames while a read is out.
        let (asked, next) = viewer_host::loading::read_on(&mut self.viewer, window, waiting, true);
        events.extend(asked);
        if let Some(window) = self.device_window() {
            window.draw_ahead(ahead);
        } else if let Some(composer) = self.composer() {
            composer.draw_ahead(ahead);
        }
        self.hand_on(next);
        self.trace.say(
            Topic::Frames,
            format_args!(
                "page {} read off the event-loop thread in {read:?}, {} event(s)",
                page.saturating_add(1),
                events.len()
            ),
        );
        if self.trace.on(Topic::Events) {
            for event in &events {
                self.trace
                    .more(Topic::Events, format_args!("{}", describe_event(event)));
            }
        }
        let mut queue = VecDeque::new();
        for event in events {
            self.react(event, &mut queue);
        }
        let due = std::mem::take(&mut self.behind_the_turn);
        self.pump_what_waited(queue, due);
        self.mind_the_keyboard();
        // The frames held back while the read was out (`App::redraw_requested`).
        self.redraw();
    }

    /// Whether this window puts up no frame for now, because a read is out and what is on the
    /// screen has not been read (ADRs 2360, 10139).
    ///
    /// **A turn's frame waits for its page, and a moved view's does not.** A frame drawn in the
    /// middle of a turn would put the window's ground where the page is, so the picture last
    /// presented stays; a person scrolling or zooming is looking at the pages that are read, which
    /// go on moving, and the ground stands only where a page has still to be read. Where the view
    /// has left every page that is read, the last picture stays there too.
    ///
    /// **And no frame goes up over a page that has lost its reading** (ADR 10155): a zoom takes it
    /// from a page whose marks the magnification places or whose layers it switches, and what this
    /// window holds of the page is then the old marks at the old size. The last picture is that
    /// page as it was, whole, until the page is read again.
    pub(crate) fn withholds_frames(&self) -> bool {
        self.turning.is_some()
            && !(self.moved_beside_the_read
                && viewer_host::loading::draws_beside_the_read(
                    &self.viewer,
                    &self.requests.iter().map(|request| request.page),
                ))
    }

    /// Reads the page the reader comes to next on a thread of its own, and takes in what an earlier
    /// read read (`doc/questions/A1203` and `A2806`, ADRs 4227 and 10246).
    ///
    /// Called where the loop is about to wait with nothing owed, and after each turn of the loop
    /// while a scroll moves the view. The core hands a read out only once every page on the screen
    /// has gone up, and one it cancelled or kept lets the next start at once
    /// ([`viewer_core::Viewer::read_ahead`]); this window starts it once the thread before it has
    /// ended, so that there is one. The thread wakes the loop when it ends.
    pub(crate) fn read_ahead(&mut self) {
        self.take_the_read_ahead();
        if self.reading_ahead.is_some() || self.turning.is_some() {
            return;
        }
        // The page in front before the next: launch leaves it at its first look, and no command need
        // follow (`doc/questions/A2842`).
        if self.viewer.shows_a_first_look() {
            self.hand_out_what_was_put_off();
            return;
        }
        let Some(ahead) = self.viewer.read_ahead() else {
            return;
        };
        match viewer_host::loading::ReadingAhead::spawn(ahead, self.when_a_read_ends()) {
            Ok(reading) => self.reading_ahead = Some(reading),
            Err(error) => self.trace.say(
                Topic::Frames,
                format_args!("no thread to read the next page ahead on: {error}"),
            ),
        }
    }

    /// Takes in the read ahead where it has ended; one cancelled meanwhile is dropped by the core.
    fn take_the_read_ahead(&mut self) {
        let Some(reading) = self
            .reading_ahead
            .take_if(|reading| viewer_host::loading::ReadingAhead::ended(reading))
        else {
            return;
        };
        let (page, read) = (reading.page(), reading.since());
        let kept = reading.land(&mut self.viewer);
        self.trace.say(
            Topic::Frames,
            format_args!(
                "page {} read ahead in {read:?}, {}",
                page.saturating_add(1),
                match kept {
                    Some(true) => "kept",
                    Some(false) => "dropped",
                    None => "its thread panicked; nothing is kept of it",
                }
            ),
        );
        if kept.is_none() {
            // Said in the terminal this program prints to, as the other hosts' windows say it
            // (review 2470-V13, ADR 8634); only an unwinding build reaches this arm.
            viewer_host::tell!("note: {}", viewer_host::loading::read_ahead_stopped(page));
        }
    }

    /// Reacts to events that were produced somewhere other than a [`Self::dispatch`].
    ///
    /// One caller: the thread that opens the document while the window and the graphics device
    /// come up. Its events are a `Vec` rather than an iterator over the viewer, because the
    /// viewer they came from was on another thread — and everything after that is the ordinary
    /// loop, so a `PasswordRequired` from the thread is answered exactly as one from a command.
    pub(crate) fn receive(&mut self, events: Vec<Event>) {
        if self.trace.on(Topic::Events) {
            self.trace.say(
                Topic::Events,
                format_args!("opened on its own thread -> {} event(s)", events.len()),
            );
            for event in &events {
                self.trace
                    .more(Topic::Events, format_args!("{}", describe_event(event)));
            }
        }
        let mut queue = VecDeque::new();
        for event in events {
            self.react(event, &mut queue);
        }
        self.pump(queue);
    }

    /// The launch document's outline and page tree, if the thread reading them has answered.
    ///
    /// The caption's section comes back as an `Event::PageChanged` and the panel's outline is
    /// asked for now, on this thread, from what has already been read (ADR 1543).
    pub(crate) fn take_the_preparation(&mut self) {
        let Some(preparing) = self.preparing.as_ref() else {
            return;
        };
        let prepared = match preparing.try_take() {
            Ok(prepared) => Some(prepared),
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            // The thread ended without an answer; the first use reads it instead, and a report a
            // person waits for is made here.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
        };
        let outline = preparing.reads_the_outline();
        self.preparing = None;
        let events: Vec<Event> = match prepared {
            Some(prepared) => self.viewer.prepared(prepared),
            None => self.viewer.report_in_place(),
        };
        let mut queue = VecDeque::new();
        for event in events {
            self.react(event, &mut queue);
        }
        self.pump(queue);
        // The other lists were taken when the document opened; only the outline waited.
        if outline && self.documents.focused() == crate::DOCUMENT {
            self.take_the_outline();
            self.say_what_the_panel_holds();
            self.redraw();
        }
        self.prepare_what_waits();
    }

    /// Starts the thread for a report a person waits for, where the window has none out
    /// (ADR 10232).
    fn prepare_what_waits(&mut self) {
        if self.preparing.is_none() && self.viewer.wants_a_preparation() {
            self.prepare();
        }
    }

    /// Runs commands until nothing is left, reacting to what each produces.
    pub(crate) fn pump(&mut self, queue: VecDeque<Command>) {
        let mut moves = queue
            .iter()
            .filter(|command| room::moves_the_page(command))
            .peekable();
        let page_moved = moves.peek().is_some();
        let scrolled = page_moved && moves.all(room::scrolls);
        self.pump_what_waited(queue, VecDeque::new());
        self.mind_the_marks();
        if page_moved {
            self.settle_the_room(scrolled);
        }
    }

    /// States the language the person types in on the way to `command`, as the clock is read on the
    /// way there. This window has no text entry to put the language question in, so where another
    /// window would ask, it states none and says so — never the platform's reading unseen (ADR 5125).
    fn state_the_typing_language(&mut self, command: &Command) {
        let viewer = &self.viewer;
        let (language, said) = self.typing_language.ahead_without_asking(command, || {
            matches!(
                viewer.query(Query::SaveReadsTypingLanguage),
                Answer::SaveReadsTypingLanguage(true)
            )
        });
        if let Some(said) = said {
            viewer_host::tell!("note: {said}");
        }
        if let Some(language) = language {
            self.pump(VecDeque::from([language]));
        }
    }

    /// [`Self::pump`], with the commands that waited behind a read just taken in, `arrived`.
    pub(crate) fn pump_what_waited(
        &mut self,
        mut queue: VecDeque<Command>,
        mut arrived: VecDeque<Behind>,
    ) {
        let mut due = VecDeque::new();
        while let Some(command) = self.next_command(&mut queue, &mut due, &mut arrived) {
            let opening = self.opening.is_some();
            let Some(command) = self.before_the_document.keep(command, opening) else {
                continue;
            };
            // **A second turn waits for the first turn's read, and every command after it**, in
            // order (ADR 2344), and a scroll, zoom or resize does not (ADR 10139), nor an edit behind
            // a view that waits (ADR 10181):
            // `viewer_host::loading::waits` is the rule, once for this window and the toolkits'. A
            // tick waits as a turn does, because §12.4.4.1's `/Dur` turns the page inside one (ADR
            // 2360). Before the clock below, which is read for the command when it is handled.
            // A preparation whose document this closes or replaces is stopped (ADR 6845).
            viewer_host::Preparing::forget_if_superseded(&mut self.preparing, &command);
            let out = self.turning.is_some();
            if out && viewer_host::loading::waits(&command, &self.viewer, &self.behind_the_turn) {
                if self.trace.on(Topic::Events) {
                    self.trace.say(
                        Topic::Events,
                        format_args!(
                            "{} waits for page {}'s read",
                            describe_command(&command),
                            self.turning
                                .as_ref()
                                .map_or(0, |turning| turning.page().saturating_add(1))
                        ),
                    );
                }
                let front = self.documents.focused();
                self.behind_the_turn
                    .push_back(Behind::new(command, &self.viewer, front));
                continue;
            }
            // A page turned takes the keyboard out of the field it is in (ADR 7939), here and not
            // where the key was pressed: until a turn that waits is made the field is on the screen
            // and typed into.
            if matches!(command, Command::GoTo(_) | Command::History(_)) {
                self.leave_field(None);
            }
            // Table 166's `/M` is what §7.5.6's update writes it into, so the clock is read on
            // the way there rather than kept. Which command that is is
            // `viewer_host::modification::before`'s, once for all three windows, because a host
            // reading its clock somewhere else reads it at a different moment (ADR 1160). It is
            // pumped here rather than put back on the queue, which would put the save behind it
            // for ever.
            if let Some(clock) = viewer_host::modification::before(&command) {
                self.pump(VecDeque::from([clock]));
            }
            self.state_the_typing_language(&command);
            let started = std::time::Instant::now();
            // The pointer is its own topic and not `events`: 285 of the 1490 lines of the trace
            // that raised ADR 0227 were pointer moves, and they arrive faster than a person
            // can read whatever else is happening.
            let topic = if matches!(command, Command::Pointer { .. }) {
                Topic::Pointer
            } else {
                Topic::Events
            };
            let described = self.trace.on(topic).then(|| describe_command(&command));
            // **A command that changes the document changes what §14.7's tree says**, so it is
            // republished here (ADR 0425): `App::attend` compares the page and the viewport, and an
            // edit moves neither. Which commands those are is `viewer_accessibility::republishes`,
            // one list for the three hosts that publish (ADR 0623).
            if viewer_accessibility::republishes(&command) {
                self.spoken = None;
            }
            let supplied = matches!(
                command.bare(),
                Command::Supply { .. } | Command::SupplyFor { .. }
            );
            if let Some(note) = self.turn_note.owed(&command) {
                self.raise(viewer_host::message_line::about::only_the_view_is_turned(
                    note,
                ));
            }
            // A read ahead that has ended is taken in first, so that a command that comes to its page
            // finds it read (ADR 10247).
            self.take_the_read_ahead();
            // While a read is out no second one is handed out, so what comes past the test above
            // is handled whole and what it uncovers waits for `Self::take_the_turn`.
            self.moved_beside_the_read |= out && viewer_host::loading::uncovers(&command);
            let recorded = self.goes_on_record(&command);
            // Changes made again are each done whole before the next.
            let again = self.keeping.is_putting_back();
            let mut events: Vec<Event> =
                if !out && !again && viewer_host::loading::may_turn(&command) {
                    self.turn(command)
                } else {
                    self.viewer.handle(command)
                };
            self.came_of_it(recorded.as_ref(), &mut events);
            self.prepare_what_waits();
            if let Some(described) = described {
                self.trace.say(
                    topic,
                    format_args!(
                        "{described} -> {} event(s) in {:?}",
                        events.len(),
                        started.elapsed()
                    ),
                );
                for event in &events {
                    self.trace
                        .more(topic, format_args!("{}", describe_event(event)));
                }
            }
            for event in events {
                self.react(event, &mut queue);
            }
            // Every event the supply caused has been seen, so an offer nothing took is spent.
            if supplied {
                self.arrivals.supplied();
            }
        }
        // A command still waiting behind a turn's read, or in the hands of the pump this one was
        // started inside, may be the one that brings this window's document to the front of the
        // core, and both questions below are about the one there: they are asked by the pump the
        // read's end starts, or by the outer one (ADRs 9767, 10349).
        if self.still_waits() {
            return;
        }
        // A tab brought to the front has had its `Command::Focus` taken by now, so the lists asked
        // of the focused document are that document's.
        if self.lists_due {
            self.take_the_lists();
            self.retitle();
        }
        // A tab opened behind is in front for the first time once its `Command::Focus` has run,
        // which is when the core answers `Query::Opening` for it (ADR 1303).
        if std::mem::take(&mut self.catalog_due) {
            self.obey_page_mode(true);
        }
        if self.turning.is_none() {
            self.clear_the_word_of_the_bar();
        }
        self.follow_the_focus();
    }

    /// §12.7.6.2's composed request, under the level the menu holds.
    ///
    /// `viewer_host::may_submit` decides and this carries the decision out: three of the four
    /// levels end in a sentence or a send, and the fourth in a question (ADR 1291).
    fn submit(
        &mut self,
        document: viewer_core::DocumentId,
        submission: pdf_model::submission::Submission,
    ) {
        match viewer_host::may_submit(&submission, self.restrictions.submissions()) {
            viewer_host::Sending::Send => self.send_form(document, submission, None),
            viewer_host::Sending::Warn(note) => self.send_form(document, submission, Some(note)),
            viewer_host::Sending::Ask(words) => self.put_a_question(
                crate::app::Pending::Submit {
                    document,
                    submission: Box::new(submission),
                },
                &words,
            ),
            // A submit not sent is a cancelled one, whose `postSubmit` the form still runs
            // (XFA 3.3 page 389, ADR 2764).
            viewer_host::Sending::Refuse(why) => {
                viewer_host::tell!(
                    "{}",
                    viewer_host::policy::submission_note(&submission, Some(&why))
                );
                self.dispatch(Command::Unanswered { document });
            }
        }
    }

    /// What a conversion's thread calls when it has something to say: this loop, woken.
    pub(crate) fn conversion_waker(&self) -> viewer_host::archiving::Wake {
        self.waker.clone().map(|waker| -> Box<dyn Fn() + Send> {
            Box::new(move || {
                // A loop that has already exited has nobody to wake, and the report it would have
                // said is one nobody is owed.
                let _ = waker.send_event(());
            })
        })
    }

    /// Puts a granted conversion in `quorra-transform-worker`, and says so; a second while one
    /// runs is refused and said, and a missing worker is the card's question (ADRs 1954, 4441,
    /// 4443).
    fn start_archiving(
        &mut self,
        document: viewer_core::DocumentId,
        bytes: pdf_syntax::FileBytes,
        asked: viewer_core::Archiving,
    ) {
        use viewer_host::archiving::NotStarted;
        let wake = self.conversion_waker();
        // The copy goes beside the document it is of, which may not be the one in front by the time
        // its question is answered (ADR 9789).
        let Some(path) = self.path_of(document) else {
            viewer_host::tell!("note: {}", viewer_host::asker::ASKER_GONE);
            return;
        };
        let password = self.kept.lend(document);
        match self
            .converter
            .start(document, path, bytes, asked, password, wake)
        {
            Ok(said) | Err(NotStarted::Busy(said) | NotStarted::NoThread(said)) => {
                viewer_host::tell!("note: {said}");
            }
            Err(NotStarted::Refused(lines)) => {
                for line in lines {
                    viewer_host::tell!("note: {line}");
                }
            }
            Err(NotStarted::WorkerMissing(question)) if self.asked.is_some() => viewer_host::tell!(
                "note: nothing was converted: {} — and another question was already waiting \
                 for your answer",
                question.reasons
            ),
            Err(NotStarted::WorkerMissing(question)) => {
                self.put_a_question(crate::app::Pending::Unconfined, &question);
            }
        }
    }

    /// Shift+Escape: the conversion running is stopped and nothing written; with none running the
    /// key is Escape's own, the selection cleared (ADR 4442).
    pub(crate) fn stop_archiving(&mut self) {
        match self.converter.stop() {
            Some(said) => viewer_host::tell!("note: {said}"),
            None if self.cleaner.stop() => {}
            None => self.dispatch(Command::Select(viewer_core::Selection::None)),
        }
    }

    /// Puts the request on a `submit-form` thread of its own, and says where it went.
    ///
    /// The thread wakes this loop when the answer is in, which is what `user_event` is for; the
    /// answer is taken by [`App::take_the_answers`] there.
    fn send_form(
        &mut self,
        document: viewer_core::DocumentId,
        submission: pdf_model::submission::Submission,
        warned: Option<viewer_host::Warning>,
    ) {
        viewer_host::tell!(
            "{}",
            viewer_host::policy::submission_note(&submission, None)
        );
        let wake = self.waker.clone().map(|waker| -> Box<dyn Fn() + Send> {
            Box::new(move || {
                // A loop that has already exited has nobody to wake, and the answer it would have
                // read is one nobody is owed.
                let _ = waker.send_event(());
            })
        });
        if let Err(sentence) = self.submitter.send(document, submission, warned, wake) {
            viewer_host::tell!("note: {sentence}");
            self.dispatch(Command::Unanswered { document });
        }
    }

    /// Table Annex O.4's `fdf` naming an absolute URI, under the level the menu holds — the one
    /// answer `viewer_host::may_fetch_import` gives (ADR 1527). A refusal is said and supplied as
    /// `None`, so the core says the import declined; a fetch arrives as `Command::Respond` by
    /// document, whichever is in front by then.
    fn fetch_import(
        &mut self,
        wanted: viewer_core::Wanted,
        url: String,
        queue: &mut VecDeque<Command>,
    ) {
        match viewer_host::may_fetch_import(&url, self.restrictions.submissions()) {
            viewer_host::Sending::Send => self.start_fetch(wanted, url, None),
            viewer_host::Sending::Warn(note) => self.start_fetch(wanted, url, Some(note)),
            viewer_host::Sending::Ask(words) => {
                self.put_a_question(crate::app::Pending::Fetch { wanted, url }, &words);
            }
            viewer_host::Sending::Refuse(why) => {
                viewer_host::tell!("{}", viewer_host::fetch_note(&url, Some(&why)));
                queue.push_back(wanted.supplied(None));
            }
        }
    }

    /// The answer to [`Self::fetch_policy`]'s question: a yes fetches the copy, and a `no` fetches
    /// nothing and says so (ADR 1738).
    fn policy_answered(
        &mut self,
        document: viewer_core::DocumentId,
        policy: viewer_host::PublishedPolicy,
        proceed: bool,
    ) {
        if proceed {
            self.start_policy_fetch(document, policy, None);
        } else {
            viewer_host::tell!(
                "{}",
                viewer_host::policy::signature_policy_declined(
                    &policy,
                    &format!("you answered \"{}\"", viewer_host::restriction::DO_NOT),
                )
            );
        }
    }

    /// A signature policy's published copy, under the level the menu holds — the one answer
    /// `viewer_host::policy::may_fetch_signature_policy` gives (ADR 1738).
    ///
    /// **One question at a time**, because this window has one card: a policy that would be asked
    /// about while another question waits is declined with that reason rather than put in its
    /// place, which would leave the first unanswered and unsaid.
    fn fetch_policy(
        &mut self,
        document: viewer_core::DocumentId,
        policy: viewer_host::PublishedPolicy,
    ) {
        use viewer_host::policy::{
            asked_to_fetch_policy, may_fetch_signature_policy, signature_policy_declined,
        };
        match may_fetch_signature_policy(&policy, self.restrictions.submissions()) {
            viewer_host::Sending::Send => self.start_policy_fetch(document, policy, None),
            viewer_host::Sending::Warn(note) => {
                self.start_policy_fetch(document, policy, Some(note));
            }
            viewer_host::Sending::Ask(_) if self.asked.is_some() => viewer_host::tell!(
                "{}",
                signature_policy_declined(
                    &policy,
                    "another question was already waiting for your answer"
                )
            ),
            viewer_host::Sending::Ask(_) => {
                let words = asked_to_fetch_policy(&policy);
                self.put_a_question(
                    crate::app::Pending::Policy {
                        document,
                        policy: Box::new(policy),
                    },
                    &words,
                );
            }
            viewer_host::Sending::Refuse(why) => {
                viewer_host::tell!("{}", signature_policy_declined(&policy, &why));
            }
        }
    }

    /// Puts a policy's GET on a `fetch-policy` thread of its own, woken and collected as a
    /// submission is.
    fn start_policy_fetch(
        &mut self,
        document: viewer_core::DocumentId,
        policy: viewer_host::PublishedPolicy,
        warned: Option<viewer_host::Warning>,
    ) {
        viewer_host::tell!("{}", viewer_host::policy::policy_fetch_note(&policy));
        let wake = self.waker.clone().map(|waker| -> Box<dyn Fn() + Send> {
            Box::new(move || {
                // A loop that has already exited has nobody to wake.
                let _ = waker.send_event(());
            })
        });
        if let Err(sentence) = self.submitter.fetch_policy(document, policy, warned, wake) {
            viewer_host::tell!("note: {sentence}");
        }
    }

    /// The European Union's trusted lists, fetched into the directory the reader named under the
    /// level the menu holds — `viewer_host::trusted_list_fetch::may_fetch_trusted_lists`'s one
    /// answer (ADR 2886).
    ///
    /// **One question at a time**, for [`Self::fetch_policy`]'s reason.
    /// `viewer_host::WindowAct::SignedRevision`: the next of the front document's signatures, its
    /// signed revision opened in a tab of its own titled with the signature
    /// (`doc/questions/A1198`, ADR 3992) — the other three windows' `show_signed_revision`.
    pub(crate) fn show_signed_revision(&mut self) {
        let Answer::Signatures(signatures) = self.viewer.query(Query::Signatures) else {
            viewer_host::tell!(
                "note: no document is open, so there is no signature to show as signed"
            );
            return;
        };
        if signatures.is_empty() {
            viewer_host::tell!(
                "note: this document carries no signature, so there is no revision to show as \
                 signed"
            );
            return;
        }
        let index = self.signed_shown.checked_rem(signatures.len()).unwrap_or(0);
        self.signed_shown = index.saturating_add(1);
        self.show_as_signed(index);
    }

    /// The document in front as the signature at `place` signed it, in a tab of its own beside it
    /// (ADR 10906) — the other three windows' `show_as_signed`.
    pub(crate) fn show_as_signed(&mut self, place: usize) {
        let Answer::Signatures(signatures) = self.viewer.query(Query::Signatures) else {
            return;
        };
        let Some(signature) = signatures.get(place) else {
            return;
        };
        let of = self.documents.focused();
        let (title, fits) = viewer_host::documents::as_signed(&self.viewer, of, place);
        let named = viewer_host::Named::signed_revision(
            &self.path,
            title.as_deref().unwrap_or(signature),
            fits,
        );
        viewer_host::tell!(
            "note: opening the document as {signature} signed it, read-only (ISO 32000-2 §12.8.1)"
        );
        self.arrivals.wait_signed(named, None, of, place);
        self.open_the_next();
    }

    /// Shift + R: the focused document's signers' revocation status fetched from the locations
    /// their certificates name, at the level the menu holds (ADRs 4202, 4216).
    pub(crate) fn fetch_revocation(&mut self) {
        use viewer_host::revocation_fetch::{may_fetch_revocation, revocation_locations};
        let document = self.documents.focused();
        let Ok(locations) = revocation_locations(&self.viewer) else {
            viewer_host::tell!(
                "note: revocation: not fetched — {}",
                viewer_host::answering::NOT_ANSWERED_YET
            );
            return;
        };
        let locations = self.issuers.places(document, locations);
        let sending = may_fetch_revocation(&locations, self.restrictions.submissions());
        // The question names what the bound left out itself; a fetch that asks nothing says it
        // here (ADR 8367).
        if matches!(
            sending,
            viewer_host::Sending::Send | viewer_host::Sending::Warn(_)
        ) && let Some(left_out) = locations.left_out()
        {
            viewer_host::tell!("note: {left_out}");
        }
        let locations = locations.urls;
        if matches!(sending, viewer_host::Sending::Refuse(_)) {
            let nowhere = locations.is_empty();
            self.raise(viewer_host::message_line::about::issuers_not_asked(nowhere));
        }
        match sending {
            viewer_host::Sending::Send => self.start_revocation_fetch(document, locations, None),
            viewer_host::Sending::Warn(note) => {
                self.start_revocation_fetch(document, locations, Some(&note));
            }
            viewer_host::Sending::Ask(_) if self.asked.is_some() => viewer_host::tell!(
                "note: revocation: not fetched — another question was already waiting for your \
                 answer"
            ),
            viewer_host::Sending::Ask(words) => self.put_a_question(
                crate::app::Pending::Revocation {
                    document,
                    locations,
                },
                &words,
            ),
            viewer_host::Sending::Refuse(why) => {
                viewer_host::tell!("note: revocation: not fetched — {why}");
            }
        }
    }

    /// One `fetch-revocation` thread per location, woken and collected as a submission is; the
    /// warning a `warn` level gave goes with the first (ADR 4202).
    fn start_revocation_fetch(
        &mut self,
        document: viewer_core::DocumentId,
        locations: Vec<String>,
        warned: Option<&viewer_host::Warning>,
    ) {
        viewer_host::tell!(
            "note: revocation: fetching {} location(s): {}",
            locations.len(),
            locations.join(", ")
        );
        let mut started = 0_usize;
        for (index, url) in locations.into_iter().enumerate() {
            let wake = self.waker.clone().map(|waker| -> Box<dyn Fn() + Send> {
                Box::new(move || {
                    // A loop that has already exited has nobody to wake.
                    let _ = waker.send_event(());
                })
            });
            let warned = if index == 0 { warned.cloned() } else { None };
            match self.submitter.fetch_revocation(document, url, warned, wake) {
                Ok(()) => started = started.saturating_add(1),
                Err(sentence) => viewer_host::tell!("note: {sentence}"),
            }
        }
        if started > 0 {
            self.issuers.begun(document, started);
            let asking = viewer_host::message_line::about::issuers_asked();
            self.raise_about(document, asking);
        }
    }

    pub(crate) fn fetch_trusted_lists(&mut self) {
        use viewer_host::trusted_list_fetch::{
            may_fetch_trusted_lists, referenced_lists, trusted_lists_declined,
        };
        let directory = self.trusting.trusted_lists.clone();
        let Ok(references) = referenced_lists(&self.viewer) else {
            viewer_host::tell!(
                "{}",
                trusted_lists_declined(viewer_host::answering::NOT_ANSWERED_YET)
            );
            return;
        };
        match may_fetch_trusted_lists(
            directory.as_deref(),
            &references,
            self.restrictions.submissions(),
        ) {
            viewer_host::Sending::Send => self.start_refresh(references, None),
            viewer_host::Sending::Warn(note) => self.start_refresh(references, Some(note)),
            viewer_host::Sending::Ask(_) if self.asked.is_some() => viewer_host::tell!(
                "{}",
                trusted_lists_declined("another question was already waiting for your answer")
            ),
            viewer_host::Sending::Ask(words) => {
                self.put_a_question(crate::app::Pending::TrustedLists { references }, &words);
            }
            viewer_host::Sending::Refuse(why) => {
                viewer_host::tell!("{}", trusted_lists_declined(&why));
            }
        }
    }

    /// The answer to [`Self::fetch_trusted_lists`]' question: a yes fetches, and a `no` fetches
    /// nothing and says the lists held stay (ADR 2886).
    fn trusted_lists_answered(&mut self, references: Vec<String>, proceed: bool) {
        if proceed {
            self.start_refresh(references, None);
        } else {
            viewer_host::tell!(
                "{}",
                viewer_host::trusted_list_fetch::trusted_lists_declined(&format!(
                    "you answered \"{}\"",
                    viewer_host::restriction::DO_NOT
                ))
            );
        }
    }

    /// Puts the refresh on a `fetch-trusted-lists` thread of its own, woken and collected as a
    /// submission is, at this machine's clock.
    fn start_refresh(&mut self, references: Vec<String>, warned: Option<viewer_host::Warning>) {
        if let Some(directory) = &self.trusting.trusted_lists {
            viewer_host::tell!(
                "{}",
                viewer_host::trusted_list_fetch::refresh_note(directory, &references)
            );
        }
        let wake = self.waker.clone().map(|waker| -> Box<dyn Fn() + Send> {
            Box::new(move || {
                // A loop that has already exited has nobody to wake.
                let _ = waker.send_event(());
            })
        });
        if let Err(sentence) = self.refresher.start(
            self.trusting.clone(),
            viewer_host::policy::now(),
            references,
            warned,
            wake,
        ) {
            viewer_host::tell!("{sentence}");
        }
    }

    /// Puts the GET on a `fetch-import` thread of its own, woken and collected as a submission is.
    fn start_fetch(
        &mut self,
        wanted: viewer_core::Wanted,
        url: String,
        warned: Option<viewer_host::Warning>,
    ) {
        viewer_host::tell!("{}", viewer_host::fetch_note(&url, None));
        let wake = self.waker.clone().map(|waker| -> Box<dyn Fn() + Send> {
            Box::new(move || {
                // A loop that has already exited has nobody to wake.
                let _ = waker.send_event(());
            })
        });
        if let Err(sentence) = self.submitter.fetch(wanted, url, warned, wake) {
            viewer_host::tell!("note: {sentence}");
        }
    }

    /// The question [`viewer_host::submit::Reply::Ask`] put, answered: a yes sends the request
    /// again to the reserved addresses it named, a no says so (`doc/questions/A1755`).
    fn reach_answered(&mut self, unreached: viewer_host::submit::Unreached, proceed: bool) {
        let follow_up = unreached.ended();
        if proceed {
            let wake = self.waker.clone().map(|waker| -> Box<dyn Fn() + Send> {
                Box::new(move || {
                    // A loop that has already exited has nobody to wake, and the answer it would
                    // have read is one nobody is owed.
                    let _ = waker.send_event(());
                })
            });
            let Err(sentence) = self.submitter.resend(unreached, wake) else {
                return;
            };
            viewer_host::tell!("note: {sentence}");
        } else {
            viewer_host::tell!(
                "{}",
                unreached.declined(&format!(
                    "you answered \"{}\"",
                    viewer_host::restriction::DO_NOT
                ))
            );
        }
        if let Some(command) = follow_up {
            self.dispatch(command);
        }
    }

    /// Every server's answer that has arrived: imported, opened beside, or said (ADR 1291).
    pub(crate) fn take_the_answers(&mut self) {
        self.look_for_the_made_copy();
        self.look_for_what_was_changed();
        // A conversion's thread wakes this loop the same way, and its report is said here
        // (ADR 1954).
        for arrived in self.converter.collect() {
            match arrived {
                viewer_host::archiving::Arrived::Started(_) => {}
                viewer_host::archiving::Arrived::Said(line)
                | viewer_host::archiving::Arrived::Stopped(line) => {
                    viewer_host::tell!("note: {line}");
                }
                viewer_host::archiving::Arrived::Finished { path, converted } => {
                    viewer_host::tell!(
                        "note: {}",
                        viewer_host::archiving::write_beside(&path, &converted)
                    );
                }
            }
        }
        for returned in self.submitter.collect() {
            let (document, url) = (returned.document, returned.url.clone());
            // A signature policy's copy goes on to the document's validation after the sentence
            // saying what was fetched (ADR 2624), and a submission that brought no form data ends
            // with the `postSubmit` events after the sentence saying how (ADR 2764).
            let follow_up = returned.follow_up();
            let reached = self.issuers.heard(&returned);
            match returned.reply() {
                viewer_host::submit::Reply::Import {
                    answers,
                    format,
                    bytes,
                    note,
                } => {
                    viewer_host::tell!("{note}");
                    self.dispatch(answers.respond(document, url, format, bytes));
                }
                viewer_host::submit::Reply::Document { bytes, note } => {
                    match viewer_host::submit::keep_answer(&bytes) {
                        Ok(path) => {
                            viewer_host::tell!("{note}; kept at {}", path.display());
                            self.arrivals.wait(viewer_host::Named::file(path), false);
                            self.open_the_next();
                        }
                        Err(sentence) => viewer_host::tell!("{note}; {sentence}"),
                    }
                }
                viewer_host::submit::Reply::Say(note) => viewer_host::tell!("{note}"),
                viewer_host::submit::Reply::Ask(unreached) => {
                    let words = unreached.question();
                    self.put_a_question(crate::app::Pending::Reach { unreached }, &words);
                }
            }
            if let Some(command) = follow_up {
                self.dispatch(command);
            }
            if let Some(reached) = reached {
                let name = self.documents.label_of(document);
                let reached = self.issuers.keep(
                    &self.viewer,
                    document,
                    &mut self.remembered,
                    self.look.remember,
                    viewer_host::remembered::seconds(),
                    reached,
                );
                viewer_host::issuers::say(
                    &mut self.messages,
                    &self.signatures.changes,
                    &self.viewer,
                    document,
                    &name,
                    reached,
                );
                self.redraw();
            }
        }
        // The trusted lists' refresh: what became of them said, then the policy read again handed
        // to the core, which words every verdict from it afresh (ADR 2886).
        if let Some(refreshed) = self.refresher.collect() {
            for line in &refreshed.said {
                viewer_host::tell!("{line}");
            }
            self.trust_was_read(refreshed);
        }
    }

    /// Does what one event asks.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per `Event` kind, and the kinds are a closed vocabulary a host must \
answer in full — splitting the match would put the question of which events this window \
answers in two places"
    )]
    fn react(&mut self, event: Event, queue: &mut VecDeque<Command>) {
        // Taken from the event itself, the one way a grant is had (ADR 8958).
        let print_grant = viewer_host::print_submission::PrintGrant::of(&event);
        self.follow_the_files(&event, queue);
        match event {
            // **Neither of these leaves the process**, on ADR 0545's argument: a window that exits
            // has told a person who launched it from a desktop nothing at all, and the two native
            // hosts say the sentence into a status bar and stay up (ADR 0564). The wording is
            // `viewer_host`'s so that the three say one thing.
            Event::Opened { document, pages } => {
                // The core's plan went with the file that was here before this one.
                if let Some(search) = self.search_of(document) {
                    *search = viewer_host::finding::Search::default();
                }
                // A document that arrived under the name this window held out for
                // `/NewWindow true` is a *second* document rather than this one reopened, so it
                // gets a tab of its own before anything else is said about it (ADR 1263).
                if self.opened_in_a_tab_behind(document) {
                    viewer_host::tell!("{}: {pages} page(s)", self.documents.label_of(document));
                    self.arrival_due = true;
                    self.remember_one_behind(document);
                    return;
                }
                let behind = self.opened_beside(document);
                if behind.is_none() {
                    // An embedded file that took the tab comes under no name of its own, and what was
                    // put to the document before it goes as it does for one that does (ADR 10372).
                    self.put_the_keyboard_away();
                    self.keeping.another_file();
                }
                self.let_go_of_the_document();
                viewer_host::tell!("{}: {pages} page(s)", self.title);
                if pages == 0 {
                    let said = viewer_host::no_pages(&self.title);
                    viewer_host::say!("{said}");
                    self.refused.say(said);
                    self.redraw();
                    // No first frame is coming to start the command line's later documents.
                    self.arrival_due = true;
                    return;
                }
                self.expect_a_line(document, queue);
                self.asking.opened();
                // A document opens at the window's levels, so the menu's ticks go back to them
                // too — the core's `Open` forgets the departures (ADR 1145).
                self.restrictions.opened();
                self.report_due.opened();
                self.gather(behind.is_none());
                // The panel's lists, taken on this thread before page one's render is asked for:
                // their own step, so that what they cost the launch is read rather than guessed
                // (review 2309's P06, ADR 6239).
                self.launch.mark("panel lists");
                // A document named behind the first gives the front back once it has its tab, and
                // the next one waiting starts. The first document's own start is its first frame.
                if let Some(front) = behind {
                    self.give_back_the_front(front, queue);
                }
                if document != crate::DOCUMENT {
                    self.arrival_due = true;
                }
            }
            // §7.6.5.1's failed match is said as a document that could not be opened, with the
            // words that supply a key: a chooser for two files is not built (ADR 2822).
            Event::RecipientRequired { document } => {
                let reason = viewer_host::policy::recipient_required();
                let said = match self.arrivals.settle(document) {
                    Some(arriving) => viewer_host::cannot_open(
                        &viewer_host::documents::label(&arriving.named.path),
                        &reason,
                    ),
                    None => viewer_host::cannot_open(&self.title, &reason),
                };
                viewer_host::say!("{said}");
                self.refused.say(said);
                self.redraw();
                self.arrival_due = true;
            }
            Event::OpenFailed { document, reason } => {
                let said = match self.arrivals.settle(document) {
                    Some(arriving) => viewer_host::cannot_open(
                        &viewer_host::documents::label(&arriving.named.path),
                        &reason,
                    ),
                    None => viewer_host::cannot_open(&self.title, &reason),
                };
                viewer_host::say!("{said}");
                self.refused.say(said);
                self.redraw();
                self.arrival_due = true;
            }
            // A card a document raises waits while the window presents (ADR 2329).
            Event::PasswordRequired { document } => {
                self.ask_or_hold(crate::presentation::Card::Password { document });
            }
            // A file held for a §12.7.8 named page's password is read and put down again, and the
            // name it was asked under is closed so this window stops holding it (ADR 1335).
            Event::Closed(document) if self.arrivals.is(document) => self.given_up(document),
            // Nor for an undo that passed no edit: this window's viewer holds its own log, so no edit
            // is kept beside it (ADR 10167).
            Event::Closed(document) => {
                self.messages.forget(document);
                self.signatures.changes.stop(document);
            }
            Event::PassedNoEdit { .. } => {}
            Event::HeldInPlace { document, by } => {
                let said = viewer_host::past::held(by, &self.viewer.past(document));
                viewer_host::say!("{said}");
                self.refused.say(said);
                self.redraw();
            }
            Event::PageChanged {
                document,
                index,
                label,
                of,
                section,
            } => {
                let caption = viewer_host::documents::caption(
                    index,
                    label.as_deref(),
                    of,
                    section.as_deref(),
                );
                self.page_changed(document, caption);
                self.remember_the_page(document, index);
            }
            Event::NeedsRender(request) => {
                // Page one's display list arriving is the launch milestone between
                // `document joined` and the first frame: interpretation, which the trace
                // behind `doc/todo/44` showed as seven unnamed seconds on a 58 009-command
                // page. Every request after the first is the steady state, and the method
                // keeps only the first (ADR 0332).
                self.launch.interpreted(request.list.commands().len());
                // **Held by page rather than replacing what came before**, because Table 29's
                // arrangement asks for one render per page on the screen and they arrive one
                // after another. In page order, which is the order they arrive in and the order
                // `viewer_core::layout` places them; a second request for a page already held is
                // that page at a new placement and replaces it.
                self.unacknowledged.push(request.token);
                // A page of a tab behind the front goes with that tab, which is where it is drawn
                // from when the tab comes back (ADR 1275).
                let front = request.document == self.documents.focused();
                let held = if front {
                    Some(&mut self.requests)
                } else {
                    self.documents
                        .parked_mut(request.document)
                        .map(|parked| &mut parked.requests)
                };
                if let Some(held) = held {
                    match held.binary_search_by_key(&request.page, |held| held.page) {
                        Ok(at) => held[at] = request.clone(),
                        Err(at) => held.insert(at, request.clone()),
                    }
                }
                if !front {
                    return;
                }
                // §12.4.4: the page a transition moves *to* is the one whose list has just
                // arrived, so this is where one that was armed can be drawn.
                if let Some(transition) = self.arming.take() {
                    self.begin_transition(&request, transition);
                }
                self.redraw();
            }
            Event::Damage(_) => self.redraw(),
            // §12.6.4.8: resolved against this document's own location where the action left it
            // partial, then declined or opened by the one policy every window shares — so a host
            // that does open links, or `doc/todo/38`'s ask and warn levels, is a change in
            // `viewer_host::policy` and not in four `println!`s (ADR 1079).
            Event::OpenUri { document, uri } => {
                let uri = viewer_host::resolve_uri(Some(&self.path), &uri);
                match viewer_host::link(&uri, self.restrictions.links()) {
                    viewer_host::Link::Say(note) => viewer_host::tell!("{}", crate::said(&note)),
                    viewer_host::Link::Ask(words) => {
                        self.put_a_question(crate::app::Pending::Link { document, uri }, &words);
                    }
                }
            }
            // §12.7.6.2: the policy is `viewer_host::policy::may_submit`'s and not this
            // window's, so that a host with a network — or `doc/todo/38`'s ask and warn levels —
            // is a change in one place (ADR 1062). What this arm owns is saying it out loud.
            Event::Submit {
                document,
                submission,
            } => self.submit(document, *submission),
            // Three of the five purposes are asked at one of four levels and §12.7.6.4's own
            // file is not, and the difference is what each does: an import puts another file's
            // *values* into the document being read, while a remote go-to, a thread in another
            // file and a named page each make this program parse a second PDF — which is the act
            // a person may want to be asked about (ADRs 1227, 1239).
            //
            // An import named by an absolute URI is fetched rather than read, under the level a
            // submission is sent at (ADR 1527).
            Event::NeedsFile {
                document,
                purpose,
                name,
                beside,
                number,
            } => {
                let wanted = viewer_core::Wanted {
                    document,
                    purpose,
                    number,
                };
                if viewer_host::under_remote_documents(purpose) {
                    self.remote(wanted, &name, beside, queue);
                    return;
                }
                if purpose == Purpose::ImportData && viewer_host::import_is_fetched(&name) {
                    self.fetch_import(wanted, name, queue);
                    return;
                }
                // §12.7.6.4's file, at the level this window holds (ADR 3991).
                match viewer_host::policy::importing(
                    purpose,
                    &name,
                    self.restrictions.import_data(),
                ) {
                    viewer_host::Importing::Read(warned) => {
                        if let Some(warned) = warned {
                            viewer_host::tell!("note: {warned}");
                        }
                        let bytes = self.supply(document, purpose, &name);
                        queue.push_back(wanted.supplied(bytes));
                    }
                    viewer_host::Importing::Ask(question) => self.put_a_question(
                        crate::app::Pending::Import {
                            wanted,
                            name: name.clone(),
                        },
                        &question,
                    ),
                    viewer_host::Importing::Refuse(why) => {
                        viewer_host::tell!("note: {why}");
                        queue.push_back(wanted.supplied(None));
                    }
                }
            }
            // §12.8.3.4.4's policy, whose published copy is fetched under the same level a form is
            // sent at, and opened beside only where it is the copy the signer signed (ADR 1738).
            Event::SignaturePoliciesPublished { document, policies } => {
                for policy in policies {
                    self.fetch_policy(document, policy);
                }
            }
            // §12.4.4: the frames of it are drawn — by this host, because a transition is an
            // animation over wall time and `viewer-core` has no clock (rule 3). What arrives here
            // is the *shape* of what to draw; when to draw it is this window's, and a window that
            // is not presenting shows the page, which is the transition's own end state. ADR 0230.
            Event::Transition { transition, .. } => self.arm_transition(transition),
            // Rule 2 in one arm: the core produced the bytes and the host owns the filesystem.
            // Written beside the document with `.edited.pdf` appended rather than over it,
            // because overwriting somebody's file is a decision this program has not been given.
            Event::Extracted {
                document,
                asked,
                name,
                bytes,
                fragment,
            } => self.extracted(document, asked, &name, bytes, fragment),
            // The mark comes off when the bytes are on disk, which only this side knows (ADR 8415).
            Event::Saved {
                document,
                save,
                bytes,
            } => {
                if self.write_saved(document, &bytes) {
                    queue.push_back(Command::Written { document, save });
                }
            }
            Event::Appended {
                document,
                save,
                update,
            } => {
                if self.write_appended(document, &update) {
                    queue.push_back(Command::Written { document, save });
                }
            }
            // ADR 4219's offer, put on the question card: its default answer, the copy under the
            // document's own handler, is the card's "go ahead". The copy under new passwords needs
            // four typed entries a yes/no card has no room for, and the card says where it is.
            Event::FreshCopyOffered {
                document,
                refusal,
                carried,
            } => self.offer_fresh_copy(document, &refusal, carried),
            Event::FreshCopy {
                document,
                save,
                bytes,
            } => {
                if self.write_fresh_copy(document, &bytes) {
                    queue.push_back(Command::Written { document, save });
                }
            }
            // The title is marked, and a close asks first (`App::may_close`).
            Event::Dirty { document, dirty } if document != self.documents.focused() => {
                if let Some(showing) = self.documents.parked_mut(document) {
                    showing.dirty = dirty;
                }
            }
            Event::Dirty { dirty, .. } => {
                self.dirty = dirty;
                self.retitle();
                if dirty {
                    viewer_host::tell!("note: this document has unsaved changes");
                    self.say_what_stands();
                }
            }
            Event::Reported {
                document, notes, ..
            } if self.is_only_the_first_step(document, &notes) => {}
            Event::Reported { page, notes, .. } => {
                for note in &notes {
                    viewer_host::trace_line!("note: {}", crate::said(note));
                }
                self.say_what_was_reported(page, &notes);
                self.retitle();
            }
            Event::Refused {
                document,
                operation,
                notes,
            } => {
                // A copy that may not be made is over: the next save is not one of it.
                if operation == pdf_model::restriction::Operation::Save {
                    self.copy_place(document);
                }
                Self::say_refused(&notes);
                self.raise(viewer_host::message_line::about::not_allowed(&notes));
            }
            // The other two of `CLAUDE.md`'s four levels (ADR 0814). *Warn* is a sentence after an
            // edit that went ahead. *Ask* is the question this window puts, on a card of its own
            // (ADR 1145).
            Event::Warned { notes, .. } => {
                viewer_host::tell!("note: {}", viewer_host::warned(&notes));
                self.raise(viewer_host::message_line::about::done_anyway(&notes));
            }
            Event::ListOpens {
                document, field, ..
            } => {
                // The list is drawn over the page in front, so its own document comes there first.
                if document != self.documents.focused() {
                    self.show_document(document);
                }
                self.list_opens(field, queue);
            }
            // The grant. The window shows it — §12.5.3's bit 3, §8.11.4.5's `Print` event and
            // §12.5.6.22's sheet are already in force on every page it draws, which is RFC 0004
            // §6's preview — and opens its print panel over it (ADR 8998).
            Event::Printing {
                document,
                pages,
                fidelity,
                ..
            } => {
                self.printing = true;
                // A print that waited may find another tab chosen since. The job shows its own
                // document, and that tab comes to the front after it (ADR 10375).
                if document != self.documents.focused() {
                    self.bring_to_front(document, queue);
                }
                // §7.6.4.2's Table 22 bit 12, said in the window that shows what would print for
                // the same reason the two that print say it: the three are level in what they
                // *show* (ADR 1190), and a reader looking at a preview of a job the document
                // wants degraded should be told so here too (ADR 1203).
                if let Some(note) = viewer_host::printing::destination_refused(fidelity) {
                    viewer_host::tell!("note: {note}");
                }
                viewer_host::tell!(
                    "note: showing what would print, over {pages} page(s); press the key again to \
                     stop"
                );
                if let Some(grant) = print_grant {
                    self.open_the_print_panel(grant, document, pages);
                }
            }
            // Table 22's bit 11 granted: the conversion runs on a thread of its own, which wakes
            // this loop when its report is in (ADR 1954).
            Event::Archiving {
                document,
                bytes,
                asked,
            } => self.start_archiving(document, bytes, asked),
            Event::Copied {
                logical,
                page_order,
                ..
            } => self.copied(logical, &page_order),
            Event::Asking {
                document,
                operation,
                notes,
                number,
            } => {
                if operation == pdf_model::restriction::Operation::Process {
                    self.arrivals.asked_about(document);
                }
                let words = if operation == pdf_model::restriction::Operation::BreakCertification {
                    let facts = self.viewer.facts(document);
                    viewer_host::message_line::about::before_a_certification_breaks(facts.as_ref())
                } else {
                    viewer_host::asked(operation, &notes)
                };
                self.put_a_question(
                    crate::app::Pending::Restricted {
                        document,
                        operation,
                        number,
                    },
                    &words,
                );
            }
            // RFC 0008 section 6.3's one question per document, on the same card (ADR 1616).
            Event::AskingToRunScripts {
                document,
                script,
                first_line,
                number,
            } => {
                let words = viewer_host::asked_to_run_scripts(&script, &first_line);
                self.put_a_question(crate::app::Pending::Scripts { document, number }, &words);
            }
            // RFC 0008 section 4.2's `app.alert` and `app.response`, on the same card, with the
            // keys for the buttons the script asked for or an entry holding its default, and
            // titled with the document that asks (ADR 1628).
            Event::ScriptAsking {
                document,
                question,
                number,
            } => {
                self.ask_or_hold(crate::presentation::Card::Script {
                    document,
                    question,
                    number,
                });
            }
            // The question's wait ran out and the runner answered it as a closed dialogue does, so
            // the card it is on comes down and a key pressed at it afterwards answers nothing (ADR
            // 1643).
            // `app.beep`: winit has no sound, so the window says which was asked for and that none
            // was played — never silence (ADR 1702).
            Event::Beep { document, sound } => viewer_host::tell!(
                "note: {}",
                viewer_host::script_timers::unplayed(
                    &self.documents.label_of(document),
                    sound,
                    "this window has no system sound to play"
                )
            ),
            // `console.show`, `hide` and `clear`: this window's console is its log, so the request
            // is said by name (ADR 1771).
            Event::Console { document, request } => viewer_host::tell!(
                "note: {}",
                viewer_host::script_timers::console(&self.documents.label_of(document), request)
            ),
            // §13.2.4.2's clip, a movie's or a sound's file, under `--media-files=`: handed to this
            // machine's player through the desktop portal, asked, or declined (ADR 3201).
            Event::Media {
                document,
                content_type,
                media,
                sound,
            } => self.media(
                document,
                content_type.as_deref(),
                media,
                sound.map(|sound| *sound),
            ),
            // §12.6.4.14's stop, pause or resume, performed by the player that holds the
            // association, or its "there is no effect" said (ADR 3433).
            Event::OperateMedia {
                document,
                annotation,
                operation,
            } => self.operate_media(document, annotation, operation),
            // §13.4's poster retrieved from the movie file, decoded beside the window (ADR 3609).
            Event::Poster {
                document,
                annotation,
                movie,
                fit,
                quarter_turns,
            } => self.ask_for_the_poster(viewer_host::video::poster::Asked {
                document,
                annotation,
                movie,
                fit,
                quarter_turns,
            }),
            // Withdrawn while held, it leaves the hold and is said withdrawn as one on the card is
            // (ADR 2329).
            Event::ScriptQuestionWithdrawn { document } => {
                self.held.withdraw_script(document);
                if matches!(
                    &self.asked,
                    Some(crate::app::Pending::Script { document: asked, .. }) if *asked == document
                ) {
                    self.asked = None;
                    self.script_wait = None;
                    self.question.answered();
                    self.redraw();
                }
                viewer_host::tell!(
                    "note: {}",
                    viewer_host::script_asks::withdrawn(&self.documents.label_of(document))
                );
            }
            // The files moved — attached, detached, or another page's now in view — so the copies
            // taken when the document came to the front are stale. Read again, and only these; one
            // of a tab behind is read when the tab comes back.
            Event::AttachmentsChanged { document } => {
                if document == self.documents.focused() {
                    self.take_the_files();
                    self.redraw();
                }
            }
            // Each list names pages by where they stood.
            Event::PagesRearranged { document } => {
                if document == self.documents.focused() {
                    self.take_the_lists();
                    self.redraw();
                }
            }
            // The layers are asked for as the panel is drawn, so a drawing is all it takes.
            Event::LayersChanged { document } => {
                if document == self.documents.focused() {
                    self.redraw();
                }
            }
            Event::Searched {
                document,
                found,
                remaining,
                wrapped,
            } => self.searched(document, found.as_ref(), remaining, wrapped),
        }
    }
}

impl App {
    /// §12.4.2's caption for the page now showing, which is the window's title bar.
    ///
    /// "Page labels and page indices need not coincide". Where the document states a label it is
    /// what a reader is meant to see — a page of front matter is *iv*, not page four — so the
    /// index is shown beside it rather than instead of it, because a title saying only `iv`
    /// cannot say `of 320`. §12.3.3's outline is a table of contents, so the item covering this
    /// page is the section a reader is in: after the page number rather than before it, because
    /// it is context for a position rather than the position itself. A turn of a document behind the
    /// front, whose command waited for a page being read, is its own tab's caption.
    fn page_changed(&mut self, document: viewer_core::DocumentId, caption: String) {
        if document == self.documents.focused() {
            self.caption = caption;
            self.retitle();
        } else if let Some(parked) = self.documents.parked_mut(document) {
            parked.caption = caption;
        }
    }

    /// §7.6.4.1: a processor tries the default user password and then prompts.
    ///
    /// **This used to write to `stderr`, read `stdin` and call `std::process::exit(1)` when there
    /// was no terminal**, which is the one place in this program that answered a document on a
    /// file descriptor and the only one that left the process for want of one. §7.6.4.1's NOTE 2
    /// describes the processor that genuinely cannot ask — "non-interactive PDF readers that do
    /// not have a person running them such as printing off-line or on a server" — and a window on
    /// a screen is not one of them whatever it was launched from, so a desktop launcher could not
    /// open an encrypted document at all. What replaces it is a modal card this host draws for
    /// itself, `viewer_ui::chrome::PasswordCard`, which is the tier-2 counterpart of
    /// `viewer-gtk`'s `gtk4::PasswordEntry` and `viewer-qt`'s `QLineEdit`.
    ///
    /// The *policy* is [`viewer_host::password`]'s and is shared with those two: how many attempts,
    /// what to say when they are used up, and that an empty entry is a decline.
    pub(crate) fn ask_again(&mut self, document: viewer_core::DocumentId) {
        if !viewer_host::documents::may_ask_about(&mut self.arrivals, document, crate::DOCUMENT) {
            viewer_host::tell!("note: {}", viewer_host::documents::not_asked(document));
            return;
        }
        self.locked = Some(document);
        // A document on its way to a tab of its own counts its own prompts, because the count in
        // this window's fields is the one in front's.
        let (asked, about) = match self.arrivals.named_mut(document) {
            Some(arriving) => (
                arriving.asking.required(),
                viewer_host::documents::label(&arriving.named.path),
            ),
            None => (self.asking.required(), self.title.clone()),
        };
        // Exhaustive over `Ask` on purpose: a case added to `viewer-host` fails to compile in all
        // three hosts, which is what holds the level-hosts decision up (ADR 0526's shape).
        match asked {
            viewer_host::Ask::Prompt { attempt, of } => {
                self.cards.put_up();
                self.password
                    .ask(viewer_host::password::prompt(&about, attempt, of));
                self.redraw();
            }
            viewer_host::Ask::Exhausted => {
                viewer_host::tell!("note: {}", viewer_host::password::EXHAUSTED);
                self.cancelled(document);
                self.redraw();
            }
        }
    }

    /// A key press while §7.6.4.1's card has the keyboard.
    ///
    /// Every key is taken, which is what *modal* means here and is stronger than the find bar's
    /// version of the same rule: the document behind this card is **not open**, so a key that
    /// turned a page would be turning a page that does not exist. Escape and an empty Enter are
    /// the same fact about the person, and [`viewer_host::password::supplied`] is where that is
    /// decided rather than here.
    pub(crate) fn password_key(&mut self, key: &winit::keyboard::Key<&str>) {
        use winit::keyboard::{Key, NamedKey};
        match key {
            Key::Named(NamedKey::Escape) => {
                // Discards what was typed and then answers, so that Escape and an empty Enter
                // reach `viewer_host::password::supplied` by the same route and one place decides
                // what a decline means. The same answer a `QDialog` dismissed with Escape gives in
                // `viewer-qt`.
                self.password.clear();
                self.password_answered();
            }
            Key::Named(NamedKey::Enter) => self.password_answered(),
            Key::Named(NamedKey::Backspace) => {
                self.password.backspace();
                self.redraw();
            }
            Key::Named(NamedKey::Space) => {
                self.password.typed(" ");
                self.redraw();
            }
            Key::Character(text) if !text.is_empty() => {
                self.password.typed(text);
                self.redraw();
            }
            // A key with no character and no meaning here. Taken anyway, for the reason above.
            _ => {}
        }
    }

    /// `CLAUDE.md`'s *ask* level: the two keys that answer the question, and nothing else.
    ///
    /// Every key is taken, which is what *modal* means here and is [`App::password_key`]'s rule
    /// one clause over: the core is holding an operation until this is answered, so a key that
    /// turned a page would leave a person reading somewhere else with an unanswered question
    /// behind them. Escape is the decline, which is what a dismissed dialogue means in the other
    /// two windows and in `pdf-transform`'s pipe.
    pub(crate) fn question_key(&mut self, key: &winit::keyboard::Key<&str>) {
        use winit::keyboard::{Key, NamedKey};
        if matches!(self.asked, Some(crate::app::Pending::Script { .. })) {
            self.script_question_key(key);
            return;
        }
        match key {
            Key::Named(NamedKey::Enter) => self.question_answered(true),
            Key::Named(NamedKey::Escape) => self.question_answered(false),
            Key::Character(typed) if typed.eq_ignore_ascii_case("c") => {
                self.question_answered_instead();
            }
            // A key with no meaning here. Taken anyway, for the reason above.
            _ => {}
        }
    }

    /// What the person answered, on its way to the viewer that is holding the operation.
    ///
    /// The decline is said out loud because `viewer-core` says nothing at all on a `no` —
    /// deliberately (ADR 0814) — and a person is still owed the fact that what they asked for did
    /// not happen. Taking the question rather than reading it is what makes a card answered twice
    /// answer once.
    pub(crate) fn question_answered(&mut self, proceed: bool) {
        self.question.answered();
        self.redraw();
        let Some(about) = self.asked.take() else {
            return;
        };
        // The preview standing is one document's, so an act that would bring another to the front
        // waits for it to end (ADRs 4363, 9789).
        if self.printing && about.takes_the_front(proceed) {
            viewer_host::tell!("note: {}", viewer_host::printing::HELD);
            self.answered_during_the_print.push_back((about, proceed));
            return;
        }
        self.carry_out(about, proceed);
    }

    /// The third key of a question that has one: what it is about is left undone, and a copy without
    /// signatures is to be worked on (ADR 11520).
    fn question_answered_instead(&mut self) {
        let asked = self
            .asked
            .take_if(|about| about.answers().instead.is_some());
        let Some(crate::app::Pending::Restricted {
            document, number, ..
        }) = asked
        else {
            return;
        };
        self.question.answered();
        self.redraw();
        let leave = Command::Answer {
            document,
            proceed: false,
        };
        self.dispatch(leave.in_answer_to(number));
        if self.documents.focused() == document {
            self.ask_for_a_copy(Some(viewer_host::clean::Copying::Unsigned));
        } else {
            viewer_host::tell!("note: {}", viewer_host::asker::ASKER_GONE);
        }
    }

    /// The answers a standing print held back, in the order they were given, once it has ended;
    /// one that starts a print of its own keeps the rest waiting (ADR 9789).
    pub(crate) fn answer_what_waited_for_the_print(&mut self) {
        while !self.printing {
            let Some((about, proceed)) = self.answered_during_the_print.pop_front() else {
                return;
            };
            self.carry_out(about, proceed);
        }
    }

    /// What an answer does, by what was asked.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per question this window asks, the exhaustive match that keeps a \
                  subject from being answered by another's branch"
    )]
    fn carry_out(&mut self, about: crate::app::Pending, proceed: bool) {
        match about {
            // §O.2.1: the act is this host's own, so the answer decides whether the file opens
            // at all (ADR 1331).
            crate::app::Pending::Embedded {
                document,
                name,
                bytes,
                fragment,
            } => {
                if proceed {
                    self.open_embedded(document, &name, bytes, fragment);
                } else {
                    viewer_host::tell!("note: {}", viewer_host::embedded_declined(&name));
                }
            }
            crate::app::Pending::Restricted {
                document,
                operation,
                number,
            } => {
                let said = if proceed {
                    viewer_host::went_ahead(operation)
                } else {
                    viewer_host::declined(operation)
                };
                viewer_host::tell!("note: {said}");
                // A print's preview and its job are of the document in front, so the one whose
                // print this may grant is there before it does (ADR 9789).
                if viewer_host::native_window::prints(operation, proceed)
                    && self.documents.focused() != document
                    && self.is_open(document)
                {
                    self.show_document(document);
                }
                self.dispatch(Command::Answer { document, proceed }.in_answer_to(number));
                // §12.11.6's `no` puts the document down unopened, so one on its way to a tab
                // never arrives and the next may start.
                if !proceed && operation == pdf_model::restriction::Operation::Process {
                    self.given_up(document);
                }
            }
            // §12.6.4.8: the act is this host's own rather than an edit the core is holding, so
            // what the answer decides is whether the URI reaches `xdg-open` (ADR 1155).
            crate::app::Pending::Link { uri, .. } => {
                viewer_host::tell!("{}", viewer_host::answered(&uri, proceed));
            }
            // RFC 0008 section 6.3: the viewer holds the document's scripts, so the answer goes to
            // it whichever document is in front (ADR 1616).
            crate::app::Pending::Scripts { document, number } => {
                viewer_host::tell!("note: {}", viewer_host::scripts_answered(proceed));
                let answer = Command::AnswerScripts { document, proceed };
                self.dispatch(answer.in_answer_to(number));
            }
            // A script's question answered other than by its own keys — which is a yes or a no
            // and nothing finer: the affirming button or what is typed, or a closed dialogue's
            // answer (ADR 1628).
            crate::app::Pending::Script {
                document,
                question,
                number,
            } => {
                self.script_answered_by_the_card(document, &question, number, proceed);
            }
            // §12.7.6.2: the act is this host's own, so the answer decides whether the request
            // leaves this machine at all (ADR 1291).
            crate::app::Pending::Submit {
                document,
                submission,
            } => {
                if proceed {
                    self.send_form(document, *submission, None);
                } else {
                    viewer_host::tell!(
                        "{}",
                        viewer_host::policy::submission_note(
                            &submission,
                            Some(&format!(
                                "you answered \"{}\"",
                                viewer_host::restriction::DO_NOT
                            )),
                        )
                    );
                    self.dispatch(Command::Unanswered { document });
                }
            }
            crate::app::Pending::Policy { document, policy } => {
                self.policy_answered(document, *policy, proceed);
            }
            // A reserved address: a yes sends it to the addresses named, a no says so and ends a
            // submission as a cancelled one (`doc/questions/A1755`).
            crate::app::Pending::Reach { unreached } => self.reach_answered(*unreached, proceed),
            crate::app::Pending::TrustedLists { references } => {
                self.trusted_lists_answered(references, proceed);
            }
            // A yes fetches every location the question named, and a `no` none (ADR 4216).
            crate::app::Pending::FreshCopy { document } => {
                if proceed {
                    self.dispatch(Command::SaveFreshCopy {
                        document,
                        protection: viewer_core::CopyProtection::Carried,
                    });
                } else {
                    viewer_host::tell!(
                        "note: no copy was written, and the document's changes are not saved — \
                         you answered \"{}\"",
                        viewer_host::restriction::DO_NOT
                    );
                }
            }
            crate::app::Pending::Revocation {
                document,
                locations,
            } => {
                if proceed {
                    self.start_revocation_fetch(document, locations, None);
                } else {
                    viewer_host::tell!(
                        "note: revocation: not fetched — you answered \"{}\"",
                        viewer_host::Subject::Revocation.answers().no
                    );
                }
            }
            // Table Annex O.4's `fdf` from a server: a `no` fetches nothing, and the core is told
            // so the import says it declined (ADR 1527).
            crate::app::Pending::Fetch { wanted, url } => {
                if proceed {
                    self.start_fetch(wanted, url, None);
                } else {
                    viewer_host::tell!(
                        "{}",
                        viewer_host::fetch_note(
                            &url,
                            Some(&format!(
                                "you answered \"{}\"",
                                viewer_host::restriction::DO_NOT
                            ))
                        )
                    );
                    self.dispatch(wanted.supplied(None));
                }
            }
            crate::app::Pending::RemoteDocument { wanted, name, path } => {
                self.remote_answered(wanted, &name, &path, proceed);
            }
            crate::app::Pending::LaunchedDocument { name, path, .. } => {
                Self::launch_answered(&name, &path, proceed);
            }
            // The conversion is this window's own act, so the answer decides whether it runs here
            // at all (ADR 4443).
            crate::app::Pending::Close {
                closing, document, ..
            } => {
                self.close_answered(closing, document, proceed);
            }
            crate::app::Pending::Unconfined => {
                let wake = self.conversion_waker();
                viewer_host::tell!("note: {}", self.converter.answer_unconfined(proceed, wake));
            }
            // §12.7.6.4's file and Table 29's full screen, the two acts ADR 3991 gave levels to.
            about @ (crate::app::Pending::Import { .. }
            | crate::app::Pending::FullScreen { .. }) => {
                self.acted(about, proceed);
            }
            // Clause 13: handing a clip to this machine's player is the host's own act, so the
            // answer decides whether it is handed over at all (ADR 3201).
            crate::app::Pending::Media {
                id,
                document,
                handed,
            } => self.media_answered(id, &document, handed, proceed),
        }
    }

    /// The person's answer about one of the two acts ADR 3991 gave levels to.
    fn acted(&mut self, about: crate::app::Pending, proceed: bool) {
        match about {
            // §12.7.6.4: a `no` reads nothing and the core says the import declined.
            crate::app::Pending::Import { wanted, name } => {
                let bytes = if !proceed {
                    viewer_host::tell!("note: {}", viewer_host::policy::import_declined(&name));
                    None
                } else if self.is_open(wanted.document) {
                    self.supply(wanted.document, wanted.purpose, &name)
                } else {
                    viewer_host::tell!("note: {}", viewer_host::policy::asker_closed(&name));
                    None
                };
                self.dispatch(wanted.supplied(bytes));
            }
            // Table 29: a `yes` presents the document full screen as its catalog asked, in front
            // because it is the page being looked at (ADR 9742).
            crate::app::Pending::FullScreen { document } => {
                if !proceed {
                    viewer_host::tell!("note: {}", viewer_host::policy::full_screen_declined());
                } else if self.is_open(document) {
                    self.show_document(document);
                    self.presenting.enter();
                    self.begin_presentation();
                } else {
                    viewer_host::tell!("note: {}", viewer_host::policy::PRESENTED_DOCUMENT_CLOSED);
                }
            }
            _ => {}
        }
    }

    /// Clause 13's question answered: a `yes` hands the clip over or plays the sound here, a `no`
    /// keeps it (ADRs 3201, 3301).
    fn media_answered(
        &mut self,
        id: viewer_core::DocumentId,
        document: &str,
        handed: viewer_host::Handed,
        proceed: bool,
    ) {
        if !proceed {
            viewer_host::tell!(
                "note: {}",
                viewer_host::policy::media_declined(document, &handed)
            );
            return;
        }
        match handed {
            viewer_host::Handed::Here { name, sound } => {
                self.play(id, document, &name, sound, None);
            }
            handed => viewer_host::tell!(
                "note: {}",
                viewer_host::hand_over_media(document, &handed, None)
            ),
        }
    }

    /// §13.3's sound, played in this window: handed to the player, which is made here at the first
    /// sound with its thread, and which starts the media worker and the sound helper on that thread
    /// (ADRs 3301, 3317). This window links no audio library; the helper program does.
    fn play(
        &mut self,
        id: viewer_core::DocumentId,
        document: &str,
        name: &str,
        sound: viewer_core::SoundData,
        note: Option<&viewer_host::Said>,
    ) {
        self.handed_on = false;
        let named = pdf_model::quoting::quoted(name);
        // A clip with pictures shows them here and sounds its sound through the same player as
        // any other (ADR 3538); its sound and its pictures start together.
        let shown =
            viewer_host::video::Shown::of(id, format!("{document}: the clip {named}"), &sound);
        let player = self.player.get_or_insert_with(|| {
            let waker = self.waker.clone();
            viewer_host::sound::Player::new(
                Box::new(viewer_host::sound::helper::open),
                Box::new(move || {
                    if let Some(waker) = &waker {
                        let _ = waker.send_event(());
                    }
                }),
            )
        });
        player.play(viewer_host::sound::Played {
            document: id,
            label: format!("{document}: the sound {named}"),
            sound,
        });
        if let Some(note) = note {
            viewer_host::tell!("note: {document}: the sound {named} {note}");
        }
        if let Some(shown) = shown {
            // The pictures follow the sound just handed over (ADR 3555).
            let sound = self
                .player
                .as_ref()
                .map(viewer_host::sound::Player::listening);
            self.start_the_pictures(shown, sound);
        }
    }

    /// §12.6.4.14's stop, pause or resume of the rendition associated with `annotation`, handed to
    /// the player, whose answer comes back through [`Self::take_the_sounds`]; with no player,
    /// nothing is associated and the clause's "there is no effect" is said here (ADR 3433).
    fn operate_media(
        &mut self,
        document: viewer_core::DocumentId,
        annotation: pdf_syntax::ObjectId,
        operation: viewer_core::MediaOperation,
    ) {
        // The clip's pictures answer the operation beside its sound (ADR 3545).
        let pictures = self
            .video
            .as_mut()
            .is_some_and(|video| video.operate(document, annotation, operation));
        if pictures {
            self.show_the_pictures();
        }
        match self.player.as_mut() {
            Some(player) => player.operate(document, annotation, operation),
            None if pictures => {}
            None => viewer_host::tell!(
                "note: {}: {}",
                self.documents.label_of(document),
                viewer_host::sound::unassociated(annotation, operation)
            ),
        }
    }

    /// What the player has said since the last wake: each sentence on the terminal, and the last
    /// one in the title while it holds — a sound sounding, or one refused (ADR 3301).
    pub(crate) fn take_the_sounds(&mut self) {
        let Some(player) = self.player.as_mut() else {
            return;
        };
        let heard = player.heard();
        if heard.is_empty() {
            return;
        }
        let repainted = player.repainted();
        for said in heard {
            viewer_host::tell!("note: {}", said.sentence());
            match said {
                viewer_host::sound::Heard::Ended(_) | viewer_host::sound::Heard::Stopped(_) => {
                    self.sounding = None;
                }
                // Whatever sounds sounds on, and the title that holds still holds (ADR 3433).
                viewer_host::sound::Heard::Unchanged(_) => {}
                holds => self.sounding = Some(holds),
            }
        }
        // Table 294's `/W` 3: the rectangle the sound plays in is painted while it plays (ADR 3407).
        for command in repainted {
            self.dispatch(command);
        }
        self.retitle();
    }

    /// Escape while a sound sounds: the sound stops, and the key goes no further (ADR 3301).
    pub(crate) fn stop_the_sound(&mut self) -> bool {
        let sounding = matches!(
            self.sounding,
            Some(
                viewer_host::sound::Heard::Playing(_)
                    | viewer_host::sound::Heard::Holding(_)
                    | viewer_host::sound::Heard::Paused(_)
            )
        );
        if let (true, Some(player)) = (sounding, self.player.as_mut()) {
            player.stop();
            return true;
        }
        false
    }

    /// Plays the sound held at its start — Table 291's `/A` false — or paused by a rendition
    /// action, and answers whether there was one: the window's resume control (ADRs 3351, 3433).
    pub(crate) fn resume_the_sound(&mut self) -> bool {
        let held = matches!(self.sounding, Some(viewer_host::sound::Heard::Paused(_)));
        if let (true, Some(player)) = (held, self.player.as_mut()) {
            player.resume();
            return true;
        }
        false
    }

    /// What the terminal says of a key or a click refused because a player holds the reader, or
    /// `None` where none does: a synchronous movie — Table 307's `/Synchronous`, "the movie player
    /// shall retain control until the movie is completed or dismissed by the user" (ADR 3853) — or
    /// a synchronous sound — ISO 32000-2 §12.6.4.9's Table 212 `/Synchronous`, "allowing no
    /// further user interaction other than cancelling the sound" (ADR 3343). While either holds,
    /// every key but Escape and every click is refused.
    pub(crate) fn held(&self) -> Option<&'static str> {
        if self
            .video
            .as_ref()
            .is_some_and(viewer_host::video::VideoPlayer::holds_the_reader)
        {
            Some(viewer_host::video::HELD)
        } else if matches!(self.sounding, Some(viewer_host::sound::Heard::Holding(_))) {
            Some(viewer_host::sound::HELD)
        } else if self.press_print.is_some() {
            // The job asks each page of the document in front under print intent, so nothing may
            // turn the page or move the focus until it ends (ADR 4351's reason, ADR 8998).
            Some(viewer_host::printing::HELD)
        } else {
            None
        }
    }

    /// Whether [`Self::held`] holds, saying so on the terminal where `said` — a press, not the
    /// rest of the gesture it began.
    pub(crate) fn refused_while_held(&self, said: bool) -> bool {
        let held = self.held();
        if let (Some(sentence), true) = (held, said) {
            viewer_host::tell!("note: {sentence}");
        }
        held.is_some()
    }

    /// A media clip under the level this window holds, which a person changes in the settings
    /// (ADR 3201).
    fn media(
        &mut self,
        document: viewer_core::DocumentId,
        content_type: Option<&str>,
        media: viewer_core::Media,
        sound: Option<viewer_core::SoundData>,
    ) {
        let label = self.documents.label_of(document);
        let directory = self.directory_of(document);
        let missing = self
            .hearing
            .get_or_insert_with(viewer_host::sound::Hearing::of_a_playing_window)
            .missing()
            .filter(|_| viewer_host::is_a_sound(content_type, sound.is_some()))
            .map(str::to_owned);
        // This window plays a sound holding its own samples itself, at the same level; every
        // other clip is handed to this machine's player (ADRs 3201, 3301) — and a sound too, said,
        // where the window has no helper to play it through (ADR 3417).
        let decided = match &missing {
            Some(missing) => viewer_host::handing_without_helper(
                &label,
                directory.as_deref(),
                content_type,
                media,
                missing,
                self.restrictions.media_files(),
                viewer_host::policy::DESKTOP_PORTAL,
            ),
            None => viewer_host::handing_here(
                &label,
                directory.as_deref(),
                content_type,
                media,
                sound,
                self.restrictions.media_files(),
                viewer_host::policy::DESKTOP_PORTAL,
            ),
        };
        match decided {
            viewer_host::Handing::Hand {
                handed: viewer_host::Handed::Here { name, sound },
                note,
            } => self.play(document, &label, &name, sound, note.as_ref()),
            viewer_host::Handing::Hand { handed, note } => {
                viewer_host::tell!(
                    "note: {}",
                    viewer_host::hand_over_media(&label, &handed, note.as_ref())
                );
                if missing.is_some() {
                    self.handed_on = true;
                    self.retitle();
                }
            }
            viewer_host::Handing::Ask { handed, question } => self.put_a_question(
                crate::app::Pending::Media {
                    id: document,
                    document: label,
                    handed,
                },
                &question,
            ),
            viewer_host::Handing::Refuse(said) => viewer_host::tell!("note: {said}"),
        }
    }

    /// §12.6.4.3's question answered: the act is opening a document in place of this one, so a
    /// `no` supplies nothing and the core says the link declined (ADR 1227).
    fn remote_answered(
        &mut self,
        wanted: viewer_core::Wanted,
        name: &str,
        path: &Path,
        proceed: bool,
    ) {
        if proceed && self.is_open(wanted.document) {
            self.supply_remote(wanted, name, path);
        } else {
            let said = if proceed {
                viewer_host::policy::asker_closed(name)
            } else {
                viewer_host::remote_declined(wanted.purpose, name)
            };
            viewer_host::tell!("note: {said}");
            self.dispatch(wanted.supplied(None));
        }
    }

    /// §12.6.4.6's question answered: handing a file to another program is the host's own act, so
    /// the answer decides whether the document is handed over at all (ADR 2171).
    fn launch_answered(name: &str, path: &Path, proceed: bool) {
        if proceed {
            Self::hand_over(name, path, &viewer_host::policy::handed(name));
        } else {
            viewer_host::tell!(
                "note: {}",
                viewer_host::remote_declined(Purpose::LaunchDocument, name)
            );
        }
    }

    /// §12.6.4.6's launched file once read: where it is not a PDF, what `--launched-documents=`
    /// does with it — a program started never, a document handed over or not (ADR 2171). The bytes
    /// still go to the core, whose sentence says the link opened nothing in this reader.
    fn launched_elsewhere(
        &mut self,
        document: viewer_core::DocumentId,
        name: &str,
        path: &Path,
        read: &[u8],
    ) {
        match viewer_host::policy::launched(
            path,
            name,
            read,
            self.restrictions.launched_documents(),
            viewer_host::URI_HANDLER,
        ) {
            None => {}
            Some(viewer_host::Launched::Program(said) | viewer_host::Launched::Refuse(said)) => {
                viewer_host::tell!("note: {said}");
            }
            Some(viewer_host::Launched::Hand { warning }) => Self::hand_over(
                name,
                path,
                &viewer_host::Said::with(viewer_host::policy::handed(name), warning.as_ref())
                    .into_words(),
            ),
            Some(viewer_host::Launched::Ask(question)) => self.put_a_question(
                crate::app::Pending::LaunchedDocument {
                    document,
                    name: name.to_owned(),
                    path: path.to_owned(),
                },
                &question,
            ),
        }
    }

    /// Hands `path` to this machine's own handler, printing `said` once it is started and the
    /// reason where it could not be.
    fn hand_over(name: &str, path: &Path, said: &str) {
        match viewer_host::policy::hand_over(path) {
            Ok(()) => viewer_host::tell!("note: {}", crate::said(said)),
            Err(error) => viewer_host::tell!(
                "note: {}",
                viewer_host::policy::not_handed(name, &error.to_string())
            ),
        }
    }

    /// §12.6.4.3's file, under the level this window was started at.
    ///
    /// The policy is `viewer_host::remote`'s and not this window's, so a level a reader sets is
    /// a value there rather than three windows' worth of editing — which is ADR 1079's shape and
    /// ADR 1155's, one clause along. What is this window's is where the question goes and where
    /// the sentence is printed (ADR 1227).
    fn remote(
        &mut self,
        wanted: viewer_core::Wanted,
        name: &str,
        beside: bool,
        queue: &mut VecDeque<Command>,
    ) {
        let viewer_core::Wanted {
            document, purpose, ..
        } = wanted;
        match viewer_host::remote(
            self.directory_of(document).as_deref(),
            name,
            self.restrictions.remote_documents(),
            purpose,
            beside,
        ) {
            viewer_host::Remote::Supply { path, note } => {
                let bytes = App::read_remote(purpose, name, &path);
                if bytes.is_some() {
                    if let Some(note) = note {
                        viewer_host::tell!("note: {note}");
                    }
                    if purpose == Purpose::LaunchDocument {
                        self.launched_elsewhere(
                            document,
                            name,
                            &path,
                            bytes.as_deref().unwrap_or_default(),
                        );
                    }
                    self.bring_forward_for(document, purpose);
                    let name = self.arrivals.offer(
                        &mut self.documents,
                        path,
                        bytes.as_deref().unwrap_or_default(),
                        (document, purpose),
                    );
                    queue.push_back(Command::Beside(Some(name)));
                }
                queue.push_back(wanted.supplied(bytes));
            }
            viewer_host::Remote::Ask { path, question } => {
                self.put_a_question(
                    crate::app::Pending::RemoteDocument {
                        wanted,
                        name: name.to_owned(),
                        path,
                    },
                    &question,
                );
            }
            viewer_host::Remote::Refuse(why) => {
                viewer_host::tell!("note: {why}");
                queue.push_back(wanted.supplied(None));
            }
        }
    }

    /// The bytes of a file this window has just been given leave to open.
    fn supply_remote(&mut self, wanted: viewer_core::Wanted, name: &str, path: &Path) {
        let viewer_core::Wanted {
            document, purpose, ..
        } = wanted;
        let bytes = App::read_remote(purpose, name, path);
        if bytes.is_some() {
            self.bring_forward_for(document, purpose);
            // Table 203's `/NewWindow true` opens the destination beside this document rather
            // than in place of it, where this window has a name free for one (ADR 1263).
            self.offer_a_name(
                path,
                bytes.as_deref().unwrap_or_default(),
                (document, purpose),
            );
            if purpose == Purpose::LaunchDocument {
                self.launched_elsewhere(document, name, path, bytes.as_deref().unwrap_or_default());
            }
        }
        self.dispatch(wanted.supplied(bytes));
    }

    /// Brings `document`'s tab to the front where a file supplied to it for `purpose` moves the
    /// page being looked at ([`Purpose::is_a_jump`], ADR 9742).
    fn bring_forward_for(&mut self, document: viewer_core::DocumentId, purpose: Purpose) {
        if purpose.is_a_jump() && self.documents.focused() != document {
            self.show_document(document);
        }
    }

    /// A script's question on the card: its title names the document, and its last line the keys
    /// (ADR 1628). [`App::put_up_what_was_held`]'s, which knows that no card is up.
    pub(crate) fn show_script_question(
        &mut self,
        document: viewer_core::DocumentId,
        question: viewer_core::ScriptQuestion,
        number: viewer_core::QuestionNumber,
    ) {
        use viewer_host::script_asks;
        let name = self.documents.label_of(document);
        viewer_host::tell!("note: {}", script_asks::put(&name, &question));
        let (label, entry) = match &question {
            viewer_core::ScriptQuestion::Alert { icon, .. } => (Some(icon.word()), None),
            viewer_core::ScriptQuestion::Response {
                label,
                default,
                password,
                ..
            } => (label.as_deref(), Some((default.as_str(), *password))),
        };
        self.cards.put_up();
        self.question.ask_script(
            &script_asks::title(&name, &question),
            &script_asks::text(&question),
            label,
            &script_asks::keys_line(&question),
            entry,
        );
        self.asked = Some(crate::app::Pending::Script {
            document,
            question,
            number,
        });
        self.script_wait = std::time::Instant::now().checked_add(script_asks::wake_after());
        self.redraw();
    }

    /// A script's question answered other than by its own keys — which is a yes or a no and
    /// nothing finer: the affirming button or the default typed, or a closed dialogue's answer.
    fn script_answered_by_the_card(
        &mut self,
        document: viewer_core::DocumentId,
        question: &viewer_core::ScriptQuestion,
        number: viewer_core::QuestionNumber,
        proceed: bool,
    ) {
        use viewer_core::{ScriptAnswer, ScriptQuestion};
        let answer = match (question, proceed) {
            (ScriptQuestion::Alert { buttons, .. }, true) => buttons
                .buttons()
                .last()
                .copied()
                .map_or_else(|| ScriptAnswer::dismissed(question), ScriptAnswer::Pressed),
            (ScriptQuestion::Response { default, .. }, true) => {
                ScriptAnswer::Typed(Some(default.clone()))
            }
            (_, false) => ScriptAnswer::dismissed(question),
        };
        let password = matches!(question, ScriptQuestion::Response { password: true, .. });
        viewer_host::tell!(
            "note: {}",
            viewer_host::script_asks::answered(&answer, password)
        );
        self.dispatch(Command::AnswerScript { document, answer }.in_answer_to(number));
    }

    /// A key while a script's question is on the card: a button's letter, Enter or Escape for an
    /// alert, and for a response the characters of the answer, Backspace, Enter and Escape.
    fn script_question_key(&mut self, key: &winit::keyboard::Key<&str>) {
        use viewer_core::{ScriptAnswer, ScriptQuestion};
        use viewer_host::script_asks::{self, Pressed};
        use winit::keyboard::{Key, NamedKey};
        let Some(crate::app::Pending::Script {
            document,
            question,
            number,
        }) = self.asked.as_ref()
        else {
            return;
        };
        let (document, number, password) = (
            *document,
            *number,
            matches!(question, ScriptQuestion::Response { password: true, .. }),
        );
        let answer = match (question, key) {
            (ScriptQuestion::Alert { buttons, .. }, _) => {
                let pressed = match key {
                    Key::Named(NamedKey::Enter) => Pressed::Enter,
                    Key::Named(NamedKey::Escape) => Pressed::Escape,
                    Key::Character(text) => Pressed::Character(text),
                    // A key with no meaning here, taken anyway: the card is modal.
                    _ => return,
                };
                let Some(button) = script_asks::button_for(*buttons, pressed) else {
                    return;
                };
                ScriptAnswer::Pressed(button)
            }
            (ScriptQuestion::Response { .. }, Key::Named(NamedKey::Enter)) => {
                ScriptAnswer::Typed(Some(self.question.typed().unwrap_or_default().to_owned()))
            }
            (ScriptQuestion::Response { .. }, Key::Named(NamedKey::Escape)) => {
                ScriptAnswer::Typed(None)
            }
            (ScriptQuestion::Response { .. }, Key::Named(NamedKey::Backspace)) => {
                if self.question.backspace() {
                    self.redraw();
                }
                return;
            }
            (ScriptQuestion::Response { .. }, Key::Named(NamedKey::Space)) => {
                if self.question.type_into(" ") {
                    self.redraw();
                }
                return;
            }
            (ScriptQuestion::Response { .. }, Key::Character(text)) => {
                if self.question.type_into(text) {
                    self.redraw();
                }
                return;
            }
            (ScriptQuestion::Response { .. }, _) => return,
        };
        self.asked = None;
        self.script_wait = None;
        self.question.answered();
        self.redraw();
        viewer_host::tell!("note: {}", script_asks::answered(&answer, password));
        self.dispatch(Command::AnswerScript { document, answer }.in_answer_to(number));
    }

    /// ADR 4219's offer of a whole copy for `document`, on the question card (review 2473's
    /// W03): [`viewer_host::saving::fresh_copy_question`]'s words, and its default answer as the
    /// card's "go ahead". Said instead where another question is waiting, which this one may not
    /// displace.
    fn offer_fresh_copy(
        &mut self,
        document: viewer_core::DocumentId,
        refusal: &str,
        carried: Option<viewer_core::HandlerCipher>,
    ) {
        if self.asked.is_some() {
            viewer_host::tell!(
                "note: {refusal}; no copy was offered — another question was already waiting for \
                 your answer, and the next save offers it again"
            );
            return;
        }
        let words = viewer_host::saving::fresh_copy_question(refusal, carried).on_a_card();
        self.put_a_question(crate::app::Pending::FreshCopy { document }, &words);
    }

    /// Writes the whole copy [`Command::SaveFreshCopy`] answered beside the file of `document` —
    /// the document the offer named, not whichever is in front — and answers whether it is on
    /// disk.
    fn write_fresh_copy(&mut self, document: viewer_core::DocumentId, bytes: &[u8]) -> bool {
        let Some(path) = self.path_of(document) else {
            viewer_host::tell!(
                "note: a copy of {} bytes arrived for a document that is no longer open, and \
                 nothing was written",
                bytes.len()
            );
            return false;
        };
        let said = match self.copy_place(document) {
            Some(copy) if copy.copying.is_some() => {
                self.make_the_copy(copy, Ok(bytes.into()));
                return false;
            }
            Some(copy) => viewer_host::saving::copied(&copy.place, bytes),
            None => viewer_host::saving::fresh_copy(&path, bytes),
        };
        match said {
            Ok(said) => {
                viewer_host::tell!("{said}");
                true
            }
            Err(refusal) => {
                viewer_host::tell!("note: {refusal}");
                false
            }
        }
    }

    /// Puts one question to the person, whatever it is about, once the card is free for it
    /// ([`App::ask_or_hold`]).
    pub(crate) fn put_a_question(
        &mut self,
        about: crate::app::Pending,
        words: &viewer_host::Question,
    ) {
        self.ask_or_hold(crate::presentation::Card::Question {
            about,
            words: words.clone(),
        });
    }

    /// Draws one question on the card, for [`App::put_up_what_was_held`], which knows that no card
    /// is up.
    ///
    /// One place, so that a subject added to `Pending` cannot arrive without the card going up or
    /// without the repaint that shows it.
    pub(crate) fn show_the_question(
        &mut self,
        about: crate::app::Pending,
        words: &viewer_host::Question,
    ) {
        self.question.ask_with(words, about.answers());
        self.asked = Some(about);
        self.cards.put_up();
        self.redraw();
    }

    /// ISO 19005's card: a press on a target or a profile chooses it (ADR 1966), answered on the
    /// press for the menu's reason, and the release taken and dropped because the card is modal.
    pub(crate) fn pressed_the_archive_card(
        &mut self,
        at: (f32, f32),
        element: winit::event::ElementState,
    ) {
        let (Some(window), Some(chrome)) = (self.window(), self.chrome.as_ref()) else {
            return;
        };
        if element != winit::event::ElementState::Pressed {
            return;
        }
        if self.archive_card.press(chrome, at, window) == viewer_ui::chrome::ArchivePress::Chose {
            self.redraw();
        }
    }

    /// ISO 19005's card: the arrows move through the targets and the profiles, Enter converts to
    /// what is chosen and keeps it for the window's life, Escape closes it having chosen nothing.
    pub(crate) fn archive_key(&mut self, key: &winit::keyboard::Key<&str>) {
        use winit::keyboard::{Key, NamedKey};
        let moved = match key {
            Key::Named(NamedKey::Escape) => {
                self.archive_card.take();
                viewer_host::tell!("note: {}", viewer_host::archiving::NOT_CHOSEN);
                true
            }
            Key::Named(NamedKey::ArrowLeft) => self.archive_card.move_target(-1),
            Key::Named(NamedKey::ArrowRight) => self.archive_card.move_target(1),
            Key::Named(NamedKey::ArrowUp) => self.archive_card.move_profile(-1),
            Key::Named(NamedKey::ArrowDown) => self.archive_card.move_profile(1),
            Key::Named(NamedKey::Enter) => {
                if let Some(choosing) = self.archive_card.take() {
                    let asked = choosing.chosen();
                    viewer_host::tell!("note: {}", viewer_host::archiving::remembered(&asked));
                    self.archive = Some(asked.clone());
                    self.dispatch(Command::Archive(asked));
                }
                true
            }
            // A key with no meaning here. Taken anyway, because the card is modal.
            _ => false,
        };
        if moved {
            self.redraw();
        }
    }

    /// The card was answered: open again with what was typed, or say why nothing opened.
    ///
    /// Called from the window, which is where the keyboard is. The [`viewer_core::Secret`] moves
    /// from the card into [`Command::Open`] and is dropped with the command — no copy of it exists
    /// in this host at any point, and none of it reaches a trace.
    pub(crate) fn password_answered(&mut self) {
        let typed = self.password.take();
        let Some(document) = self.locked else {
            return;
        };
        self.redraw();
        // Exhaustive over `Supplied` on purpose, for `ask_again`'s reason.
        let secret = match viewer_host::password::supplied(typed) {
            viewer_host::Supplied::Open(secret) => secret,
            viewer_host::Supplied::Cancelled => {
                viewer_host::tell!("note: {}", viewer_host::password::CANCELLED);
                self.cancelled(document);
                return;
            }
        };
        // The document the prompt was about, from its own bytes: one on its way to a tab — a
        // file named, an embedded file §O.2.1's `ef` opened, a file §12.6.4.3 reached — or the
        // first, which is the only other document a prompt is put about (ADR 1332).
        if self.arrivals.is(document) {
            self.open_arriving(secret);
            return;
        }
        if document != crate::DOCUMENT {
            viewer_host::tell!("note: {}", viewer_host::documents::not_asked(document));
            return;
        }
        self.kept.keep(document, &secret);
        // The file again, off the disk. An embedded file Annex O's `ef` opened is on its way to a
        // tab of its own and holds its bytes there (`viewer_host::Arriving::bytes`), so the one in
        // front always has a path. Trap 5: a file that has gone away between the first open and
        // the second is a fact about this machine, and a window that vanished rather than saying so
        // would be answering nothing.
        let bytes = match pdf_syntax::FileBytes::on_disk(&self.path) {
            Ok(bytes) => bytes,
            Err(error) => {
                viewer_host::tell!("note: cannot re-open {}: {error}", self.title);
                return;
            }
        };
        self.dispatch(Command::Open {
            id: document,
            bytes,
            password: Some(secret),
            fragment: self.fragment.clone(),
        });
    }
}
