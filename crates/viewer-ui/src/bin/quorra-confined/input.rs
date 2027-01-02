//! What the reader does at the keyboard and the pointer, and the prompt's share of it.
//!
//! Methods of [`crate::Host`], which this file continues (ADR 2352).

use std::time::Instant;

use viewer_confined::{Confined, ConfinedError, Reply};
use viewer_core::{Command, Query, Zoom};
use viewer_host::card_keys::{Card, Goes, Standing};
use viewer_host::settings_dialogue::Which;
use viewer_host::trace::Topic;
use viewer_host::{Meaning, Mode, Supplied, Waiting, WheelTravel, WindowAct};
use winit::event::{ElementState, KeyEvent, MouseScrollDelta};
use winit::keyboard::{Key, NamedKey};

use crate::exchange::{Answer, Held, commanded};
use crate::{DOCUMENT, Host, typing};

impl Host {
    /// A key press while §7.6.4.1's card has the keyboard.
    ///
    /// Every key is taken, which is what *modal* means here (the flagship's `password_key`, whose
    /// rule this copies): the document behind the card is **not open**, so a key that turned a
    /// page would be turning a page that does not exist — and Escape is the prompt's decline
    /// rather than [`Self::abort`], because what the person is declining is the question, not the
    /// worker. Escape and an empty Enter reach [`viewer_host::password::supplied`] by the same
    /// route, and that one place decides what a decline means.
    pub(crate) fn password_key(&mut self, key: &Key<&str>) {
        match key {
            Key::Named(NamedKey::Escape) => {
                self.password.clear();
                self.password_answered();
            }
            Key::Named(NamedKey::Enter) => self.password_answered(),
            Key::Named(NamedKey::Backspace) => {
                self.password.backspace();
                self.card_changed();
            }
            Key::Named(NamedKey::Space) => {
                self.password.typed(" ");
                self.card_changed();
            }
            Key::Character(text) if !text.is_empty() => {
                self.password.typed(text);
                self.card_changed();
            }
            // A key with no character and no meaning here. Taken anyway, for the reason above.
            _ => {}
        }
    }

    /// The card was answered: open again with what was typed, or say why nothing opened.
    ///
    /// The [`viewer_core::Secret`] moves from the card into [`Command::Open`], and one copy stays
    /// on this side beside the file it opens ([`viewer_host::open_file::OpenFile::retried`]), for the
    /// conversion and a restarted worker to open that file again with (ADRs 4554, 9567) —
    /// `viewer_host::password::Kept`'s rule and its written-down cost; the trace's
    /// [`super::arguments::brief`] never prints either. The bytes are those the worker was handed,
    /// so what the password opens is the file that asked for it.
    fn password_answered(&mut self) {
        let typed = self.password.take();
        self.card_changed();
        let secret = match viewer_host::password::supplied(typed) {
            Supplied::Open(secret) => secret,
            Supplied::Cancelled => {
                self.the_prompt_is_not_put(viewer_host::password::CANCELLED);
                return;
            }
        };
        let bytes = match self.file.retried(&secret) {
            Ok(bytes) => bytes,
            Err(problem) => {
                viewer_host::say!(
                    "note: cannot reopen {}: {problem}",
                    self.file.prompted_for()
                );
                if self.decline_the_prompted() {
                    return;
                }
                self.heading = format!("{} — cannot reopen the file", self.name());
                self.retitle();
                return;
            }
        };
        // The worker survives an open it could not finish (ADR 0597), so the retry goes to the
        // same process: the document's descriptor crosses once more, which since ADR 0812 costs
        // an `open` and a `sendmsg` rather than the file's whole length down a pipe, however
        // many of `ATTEMPTS` it is paid.
        self.dispatch(Command::Open {
            id: DOCUMENT,
            bytes,
            password: Some(secret),
            fragment: None,
        });
    }

    /// The left button, given to the one thing it is for: the page, the card over it or the measuring.
    pub(crate) fn left_button(&mut self, state: ElementState) {
        // The release of a press the page had is the page's, whatever card that press or the worker
        // has put up meanwhile (ADR 10147).
        if state == ElementState::Released && self.pressing {
            self.click(state);
            return;
        }
        let asked = self.password.shown || self.question.shown;
        if self.commands.search.shown && !asked {
            if state == ElementState::Pressed {
                self.pressed_the_commands();
            }
            return;
        }
        if self.settings.shown {
            if state == ElementState::Pressed && !asked {
                self.pressed_the_settings();
            }
        } else if self.measuring.is_on() {
            match state {
                ElementState::Released => {}
                ElementState::Pressed if self.must_hold() => self.hold(Held::Point {
                    cursor: self.cursor,
                    at: Instant::now(),
                }),
                ElementState::Pressed => self.measure_at(),
            }
        } else if !asked {
            // §12.5.1's activation: both ends of the press go to the worker, whose viewer finds the
            // annotation under them and performs its actions — a link, a field, §12.6.4.14's
            // rendition — and answers in the events every other command's arrive in (ADR 1987).
            self.click(state);
        }
    }

    /// A press or a release on the page, as `Command::Pointer` (ADR 1987), or the one edit that turns
    /// a check box or a radio button (ADR 10319).
    ///
    /// Held behind a busy worker as any command is, so the two ends arrive in order. **After the
    /// release the keyboard follows the focus**, as after a Tab: a press inside a text field is
    /// how a person says "type here", and the worker's viewer has moved §12.6.3's focus there.
    pub(crate) fn click(&mut self, state: ElementState) {
        if self.stopped.is_some() {
            return;
        }
        self.pressing = state == ElementState::Pressed;
        if self.pressing {
            self.in_a_row.acted();
        }
        if self.must_hold() {
            self.hold(Held::Click {
                cursor: self.cursor,
                state,
                at: Instant::now(),
            });
        } else {
            self.click_at(self.cursor, state);
        }
        if state == ElementState::Released {
            if self.must_hold() {
                self.hold(Held::Focus);
            } else {
                self.ask_the_focus();
            }
        }
    }

    /// One end of a click, sent on the errand's thread (`exchange`) once the worker has said what
    /// stands under it.
    ///
    /// **A box is turned as the button comes up over it, by the one edit that is the whole click**, as
    /// a toolkit's control placed over it is (ADR 10147): this window learns what is under a point
    /// only from the worker, and the worker's viewer gives no value for a press by itself. Everything
    /// else is told as the press and the release it was.
    pub(crate) fn click_at(&mut self, at: (f32, f32), state: ElementState) {
        let released_on = self.on_button.take();
        if self.confined.is_none() {
            return;
        }
        // Where the keyboard is, is this press's to say from here on, and not from when the button went down:
        // a letter typed before it may still have been waiting, and find its field gone (ADR 10371).
        if state == ElementState::Pressed {
            self.astray = false;
            self.settling = true;
        }
        let sent = Instant::now();
        self.sent = Some(sent);
        // Let go of over the box it was pressed on, the button turns it.
        self.changing = released_on.is_some();
        self.start(move |confined| {
            let pressed = state == ElementState::Pressed;
            let under = if pressed || released_on.is_some() {
                match under(confined, at) {
                    Ok(under) => under,
                    Err(problem) => return Answer::Unread(problem),
                }
            } else {
                viewer_host::Clicked::Page
            };
            let button = match &under {
                viewer_host::Clicked::Toggles { annotation, .. } => Some(*annotation),
                _ => None,
            };
            if pressed && let Some(button) = button {
                return Answer::OnAButton(button);
            }
            if released_on.is_some() {
                let viewer_host::Clicked::Toggles {
                    name,
                    entered,
                    annotation,
                    ..
                } = under
                else {
                    return Answer::Unchanged;
                };
                if released_on != Some(annotation) {
                    // Let go of beside the box, a press the person changed their mind about.
                    return Answer::Unchanged;
                }
                let turned =
                    viewer_host::form::turned(annotation, name.qualified, entered, Some(at));
                return Answer::Sent {
                    commanded: commanded(confined, &turned, sent),
                    command: turned,
                    said: None,
                };
            }
            let command = crate::worker::pointer(at, state);
            Answer::Sent {
                commanded: commanded(confined, &command, sent),
                command,
                said: under.note(),
            }
        });
    }

    /// One key, one meaning; anything else is nothing.
    pub(crate) fn key(&mut self, event: &KeyEvent) {
        if event.state != ElementState::Pressed {
            return;
        }
        let at = self.pressed_where(event.repeat);
        self.press_at(&event.logical_key, at, false);
    }

    /// The card a key pressed now is pressed at, or none. A key that is no card's is the person's act in the
    /// document, after which it may ask again ([`viewer_host::question_queue::InARow`]); a repeat is the
    /// press it repeats.
    fn pressed_where(&mut self, repeat: bool) -> Option<Standing> {
        let at = self.cards.pressed(self.card_up(), repeat);
        if at.is_none() && !repeat {
            self.in_a_row.acted();
        }
        at
    }

    /// The card that is up and takes the keys, in the order the cards are drawn over each other.
    pub(crate) fn card_up(&self) -> Option<Card> {
        if self.password.shown {
            Some(Card::Password)
        } else if self.question.shown {
            Some(Card::Question)
        } else {
            self.print
                .panel
                .as_ref()
                .map(|panel| Card::Print(panel.stage()))
        }
    }

    /// A key pressed now, at the card on the screen.
    #[cfg(test)]
    pub(crate) fn press(&mut self, key: &Key) {
        let at = self.pressed_where(false);
        self.press_at(key, at, false);
    }

    /// A key pressed at the card `at`, or at none: held while the worker is busy, unless it is one
    /// about the wait itself (ADR 1827), and otherwise what it means now.
    ///
    /// **A card takes only what was pressed at it** (ADR 10370): a key pressed before the card was on the
    /// screen goes to the field or the page it was pressed for, and one pressed at a card that has gone
    /// does nothing. A key that has `waited` was pressed with no menu up, whose keys never wait, so it is
    /// not the menu's either.
    pub(crate) fn press_at(&mut self, key: &Key, at: Option<Standing>, waited: bool) {
        let card = match self.cards.goes(at, self.card_up()) {
            Goes::ToTheCard => self.card_up(),
            Goes::WhereItWasMeant => None,
            Goes::Nowhere => {
                self.trace.say(
                    Topic::Events,
                    format_args!("a key pressed at a card that has gone does nothing"),
                );
                return;
            }
        };
        if card.is_none() && !waited && self.commands_key(key) {
            return;
        }
        if !waited
            && !matches!(card, Some(Card::Password | Card::Question))
            && self.settings_key(key)
        {
            return;
        }
        // The print card's keys ask the worker nothing directly, so they are taken at once.
        if matches!(card, Some(Card::Print(_))) && self.print_card_key(key) {
            return;
        }
        if self.must_hold() && !(card.is_none() && self.acts_at_once(key)) {
            self.hold(Held::Key {
                key: key.clone(),
                modifiers: self.modifiers,
                card: at,
                at: Instant::now(),
            });
            return;
        }
        if card.is_none() && self.ends_the_wait(key) {
            self.abort();
            return;
        }
        match card {
            Some(Card::Password) => {
                self.password_key(&key.as_ref());
                return;
            }
            Some(Card::Question) => {
                self.question_key(&key.as_ref());
                return;
            }
            _ => {}
        }
        if let typing::Typed::Taken = self.field_key(&key.as_ref()) {
            return;
        }
        // An `r` that waited to learn whether a field had the keyboard, and none had.
        if self.restrictions_letter(key) {
            return;
        }
        // An Escape pressed to end a wait the worker has ended meanwhile, by asking something.
        if matches!(key, Key::Named(NamedKey::Escape)) && self.card_up().is_some() {
            return;
        }
        // This window's own two keys, ahead of the shared table and each for a reason only this
        // window has. `q` leaves, which the table binds to nothing. Escape unshifted is the abort,
        // the kill the document cannot decline (ADR 0241): the worker is a process this window
        // started, and the table's Escape — clearing a selection this window does not show — would
        // leave the reader no way to end a document written to take for ever. Shift with Escape
        // goes on to the table, whose row stops a conversion (ADR 4442).
        let held = viewer_ui::winit_input::held(self.modifiers);
        match key {
            Key::Character(text) if text.as_str() == "q" => {
                self.leaving = true;
                return;
            }
            Key::Named(NamedKey::Escape) if !held.shift => {
                if self.would_only_lose_work() {
                    viewer_host::say!("note: {NOTHING_TO_END}");
                } else {
                    self.abort();
                }
                return;
            }
            _ => {}
        }
        match self.meaning(&key.as_ref()) {
            Some(Meaning::Send(Command::Save)) => self.ask_to_save(),
            Some(Meaning::Send(command)) => self.dispatch(command),
            Some(Meaning::Window(act)) => self.window_act(act),
            None => {}
        }
    }

    /// Whether the abort would end nothing a person waits for and lose what they have not saved: no
    /// wait is said to be long, no page is being drawn, and the worker, which holds every change, has one
    /// no save has written (ADR 10318).
    fn would_only_lose_work(&self) -> bool {
        self.edits.unsaved()
            && self.waiting.is_none()
            && self.loading.is_none()
            && self.drawing.interval().is_none()
    }

    /// What the shared table says a press means in this window (review 2394, U08).
    ///
    /// **The table is `viewer_host::keys::meaning`, the one the other three windows read**, so
    /// Shift and an arrow retrace the history here as there (ADR 2805), and a binding added to it
    /// reaches this window too. This window runs no presentation, so the mode is always
    /// [`Mode::Reading`]; and it puts up no warning about a slow draw that a key could answer,
    /// because its Escape is the abort above, so the wait is always [`Waiting::Nothing`].
    pub(crate) fn meaning(&self, key: &Key<&str>) -> Option<Meaning> {
        let stated = viewer_ui::winit_input::stated(key)?;
        let held = viewer_ui::winit_input::held(self.modifiers);
        viewer_host::meaning(
            viewer_ui::winit_input::SYSTEM,
            stated,
            held,
            Mode::Reading,
            Waiting::Nothing,
        )
    }

    /// The half of the shared table that is a window's rather than the document's.
    ///
    /// **Matched with no catch-all arm**, so that a binding added to `viewer_host::keys` fails to
    /// compile here as it does in `quorra` (`doc/ui-boundary.md`'s rule). The acts this window has
    /// no chrome for are named in one arm and answered with one sentence: what it draws is the
    /// page and the cards it puts over it, and a find bar, a panel, a strip of documents or a
    /// dialogue would each be a second window's worth of chrome on the outside of the sandbox.
    pub(crate) fn window_act(&mut self, act: WindowAct) {
        match act {
            // Logical pixels out of the table and device pixels into the command.
            WindowAct::ScrollBy(by) => self.dispatch(viewer_host::scroll_by(by, self.scale())),
            WindowAct::Print => self.print_pressed(),
            // The worker's policy asks, and the grant starts the conversion in
            // `quorra-transform-worker` (ADR 4444); the chooser is answered in words (ADR 7198).
            WindowAct::Archive => self.ask_to_archive(false),
            WindowAct::ChooseArchive => self.ask_to_archive(true),
            WindowAct::StopArchive => self.stop_archiving(),
            WindowAct::Measure => {
                let on = self.measuring.toggle();
                viewer_host::say!("note: {}", viewer_host::measuring::switched(on));
            }
            // `settings_key` takes both keys before the table; the rows mean the same cards.
            WindowAct::Restrictions => self.put_up_the_settings(Which::ThisDocument, 0),
            WindowAct::Preferences => self.put_up_the_settings(Which::Settings, 0),
            WindowAct::FindCommand => self.find_a_command(),
            WindowAct::AbortDrawing => self.abort(),
            WindowAct::Copy
            | WindowAct::Find
            | WindowAct::FindAgain { .. }
            | WindowAct::Panel
            | WindowAct::ShowPanel(_)
            | WindowAct::ShowChanges
            | WindowAct::Notices
            | WindowAct::GoToPage
            | WindowAct::Present
            | WindowAct::LeaveFullScreen
            | WindowAct::NextLayout
            | WindowAct::Layout(_)
            | WindowAct::FitControls
            | WindowAct::FreeText
            | WindowAct::Arrange
            | WindowAct::DeleteHeld
            | WindowAct::Note
            | WindowAct::InTheBox(_)
            | WindowAct::Decide(_)
            | WindowAct::BlackOut(_)
            | WindowAct::SignatureLayer
            | WindowAct::IsThisSigned
            | WindowAct::AsSigned(_)
            | WindowAct::ChangedPlace { .. }
            | WindowAct::NextDocument
            | WindowAct::CloseDocument
            | WindowAct::OpenDocument
            | WindowAct::Separations
            | WindowAct::Guidelines
            | WindowAct::TrustedLists
            | WindowAct::FetchRevocation
            | WindowAct::SaveRevocation
            | WindowAct::SaveCopy
            | WindowAct::MakeSmaller
            | WindowAct::CleanCopy
            | WindowAct::LockedCopy
            | WindowAct::CopyForPeople
            | WindowAct::UnlockedCopy
            | WindowAct::EarlierStates
            | WindowAct::Remembered(_)
            | WindowAct::ChoosePages(_)
            | WindowAct::AllPages
            | WindowAct::SignedRevision
            | WindowAct::Files(_) => viewer_host::say!("note: {NOT_IN_THIS_WINDOW}"),
        }
    }

    /// One wheel event: a scroll, or with Control a zoom about the pointer, in the shared row's
    /// distances (ADR 2274; review 2394, U08).
    ///
    /// **The zoom counts whole steps, carrying a part of one to the next event**
    /// (`viewer_host::ZoomWheel`, ADR 1118), where the other windows magnify by a proportion of a
    /// step at once (`viewer_host::ZoomTravel`). A proportion is of the magnification the page
    /// shows, which `viewer_host::magnification` reads from a `viewer_core::Viewer`; this window's
    /// viewer is in the worker, and a question across the boundary for every event of a touchpad
    /// gesture would put a round trip in front of each one. The carry needs nothing from it.
    pub(crate) fn wheel(&mut self, delta: MouseScrollDelta) {
        for command in self.wheel_commands(delta) {
            self.dispatch(command);
        }
    }

    /// What one wheel event asks of the worker, for [`Self::wheel`] to send.
    pub(crate) fn wheel_commands(&mut self, delta: MouseScrollDelta) -> Vec<Command> {
        let scale = self.scale();
        let travel = viewer_ui::winit_input::wheel_travel(delta, scale);
        if viewer_ui::winit_input::held(self.modifiers).ctrl {
            let steps = match travel {
                WheelTravel::Notches { y, .. } => self.zoom_wheel.lines(y),
                WheelTravel::Pixels { y, .. } => self.zoom_wheel.pixels(y),
            };
            let zoom = if steps > 0 { Zoom::In } else { Zoom::Out };
            let at = Some(self.cursor);
            return (0..steps.unsigned_abs())
                .map(|_| Command::Zoom { zoom, at })
                .collect();
        }
        // Turned away from the person is positive in the row and moves the content down, which
        // `Command::Scroll` states as a negative delta in device pixels.
        let (across, by) = travel.distance();
        vec![Command::Scroll {
            dx: -across * scale,
            dy: -by * scale,
        }]
    }

    /// The window's ratio of device pixels to logical ones, or 1 before it is up.
    pub(crate) fn scale(&self) -> f32 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a display's scale factor is a small ratio"
        )]
        self.window
            .as_ref()
            .map_or(1.0, |window| window.scale_factor() as f32)
    }
}

/// What Escape says where it would end a worker nobody waits for, and the unsaved changes with it.
const NOTHING_TO_END: &str = "Escape ended nothing: no page is slow to draw, and the confined viewer it \
                              ends holds changes that are not saved";

/// What this window says of a key the shared table binds to chrome it does not have.
const NOT_IN_THIS_WINDOW: &str = "that key opens something this confined window does not show — \
                                  it draws the page and the cards it puts over it, and the other \
                                  windows carry the rest of the chrome";

/// What a click at a point of the page reaches, by the one rule every window has for it
/// ([`viewer_host::clicked`]), asked of the worker.
fn under(confined: &mut Confined, at: (f32, f32)) -> Result<viewer_host::Clicked, ConfinedError> {
    let Reply::Field {
        qualified,
        alternative,
        ..
    } = confined.query(Query::FieldAt(at))?
    else {
        return Ok(viewer_host::Clicked::Page);
    };
    let Reply::Fields(fields) = confined.query(Query::Fields)? else {
        return Ok(viewer_host::Clicked::Page);
    };
    let name = pdf_model::view::FieldName {
        qualified,
        alternative,
    };
    Ok(viewer_host::clicked(&Under { name, fields }, at))
}

/// The worker's two answers about a point, for the shared rule to read.
struct Under {
    /// The field the point is in.
    name: pdf_model::view::FieldName,
    /// The fields on the pages shown.
    fields: Vec<viewer_core::FormField>,
}

impl viewer_host::answering::Answering for Under {
    /// Always an answer: both were heard before this was built.
    fn ask(
        &self,
        query: Query<'_>,
    ) -> Result<viewer_core::Answer<'_>, viewer_host::answering::NotYet> {
        Ok(match query {
            Query::FieldAt(_) => viewer_core::Answer::Field {
                name: self.name.clone(),
                value: None,
            },
            Query::Fields => viewer_core::Answer::Fields(self.fields.clone()),
            _ => viewer_core::Answer::None,
        })
    }
}
