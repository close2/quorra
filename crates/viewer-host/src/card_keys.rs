//! Which card a key was pressed at: a question is answered only by a key pressed after a frame that
//! shows it was on the screen (ADR 10370).
//!
//! A window that draws its own cards — the password's, a question's, the print panel's — receives
//! keys that were pressed before the card was put up: a confined window holds them while its worker is
//! busy, and any window has some of them queued behind the event that raised the card. **How long
//! that takes is the document's to choose**, so an Enter typed into a form could send the form it
//! was typed into. A key therefore carries the card it was pressed at ([`Standing`]), and
//! [`CardKeys::goes`] says what becomes of it where another card stands, or none.
//!
//! The toolkit windows' dialogues are windows of their own, and the toolkit gives each key to the window that
//! had the keyboard as it was pressed.

/// A card that takes the keys while it is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Card {
    /// §7.6.4.1's prompt.
    Password,
    /// A question of the *ask* level, or a script's.
    Question,
    /// The archive's list of targets.
    Archive,
    /// The ticks of a clean copy, or a file's earlier states.
    List,
    /// The ways to make the document smaller.
    Smaller,
    /// The print panel, by what it asks now: a panel whose question has changed is another card.
    Print(crate::print_route::panel::Stage),
}

/// One card as it was put up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing {
    /// Which card.
    card: Card,
    /// How many had been put up before it, which tells the second question from the first.
    number: u64,
}

/// What becomes of a key, by the card it was pressed at and the one that is up as it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goes {
    /// To the card that is up, which is the one the person pressed it at.
    ToTheCard,
    /// Where it was meant: no card was on the screen when it was pressed. A card that is up now is
    /// left as it stands.
    WhereItWasMeant,
    /// Nowhere: it was an answer to a card that is gone.
    Nowhere,
}

/// The cards of one window, and the one its screen shows.
#[derive(Debug, Default)]
pub struct CardKeys {
    /// How many cards have been put up.
    number: u64,
    /// The card in the frame that is on the screen.
    on_screen: Option<Standing>,
    /// Whether this window has a screen. One that has none, in a test, shows each card as it is put up.
    has_a_screen: bool,
    /// Which card the key now held down was pressed at, for the presses its repeat makes.
    pressed_at: Option<Standing>,
}

impl CardKeys {
    /// The window has come up: from here on a card is on the screen when a frame of it is.
    pub fn has_a_screen(&mut self) {
        self.has_a_screen = true;
    }

    /// Another card has been put up, or the same one asks again.
    pub fn put_up(&mut self) {
        self.number = self.number.wrapping_add(1);
    }

    /// `card` as it stands, where one is up.
    #[must_use]
    pub fn standing(&self, card: Option<Card>) -> Option<Standing> {
        card.map(|card| Standing {
            card,
            number: self.number,
        })
    }

    /// A frame reached the screen, and `standing` is the card in it.
    pub fn shown(&mut self, standing: Option<Standing>) {
        self.on_screen = standing;
    }

    /// Whether `card`, which is up, is on the screen, so that a press of the pointer is at it.
    #[must_use]
    pub fn on_the_screen(&self, card: Option<Card>) -> bool {
        !self.has_a_screen || self.on_screen == self.standing(card)
    }

    /// The card a key was pressed at, where `up` is the one that is up: the one on the screen, or none.
    ///
    /// **A repeat is the press it repeats** (`repeat`): a key held down since before the card was there
    /// has not been pressed at it.
    pub fn pressed(&mut self, up: Option<Card>, repeat: bool) -> Option<Standing> {
        if repeat {
            return self.pressed_at;
        }
        let up = self.standing(up);
        // With no card up, a frame that still shows the last one is about to go: its answer has been
        // given, and what follows is for the page.
        self.pressed_at = if self.has_a_screen && up.is_some() {
            self.on_screen
        } else {
            up
        };
        self.pressed_at
    }

    /// What becomes of a key pressed at `at`, where `up` is the card that is up now.
    #[must_use]
    pub fn goes(&self, at: Option<Standing>, up: Option<Card>) -> Goes {
        match at {
            None => Goes::WhereItWasMeant,
            Some(_) if at == self.standing(up) => Goes::ToTheCard,
            Some(_) => Goes::Nowhere,
        }
    }
}

/// Which dialogue a run of quick presses of the pointer began at, for the windows whose dialogues are
/// windows of their own.
///
/// **The second press of a double click is the first one's.** A question answered by the first goes, and
/// the next one goes up under the pointer: it has been on the screen, so [`CardKeys`]' rule lets the press
/// through, and nobody has read it. How close together two presses are is the toolkit's own setting for
/// a double click (ADR 10658).
#[derive(Debug, Default)]
pub struct Presses {
    /// When the last press that was taken was made, in the display's milliseconds, and where its run began.
    last: Option<(u32, u64)>,
}

impl Presses {
    /// A press at `time` over the dialogue `whose`, or over `0` for a window that is none: whether it is
    /// that window's, which it is unless it goes on with a run, each press within `double_click`
    /// milliseconds of the one before, that began at another.
    ///
    /// **A press that is not taken does not lengthen the run.** Whoever sees nothing happen presses
    /// again, and the time is the person's own setting, long for those who need it long: counted, each such
    /// press would put off the next. So the third press of a triple click may be the dialogue's, where it
    /// comes later than a double click's time after the first (ADR 10658).
    ///
    /// Asked twice of one press, it says the same.
    pub fn pressed(&mut self, time: u32, double_click: u32, whose: u64) -> bool {
        let began_at = match self.last {
            // The display's clock goes round every 49 days.
            Some((last, at)) if time.wrapping_sub(last) <= double_click => at,
            _ => whose,
        };
        let taken = began_at == whose;
        if taken {
            self.last = Some((time, began_at));
        }
        taken
    }
}

#[cfg(test)]
mod tests {
    use super::{Card, CardKeys, Goes, Presses};
    use crate::print_route::panel::Stage;

    /// Finding 3405-N02: a double click on the button of one question is no answer to the next, which the
    /// first press put up; one made after that is.
    #[test]
    fn a_double_click_is_the_dialogues_it_began_at() {
        let mut presses = Presses::default();
        assert!(presses.pressed(u32::MAX - 50, 400, 1));
        assert!(!presses.pressed(100, 400, 2), "the clock went round");
        assert!(!presses.pressed(100, 400, 2), "the same press, asked again");
        assert!(!presses.pressed(300, 400, 2), "and a third within the time");
        assert!(presses.pressed(900, 400, 2));
        assert!(presses.pressed(1000, 400, 2), "its own double click");
        // From a page: a link clicked twice does not answer the question it raises.
        assert!(presses.pressed(9000, 400, 0));
        assert!(!presses.pressed(9200, 400, 3));
    }

    /// Finding 3442-C08: a person whose double click may take a second and a half answers one question and
    /// presses at the next a second later, which is not taken, and a second after that, which is: the
    /// press that was not taken has not put it off.
    #[test]
    fn a_press_that_is_not_taken_puts_off_none_after_it() {
        let mut presses = Presses::default();
        assert!(presses.pressed(0, 1500, 1));
        assert!(!presses.pressed(1000, 1500, 2));
        assert!(presses.pressed(2000, 1500, 2));
        assert!(presses.pressed(3000, 1500, 2));
    }

    /// The window up, with `Question` put up and not yet drawn.
    fn a_question_not_drawn() -> CardKeys {
        let mut cards = CardKeys::default();
        cards.has_a_screen();
        cards.shown(None);
        cards.put_up();
        cards
    }

    /// Put up; Enter; drawn; Enter. The first was pressed at the page, and the second answers.
    #[test]
    fn a_card_takes_a_key_once_a_frame_of_it_is_on_the_screen() {
        let up = Some(Card::Question);
        let mut cards = a_question_not_drawn();
        let early = cards.pressed(up, false);
        assert_eq!(cards.goes(early, up), Goes::WhereItWasMeant);
        cards.shown(cards.standing(up));
        assert_eq!(cards.goes(early, up), Goes::WhereItWasMeant);
        let seen = cards.pressed(up, false);
        assert_eq!(cards.goes(seen, up), Goes::ToTheCard);
        // Answered, and what comes next is the page's although the frame still shows the card.
        let after = cards.pressed(None, false);
        assert_eq!(cards.goes(after, None), Goes::WhereItWasMeant);
    }

    /// Enter pressed twice at one question, and a second question put up by the first: the second press
    /// was read off the first question, so it is no answer to the other, before or after it is drawn.
    #[test]
    fn a_second_question_is_not_answered_by_a_key_pressed_at_the_first() {
        let up = Some(Card::Question);
        let mut cards = a_question_not_drawn();
        cards.shown(cards.standing(up));
        let first = cards.pressed(up, false);
        assert_eq!(cards.goes(first, up), Goes::ToTheCard);
        cards.put_up();
        let second = cards.pressed(up, false);
        assert_eq!(cards.goes(second, up), Goes::Nowhere);
        cards.shown(cards.standing(up));
        assert_eq!(cards.goes(second, up), Goes::Nowhere);
    }

    /// A key held down from before the card repeats for ever without answering it, and one pressed at
    /// the card repeats there.
    #[test]
    fn a_repeat_is_the_press_it_repeats() {
        let up = Some(Card::Print(Stage::Choosing));
        let mut cards = a_question_not_drawn();
        let _ = cards.pressed(None, false);
        cards.shown(cards.standing(up));
        let repeated = cards.pressed(up, true);
        assert_eq!(cards.goes(repeated, up), Goes::WhereItWasMeant);
        let _ = cards.pressed(up, false);
        let repeated = cards.pressed(up, true);
        assert_eq!(cards.goes(repeated, up), Goes::ToTheCard);
        // The panel has moved on to its question, which the key has not been let go for.
        let asks = Some(Card::Print(Stage::Asking));
        assert_eq!(cards.goes(repeated, asks), Goes::Nowhere);
    }
}
