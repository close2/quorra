//! Moving the chosen pages within their document: dragged to another place, sent there with the arrows, or cut
//! and pasted (ADR 11749).
//!
//! What is asked for is a [`PageWork`] for the pages chosen; where nothing would be another, nothing is asked,
//! so that a page let go where it stood is no change to take back.

use std::collections::BTreeSet;
use std::time::Duration;

use viewer_core::{Command, Edit, PageWork, ViewTurn, WhichPages};

use super::{Came, PageChoice, Rows};
use crate::keys::{Key, Modifiers};

/// How near an edge of the list pages are held for it to scroll on, in logical pixels.
const EDGE: f32 = 32.0;

/// The most it scrolls at a time, in logical pixels: where they are held over the edge or past it.
const MOST_AT_A_TIME: f32 = 24.0;

/// How often it does.
pub const EDGE_EVERY: Duration = Duration::from_millis(30);

/// How far a list `height` high scrolls on now, with pages held at `y` in it: less than nothing is up. The
/// nearer to the edge, the faster.
#[must_use]
pub fn edge_scroll(y: f32, height: f32) -> f32 {
    // In a list lower than three edges the middle third stays still.
    let edge = EDGE.min(height / 3.0).max(1.0);
    let (above, below) = (edge - y, y - (height - edge));
    (below.max(0.0) - above.max(0.0)).clamp(-edge, edge) / edge * MOST_AT_A_TIME
}

/// Pages that were cut or copied, waiting to be pasted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Carried {
    /// Which, by where they stand now.
    pub(super) pages: BTreeSet<usize>,
    /// They go from where they stand; else a second one of each is made.
    pub(super) cut: bool,
}

/// A place among the pages: beside this one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropAt {
    /// The page the line is drawn beside.
    pub page: usize,
    /// Behind it, and not before it.
    pub behind: bool,
}

/// A rectangle: its left and its top, its width and its height.
pub type Rectangle = (f32, f32, f32, f32);

impl DropAt {
    /// The place nearest to the point `at` among `cells`, the pages in sight with what each stands in.
    ///
    /// It is before the page or behind it by the half the point is in, from side to side where pages stand
    /// beside one another (`across` more than one), and else from top to bottom.
    #[must_use]
    pub fn near(
        cells: impl IntoIterator<Item = (usize, Rectangle)>,
        (x, y): (f32, f32),
        across: usize,
    ) -> Option<Self> {
        let off = |at: f32, from: f32, long: f32| (from - at).max(at - (from + long)).max(0.0);
        // The row first, and then the page in it: what is right of the last page belongs to that row.
        let far = |cell: &Rectangle| (off(y, cell.1, cell.3), off(x, cell.0, cell.2));
        cells
            .into_iter()
            .min_by(|(_, one), (_, other)| {
                let (one, other) = (far(one), far(other));
                one.0.total_cmp(&other.0).then(one.1.total_cmp(&other.1))
            })
            .map(|(page, (left, top, wide, high))| Self {
                page,
                behind: if across > 1 {
                    x > left + wide / 2.0
                } else {
                    y > top + high / 2.0
                },
            })
    }

    /// The line that shows it beside its page's `cell`, `thick` wide.
    #[must_use]
    pub fn line(self, (left, top, wide, high): Rectangle, across: usize, thick: f32) -> Rectangle {
        let half = thick / 2.0;
        if across > 1 {
            let x = if self.behind { left + wide } else { left };
            (x - half, top, thick, high)
        } else {
            let y = if self.behind { top + high } else { top };
            (left, y - half, wide, thick)
        }
    }

    /// The place as the page that stands there now, counted from nought; one past the last behind all.
    #[must_use]
    pub const fn place(self) -> usize {
        self.page.saturating_add(self.behind as usize)
    }
}

/// What the pointer does with the pages chosen while the button is down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Drag {
    /// It has not moved them.
    #[default]
    No,
    /// It carries them, and they would go there if the button came up now.
    To(Option<DropAt>),
    /// It did, until Escape: nothing comes of it any more.
    CalledOff,
}

impl PageChoice {
    /// The pages chosen are dragged, and would stand `at` if they were let go now; nowhere in the document
    /// where it is `None`. How many they are, which is none where the press took its page out of the
    /// choice, and after Escape.
    pub fn drag(&mut self, at: Option<DropAt>) -> usize {
        if self.drag == Drag::CalledOff || !self.at.is_some_and(|at| self.is_chosen(at)) {
            return 0;
        }
        let to = Drag::To(at.filter(|at| at.page < self.count));
        if self.drag != to {
            self.drag = to;
            self.moved();
        }
        self.chosen.len()
    }

    /// How many pages the pointer carries.
    #[must_use]
    pub fn carries(&self) -> usize {
        match self.drag {
            Drag::To(_) => self.chosen.len(),
            Drag::No | Drag::CalledOff => 0,
        }
    }

    /// Where the line is drawn that says where the dragged pages go.
    #[must_use]
    pub const fn drop_at(&self) -> Option<DropAt> {
        match self.drag {
            Drag::To(at) => at,
            Drag::No | Drag::CalledOff => None,
        }
    }

    /// The pages chosen put before the page that stands at `place`, where that changes anything.
    pub(super) fn to_go(&self, place: usize) -> Came {
        let (Some(first), Some(last)) = (self.chosen.first(), self.chosen.last()) else {
            return Came::Here;
        };
        let together = last.saturating_sub(*first) < self.chosen.len();
        if together && (*first..=last.saturating_add(1)).contains(&place) {
            return Came::Here;
        }
        Came::Do(PageWork::Before(place))
    }

    /// `work` for the pages chosen, as [`Came::Do`] asks for it.
    #[must_use]
    pub fn work(&self, work: PageWork) -> Command {
        Command::Edit(Edit::Pages {
            which: WhichPages::These(self.chosen().collect()),
            work,
        })
    }

    /// The pages chosen are kept to be pasted, and leave where they stand where they were `cut`.
    fn carry(&mut self, cut: bool) {
        self.carried = (!self.chosen.is_empty()).then(|| Carried {
            pages: self.chosen.clone(),
            cut,
        });
        self.moved();
    }

    /// The pages that are kept are chosen and go behind those that were, or a second one of each does.
    fn paste(&mut self) -> Came {
        let Some(carried) = self.carried.clone() else {
            return Came::Here;
        };
        let place = self
            .chosen
            .last()
            .copied()
            .or(self.at)
            .map_or(self.count, |last| last.saturating_add(1));
        self.these(carried.pages);
        if carried.cut {
            self.carried = None;
            self.to_go(place)
        } else {
            Came::Do(PageWork::CopyBefore(place))
        }
    }

    /// The pages that are cut and wait to be pasted, for which they are drawn paler.
    pub fn cut(&self) -> impl Iterator<Item = usize> + '_ {
        let carried = self.carried.iter().filter(|carried| carried.cut);
        carried.flat_map(|carried| carried.pages.iter().copied())
    }

    /// Whether `page` is one of them.
    #[must_use]
    pub fn is_cut(&self, page: usize) -> bool {
        self.carried
            .as_ref()
            .is_some_and(|carried| carried.cut && carried.pages.contains(&page))
    }

    /// An arrow with Alt: the pages chosen go that way together, by one place or by a row.
    pub(super) fn goes(&self, key: Key, rows: Rows) -> Option<Came> {
        let (first, last) = (*self.chosen.first()?, *self.chosen.last()?);
        let by = match key {
            Key::Left | Key::Right => 1,
            Key::Up | Key::Down => rows.across.max(1),
            _ => return None,
        };
        Some(match key {
            Key::Left | Key::Up => self.to_go(first.saturating_sub(by)),
            // Before the one behind those they pass.
            _ => self.to_go(last.saturating_add(1).saturating_add(by).min(self.count)),
        })
    }

    /// What `key` with `held` down does to the pages chosen, where it is a key for that.
    pub(super) fn done_by(&mut self, key: Key, held: Modifiers) -> Option<Came> {
        Some(match (key, held.ctrl, held.shift) {
            (Key::Delete, false, false) => Came::Do(PageWork::Delete),
            (Key::R, false, false) => Came::Do(PageWork::Turn(ViewTurn::Quarter)),
            (Key::R, false, true) => Came::Do(PageWork::Turn(ViewTurn::ThreeQuarters)),
            (Key::X, true, false) => {
                self.carry(true);
                Came::Here
            }
            (Key::C, true, false) => {
                self.carry(false);
                Came::Here
            }
            (Key::V, true, false) => self.paste(),
            _ => return None,
        })
    }

    /// That the pages chosen are those cut or copied, for the line under the list.
    pub(super) fn says_what_is_carried(&self) -> Option<String> {
        let carried = self.carried.as_ref()?;
        let done = match (carried.cut, carried.pages == self.chosen) {
            (true, _) => "cut, not pasted yet",
            (false, true) => "copied",
            (false, false) => return None,
        };
        Some(match carried.pages.len() {
            1 => format!("1 page {done}"),
            many => format!("{many} pages {done}"),
        })
    }
}
