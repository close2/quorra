//! What the dialogue of *Make Smaller…* shows at any moment: its sentences, its rows and what is said
//! under them (ADR 11587).

use std::sync::Arc;

use pdf_difference_worker::Drawn;
use pdf_transform::smaller::at_most::Tried;
use pdf_transform::smaller::size;
use pdf_transform::weigh::Share;

use super::runner::{Asked, LONGEST, NoAnswer};
use super::{Came, Choice, DRAWN_AT, GO, HeavyPage, Loss, Making, Shares, TITLE, Way};
use crate::before_and_after::BeforeAndAfter;
use crate::untrusted;

/// The most bytes of a name a document gives a font or a file.
const NAME_BYTES: usize = 120;

/// The most pages a sentence names one by one.
const MOST_NAMED: usize = 4;

/// The colours of the bar, one for each part of it from the left: red, green and blue. They are told apart
/// by who sees no red or no green too, and stand out from a light and from a dark window. Nothing is said by
/// colour alone: each part has its row, with its name and its share.
pub const SHADES: [(u8, u8, u8); 5] = [
    (0x00, 0x72, 0xb2),
    (0xe6, 0x9f, 0x00),
    (0x00, 0x9e, 0x73),
    (0xcc, 0x79, 0xa7),
    (0x8c, 0x8c, 0x8c),
];

/// Which row it is. It stays the same while what the row says changes, so that a window can keep the
/// keyboard where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Id {
    /// The bar with the shares.
    Bar,
    /// One share.
    Share(Share),
    /// One of its largest, counted from 0.
    One(Share, u8),
    /// What is in none of the shares.
    Rest,
    /// One of the ways.
    Choice(Choice),
    /// The line for a size.
    Size,
    /// What the way that is chosen takes from the document.
    Losses,
    /// The tick that draws the heavy pages.
    Draw,
    /// The heavy pages that stay as they are.
    Heavy,
    /// What brings the rest into sight.
    More,
    /// The resolution heavy pages are drawn at.
    Dots(u16),
    /// Pictures in grey.
    Grey,
    /// A row of the archive's three steps, which [`crate::archiving::steps`] numbers.
    Archive(u16),
    /// A row of what looks different, which [`crate::before_and_after`] numbers.
    Beside(u16),
}

/// The number of the archive's first row.
const ARCHIVE: u32 = 10_000;

/// The number of the first row of what looks different: past every other.
const BESIDE: u32 = 100_000;

impl Id {
    /// The row as a number, for a window that is not written in Rust.
    #[must_use]
    pub fn number(self) -> u32 {
        let place = |found: Option<usize>| {
            found
                .and_then(|place| u32::try_from(place).ok())
                .unwrap_or_default() // not a repair: each is found in the list of all there are.
        };
        let share = |share| place(Share::ALL.iter().position(|one| *one == share));
        match self {
            Self::Bar => 0,
            Self::Share(one) => share(one).saturating_add(1),
            Self::Rest => 9,
            Self::Choice(choice) => {
                place(Choice::ALL.iter().position(|one| *one == choice)).saturating_add(10)
            }
            Self::Size => 20,
            Self::Losses => 21,
            Self::Draw => 22,
            Self::Heavy => 23,
            Self::More => 24,
            Self::Grey => 25,
            Self::Dots(dots) => {
                place(DRAWN_AT.iter().position(|one| *one == dots)).saturating_add(30)
            }
            Self::Archive(row) => ARCHIVE.saturating_add(u32::from(row)),
            Self::Beside(row) => BESIDE.saturating_add(u32::from(row)),
            Self::One(one, at) => share(one)
                .saturating_add(1)
                .saturating_mul(100)
                .saturating_add(u32::from(at)),
        }
    }

    /// The row with this number, or `None`.
    #[must_use]
    pub fn numbered(number: u32) -> Option<Self> {
        let at = |from: u32| usize::try_from(number.checked_sub(from)?).ok();
        Some(match number {
            0 => Self::Bar,
            1..=8 => Self::Share(*Share::ALL.get(at(1)?)?),
            9 => Self::Rest,
            10..=19 => Self::Choice(*Choice::ALL.get(at(10)?)?),
            20 => Self::Size,
            21 => Self::Losses,
            22 => Self::Draw,
            23 => Self::Heavy,
            24 => Self::More,
            25 => Self::Grey,
            30..=39 => Self::Dots(*DRAWN_AT.get(at(30)?)?),
            BESIDE.. => Self::Beside(u16::try_from(number.checked_sub(BESIDE)?).ok()?),
            ARCHIVE.. => Self::Archive(u16::try_from(number.checked_sub(ARCHIVE)?).ok()?),
            _ => Self::One(
                *Share::ALL.get(at(100)?.checked_div(100)?)?,
                u8::try_from(number.checked_rem(100)?).ok()?,
            ),
        })
    }
}

/// One part of the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slice {
    /// How wide it is, of a thousand.
    pub wide: u16,
    /// Its colour.
    pub shade: (u8, u8, u8),
}

/// A page drawn twice, as it is and as it will be, of which one is in sight at a time
/// ([`crate::before_and_after`]).
#[derive(Debug, Clone)]
pub struct Picture {
    /// Another number for every other drawing, so that a window makes a picture once of each.
    pub number: u64,
    /// The two drawings; `None` while there are none.
    pub drawn: Option<Arc<Drawn>>,
    /// Whether the page is in sight as it is now, rather than as it will be.
    pub original: bool,
}

impl PartialEq for Picture {
    /// Its number says which drawing it is, and the dots are not gone through for it.
    fn eq(&self, other: &Self) -> bool {
        (self.number, self.original) == (other.number, other.original)
    }
}

impl Eq for Picture {}

impl Picture {
    /// How wide and how high it is, in dots, and the dots that are in sight.
    #[must_use]
    pub fn in_sight(&self) -> Option<(u32, u32, &[u8])> {
        let drawn = self.drawn.as_ref()?;
        let dots = if self.original { &drawn.was } else { &drawn.is };
        Some((drawn.width, drawn.height, dots))
    }
}

/// What a row is, and so which control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// The bar, its parts from the left.
    Bar(Vec<Slice>),
    /// A share: a press shows its largest beneath it, or puts them away.
    Part {
        /// Whether they are in sight.
        open: bool,
        /// Its colour in the bar.
        shade: (u8, u8, u8),
    },
    /// A share that has nothing more to show.
    Rest {
        /// Its colour in the bar.
        shade: (u8, u8, u8),
    },
    /// One of the largest, under its share.
    One,
    /// One of several of which one is chosen, whether it is, and which several it is of: 0 the ways, 1 the
    /// resolutions.
    Choice {
        /// Whether it is the one.
        on: bool,
        /// Which several.
        of: u8,
    },
    /// A line for a size, with what is in it.
    Line(String),
    /// A tick, set or not.
    Tick(bool),
    /// What brings the rows after it into sight, and whether they are.
    More(bool),
    /// Words alone.
    Words,
    /// One of several that cannot be chosen; its sentence says why.
    Barred,
    /// A press goes somewhere, to a page or from it to where one was before, or does at once what it says.
    Opens {
        /// Whether it is the way back.
        back: bool,
    },
    /// A page as it is and as it will be. The space bar shows the one it is now for as long as it is held
    /// down, and so does the pointer ([`super::Did::Held`]).
    Picture(Picture),
}

impl Kind {
    /// Which it is as a number, for a window that is not written in Rust: 0 the bar, 1 a share, 2 one with
    /// nothing more to show, 3 one of the largest, 4 one of several, 5 a line, 6 a tick, 7 what brings
    /// others into sight, 8 words, 9 one of several that cannot be chosen, 10 one that goes somewhere, 11 a
    /// page drawn twice.
    #[must_use]
    pub const fn number(&self) -> u8 {
        match self {
            Self::Bar(_) => 0,
            Self::Part { .. } => 1,
            Self::Rest { .. } => 2,
            Self::One => 3,
            Self::Choice { .. } => 4,
            Self::Line(_) => 5,
            Self::Tick(_) => 6,
            Self::More(_) => 7,
            Self::Words => 8,
            Self::Barred => 9,
            Self::Opens { .. } => 10,
            Self::Picture(_) => 11,
        }
    }

    /// Whether it is open, chosen or ticked, which one that can be neither is not; of one that goes somewhere
    /// whether it goes back, and of a page whether it is in sight as it is now.
    #[must_use]
    pub const fn is_on(&self) -> bool {
        match self {
            Self::Part { open: on, .. }
            | Self::Choice { on, .. }
            | Self::Tick(on)
            | Self::More(on) => *on,
            Self::Picture(picture) => picture.original,
            Self::Opens { back } => *back,
            Self::Bar(_)
            | Self::Rest { .. }
            | Self::One
            | Self::Line(_)
            | Self::Words
            | Self::Barred => false,
        }
    }

    /// Its parts of the bar: all of them for the bar, and for a share the one whose colour it has, of no
    /// width.
    #[must_use]
    pub fn slices(&self) -> Vec<Slice> {
        match self {
            Self::Bar(slices) => slices.clone(),
            Self::Part { shade, .. } | Self::Rest { shade } => vec![Slice {
                wide: 0,
                shade: *shade,
            }],
            _ => Vec::new(),
        }
    }

    /// What stands in a line; empty for any other.
    #[must_use]
    pub fn typed(&self) -> &str {
        match self {
            Self::Line(typed) => typed,
            _ => "",
        }
    }
}

impl Slice {
    /// Its colour as one number, `0xRRGGBB`.
    #[must_use]
    pub fn colour(self) -> u32 {
        let (red, green, blue) = self.shade;
        u32::from_be_bytes([0, red, green, blue])
    }
}

/// One row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Which.
    pub id: Id,
    /// What it is.
    pub kind: Kind,
    /// Its name; empty for a row of words alone.
    pub title: String,
    /// What it holds or comes to, at its right or after its name; empty for a row without.
    pub value: String,
    /// The sentence under it; empty for a row whose name says it all.
    pub sentence: String,
}

impl Row {
    /// The row in one line, for a screen reader and for a window that draws its own.
    #[must_use]
    pub fn aloud(&self) -> String {
        let stands = match &self.kind {
            Kind::Choice { on: true, .. } => ", chosen",
            Kind::Choice { on: false, .. } => ", not chosen",
            Kind::Tick(true) => ", ticked",
            Kind::Tick(false) => ", not ticked",
            Kind::Part { open: true, .. } | Kind::More(true) => ", open",
            Kind::Part { open: false, .. } | Kind::More(false) => ", closed",
            Kind::Barred => ", cannot be chosen",
            Kind::Line(typed) if typed.is_empty() => ", empty",
            Kind::Bar(_)
            | Kind::Rest { .. }
            | Kind::One
            | Kind::Line(_)
            | Kind::Words
            | Kind::Opens { .. }
            | Kind::Picture(_) => "",
        };
        let typed = match &self.kind {
            Kind::Line(typed) => typed.as_str(),
            _ => "",
        };
        let name = format!("{}{stands}", self.title);
        [name.as_str(), typed, &self.value, &self.sentence]
            .into_iter()
            .filter(|words| !words.is_empty())
            .collect::<Vec<_>>()
            .join(". ")
    }
}

/// The dialogue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// Its title.
    pub title: &'static str,
    /// The sentences over the rows.
    pub about: Vec<String>,
    /// The rows.
    pub rows: Vec<Row>,
    /// What is said under them.
    pub says: String,
    /// What the button says that goes on.
    pub go: &'static str,
    /// The row the keyboard is on first, and where the one it was on is gone.
    pub first: Id,
    /// Whether that button can be pressed: there is a file to save, or a next step.
    pub good: bool,
    /// Whether something is being worked out, which [`super::STOP`] ends.
    pub works: bool,
}

/// What the ways are called, and the sentence under each.
const fn words_of(choice: Choice) -> (&'static str, &'static str) {
    match choice {
        Choice::Nothing => (
            "Lose nothing",
            "Every page stays as it is, to the last dot. The file is only packed better.",
        ),
        Choice::Good => (
            "Good for the screen and the office printer",
            "Pictures get as many dots as those show. In drawings nothing moves by more than two \
             thousandths of a millimetre.",
        ),
        Choice::Least => (
            "As small as can be read",
            "Pictures get fewer dots still, and are no longer sharp when enlarged.",
        ),
        Choice::AtMost => (
            "At most a size you type",
            "As little is lost as it takes to get there.",
        ),
    }
}

/// What the two ways that lose something do, in figures.
const FIGURES: &str = "Good for the screen: pictures with more than 225 dots an inch get 150, at quality \
     80 of 100. As small as can be read: those with more than 165 get 110, at quality 70. In both no \
     point of a drawing moves by more than 0.005 of a point on the page.";

/// What drawing a page as a picture costs.
const DRAWN: &str = "Enlarged, the lines are no longer sharp, and none can be taken out or edited. The \
     words can still be found and copied.";

impl Making {
    /// What a window shows now.
    #[must_use]
    pub fn shown(&self) -> Shown {
        let beside = self.beside.as_ref().map(|(_, beside)| beside);
        if let Some((rows, first)) = beside.and_then(BeforeAndAfter::page) {
            return self.shown_of(Vec::new(), rows, first);
        }
        let mut rows = Vec::new();
        if let Some(shares) = &self.shares {
            rows.extend(rows_of(shares));
        }
        if self.broken.is_none() {
            rows.extend(self.rows_of_the_ways());
            rows.extend(self.rows_of_the_heavy());
            rows.extend(beside.map_or_default(BeforeAndAfter::rows));
            rows.extend(self.rows_of_more());
        }
        let mut about = self.told.sentences(
            "A smaller copy is saved where you say. This document stays as it is.",
            "The password stays: the copy opens with the same one.",
        );
        if self.unsaved {
            about.insert(
                1,
                "What you changed and have not saved is in the copy.".to_owned(),
            );
        }
        let came_from = beside.and_then(BeforeAndAfter::came_from);
        self.shown_of(about, rows, came_from.unwrap_or(Id::Choice(self.choice)))
    }

    /// The dialogue around `rows`.
    fn shown_of(&self, about: Vec<String>, rows: Vec<Row>, first: Id) -> Shown {
        let compares = (self.beside.as_ref()).is_some_and(|(_, beside)| beside.compares());
        Shown {
            title: TITLE,
            about,
            rows,
            says: self.says(),
            go: GO,
            first,
            good: self.is_ready(),
            works: self.running.is_some() || compares,
        }
    }

    /// The ways, the line for a size, and what the one that is chosen loses.
    fn rows_of_the_ways(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        for choice in Choice::ALL {
            let (title, sentence) = words_of(choice);
            let chosen = self.choice == choice;
            let way = match choice {
                Choice::Nothing => Some(self.way_of(Loss::Nothing)),
                Choice::Good => Some(self.way_of(Loss::Good)),
                Choice::Least => Some(self.way_of(Loss::Least)),
                Choice::AtMost if chosen => self.way(),
                Choice::AtMost => None,
            };
            rows.push(Row {
                id: Id::Choice(choice),
                kind: Kind::Choice { on: chosen, of: 0 },
                title: title.to_owned(),
                value: way.map_or_default(|way| self.comes_to(way)),
                sentence: sentence.to_owned(),
            });
        }
        if self.choice == Choice::AtMost {
            rows.push(Row {
                id: Id::Size,
                kind: Kind::Line(self.typed.0.clone()),
                title: "Megabytes".to_owned(),
                value: String::new(),
                sentence: String::new(),
            });
        }
        let losses = self
            .way()
            .and_then(|way| self.came_of(way))
            .map(|came| losses(self.choice, came))
            .filter(|losses| !losses.is_empty());
        rows.extend(losses.map(|losses| words(Id::Losses, losses)));
        rows
    }

    /// What `way` comes to, in a few words.
    fn comes_to(&self, way: Way) -> String {
        let before = self.bytes.len();
        match self.came_of(way) {
            Some(Came::To { size: after, .. }) if *after < before => {
                let less = percent(before.saturating_sub(*after), before);
                format!("{}, {less} less", size(*after))
            }
            Some(Came::To { .. }) => "not smaller".to_owned(),
            Some(Came::NoneFits(nearest)) => format!("at best {}", bytes_of(nearest)),
            Some(Came::Nothing(_)) => "not known".to_owned(),
            None => {
                let asked = Asked::File(way);
                if self
                    .running
                    .as_ref()
                    .is_some_and(|running| running.asked == asked)
                {
                    "being worked out".to_owned()
                } else if self.stopped {
                    "not known".to_owned()
                } else {
                    "comes next".to_owned()
                }
            }
        }
    }

    /// The heavy pages as they are known now: from the way that says it under what is chosen, or else from
    /// any that drew them, so that the row does not go while the next one is worked out.
    fn heavy(&self) -> &[HeavyPage] {
        let drawn = |way: &Way| way.draw == Some(self.dots);
        let of = |came: &'_ Came| match came {
            Came::To { heavy, .. } => !heavy.is_empty(),
            _ => false,
        };
        let exact = self.way_drawn();
        let found = self
            .came
            .iter()
            .find(|(way, came)| *way == exact && of(came))
            .or_else(|| self.came.iter().find(|(way, came)| drawn(way) && of(came)))
            .or_else(|| self.came.iter().find(|(_, came)| of(came)));
        match found {
            Some((_, Came::To { heavy, .. })) => heavy,
            _ => &[],
        }
    }

    /// The tick for the pages that can be drawn, and the words about those that stay.
    fn rows_of_the_heavy(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        let (drawn, stay): (Vec<_>, Vec<_>) =
            self.heavy().iter().partition(|page| page.stays.is_none());
        if !drawn.is_empty() {
            let sum = |of: &dyn Fn(&HeavyPage) -> usize| {
                size(
                    drawn
                        .iter()
                        .map(|page| of(page))
                        .fold(0, usize::saturating_add),
                )
            };
            let named = named(
                &drawn,
                |page| {
                    let many = instructions(page.instructions);
                    format!("page {} ({many})", page.page)
                },
                ", ",
            );
            rows.push(Row {
                id: Id::Draw,
                kind: Kind::Tick(self.draw),
                title: match drawn[..] {
                    [one] => format!("Draw page {} as a picture", one.page),
                    _ => format!("Draw {} pages as pictures", drawn.len()),
                },
                value: format!(
                    "{} becomes {}",
                    sum(&|page| page.before),
                    sum(&|page| page.after.unwrap_or(page.before))
                ),
                sentence: format!("{}. {DRAWN}", capital(&named)),
            });
        }
        if !stay.is_empty() {
            let named = named(
                &stay,
                |page| {
                    let why = page.stays.as_deref().map_or("", reason);
                    format!(
                        "Page {} takes {} of drawing and stays as it is: {}.",
                        page.page,
                        size(page.before),
                        untrusted::said(why, NAME_BYTES)
                    )
                },
                " ",
            );
            rows.push(words(Id::Heavy, named));
        }
        rows
    }

    /// *More*, and what is behind it.
    fn rows_of_more(&self) -> Vec<Row> {
        let mut rows = vec![Row {
            id: Id::More,
            kind: Kind::More(self.more),
            title: "More".to_owned(),
            value: String::new(),
            sentence: String::new(),
        }];
        if !self.more {
            return rows;
        }
        let first = rows.first_mut();
        if let Some(more) = first {
            FIGURES.clone_into(&mut more.sentence);
        }
        rows.push(Row {
            id: Id::Grey,
            kind: Kind::Tick(self.grey),
            title: "Pictures in grey".to_owned(),
            value: String::new(),
            sentence: "Where pictures get fewer dots they lose their colour too.".to_owned(),
        });
        if self.heavy().iter().any(|page| page.stays.is_none()) {
            rows.extend(DRAWN_AT.map(|dots| Row {
                id: Id::Dots(dots),
                kind: Kind::Choice {
                    on: self.dots == dots,
                    of: 1,
                },
                title: format!("Draw pages with {dots} dots an inch"),
                value: String::new(),
                sentence: String::new(),
            }));
        }
        rows
    }

    /// What is said under the rows: of the way that is chosen, or why there is nothing to say of it.
    fn says(&self) -> String {
        if let Some(why) = &self.broken {
            return why.clone();
        }
        if self.shares.is_none() {
            return if self.stopped {
                STOPPED
            } else {
                "Looking at what takes the room."
            }
            .to_owned();
        }
        let Some(way) = self.way() else {
            return "Type how many megabytes the file may have.".to_owned();
        };
        let before = self.bytes.len();
        match self.came_of(way) {
            Some(Came::To { size: after, .. }) if *after < before => {
                format!("{} becomes {}.", size(before), size(*after))
            }
            Some(Came::To { .. }) if self.is_as_small_as_it_gets() => {
                format!(
                    "There is nothing to save: this document has {}, and no way makes it smaller.",
                    size(before)
                )
            }
            Some(Came::To { .. }) => {
                format!(
                    "There is nothing to save this way: the document has {} already.",
                    size(before)
                )
            }
            Some(Came::NoneFits(nearest)) => {
                let lost = lost_by(nearest);
                let drawing =
                    if way.draw.is_none() && self.heavy().iter().any(|page| page.stays.is_none()) {
                        " Drawing pages as pictures may get there."
                    } else {
                        ""
                    };
                format!(
                    "No way gets there. The nearest has {}: {lost}{drawing} The document can also be \
                     sent in parts.",
                    bytes_of(nearest)
                )
            }
            Some(Came::Nothing(why)) => no_answer(why),
            None if self.stopped => STOPPED.to_owned(),
            None => "The size is being worked out. You can go on choosing.".to_owned(),
        }
    }

    /// Whether each of the three ways is there and none is smaller.
    fn is_as_small_as_it_gets(&self) -> bool {
        Loss::THREE.into_iter().all(|loss| {
            matches!(
                self.came_of(self.way_of(loss)),
                Some(Came::To { size, .. }) if *size >= self.bytes.len()
            )
        })
    }
}

/// What is said once the person has stopped the work.
const STOPPED: &str = "Stopped. Choose a way to go on.";

/// The bar and the shares, with their largest where they are open.
fn rows_of(shares: &Shares) -> Vec<Row> {
    let all = shares
        .parts
        .iter()
        .map(|part| part.bytes)
        .chain([shares.rest]);
    let slices = all.zip(SHADES).map(|(bytes, shade)| Slice {
        wide: thousandths(bytes, shares.total),
        shade,
    });
    let holds = |bytes: usize| format!("{}, {}", size(bytes), percent(bytes, shares.total));
    let mut rows = vec![Row {
        id: Id::Bar,
        kind: Kind::Bar(slices.collect()),
        title: "What takes the room".to_owned(),
        value: size(shares.total),
        sentence: String::new(),
    }];
    for (part, shade) in shares.parts.iter().zip(SHADES) {
        let title = capital(part.share.name());
        let row = |kind| Row {
            id: Id::Share(part.share),
            kind,
            title,
            value: if part.bytes == 0 {
                "none".to_owned()
            } else {
                holds(part.bytes)
            },
            sentence: String::new(),
        };
        if part.largest.is_empty() {
            rows.push(row(Kind::Rest { shade }));
            continue;
        }
        rows.push(row(Kind::Part {
            open: part.open,
            shade,
        }));
        if part.open {
            rows.extend((0_u8..).zip(&part.largest).map(|(at, one)| {
                Row {
                    id: Id::One(part.share, at),
                    kind: Kind::One,
                    title: one
                        .page
                        .map_or_else(|| "On no page".to_owned(), |page| format!("Page {page}")),
                    value: size(one.bytes),
                    sentence: untrusted::said(&one.what, NAME_BYTES),
                }
            }));
        }
    }
    let shade = SHADES[SHADES.len().saturating_sub(1)];
    rows.push(Row {
        id: Id::Rest,
        kind: Kind::Rest { shade },
        title: "The rest".to_owned(),
        value: holds(shares.rest),
        sentence: String::new(),
    });
    rows
}

/// A row of words alone.
fn words(id: Id, sentence: String) -> Row {
    Row {
        id,
        kind: Kind::Words,
        title: String::new(),
        value: String::new(),
        sentence,
    }
}

/// What is worth saying of a finished way beside its own sentence: with what a size was reached, and the
/// pages that keep their numbers.
fn losses(choice: Choice, came: &Came) -> String {
    let Came::To { keeps, taken, .. } = came else {
        return String::new();
    };
    let mut said = Vec::new();
    if choice == Choice::AtMost {
        said.push(taken.as_ref().map_or_else(nothing_lost, lost_by));
    }
    if !keeps.is_empty() {
        said.push(named(
            &keeps.iter().collect::<Vec<_>>(),
            |(page, why)| {
                format!(
                    "The drawings of page {page} stay as they are: {}.",
                    untrusted::said(reason(why), NAME_BYTES)
                )
            },
            " ",
        ));
    }
    said.join(" ")
}

fn nothing_lost() -> String {
    "Nothing is lost.".to_owned()
}

/// What a way that was tried for a size takes from the document.
fn lost_by(tried: &Tried) -> String {
    let dots = tried.setting.as_deref().and_then(|setting| {
        setting
            .split(',')
            .find_map(|word| word.strip_prefix("downsample="))
    });
    match (tried.paths, dots) {
        (false, None) => nothing_lost(),
        (true, None) => "the numbers of drawings have fewer digits.".to_owned(),
        (_, Some(dots)) => format!("pictures have {dots} dots an inch where they had many more."),
    }
}

/// What the file that is saved has lost, for the line that says that it is saved.
pub(super) fn lost(way: Option<Way>, came: &Came) -> String {
    let Came::To { heavy, taken, .. } = came else {
        return String::new();
    };
    let mut said = vec![match way.map(|way| way.loss) {
        Some(Loss::Good) => {
            "Its pictures have as many dots as a screen and an office printer show.".to_owned()
        }
        Some(Loss::Least) => "Its pictures have as many dots as it takes to read them.".to_owned(),
        Some(Loss::AtMost(_)) => taken
            .as_ref()
            .map_or_else(nothing_lost, |tried| capital(&lost_by(tried))),
        Some(Loss::Nothing) | None => nothing_lost(),
    }];
    let drawn: Vec<_> = heavy.iter().filter(|page| page.stays.is_none()).collect();
    if !drawn.is_empty() {
        let pages = named(&drawn, |page| format!("page {}", page.page), ", ");
        said.push(format!("Drawn as pictures: {pages}."));
        // A copy with a page drawn as a picture has lost something, whatever its way is called.
        said.retain(|words| *words != nothing_lost());
    }
    said.join(" ")
}

/// Why there is no answer, for a person.
pub(super) fn no_answer(why: &NoAnswer) -> String {
    match why {
        NoAnswer::TookTooLong => format!(
            "This took more than {} minutes and was given up.",
            LONGEST.as_secs() / 60
        ),
        NoAnswer::Died => {
            "This document needs more memory for it than this program allows, or it cannot \
                           be read. Nothing was made of it."
                .to_owned()
        }
        NoAnswer::Said(why) => format!("This cannot be done with this document: {why}"),
    }
}

/// The part of a reason of the worker's that is for a person: what stands after a colon names what the
/// reader found, in the reader's words.
fn reason(why: &str) -> &str {
    why.split_once(": ").map_or(why, |(first, _)| first)
}

/// `all` by `name`, the first [`MOST_NAMED`] of them, and how many more there are.
fn named<T>(all: &[&T], name: impl Fn(&T) -> String, between: &str) -> String {
    let mut names: Vec<String> = all.iter().take(MOST_NAMED).map(|one| name(one)).collect();
    match all.len().saturating_sub(MOST_NAMED) {
        0 => {}
        1 => names.push("and 1 more page".to_owned()),
        more => names.push(format!("and {more} more pages")),
    }
    names.join(between)
}

/// How many instructions a page is painted with, as a person says it.
fn instructions(many: usize) -> String {
    let tenths = many.saturating_add(50_000) / 100_000;
    if tenths >= 10 {
        format!("{}.{} million instructions", tenths / 10, tenths % 10)
    } else if many >= 1000 {
        format!("{},{:03} instructions", many / 1000, many % 1000)
    } else {
        format!("{many} instructions")
    }
}

fn bytes_of(tried: &Tried) -> String {
    size(usize::try_from(tried.bytes).unwrap_or(usize::MAX))
}

/// `part` of `whole` in percent, and less than one of them as that.
fn percent(part: usize, whole: usize) -> String {
    match thousandths(part, whole) {
        0 if part == 0 => "0 %".to_owned(),
        0..=9 => "under 1 %".to_owned(),
        more => format!("{} %", more.saturating_add(5) / 10),
    }
}

/// `part` of `whole`, of a thousand.
fn thousandths(part: usize, whole: usize) -> u16 {
    let of = part
        .saturating_mul(1000)
        .checked_div(whole)
        .unwrap_or(0)
        .min(1000);
    u16::try_from(of).unwrap_or(1000)
}

/// `words` with a capital.
fn capital(words: &str) -> String {
    crate::settings_dialogue::capital(words)
}

impl Shown {
    /// Whether the button that goes on asks for the place of the file, and not for the next step.
    #[must_use]
    pub fn asks_where(&self) -> bool {
        self.go != crate::archiving::steps::NEXT
    }
}
