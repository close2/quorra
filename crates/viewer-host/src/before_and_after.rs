//! What a task that writes a whole document anew does to its pages, before anything is saved: which of them
//! look different, and any page as it is now and as it will be, one over the other (ADRs 11054, 11693, 11695).
//!
//! [`BeforeAndAfter`] holds the comparison, which runs in the confined worker beside the dialogue, and says
//! at any moment what a dialogue of rows shows of it. Nothing waits for it: a file can be saved while its
//! pages are still compared. The dialogue it stands in says which pages its own sentences have announced, and
//! a page that looks different and is not among them is marked, for that is a fault of this program. What it
//! announced of the look itself, pictures with fewer dots, is told to the worker, which finds what is more
//! than that ([`Announced`], ADR 11739).
//!
//! **One page is looked at at a time, in the place of the rows.** The two drawings lie on the same spot, so
//! what changed is what moves when one takes the other's place. The space bar or the pointer held down shows
//! the page as it is now, and a tick does the same for whoever cannot hold a key.

use std::collections::BTreeSet;

use pdf_difference_worker::{
    Announced, AskedOfTwo, Beside, Bounds, Drawn, Expected, LookedAt, One, Two,
};

use crate::archiving::Wake;
use crate::smaller::{Did, Id, Kind, Picture, Row as Shows};

/// The most pages that have a row of their own. The others are reached from page to page.
const MOST_ROWS: usize = 100;

/// Which row a number of [`Id::Beside`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    /// How many pages look different.
    Sum,
    /// How many of them nobody announced.
    Unannounced,
    /// How many have no row.
    Rest,
    /// Back from the page to the rows.
    Back,
    /// The page.
    Picture,
    /// The tick that shows it as it is now.
    AsItIs,
    Next,
    Previous,
    /// A page that looks different, by its place among those.
    Page(usize),
}

/// The rows that have a number of their own, in its order.
const ROWS: [Row; 8] = [
    Row::Sum,
    Row::Unannounced,
    Row::Rest,
    Row::Back,
    Row::Picture,
    Row::AsItIs,
    Row::Next,
    Row::Previous,
];

/// The number of the first page's row.
const PAGES: usize = 100;

impl Row {
    fn id(self) -> Id {
        let number = match self {
            Self::Page(at) => at.saturating_add(PAGES),
            other => ROWS.iter().position(|row| *row == other).unwrap_or(PAGES), // it is in the list.
        };
        Id::Beside(u16::try_from(number).unwrap_or(u16::MAX)) // not a repair: MOST_ROWS is far below it.
    }

    fn of(id: Id) -> Option<Self> {
        let Id::Beside(number) = id else {
            return None;
        };
        let number = usize::from(number);
        match number.checked_sub(PAGES) {
            Some(at) => Some(Self::Page(at)),
            None => ROWS.get(number).copied(),
        }
    }
}

/// The page that is looked at.
#[derive(Debug)]
struct Looking {
    /// Its number, from one.
    page: usize,
    /// The pages that are gone through from here, in their order.
    among: Vec<usize>,
    /// The row it was opened from.
    from: Id,
    /// Whether the tick is set.
    ticked: bool,
    /// Whether the key or the pointer is held down.
    held: bool,
}

/// The two documents, and the page that is looked at.
#[derive(Debug)]
pub struct BeforeAndAfter {
    two: Two,
    looking: Option<Looking>,
    /// The page a drawing is waited for, from one.
    awaited: Option<usize>,
    /// How many drawings came.
    drawings: u64,
    /// Whether the person wanted no more pages compared.
    stopped: bool,
    /// The row the person was on before they looked at a page.
    came_from: Option<Id>,
    /// Whether what was marked is to be gone, and nothing else ([`Expected::BlackedOut`]).
    blacked_out: bool,
}

impl BeforeAndAfter {
    /// Begins to compare the document as it `was` with the one it will be, of whose look this much is
    /// `announced`. `wake` is called when there is something new, for a window whose loop can be woken from
    /// another thread.
    #[must_use]
    pub fn of(was: One, is: One, announced: Announced, wake: Wake) -> Self {
        let blacked_out = announced.everywhere == Expected::BlackedOut;
        let asked = AskedOfTwo {
            was,
            is,
            announced,
            bounds: Bounds::default(),
            program: None,
        };
        let two = Two::start(asked, move || {
            if let Some(wake) = &wake {
                wake();
            }
        });
        Self {
            two,
            looking: None,
            awaited: None,
            drawings: 0,
            stopped: false,
            came_from: None,
            blacked_out,
        }
    }

    /// Takes in what has come; whether there is something new to show.
    pub fn look(&mut self) -> bool {
        let moved = self.two.collect();
        if moved
            && let Some((page, _)) = self.two.drawn()
            && self.awaited == page.checked_add(1)
        {
            self.awaited = None;
            self.drawings = self.drawings.saturating_add(1);
        }
        moved
    }

    /// Whether something more is to come.
    #[must_use]
    pub fn is_at_work(&self) -> bool {
        self.compares() || self.awaited.is_some()
    }

    /// Whether pages are still compared.
    #[must_use]
    pub const fn compares(&self) -> bool {
        !self.two.is_over()
    }

    /// The person wants no more pages compared. What was found stays.
    pub fn stop(&mut self) {
        self.stopped = true;
        self.two.enough();
    }

    /// Opens `page`, counted from one, from the row `from`, with `among` as the pages that are gone through
    /// from there.
    pub fn open(&mut self, page: usize, among: Vec<usize>, from: Id) {
        let ticked = self.looking.as_ref().is_some_and(|looking| looking.ticked);
        self.looking = Some(Looking {
            page,
            among,
            from,
            ticked,
            held: false,
        });
        let Some(at) = page.checked_sub(1) else {
            return; // No document has a page nought, and its drawing is the one that does not come.
        };
        self.awaited = Some(page);
        self.two.draw(at);
    }

    /// Goes back from a page to the rows; whether one was looked at.
    pub fn goes_back(&mut self) -> bool {
        self.awaited = None;
        let Some(looking) = self.looking.take() else {
            return false;
        };
        self.came_from = Some(looking.from);
        true
    }

    /// Takes in what a person did in one of its rows.
    pub fn did(&mut self, did: &Did) {
        match did {
            Did::Held(id, down) => {
                if let (Some(Row::Picture), Some(looking)) = (Row::of(*id), &mut self.looking) {
                    looking.held = *down;
                }
            }
            Did::Pressed(id) => match Row::of(*id) {
                Some(Row::Back) => {
                    self.goes_back();
                }
                Some(Row::AsItIs | Row::Picture) => {
                    if let Some(looking) = &mut self.looking {
                        looking.ticked = !looking.ticked;
                    }
                }
                Some(Row::Next) => self.goes(Way::Next),
                Some(Row::Previous) => self.goes(Way::Previous),
                Some(Row::Page(at)) => {
                    let among = self.different();
                    if let Some(page) = among.get(at).copied() {
                        self.open(page, among, *id);
                    }
                }
                Some(Row::Unannounced) => {
                    let among = self.unannounced();
                    if let Some(first) = among.first().copied() {
                        self.open(first, among, *id);
                    }
                }
                Some(Row::Sum | Row::Rest) | None => {}
            },
            Did::Typed(..) | Did::Stopped => {}
        }
    }

    fn goes(&mut self, way: Way) {
        let Some(looking) = &self.looking else {
            return;
        };
        if let Some(page) = looking.beside(way) {
            let (among, from) = (looking.among.clone(), looking.from);
            self.open(page, among, from);
        }
    }

    /// The pages that are known to look different, from one.
    #[must_use]
    pub fn different(&self) -> Vec<usize> {
        self.two
            .found()
            .iter()
            .filter(|(_, looked_at)| looked_at.is_different())
            .filter_map(|(at, _)| at.checked_add(1))
            .collect()
    }

    /// Those of them on which more is different than what was announced, from one and in their order.
    fn unannounced(&self) -> Vec<usize> {
        self.two
            .found()
            .iter()
            .filter(|(_, looked_at)| {
                matches!(looked_at, LookedAt::Drawn(beside)
                    if !beside.unexpected.is_empty())
            })
            .filter_map(|(at, _)| at.checked_add(1))
            .collect()
    }

    /// The row the keyboard goes back to after a page was looked at.
    #[must_use]
    pub const fn came_from(&self) -> Option<Id> {
        self.came_from
    }

    /// Which pages look different, as rows.
    #[must_use]
    pub fn rows(&self) -> Vec<Shows> {
        let different = self.different();
        let unannounced = self.unannounced();
        let mut rows = vec![self.sum(different.len())];
        if !unannounced.is_empty() {
            rows.push(row(
                Row::Unannounced,
                Kind::Opens { back: false },
                match (unannounced.len(), self.blacked_out) {
                    (1, false) => "Of one of them nothing above says so".to_owned(),
                    (many, false) => format!("Of {many} of them nothing above says so"),
                    (many, true) => format!("On {} something else changed too", pages(many)),
                },
                "That is a fault of this program and not of your document. Look at the page before you \
                 keep the copy.",
            ));
        }
        for (at, page) in (0_usize..).zip(&different).take(MOST_ROWS) {
            let mut shows = row(
                Row::Page(at),
                Kind::Opens { back: false },
                format!("Page {page}"),
                "",
            );
            let found = page.checked_sub(1).and_then(|at| self.two.found().get(&at));
            if let Some(LookedAt::Drawn(beside)) = found {
                shows.value = how(beside);
            }
            if unannounced.binary_search(page).is_ok() {
                let words = if self.blacked_out {
                    "Something changed outside the boxes."
                } else {
                    "Nothing above says so."
                };
                words.clone_into(&mut shows.sentence);
            }
            rows.push(shows);
        }
        if let more @ 1.. = different.len().saturating_sub(MOST_ROWS) {
            let words = format!(
                "And {} more. From one page you can go on to the next.",
                pages(more)
            );
            rows.push(row(Row::Rest, Kind::Words, "", words));
        }
        rows
    }

    /// How many pages look different, and what is not known.
    fn sum(&self, different: usize) -> Shows {
        let Some((was, is)) = self.two.pages() else {
            return if self.two.is_over() {
                row(
                    Row::Sum,
                    Kind::One,
                    "The pages could not be compared",
                    "Nothing is known of whether they look different.",
                )
            } else {
                row(
                    Row::Sum,
                    Kind::One,
                    "The pages are being compared",
                    WITHOUT_WAITING,
                )
            };
        };
        let (both, found) = (was.min(is), self.two.found().len());
        let title = match different {
            0 if found < both => format!("None of {} looks different so far", pages(both)),
            0 => "No page looks different".to_owned(),
            1 => format!("1 of {} looks different", pages(both)),
            many => format!("{many} of {} look different", pages(both)),
        };
        let mut said = Vec::new();
        if self.compares() {
            said.push(WITHOUT_WAITING.to_owned());
        } else if found < both {
            let why = if self.stopped {
                "Stopped"
            } else {
                "It ended early"
            };
            let rest = pages(both.saturating_sub(found));
            said.push(format!("{why}: {rest} not compared."));
        }
        let not = |looked_at: &&LookedAt| match looked_at {
            LookedAt::Not => true,
            LookedAt::Drawn(beside) => beside.unread,
        };
        if let many @ 1.. = self.two.found().values().filter(not).count() {
            said.push(format!(
                "{} could not be drawn whole, and may look different too.",
                pages(many)
            ));
        }
        if let more @ 1.. = is.saturating_sub(was) {
            said.push(format!("{} added at the end.", pages(more)));
        }
        if let fewer @ 1.. = was.saturating_sub(is) {
            said.push(format!("{} missing at the end.", pages(fewer)));
        }
        let mut shows = row(Row::Sum, Kind::One, title, said.join(" "));
        if self.compares() {
            shows.value = format!("{found} compared so far");
        }
        shows
    }

    /// The page that is looked at, as rows in the place of all others, and the row the keyboard is on first.
    #[must_use]
    pub fn page(&self) -> Option<(Vec<Shows>, Id)> {
        let looking = self.looking.as_ref()?;
        let page = looking.page;
        let original = looking.ticked || looking.held;
        let drawn = (self.two.drawn())
            .filter(|(at, _)| self.awaited.is_none() && at.checked_add(1) == Some(page))
            .and_then(|(_, drawn)| drawn);
        let title = if original {
            format!("Page {page} as it is now")
        } else {
            format!("Page {page} as it will be")
        };
        let found = page.checked_sub(1).and_then(|at| self.two.found().get(&at));
        let sentence = match (drawn, found) {
            (None, _) if self.awaited.is_some() => "It is being drawn.".to_owned(),
            (None, _) => "This page cannot be drawn.".to_owned(),
            (Some(drawn), Some(LookedAt::Drawn(beside))) => where_it_differs(beside, drawn),
            (Some(_), Some(LookedAt::Not) | None) => {
                "It is not known yet whether the two look different.".to_owned()
            }
        };
        let picture = Picture {
            number: if drawn.is_some() { self.drawings } else { 0 },
            drawn: drawn.cloned(),
            original,
        };
        let mut rows = vec![
            row(
                Row::Back,
                Kind::Opens { back: true },
                "Back to the list",
                "",
            ),
            row(Row::Picture, Kind::Picture(picture), title, sentence),
            row(
                Row::AsItIs,
                Kind::Tick(looking.ticked),
                "Show the page as it is now",
                "Or hold the space bar on the page, or the pointer.",
            ),
        ];
        for (at, way, title) in [
            (Row::Next, Way::Next, "Next page of the list"),
            (Row::Previous, Way::Previous, "Previous page of the list"),
        ] {
            let back = matches!(way, Way::Previous);
            if let Some(page) = looking.beside(way) {
                let mut shows = row(at, Kind::Opens { back }, title, "");
                shows.value = format!("page {page}");
                rows.push(shows);
            }
        }
        Some((rows, Row::Picture.id()))
    }
}

/// What is said while pages are compared.
const WITHOUT_WAITING: &str = "You can save without waiting for the rest.";

/// Which way one goes through the pages.
#[derive(Debug, Clone, Copy)]
enum Way {
    Next,
    Previous,
}

impl Looking {
    /// The page that is next that way, where there is one.
    fn beside(&self, way: Way) -> Option<usize> {
        match way {
            Way::Next => self.among.iter().find(|page| **page > self.page),
            Way::Previous => self.among.iter().rev().find(|page| **page < self.page),
        }
        .copied()
    }
}

fn row(id: Row, kind: Kind, title: impl Into<String>, sentence: impl Into<String>) -> Shows {
    Shows {
        id: id.id(),
        kind,
        title: title.into(),
        value: String::new(),
        sentence: sentence.into(),
    }
}

fn pages(many: usize) -> String {
    match many {
        1 => "1 page".to_owned(),
        many => format!("{many} pages"),
    }
}

/// How different a page is, in a word or two.
fn how(beside: &Beside) -> String {
    match (beside.reshaped, beside.places.len()) {
        (true, _) => "it has another size or is turned".to_owned(),
        (false, 1) => "in 1 place".to_owned(),
        (false, many) => format!("in {many} places"),
    }
}

/// The most parts of a page that are named one by one. Where there are more it is all over it.
const MOST_PARTS: usize = 4;

/// Where a page looks different, for whoever cannot see it or does not know where to look.
fn where_it_differs(beside: &Beside, drawn: &Drawn) -> String {
    if beside.reshaped {
        return "It has another size or is turned.".to_owned();
    }
    if beside.places.is_empty() {
        return "The two look the same.".to_owned();
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "a page's extent in dots is far below what a float counts exactly"
    )]
    let (wide, high) = (
        drawn.width as f32 / drawn.dots,
        drawn.height as f32 / drawn.dots,
    );
    let third = |at: f32, of: f32| match at / of {
        part if part < 1.0 / 3.0 => 0_u8,
        part if part < 2.0 / 3.0 => 1,
        _ => 2,
    };
    let parts: BTreeSet<(u8, u8)> = (beside.places.iter())
        .map(|place| {
            let (x, y) = (
                f32::midpoint(place.min.x, place.max.x),
                f32::midpoint(place.min.y, place.max.y),
            );
            // A page's heights are counted from below.
            (third(high - y, high), third(x, wide))
        })
        .collect();
    if parts.len() > MOST_PARTS {
        return "It looks different in many places all over the page.".to_owned();
    }
    let named: Vec<&str> = parts
        .into_iter()
        .map(|part| match part {
            (0, 0) => "at the top left",
            (0, 1) => "at the top",
            (0, _) => "at the top right",
            (1, 0) => "at the left",
            (1, 1) => "in the middle",
            (1, _) => "at the right",
            (_, 0) => "at the bottom left",
            (_, 1) => "at the bottom",
            _ => "at the bottom right",
        })
        .collect();
    format!("It looks different {}.", named.join(", "))
}

#[cfg(test)]
pub(crate) mod tests;
