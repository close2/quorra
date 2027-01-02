//! Which pages are chosen in the list of pages and in its grid, and what a press or a key there does to the
//! choice (ADR 11705).
//!
//! The rules are here and nowhere else. A window says what was pressed — [`PageChoice::press`],
//! [`PageChoice::release`], [`PageChoice::key`], [`PageChoice::round`] — and shows what
//! [`PageChoice::is_chosen`] and [`PageChoice::at`] answer, so that a page chosen with Shift in one window is
//! the page chosen with Shift in every other.
//!
//! **One page chosen by going to it is the page in front, and stays that**: as the person reads on, the choice
//! goes with them ([`PageChoice::turned_to`]), so that what is done to *the page* is done to the one they see.
//! Any other choice stays as it was made until it is made anew.
//!
//! **A choice nobody sees does nothing** ([`PageChoice::seen`]): with the list put away, the commands are for
//! the page in front.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use viewer_core::{Command, Edit, PageWork, WhichPages};

use crate::keys::{Key, Modifiers};

pub mod in_a_window;
pub mod looking;
mod moving;
mod range;

use moving::{Carried, Drag};
pub use moving::{DropAt, EDGE_EVERY, Rectangle, edge_scroll};
pub use range::{NoSuchPages, PagesByName, pages_of};

#[cfg(test)]
mod tests;

/// The pages chosen in one document. See the [module](self).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageChoice {
    /// How many pages the document has.
    count: usize,
    /// The chosen ones, by where they stand.
    chosen: BTreeSet<usize>,
    /// Where a choice made with Shift begins.
    from: Option<usize>,
    /// The page the keyboard is on.
    at: Option<usize>,
    /// The one page chosen is the page in front and goes with it.
    in_front: bool,
    /// What was chosen before the round being dragged, where it adds to that.
    before: Option<BTreeSet<usize>>,
    /// The press that is still down on a page of several chosen: let go without a drag, it chooses that page
    /// alone.
    held: Option<usize>,
    /// What the pointer does with the pages chosen.
    drag: Drag,
    /// The pages that were cut or copied.
    carried: Option<Carried>,
    /// Whether the list or the grid is on the screen.
    seen: bool,
    /// Moved whenever what is shown of the choice is another.
    times: u64,
}

/// The commands of *Choose Pages*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhichOnes {
    /// Every page.
    All,
    /// The first, the third and so on, as they stand: the fronts of sheets printed on both sides.
    Odd,
    /// The second, the fourth and so on.
    Even,
    /// Those as large as the one the keyboard is on.
    SameSize,
    /// Those nothing is drawn on.
    Empty,
    /// Those a person types.
    Range,
    /// Those not chosen now.
    TheOthers,
}

/// How the pages stand: what an arrow and a page of the list come to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rows {
    /// Pages beside one another: one in the list.
    pub across: usize,
    /// Whole rows in sight.
    pub down: usize,
}

/// What a press or a key came to beside the choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Came {
    /// The key is not one of the list's, and keeps the meaning it has over the page.
    NotHere,
    /// It was the list's, and the choice or the page the keyboard is on may be another.
    Here,
    /// This page is to be shown, and the keyboard stays in the list.
    Show(usize),
    /// This page is to be shown, and the keyboard goes to it.
    Read(usize),
    /// The keyboard goes back to the page.
    Leave,
    /// This is to be done to the pages chosen ([`PageChoice::work`]), and the keyboard stays in the list.
    Do(PageWork),
}

impl PageChoice {
    /// The document has `count` pages, of which `front` is in front.
    pub fn of(&mut self, count: usize, front: usize) {
        if self.count == count {
            return;
        }
        self.count = count;
        self.chosen.retain(|page| *page < count);
        self.from = self.from.filter(|page| *page < count);
        self.at = self.at.filter(|page| *page < count);
        self.moved();
        if self.chosen.is_empty() {
            self.turned_to(front);
        }
    }

    /// How many pages there are.
    #[must_use]
    pub const fn pages(&self) -> usize {
        self.count
    }

    /// Whether `page` is chosen.
    #[must_use]
    pub fn is_chosen(&self, page: usize) -> bool {
        self.chosen.contains(&page)
    }

    /// The chosen pages, from the first to the last.
    pub fn chosen(&self) -> impl Iterator<Item = usize> + '_ {
        self.chosen.iter().copied()
    }

    /// How many are chosen.
    #[must_use]
    pub fn len(&self) -> usize {
        self.chosen.len()
    }

    /// Whether none is.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.chosen.is_empty()
    }

    /// The page the keyboard is on.
    #[must_use]
    pub const fn at(&self) -> Option<usize> {
        self.at
    }

    /// A number that is another one whenever what is shown of the choice is.
    #[must_use]
    pub const fn times(&self) -> u64 {
        self.times
    }

    const fn moved(&mut self) {
        self.times = self.times.wrapping_add(1);
    }

    /// Whether the list or the grid is on the screen now.
    pub const fn seen(&mut self, seen: bool) {
        self.seen = seen;
    }

    /// The page in front is `page`.
    pub fn turned_to(&mut self, page: usize) {
        if page >= self.count || !(self.in_front || self.chosen.is_empty() || self.is_only(page)) {
            return;
        }
        if !self.is_only(page) || self.at != Some(page) {
            self.only(page);
        }
        self.in_front = true;
    }

    fn is_only(&self, page: usize) -> bool {
        self.chosen.len() == 1 && self.is_chosen(page)
    }

    /// Chooses `page` and no other, and puts the keyboard there.
    fn only(&mut self, page: usize) {
        self.chosen = BTreeSet::from([page]);
        self.from = Some(page);
        self.at = Some(page);
        self.in_front = false;
        self.moved();
    }

    /// Chooses what lies between where the choice began and `page`, and where `more` what was chosen
    /// already.
    fn up_to(&mut self, page: usize, more: bool) {
        let from = self.from.or(self.at).unwrap_or(page);
        if !more {
            self.chosen.clear();
        }
        self.chosen.extend(between(from, page));
        self.from = Some(from);
        self.at = Some(page);
        self.in_front = false;
        self.moved();
    }

    /// Takes `page` into the choice, or out of it.
    fn other_way(&mut self, page: usize) {
        if !self.chosen.remove(&page) {
            self.chosen.insert(page);
        }
        self.from = Some(page);
        self.at = Some(page);
        self.in_front = false;
        self.moved();
    }

    /// `page` was pressed with `held` down: what is to be shown, where the press alone says so.
    ///
    /// On one of several chosen pages a press without a key chooses nothing yet: it may be the beginning of a
    /// drag of them all. [`Self::release`] says what it was.
    pub fn press(&mut self, page: usize, held: Modifiers) -> Came {
        self.held = None;
        if page >= self.count {
            return Came::Here;
        }
        match (held.shift, held.ctrl) {
            (true, more) => self.up_to(page, more),
            (false, true) => self.other_way(page),
            (false, false) if self.chosen.len() > 1 && self.is_chosen(page) => {
                self.held = Some(page);
                if self.at != Some(page) {
                    self.at = Some(page);
                    self.moved();
                }
            }
            (false, false) => return self.go_to(page),
        }
        Came::Here
    }

    fn go_to(&mut self, page: usize) -> Came {
        self.only(page);
        self.in_front = true;
        Came::Show(page)
    }

    /// The button came up, `dragged` where it had moved the pages meanwhile: they go to where
    /// [`Self::drag`] said last.
    pub fn release(&mut self, dragged: bool) -> Came {
        let held = self.held.take();
        match std::mem::take(&mut self.drag) {
            Drag::To(at) => {
                self.moved();
                at.map_or(Came::Here, |at| self.to_go(at.place()))
            }
            Drag::CalledOff => Came::Here,
            Drag::No => match held {
                Some(page) if !dragged => self.go_to(page),
                _ => Came::Here,
            },
        }
    }

    /// A rectangle is dragged round pages from a place between them: `inside` are those it touches now. With
    /// Shift or Ctrl down they come to what was chosen before.
    pub fn round(&mut self, inside: impl IntoIterator<Item = usize>, held: Modifiers) {
        let adds = held.shift || held.ctrl;
        let before = self.before.get_or_insert_with(|| {
            if adds {
                self.chosen.clone()
            } else {
                BTreeSet::new()
            }
        });
        let count = self.count;
        let mut chosen = before.clone();
        chosen.extend(inside.into_iter().filter(|page| *page < count));
        if chosen != self.chosen {
            self.at = chosen.iter().next_back().copied().or(self.at);
            self.from = chosen.iter().next().copied();
            self.chosen = chosen;
            self.in_front = false;
            self.moved();
        }
    }

    /// The rectangle is finished.
    pub fn round_ends(&mut self) {
        self.before = None;
    }

    /// `key` was pressed in the list with `held` down, where the pages stand as `rows` says.
    ///
    /// An arrow goes to the next page and chooses it alone, with Shift it chooses up to there, and with Ctrl it
    /// goes there and leaves the choice, which Space then adds to or takes from.
    pub fn key(&mut self, key: Key, held: Modifiers, rows: Rows) -> Came {
        if self.count == 0 {
            return Came::NotHere;
        }
        if held.alt {
            let alone = !held.ctrl && !held.shift;
            let goes = alone.then(|| self.goes(key, rows)).flatten();
            return goes.unwrap_or(Came::NotHere);
        }
        if let Some(came) = self.done_by(key, held) {
            return if matches!(came, Came::Do(_)) && self.chosen.is_empty() {
                Came::Here
            } else {
                came
            };
        }
        if let Some(to) = self.leads_to(key, rows) {
            match (held.shift, held.ctrl) {
                (true, more) => self.up_to(to, more),
                (false, true) => {
                    self.at = Some(to);
                    self.moved();
                }
                (false, false) => self.only(to),
            }
            return Came::Here;
        }
        match key {
            Key::A if held.ctrl && !held.shift => self.all(),
            Key::Space => match self.at {
                Some(at) if held.ctrl => self.other_way(at),
                Some(at) if held.shift => self.up_to(at, false),
                Some(at) => return self.go_to(at),
                None => {}
            },
            Key::Enter if held == Modifiers::NONE => match self.at {
                Some(at) => {
                    let _ = self.go_to(at);
                    return Came::Read(at);
                }
                None => return Came::Leave,
            },
            // First what is being dragged, then what was cut, then the pages chosen, then the list.
            Key::Escape if matches!(self.drag, Drag::To(_)) => {
                self.drag = Drag::CalledOff;
                self.moved();
            }
            Key::Escape if self.carried.as_ref().is_some_and(|carried| carried.cut) => {
                self.carried = None;
                self.moved();
            }
            Key::Escape if self.chosen.len() > 1 => match self.at {
                Some(at) => self.only(at),
                None => self.none(),
            },
            Key::Escape => return Came::Leave,
            _ => return Came::NotHere,
        }
        Came::Here
    }

    /// The page `key` leads to, where it is one that goes among the pages.
    fn leads_to(&self, key: Key, rows: Rows) -> Option<usize> {
        let last = self.count.checked_sub(1)?;
        let across = rows.across.max(1);
        let Some(at) = self.at else {
            return match key {
                Key::Up
                | Key::Down
                | Key::Left
                | Key::Right
                | Key::PageUp
                | Key::PageDown
                | Key::Home => Some(0),
                Key::End => Some(last),
                _ => None,
            };
        };
        let back = |by: usize| at.checked_sub(by);
        let on = |by: usize| Some(at.saturating_add(by)).filter(|to| *to <= last);
        let a_page = across.saturating_mul(rows.down.max(1));
        let to = match key {
            Key::Left if across > 1 => back(1),
            Key::Right if across > 1 => on(1),
            Key::Up => back(across),
            // Below the last whole row, the last page.
            Key::Down => on(across)
                .or_else(|| (at.checked_div(across) < last.checked_div(across)).then_some(last)),
            Key::PageUp => back(a_page).or_else(|| at.checked_rem(across)),
            Key::PageDown => on(a_page).or(Some(last)),
            Key::Home => Some(0),
            Key::End => Some(last),
            _ => return None,
        };
        // At the end of the way it stays where it is.
        Some(to.unwrap_or(at))
    }

    /// Chooses every page.
    pub fn all(&mut self) {
        self.these(0..self.count);
    }

    /// Chooses `pages` and no others. The keyboard goes to the first of them where it is on none.
    pub fn these(&mut self, pages: impl IntoIterator<Item = usize>) {
        let count = self.count;
        self.chosen = pages.into_iter().filter(|page| *page < count).collect();
        self.in_front = false;
        if self.at.is_none_or(|at| !self.is_chosen(at)) {
            self.at = self.chosen.first().copied().or(self.at);
        }
        self.from = self.at;
        self.moved();
    }

    /// Chooses none. The page in front is the one that is done to then.
    pub fn none(&mut self) {
        self.these([]);
    }

    /// The pages `which` names, where that is known without reading them or asking.
    #[must_use]
    pub fn at_once(&self, which: WhichOnes) -> Option<Vec<usize>> {
        let every = 0..self.count;
        Some(match which {
            WhichOnes::All => every.collect(),
            WhichOnes::Odd => every.step_by(2).collect(),
            WhichOnes::Even => every.skip(1).step_by(2).collect(),
            WhichOnes::TheOthers => every.filter(|page| !self.is_chosen(*page)).collect(),
            WhichOnes::SameSize | WhichOnes::Empty | WhichOnes::Range => return None,
        })
    }

    /// Every page went where `went` says, or went away, and there are `count` now: the choice goes with
    /// them.
    ///
    /// Where all that was chosen is gone, the page that stands there now is chosen, so that the list stays
    /// where a person was at work and the next command is for a page they see. Pages that came back into a
    /// list on the screen are chosen, as they were when they went.
    pub fn follow(&mut self, went: &[Option<usize>], count: usize) {
        let to = |page: usize| went.get(page).copied().flatten();
        let goes = |page: Option<usize>| page.and_then(to);
        // The next page that stayed took the place of one that went, and else the last one.
        let near = self.at.and_then(|at| {
            went.iter()
                .skip(at)
                .find_map(|to| *to)
                .or_else(|| count.checked_sub(1))
        });
        let stayed: BTreeSet<usize> = went.iter().flatten().copied().collect();
        self.count = count;
        self.before = None;
        self.held = None;
        if matches!(self.drag, Drag::To(_)) {
            self.drag = Drag::CalledOff;
        }
        self.carried = self.carried.take().and_then(|carried| {
            let pages: BTreeSet<usize> =
                carried.pages.iter().filter_map(|page| to(*page)).collect();
            (!pages.is_empty()).then_some(Carried { pages, ..carried })
        });
        if self.seen && stayed.len() < count {
            self.these((0..count).filter(|page| !stayed.contains(page)));
            return;
        }
        self.chosen = self.chosen.iter().filter_map(|page| to(*page)).collect();
        self.from = goes(self.from);
        self.at = goes(self.at).or(near);
        if self.chosen.is_empty() {
            let in_front = self.in_front;
            if let Some(at) = self.at {
                self.only(at);
            }
            self.in_front = in_front;
        }
        self.moved();
    }

    /// The pages a command is for: those chosen, where a person sees them, and else the one in front.
    #[must_use]
    pub fn which(&self) -> WhichPages {
        if self.stands() {
            WhichPages::These(self.chosen().collect())
        } else {
            WhichPages::InFront
        }
    }

    /// Whether a choice other than the page in front is in sight.
    fn stands(&self) -> bool {
        self.seen && !self.in_front && !self.chosen.is_empty()
    }

    /// How many pages a command is for.
    #[must_use]
    pub fn for_how_many(&self) -> usize {
        if self.stands() { self.len() } else { 1 }
    }

    /// `command` for the chosen pages, where it is one for the page in front that can be for several.
    #[must_use]
    pub fn aimed(&self, command: Command) -> Command {
        match command {
            Command::Edit(Edit::Pages {
                which: WhichPages::InFront,
                work,
            }) => Command::Edit(Edit::Pages {
                which: self.which(),
                work,
            }),
            other => other,
        }
    }

    /// The line under the list, and what a screen reader says of it: how many are chosen, where it is more
    /// than the one a person is at, or that they are cut or copied.
    #[must_use]
    pub fn says(&self) -> Option<String> {
        self.says_what_is_carried()
            .or_else(|| (self.len() > 1).then(|| pages_chosen(self.len(), self.count)))
    }
}

/// *3 of 12 pages chosen*.
#[must_use]
pub fn pages_chosen(chosen: usize, count: usize) -> String {
    format!("{chosen} of {count} pages chosen")
}

/// From one page to another, whichever comes first.
fn between(one: usize, other: usize) -> RangeInclusive<usize> {
    one.min(other)..=one.max(other)
}
