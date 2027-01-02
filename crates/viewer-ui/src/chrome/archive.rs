//! ISO 19005's conversion chosen after launch, as the card this window draws for itself (ADR 1966).
//!
//! **The restrictions card's shape**: a keyboard-driven card over the dimmed page, because this
//! window has no window manager behind its chrome. What it offers is
//! [`viewer_host::archiving::Choosing`] unchanged — the six targets and the shipped profiles, each
//! with the one sentence its file states — which is the list the GTK and Qt dialogues offer too.

use std::ops::Range;

use pdf_font::shaping::Label;
use pdf_render::DisplayList;
use viewer_accessibility::{Asked, Part};
use viewer_host::archiving::Choosing;

use super::{
    CARD_INK, CARD_PADDING, CARD_PAPER, Chrome, DIMMED, RESTRICTION_CURSOR, Style, TEXT_SIZE,
    dimmed, rectangle, rows_in_view, wrap,
};

/// How wide the card is, in logical pixels, in a window that has the room.
const ARCHIVE_WIDTH: f32 = 640.0;

/// The keys, said at the card's foot.
const KEYS: &str = "← → target   ·   ↑ ↓ profile   ·   Enter to convert   ·   Escape to close";

/// The card, and the choice being made on it.
#[derive(Debug, Clone, Default)]
pub struct ArchiveCard {
    /// The choice, while the card is over the page.
    choosing: Option<Choosing>,
}

/// What a press on the card did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchivePress {
    /// The press chose a target or a profile, and the card is to be drawn again.
    Chose,
    /// The press was on the card and chose nothing.
    Nothing,
}

impl ArchiveCard {
    /// Whether the card is over the page.
    #[must_use]
    pub const fn shown(&self) -> bool {
        self.choosing.is_some()
    }

    /// Puts the card up with a choice as it begins.
    pub fn show(&mut self, choosing: Choosing) {
        self.choosing = Some(choosing);
    }

    /// Takes the card down, with whatever was chosen on it: the person's answer, on Enter.
    pub fn take(&mut self) -> Option<Choosing> {
        self.choosing.take()
    }

    /// Moves the target by `by`; answers whether anything changed.
    pub fn move_target(&mut self, by: isize) -> bool {
        self.choosing
            .as_mut()
            .is_some_and(|choosing| choosing.move_target(by))
    }

    /// Moves the profile by `by`; answers whether anything changed.
    pub fn move_profile(&mut self, by: isize) -> bool {
        self.choosing
            .as_mut()
            .is_some_and(|choosing| choosing.move_profile(by))
    }

    /// What a press at `at`, a point of the window in pixels, chose.
    pub fn press(
        &mut self,
        chrome: &Chrome,
        at: (f32, f32),
        window: (u32, u32, f32),
    ) -> ArchivePress {
        let Some(choosing) = self.choosing.as_mut() else {
            return ArchivePress::Nothing;
        };
        let layout = Layout::of(chrome, choosing, window);
        let target = (0..choosing.targets().len()).find(|&index| holds(layout.target(index), at));
        let profile = layout
            .shown
            .clone()
            .find(|&index| holds(layout.profile(index), at));
        let chose = match (target, profile) {
            (Some(target), _) => choosing.set_target(target),
            (None, Some(profile)) => choosing.set_profile(profile),
            (None, None) => false,
        };
        if chose {
            ArchivePress::Chose
        } else {
            ArchivePress::Nothing
        }
    }

    /// The card in words, where it is up.
    #[must_use]
    pub fn aloud(&self) -> Option<Asked> {
        let choosing = self.choosing.as_ref()?;
        let on = choosing.target_index();
        let target = choosing.targets().get(on).map(ToString::to_string);
        let mut parts = vec![Part::Words(viewer_host::archiving::CHOOSING.to_owned())];
        parts.extend(target.map(|target| Part::Status(format!("Target: {target}"))));
        let rows = choosing.profiles().iter().enumerate();
        parts.extend(rows.map(|(index, offered)| Part::Row {
            words: format!("{}. {}", offered.name, offered.sentence),
            chosen: index == choosing.profile_index(),
        }));
        parts.push(Part::Words(KEYS.to_owned()));
        Some(Asked {
            title: viewer_host::archiving::CHOOSING_TITLE.to_owned(),
            parts,
        })
    }

    /// The card over a dimmed page, or nothing while it is not shown.
    #[must_use]
    pub fn draw(&self, chrome: &Chrome, window: (u32, u32, f32)) -> Option<DisplayList> {
        let choosing = self.choosing.as_ref()?;
        let layout = Layout::of(chrome, choosing, window);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let mut list = dimmed(window.0 as f32, window.1 as f32);
        rectangle(&mut list, layout.card, CARD_PAPER);
        layout.lines(
            &mut list,
            chrome,
            &layout.title,
            layout.card.1 + layout.pad,
            BOLD,
        );
        layout.lines(&mut list, chrome, &layout.about, layout.about_top, PLAIN);
        for (index, target) in choosing.targets().iter().enumerate() {
            let place = layout.target(index);
            let on = index == choosing.target_index();
            if on {
                rectangle(&mut list, place, RESTRICTION_CURSOR);
            }
            chrome.text(
                &mut list,
                &target.to_string(),
                (place.0 + layout.pad / 3.0, layout.baseline(place.1)),
                layout.size,
                if on { BOLD.0 } else { Style::default() },
                CARD_INK,
            );
        }
        for index in layout.shown.clone() {
            let place = layout.profile(index);
            if index == choosing.profile_index() {
                rectangle(&mut list, place, RESTRICTION_CURSOR);
            }
            if let Some((name, sentence)) = layout.profiles.get(index) {
                let beneath = layout.lines(&mut list, chrome, name, place.1, BOLD);
                layout.lines(&mut list, chrome, sentence, beneath, PLAIN);
            }
        }
        layout.lines(&mut list, chrome, &layout.keys, layout.keys_top, PLAIN);
        Some(list)
    }
}

/// How a title or a name is written.
const BOLD: (Style, pdf_render::Color) = (
    Style {
        bold: true,
        italic: false,
    },
    CARD_INK,
);

/// How the words beneath one are written.
const PLAIN: (Style, pdf_render::Color) = (
    Style {
        bold: false,
        italic: false,
    },
    DIMMED,
);

/// A place of the window: its left, its top, how wide and how tall it is.
type Place = (f32, f32, f32, f32);

/// Whether `at` lies in `place`.
fn holds((left, top, wide, tall): Place, at: (f32, f32)) -> bool {
    at.0 >= left && at.0 < left + wide && at.1 >= top && at.1 < top + tall
}

/// Where everything stands, for drawing and for a press alike.
struct Layout {
    card: Place,
    size: f32,
    pad: f32,
    line: f32,
    title: Vec<Label>,
    /// What a profile is, where there is room to say it.
    about: Vec<Label>,
    about_top: f32,
    targets_top: f32,
    /// How many targets stand beside each other, and how wide each one's place is.
    across: (std::num::NonZeroUsize, f32),
    /// Each profile's name and its sentence.
    profiles: Vec<(Vec<Label>, Vec<Label>)>,
    /// How tall each profile is.
    heights: Vec<f32>,
    /// The profiles there is room for, the chosen one among them.
    shown: Range<usize>,
    profiles_top: f32,
    /// What the keys do, where there is room to say it.
    keys: Vec<Label>,
    keys_top: f32,
}

impl Layout {
    /// The card for `choosing` in a window of that width, height and scale.
    ///
    /// Every sentence is broken to the card's width, and the card is no wider than the window. Where the
    /// window is too low for all of it, what the keys do goes first, then what a profile is, then the
    /// profiles furthest from the chosen one.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window's extent in pixels and the lines of one card, which are thousands"
    )]
    fn of(chrome: &Chrome, choosing: &Choosing, window: (u32, u32, f32)) -> Self {
        let (window_wide, window_tall, scale) = (window.0 as f32, window.1 as f32, window.2);
        let size = TEXT_SIZE * scale;
        let line = size * 1.5;
        let pad = (CARD_PADDING * scale).min(window_wide / 12.0);
        let wide = (ARCHIVE_WIDTH * scale).min(window_wide);
        let inner = (wide - pad * 2.0).max(size);
        // Bold is wider than what `wrap` measures by, so what is bold has less room.
        let bold = |words: &str| wrap(chrome, words, size, inner * 0.9);
        let title = bold(viewer_host::archiving::CHOOSING_TITLE);
        let mut about = wrap(chrome, viewer_host::archiving::CHOOSING, size, inner);
        let mut keys = wrap(chrome, KEYS, size, inner);
        let many = choosing.targets().len();
        let widest = choosing
            .targets()
            .iter()
            .map(|target| chrome.width(&target.to_string(), size, BOLD.0) + pad * 2.0 / 3.0)
            .fold(size, f32::max);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a positive width over a positive width: a small count"
        )]
        let fitting = ((inner / widest) as usize).min(many);
        // One stands there whatever the room.
        let beside = std::num::NonZeroUsize::new(fitting).unwrap_or(std::num::NonZeroUsize::MIN);
        let across = (beside, inner / beside.get() as f32);
        let profiles: Vec<_> = choosing
            .profiles()
            .iter()
            .map(|offered| {
                let sentence = wrap(chrome, &offered.sentence, size, inner);
                (bold(&offered.name), sentence)
            })
            .collect();
        let heights: Vec<f32> = profiles
            .iter()
            .map(|(name, sentence)| line * name.len().saturating_add(sentence.len()) as f32)
            .collect();
        let gap = line * 0.5;
        let targets = line * many.div_ceil(beside.get()) as f32;
        let at = choosing.profile_index();
        let least = heights.get(at).copied().unwrap_or(0.0);
        let room = |about: &[Label], keys: &[Label]| {
            let words = title
                .len()
                .saturating_add(about.len())
                .saturating_add(keys.len());
            window_tall - (pad * 2.0 + line * words as f32 + targets + gap * 3.0)
        };
        if room(&about, &keys) < least {
            keys.clear();
        }
        if room(&about, &keys) < least {
            about.clear();
        }
        let room = room(&about, &keys).max(0.0);
        let (shown, taken) = rows_in_view(&heights, at, room);
        let tall = window_tall - room + taken;
        let left = (window_wide - wide).max(0.0) / 2.0;
        let top = (window_tall - tall).max(0.0) / 2.0;
        let about_top = top + pad + line * title.len() as f32;
        let targets_top = about_top + line * about.len() as f32 + gap;
        let profiles_top = targets_top + targets + gap;
        Self {
            card: (left, top, wide, tall),
            size,
            pad,
            line,
            title,
            about,
            about_top,
            targets_top,
            across,
            profiles,
            heights,
            shown,
            profiles_top,
            keys,
            keys_top: profiles_top + taken + gap,
        }
    }

    /// Where the words of a line stand whose top is at `top`.
    fn baseline(&self, top: f32) -> f32 {
        top + self.size
    }

    /// Writes `labels` beneath each other from `top`, and answers where the next line begins.
    fn lines(
        &self,
        list: &mut DisplayList,
        chrome: &Chrome,
        labels: &[Label],
        mut top: f32,
        (style, ink): (Style, pdf_render::Color),
    ) -> f32 {
        for label in labels {
            let at = (self.card.0 + self.pad, self.baseline(top));
            chrome.label(list, label, at, self.size, style, ink);
            top += self.line;
        }
        top
    }

    /// The place of the target of this index.
    #[expect(clippy::cast_precision_loss, reason = "six targets")]
    fn target(&self, index: usize) -> Place {
        let (beside, wide) = self.across;
        let (row, column) = (index / beside, index % beside);
        (
            self.card.0 + self.pad + wide * column as f32,
            self.targets_top + self.line * row as f32,
            wide,
            self.line,
        )
    }

    /// The place of the profile of this index, which is shown.
    fn profile(&self, index: usize) -> Place {
        let tall = |index: usize| self.heights.get(index).copied().unwrap_or(0.0);
        let above: f32 = (self.shown.start..index).map(tall).sum();
        (
            self.card.0,
            self.profiles_top + above,
            self.card.2,
            tall(index),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn middle((x, y, wide, tall): Place) -> (f32, f32) {
        (x + wide / 2.0, y + tall / 2.0)
    }

    fn laid(chrome: &Chrome, card: &ArchiveCard, window: (u32, u32, f32)) -> Layout {
        Layout::of(chrome, card.choosing.as_ref().expect("shown"), window)
    }

    /// A press on a target's place and on a profile's chooses them, a press on the heading chooses
    /// nothing, and what is chosen is what Enter takes.
    #[test]
    fn a_press_chooses_where_the_card_draws_and_enter_takes_it() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        let window = (1000, 800, 1.0);
        let mut card = ArchiveCard::default();
        card.show(Choosing::new());
        let layout = laid(&chrome, &card, window);
        let heading = (layout.card.0 + layout.pad, layout.card.1 + layout.pad);
        assert_eq!(card.press(&chrome, heading, window), ArchivePress::Nothing);
        let fourth = middle(layout.target(3));
        assert_eq!(card.press(&chrome, fourth, window), ArchivePress::Chose);
        let second = middle(layout.profile(1));
        assert_eq!(card.press(&chrome, second, window), ArchivePress::Chose);
        let chosen = card.take().expect("shown").chosen();
        assert_eq!(chosen.target.to_string(), "PDF/A-4");
        assert_eq!(chosen.profile, "at-least-a-scan");
        assert!(!card.shown());
    }

    /// No word runs past the card and the card past no window: as delivered, in a narrow one, and with
    /// letters twice as large. The chosen profile and every target are in sight in each.
    #[test]
    fn every_word_stands_on_the_card_and_the_card_in_the_window() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        for window in [
            (800_u32, 1000_u32, 1.0),
            (320, 480, 1.0),
            (800, 1000, 2.0),
            (1600, 700, 2.0),
        ] {
            let mut card = ArchiveCard::default();
            card.show(Choosing::new());
            for at in 0..Choosing::new().profiles().len() {
                let layout = laid(&chrome, &card, window);
                let (left, top, wide, tall) = layout.card;
                let edge = |pixels: u32| f32::from(u16::try_from(pixels).expect("small"));
                assert!(
                    left >= 0.0 && left + wide <= edge(window.0) + 0.5,
                    "{window:?}"
                );
                assert!(
                    top >= 0.0 && top + tall <= edge(window.1) + 0.5,
                    "{window:?}"
                );
                let inner = wide - layout.pad * 2.0;
                let names = layout.profiles.iter().flat_map(|(name, _)| name);
                for label in layout.title.iter().chain(names) {
                    let mut unseen = DisplayList::new(pdf_render::Size {
                        width: 1.0,
                        height: 1.0,
                    });
                    let end = chrome.label(
                        &mut unseen,
                        label,
                        (0.0, 0.0),
                        layout.size,
                        BOLD.0,
                        CARD_INK,
                    );
                    assert!(end <= inner, "{window:?}: a bold line of {end} in {inner}");
                }
                let sentences = layout.profiles.iter().flat_map(|(_, sentence)| sentence);
                for label in layout.about.iter().chain(&layout.keys).chain(sentences) {
                    let mut unseen = DisplayList::new(pdf_render::Size {
                        width: 1.0,
                        height: 1.0,
                    });
                    let end =
                        chrome.label(&mut unseen, label, (0.0, 0.0), layout.size, PLAIN.0, DIMMED);
                    assert!(end <= inner + 0.5, "{window:?}: a line of {end} in {inner}");
                }
                for (index, target) in Choosing::new().targets().iter().enumerate() {
                    let words = chrome.width(&target.to_string(), layout.size, BOLD.0);
                    assert!(words <= layout.target(index).2, "{window:?}: {target}");
                }
                assert!(layout.shown.contains(&at));
                let chosen = layout.profile(at);
                assert!(chosen.1 + chosen.3 <= top + tall, "{window:?}: {at}");
                let _ = card.move_profile(1);
            }
        }
    }
}
