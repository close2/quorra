//! What a press and a key wait for in this window, and where a key goes whose field has gone.
//!
//! This window keeps no text of its own and draws its own controls, so every key and every press here is
//! made into a command out of what the viewer answers with. [`viewer_host::in_order`] says why what waits
//! behind a page's read is done first, and why the press waits for it and the window does not; this is that
//! rule at this window's two doors, the press on the page and the key.

use std::collections::VecDeque;
use std::time::Instant;

use viewer_core::{Answer, Command, InFront, PointerAction, Query};
use viewer_host::Press;
use viewer_host::in_order::{self, Behind, Given};
use winit::event::ElementState;
use winit::keyboard::{Key, SmolStr};

use super::Typing;
use crate::app::App;
use crate::trace::Topic;

/// A press this window keeps itself, with what only it knows of one.
#[derive(Debug)]
pub(crate) enum Kept {
    /// A key, with the text it writes and the modifiers it was pressed under.
    Key {
        /// The key.
        key: Key<SmolStr>,
        /// What was held with it.
        held: viewer_host::Modifiers,
        /// The file whose field or list it was typed into, or `None` for one pressed on the page.
        typed: Option<InFront>,
    },
    /// One end of a click on the page.
    Click {
        /// Where, in the page viewport's device pixels.
        at: (f32, f32),
        /// Which end.
        element: ElementState,
        /// Whether both ends are one act and no button is held between.
        whole: bool,
        /// Whether it puts the keyboard in what stands there.
        to_type: bool,
    },
    /// §12.5.6.6's rectangle, drawn.
    Rectangle {
        /// Where the pointer went down.
        from: (f32, f32),
        /// Where it was let go.
        to: (f32, f32),
    },
}

/// The presses of this window's own that wait, each under the number [`Press::Own`] names it by.
#[derive(Debug, Default)]
pub(crate) struct Keeping {
    /// The number of the next.
    next: u64,
    /// Those that wait, in the order they were made.
    waiting: VecDeque<(u64, Kept)>,
    /// While a press is decided: when it was made, and whether it was kept again.
    deciding: Option<(Instant, bool)>,
}

impl Keeping {
    /// Takes `own` in and answers its number.
    fn take_in(&mut self, own: Kept) -> u64 {
        let number = self.next;
        self.next = self.next.wrapping_add(1);
        self.waiting.push_back((number, own));
        number
    }

    /// Hands the one under `number` out.
    fn take(&mut self, number: u64) -> Option<Kept> {
        let at = self.waiting.iter().position(|(kept, _)| *kept == number)?;
        self.waiting.remove(at).map(|(_, own)| own)
    }

    /// Whether the last end of a click that waits is a press, so that its release is still to come.
    fn holds_a_press(&self) -> bool {
        self.waiting
            .iter()
            .rev()
            .find_map(|(_, own)| match own {
                Kept::Click { element, .. } => Some(*element == ElementState::Pressed),
                Kept::Key { .. } | Kept::Rectangle { .. } => None,
            })
            .unwrap_or(false)
    }
}

/// `key` with its text its own.
fn owned(key: &Key<&str>) -> Key<SmolStr> {
    match key {
        Key::Named(named) => Key::Named(*named),
        Key::Character(text) => Key::Character(SmolStr::new(text)),
        Key::Unidentified(native) => Key::Unidentified(native.clone()),
        Key::Dead(dead) => Key::Dead(*dead),
    }
}

/// Whether what a person types still goes where they are typing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Keyboard {
    /// Every key goes where the window says the keyboard is.
    #[default]
    Settled,
    /// Keys went into a field while a turn waited that may take the field off the screen.
    BesideATurn,
    /// The field somebody was typing into has gone under their hands. A letter meant for it would be a
    /// command of the page's — `s` saves — so letters are kept from the page until a press or a key that
    /// types nothing says they have seen it.
    Astray,
}

impl App {
    /// Keeps `press` in its turn behind what waits, and `own` beside it where it is this window's: it is
    /// decided once the page being read is there, or given up and said ([`Self::give_up_the_presses`],
    /// ADR 10734). One decided in its turn and still not decidable keeps the time it was made.
    fn keep(&mut self, press: Press, given: Given) {
        let made = match self.presses.deciding.as_mut() {
            Some((made, again)) => {
                *again = true;
                *made
            }
            None => Instant::now(),
        };
        self.trace.say(
            Topic::Events,
            format_args!("{press:?} is kept until what waits is done"),
        );
        in_order::keep(&mut self.behind_the_turn, press, given, made);
    }

    /// [`Self::keep`] for a press of this window's own.
    fn keep_own(&mut self, own: Kept, given: Given) {
        let number = self.presses.take_in(own);
        self.keep(Press::Own(number), given);
    }

    /// Whether one end of a click at a point of the page's viewport was kept, because something waits
    /// that may change what stands there. A release is kept behind its press and otherwise ends what the
    /// press began.
    pub(crate) fn keeps_the_click(
        &mut self,
        at: (f32, f32),
        element: ElementState,
        whole: bool,
    ) -> bool {
        let pressed = element == ElementState::Pressed;
        if pressed {
            self.keyboard = Keyboard::Settled;
        }
        let waits = if pressed {
            !self.behind_the_turn.is_empty()
        } else {
            self.presses.holds_a_press()
        };
        if waits {
            let given = if pressed {
                Given::to_a_click(&self.viewer, at)
            } else {
                self.for_the_shown()
            };
            let to_type = pressed && self.takes_typing(at);
            self.keep_own(
                Kept::Click {
                    at,
                    element,
                    whole,
                    to_type,
                },
                given,
            );
        }
        waits
    }

    /// Whether `action` at `at` was kept for `e`'s mode, whose press waits or would hold what stands on a
    /// page that waits (`viewer_host::annotating::pointed` in a window that is no such window).
    pub(crate) fn keeps_the_arranging(&mut self, at: (f32, f32), action: PointerAction) -> bool {
        let begun = in_order::the_button_waits(&self.behind_the_turn);
        let waits = viewer_host::loading::holds_an_edit_up(&self.behind_the_turn)
            && self.arranging.may_take(&self.viewer, at, action);
        if begun.is_none() && !waits {
            return false;
        }
        let place = match action {
            PointerAction::Pressed => Some(at),
            PointerAction::Released => {
                begun.or_else(|| self.arranging.takes(&self.viewer, at, action))
            }
            PointerAction::Dragged | PointerAction::Moved => None,
        };
        let given = match place {
            Some(place) => Given::to_a_click(&self.viewer, place),
            None => self.for_the_shown(),
        };
        self.keep(Press::Pointer(at, action), given);
        true
    }

    /// Whether a point of a measurement was kept: it was put down on the page the person saw.
    pub(crate) fn keeps_the_point(&mut self, at: (f32, f32)) -> bool {
        let waits = !self.behind_the_turn.is_empty();
        if waits {
            let given = Given::to_a_click(&self.viewer, at);
            self.keep(Press::Measure(at), given);
        }
        waits
    }

    /// Whether Delete was kept, for what is held in the document that is shown.
    pub(crate) fn keeps_the_delete(&mut self) -> bool {
        let waits = !self.behind_the_turn.is_empty();
        if waits {
            let given = Given::of_the_tab(&self.viewer, self.documents.focused());
            self.keep(Press::Act(viewer_host::WindowAct::DeleteHeld), given);
        }
        waits
    }

    /// Whether the rectangle between `from` and `to` was kept, `given` being the page its first corner
    /// was put down on: the annotation is asked for as soon as it is made.
    pub(crate) fn keeps_the_rectangle(
        &mut self,
        from: (f32, f32),
        to: (f32, f32),
        given: &Given,
    ) -> bool {
        let waits = !self.behind_the_turn.is_empty();
        if waits {
            self.keep_own(Kept::Rectangle { from, to }, given.clone());
        }
        waits
    }

    /// What is meant for the document whose page is shown, and for nothing on it.
    fn for_the_shown(&self) -> Given {
        let front = self.viewer.in_front();
        let document = front.map_or(self.documents.focused(), |front| front.document());
        Given::of_the_tab(&self.viewer, document)
    }

    /// Carries out `press`, whose turn has come.
    fn decide_the_press(&mut self, press: &Press) {
        match *press {
            Press::Own(number) => match self.presses.take(number) {
                // A card came up since, which would have taken the press had it been there.
                Some(own) if self.card_up().is_some() => {
                    viewer_host::tell!("note: {}", in_order::NOT_THERE_ANY_MORE);
                    self.end_what_it_began(&own);
                }
                Some(own) => self.decide_own(own),
                None => {}
            },
            Press::Pointer(at, action) => self.arrange_now(at, action),
            Press::Measure(at) => self.measure_now(at),
            Press::Act(_) => self.delete_the_held(),
            // The key and the click of a window whose toolkit holds the text; here both are `Own`. The
            // viewer of this window answers as it is asked, so a text box drawn is typed into and a chosen command decided at once.
            Press::Key(..) | Press::Click(_) | Press::Type(_) | Press::Chosen(_) => {}
        }
        self.redraw();
    }

    /// [`Self::decide_the_press`], for one of this window's own.
    fn decide_own(&mut self, own: Kept) {
        match own {
            Kept::Key { key, held, typed } => {
                if typed.is_some() && !self.what_is_typed_into_stands() {
                    self.typed_astray();
                    viewer_host::tell!("note: {}", in_order::NOT_THERE_ANY_MORE);
                    return;
                }
                let now = self.held_now();
                (self.shift, self.control, self.alt) = (held.shift, held.ctrl, held.alt);
                self.key_under_no_question(&key.as_ref(), None);
                (self.shift, self.control, self.alt) = (now.shift, now.ctrl, now.alt);
            }
            Kept::Click {
                at, element, whole, ..
            } => self.click_now(at, element, whole),
            Kept::Rectangle { from, to } => self.make_the_rectangle(from, to),
        }
    }

    /// `press` will not be carried out: what it would have begun is over.
    fn pass_over(&mut self, press: &Press) {
        match press {
            Press::Own(number) => {
                if let Some(own) = self.presses.take(*number) {
                    self.end_what_it_began(&own);
                }
            }
            Press::Pointer(_, action) => {
                self.arranging.pass_over(*action);
                self.dragging = false;
            }
            Press::Key(..)
            | Press::Click(_)
            | Press::Measure(_)
            | Press::Type(_)
            | Press::Chosen(_)
            | Press::Act(_) => {}
        }
        self.redraw();
    }

    /// [`Self::pass_over`], for one of this window's own: where it put the keyboard in a field, or was
    /// typed into one that has gone, the letters after it are for no command.
    fn end_what_it_began(&mut self, own: &Kept) {
        match own {
            Kept::Key {
                typed: Some(front), ..
            } => {
                if self.viewer.in_front().as_ref() != Some(front)
                    || !self.what_is_typed_into_stands()
                {
                    self.typed_astray();
                }
            }
            Kept::Click {
                element, to_type, ..
            } => {
                if *to_type {
                    self.keyboard = Keyboard::Astray;
                }
                if *element == ElementState::Pressed {
                    self.dragging = false;
                }
            }
            Kept::Key { typed: None, .. } | Kept::Rectangle { .. } => {}
        }
    }

    /// Gives up the presses that have waited too long, and says so once
    /// (`viewer_host::native_window::NativeWindow::give_up_the_presses` in a window that is no such
    /// window). Answers when the loop looks again.
    pub(crate) fn give_up_the_presses(&mut self) -> Option<Instant> {
        if self.turning.is_none() && !self.behind_the_turn.is_empty() && !self.printing {
            // What is kept for want of an answer is decided again as the loop comes round.
            let due = std::mem::take(&mut self.behind_the_turn);
            self.pump_what_waited(VecDeque::new(), due);
        }
        let given_up = in_order::give_up(&mut self.behind_the_turn, Instant::now());
        if !given_up.is_empty() {
            let page = self
                .turning
                .as_ref()
                .map(viewer_host::loading::Turning::page);
            viewer_host::tell!("note: {}", in_order::given_up(page));
            for press in given_up.iter().flatten() {
                self.pass_over(press);
            }
            let mut due = VecDeque::new();
            in_order::free_the_rest(&mut self.behind_the_turn, &mut due, &self.viewer);
            if !due.is_empty() {
                self.pump_what_waited(VecDeque::new(), due);
            }
        }
        in_order::given_up_at(&self.behind_the_turn)
    }

    /// The next command to carry out: one off `queue`, and where that is empty one of `due`, which
    /// waited behind a read — `viewer_host::native_window::NativeWindow::next_command` in a window that
    /// is no such window. One whose document or page has gone is said and not carried out (ADR 10262), a
    /// tab chosen comes to the window's front with it (ADR 10372), and a press whose turn it is is decided
    /// here (ADR 10734).
    pub(crate) fn next_command(
        &mut self,
        queue: &mut VecDeque<Command>,
        due: &mut VecDeque<Behind>,
        arrived: &mut VecDeque<Behind>,
    ) -> Option<Command> {
        loop {
            let read_out = self.turning.is_some();
            let turn = self.order.next(
                queue,
                due,
                arrived,
                &self.viewer,
                read_out.then_some(&mut self.behind_the_turn),
                in_order::Window {
                    front: self.documents.focused(),
                    printing: self.printing,
                },
            );
            if let Some(said) = turn.gone.and_then(in_order::Standing::said) {
                viewer_host::tell!("note: {said}");
            }
            for press in &turn.passed_over {
                self.pass_over(press);
            }
            if let Some(chosen) = turn.front {
                self.bring_to_front(chosen, queue);
            }
            if turn.not_yet {
                self.order.let_go(due.len());
                self.behind_the_turn.append(due);
            }
            let Some((press, made)) = turn.press else {
                return turn.command;
            };
            self.presses.deciding = Some((made, false));
            self.decide_the_press(&press);
            let kept_again = self.presses.deciding.take().is_some_and(|(_, kept)| kept);
            if kept_again && self.turning.is_none() {
                // The viewer has still not answered, and what stands behind the press waits with it.
                self.order.let_go(due.len());
                self.behind_the_turn.append(due);
            } else {
                in_order::learn(due, &self.viewer);
            }
        }
    }

    /// Whether a command that waited is still to be carried out, behind a read or in the hands of a pump
    /// (`viewer_host::native_window::WindowState::still_waits`).
    pub(crate) fn still_waits(&self) -> bool {
        !self.behind_the_turn.is_empty() || self.order.holds_some()
    }

    /// Whether the tab that was chosen has still to be brought to the viewer's front, so that every
    /// answer is about the document that was left
    /// (`viewer_host::native_window::WindowState::waits_for_its_document`).
    pub(crate) fn waits_for_its_document(&self) -> bool {
        self.viewer
            .in_front()
            .is_some_and(|front| front.document() != self.documents.focused())
    }

    /// Whether a press at a point puts the keyboard in a field or an annotation there.
    fn takes_typing(&self, at: (f32, f32)) -> bool {
        matches!(
            self.viewer.query(Query::FieldAt(at)),
            Answer::Field { value: Some(_), .. }
        ) || matches!(
            self.viewer.query(Query::FreeTextAt { at }),
            Answer::FreeText { .. }
        )
    }

    /// Whether `key` was kept: it is typed into a field or an open list whose value something waits to
    /// change, or it stands behind a press that is kept itself and may be what gives a field the keyboard,
    /// or it operates the control the focus is on ([`in_order::key_waits`]). It is kept with its text, so
    /// that what a person goes on typing is all there when its turn comes.
    pub(crate) fn keeps_the_key(&mut self, key: &Key<&str>) -> bool {
        let typed = self.typing.is_some() || self.choosing.is_some();
        if typed && !self.what_is_typed_into_stands() {
            self.typed_astray();
        }
        let typed = typed && self.keyboard != Keyboard::Astray;
        let stated = viewer_ui::winit_input::stated(key);
        let held = self.held_now();
        let waits = in_order::a_press_waits(&self.behind_the_turn)
            || if typed {
                viewer_host::loading::holds_an_edit_up(&self.behind_the_turn)
            } else {
                stated.is_some_and(|stated| {
                    in_order::key_waits(&self.viewer, stated, held, &self.behind_the_turn)
                })
            };
        if !waits || (!typed && self.chrome_takes_the_keys()) {
            if self.typing.is_some() && !self.behind_the_turn.is_empty() {
                self.keyboard = Keyboard::BesideATurn;
            }
            return false;
        }
        let given = match stated {
            Some(stated) if !typed => Given::to_a_key(&self.viewer, stated, held),
            _ => self.for_the_shown(),
        };
        if self.typing.is_some() {
            self.keyboard = Keyboard::BesideATurn;
        }
        self.keep_own(
            Kept::Key {
                key: owned(key),
                held,
                typed: typed.then(|| self.viewer.in_front()).flatten(),
            },
            given,
        );
        true
    }

    /// Whether what is typed into, or the list that is open, is still on the screen to take a key.
    fn what_is_typed_into_stands(&self) -> bool {
        self.typing.is_none_or(|typing| self.stands(typing))
            && (self.choosing.is_none() || self.choices().is_some())
            && (self.typing.is_some() || self.choosing.is_some())
    }

    /// The field or the list has gone from under the hands of the person typing.
    fn typed_astray(&mut self) {
        self.typing = None;
        self.obscured = None;
        self.close_choices();
        self.keyboard = Keyboard::Astray;
    }

    /// Whether `key`, which no chrome over the page took, was typed for a field that has gone: it is said
    /// and does nothing. A key that types nothing ends that, and is the page's.
    pub(crate) fn is_typed_astray(
        &mut self,
        key: viewer_host::Key,
        held: viewer_host::Modifiers,
    ) -> bool {
        use viewer_host::Key as K;
        if self.keyboard != Keyboard::Astray {
            return false;
        }
        let moves = matches!(
            key,
            K::Escape
                | K::Tab
                | K::Home
                | K::End
                | K::Left
                | K::Right
                | K::Up
                | K::Down
                | K::PageUp
                | K::PageDown
        );
        if moves || held.ctrl || held.alt {
            self.keyboard = Keyboard::Settled;
            return false;
        }
        viewer_host::tell!(
            "note: {} (Escape or a click on the page gives the page its keys back)",
            in_order::NOT_THERE_ANY_MORE
        );
        true
    }

    /// Whether what is being typed into is still on the screen to take a key.
    fn stands(&self, typing: Typing) -> bool {
        self.aimed(typing).is_some()
    }

    /// After a read was taken in and what waited behind it carried out: letters typed beside a turn go on
    /// coming for a moment after the turn has taken their field away.
    pub(crate) fn mind_the_keyboard(&mut self) {
        if self.keyboard == Keyboard::BesideATurn && self.behind_the_turn.is_empty() {
            self.keyboard = if self.typing.is_some() {
                Keyboard::Settled
            } else {
                Keyboard::Astray
            };
        }
    }
}
