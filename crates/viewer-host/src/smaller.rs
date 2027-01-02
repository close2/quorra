//! *Make Smaller…*: what takes the room in a document, three ways to take less, each with the size it
//! really comes to, and the one that is saved (ADRs 11056, 11586).
//!
//! Under the ways stand the pages that look different in the file that is chosen, each to be looked at before
//! it is saved ([`crate::before_and_after`], ADR 11739).
//!
//! [`Making`] is the whole of it: it asks `quorra-transform-worker` one thing after another
//! (`runner`), keeps the files that come back, and says at any moment what a dialogue shows
//! ([`Making::shown`]): rows from the top, each with what it is called, what it holds and what it does. A
//! window draws the rows, hands back what a person did ([`Did`]) and looks again on its timer
//! ([`Making::look`]). It has no words, no numbers and no order of its own.
//!
//! **A size is the length of a file that is there.** Each way is made whole, in this process's memory, and
//! what is saved is that file and no second one. The document's bytes are those a save would write, as for
//! every other copy ([`crate::clean`]), so what a person changed and has not saved is in it.

mod either;
mod runner;
mod shown;

use std::time::{Duration, Instant};

use pdf_difference_worker::{Announced, Expected, One};
use pdf_transform::smaller::DOTS;
use pdf_transform::smaller::at_most::Tried;
use pdf_transform::smaller::facts::Fact;
use pdf_transform::weigh::{Share, Weighed};
use viewer_core::{DocumentId, Secret};

use crate::archiving::Wake;
use crate::before_and_after::BeforeAndAfter;
use crate::errand::ending::{Made, Written};
use crate::locked::Told;
use crate::message_line::{Saying, about};
use runner::{Answer, Asked, NoAnswer, Running};

pub use either::InRows;
pub use pdf_difference_worker::Drawn;
pub use shown::{Id, Kind, Picture, Row, SHADES, Shown, Slice};

/// The command as the one table names it.
pub const COMMAND: &str = "Make Smaller…";

/// What the dialogue is called.
pub const TITLE: &str = "Make Smaller";

/// What its button says: the place is asked for next.
pub const GO: &str = "Choose Where…";

/// What the button says that ends the work.
pub const STOP: &str = "Stop";

/// What the button says that puts the dialogue away.
pub const CLOSE: &str = "Close";

/// What the dialogue for the place is called.
pub const PLACE_TITLE: &str = "Save the smaller copy";

/// The resolutions a heavy page may be drawn at (ADR 11056 point 4).
pub const DRAWN_AT: [u16; 3] = [150, DOTS, 300];

/// How long nobody types before what is typed is taken for the size meant.
const SETTLES: Duration = Duration::from_millis(700);

/// The most bytes of finished files that are kept beside each other. Past it the largest go that are not
/// chosen, and one of them that is chosen later is made again.
const MOST_KEPT: usize = 1 << 30;

/// What a way takes from the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Loss {
    /// Nothing: it is only packed better.
    Nothing,
    /// What neither a screen nor an office printer shows.
    Good,
    /// What can be done without for it still to be read.
    Least,
    /// As little as it takes to be at most so many bytes.
    AtMost(u64),
}

impl Loss {
    /// The three that are always weighed.
    const THREE: [Self; 3] = [Self::Nothing, Self::Good, Self::Least];

    /// Whether the numbers of paths get fewer digits (`doc/questions/A2952`).
    const fn shortens(self) -> bool {
        matches!(self, Self::Good | Self::Least)
    }

    /// The dots an inch pictures get, above how many they get them, and the quality they are written with.
    const fn pictures(self) -> Option<(u16, u16, u8)> {
        match self {
            Self::Good => Some((150, 225, 80)),
            Self::Least => Some((110, 165, 70)),
            Self::Nothing | Self::AtMost(_) => None,
        }
    }
}

/// One way to make the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Way {
    /// What is lost.
    loss: Loss,
    /// Whether pictures lose their colour, where they lose anything.
    grey: bool,
    /// The dots an inch at which heavy pages are drawn, where they are.
    draw: Option<u16>,
}

/// Which of the ways a person chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// *Lose nothing*.
    Nothing,
    /// *Good for the screen and the office printer*.
    Good,
    /// *As small as can be read*.
    Least,
    /// *At most a size I type*.
    AtMost,
}

impl Choice {
    /// In the order they stand in.
    pub const ALL: [Self; 4] = [Self::Nothing, Self::Good, Self::Least, Self::AtMost];
}

/// What a person did in the dialogue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Did {
    /// Pressed a row, or Space or Enter on it.
    Pressed(Id),
    /// Wrote this in the line of a row.
    Typed(Id, String),
    /// Holds down the space bar or the pointer on the picture of this row, or let go of it.
    Held(Id, bool),
    /// Pressed [`STOP`].
    Stopped,
}

/// One share of the file, with its largest.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Part {
    share: Share,
    bytes: usize,
    largest: Vec<Weighed>,
    open: bool,
}

/// What takes the room.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shares {
    total: usize,
    parts: Vec<Part>,
    rest: usize,
    may_be_heavy: bool,
}

impl Shares {
    fn of(facts: Vec<Fact>) -> Self {
        let mut shares = Self {
            total: 0,
            parts: Vec::new(),
            rest: 0,
            may_be_heavy: false,
        };
        for fact in facts {
            match fact {
                Fact::File(bytes) => shares.total = bytes,
                Fact::Rest(bytes) => shares.rest = bytes,
                Fact::MayBeHeavy => shares.may_be_heavy = true,
                Fact::Share { share, bytes, .. } => shares.parts.push(Part {
                    share,
                    bytes,
                    largest: Vec::new(),
                    open: false,
                }),
                Fact::Largest { share, one } => {
                    let part = shares.parts.iter_mut().find(|part| part.share == share);
                    if let Some(part) = part {
                        part.largest.push(one);
                    }
                }
                _ => {}
            }
        }
        shares
    }
}

/// A heavy page, as the worker found it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct HeavyPage {
    page: usize,
    instructions: usize,
    before: usize,
    after: Option<usize>,
    stays: Option<String>,
}

/// What a way came to.
#[derive(Debug, Clone)]
enum Came {
    /// A file of `size` bytes, kept where it is smaller and there is room for it.
    To {
        size: usize,
        file: Option<pdf_syntax::FileBytes>,
        /// What became of the heavy pages, where they were to be drawn.
        heavy: Vec<HeavyPage>,
        /// The pages whose numbers stay, and why.
        keeps: Vec<(usize, String)>,
        /// With what the size asked for was reached.
        taken: Option<Tried>,
    },
    /// No file, since none is as small as was asked: how near one comes.
    NoneFits(Tried),
    /// Nothing, and why.
    Nothing(NoAnswer),
}

/// The dialogue of one document, from when it is opened to when it is put away.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one tick a person sets by itself, or a thing that is so or is not"
)]
pub struct Making {
    document: DocumentId,
    told: Told,
    /// Whether the document has changes that are in no file yet.
    unsaved: bool,
    bytes: pdf_syntax::FileBytes,
    password: Option<Secret>,
    shares: Option<Shares>,
    /// Why nothing can be done with this document at all.
    broken: Option<String>,
    came: Vec<(Way, Came)>,
    running: Option<Running>,
    /// The file made the one way, held against the document.
    beside: Option<(Way, BeforeAndAfter)>,
    /// The person wants no more to be worked out, until they do something else.
    stopped: bool,
    choice: Choice,
    grey: bool,
    draw: bool,
    dots: u16,
    more: bool,
    /// What is typed for *At most*, and when it was last typed.
    typed: (String, Option<Instant>),
}

impl Making {
    /// The dialogue for `document`, whose bytes are `bytes` with what was changed, `unsaved` where that is
    /// in no file yet, and which opened with `password` where it needed one.
    #[must_use]
    pub fn of(
        document: DocumentId,
        told: Told,
        unsaved: bool,
        bytes: pdf_syntax::FileBytes,
        password: Option<Secret>,
    ) -> Self {
        Self {
            document,
            told,
            unsaved,
            bytes,
            password,
            shares: None,
            broken: None,
            came: Vec::new(),
            running: None,
            beside: None,
            stopped: false,
            choice: Choice::Nothing,
            grey: false,
            draw: false,
            dots: DOTS,
            more: false,
            typed: (String::new(), None),
        }
    }

    /// The document it is about.
    #[must_use]
    pub const fn document(&self) -> DocumentId {
        self.document
    }

    /// Takes in what a person did.
    pub fn did(&mut self, did: Did) {
        if let Some((_, beside)) = &mut self.beside {
            beside.did(&did);
        }
        match did {
            Did::Stopped => {
                self.running = None;
                self.stopped = true;
                if let Some((_, beside)) = &mut self.beside {
                    beside.stop();
                }
                return;
            }
            Did::Pressed(id) => match id {
                Id::Share(share) => {
                    let parts = self.shares.iter_mut().flat_map(|shares| &mut shares.parts);
                    for part in parts.filter(|part| part.share == share) {
                        part.open = !part.open;
                    }
                    return;
                }
                Id::More => {
                    self.more = !self.more;
                    return;
                }
                Id::Choice(choice) => self.choice = choice,
                Id::Grey => self.grey = !self.grey,
                Id::Draw => self.draw = !self.draw,
                Id::Dots(dots) if DRAWN_AT.contains(&dots) => self.dots = dots,
                Id::Bar
                | Id::Rest
                | Id::One(..)
                | Id::Size
                | Id::Heavy
                | Id::Losses
                | Id::Archive(_)
                | Id::Beside(_)
                | Id::Dots(_) => return,
            },
            Did::Typed(Id::Size, typed) => self.typed = (typed, Some(Instant::now())),
            Did::Typed(..) | Did::Held(..) => return,
        }
        self.stopped = false;
    }

    /// Looks for an answer and asks the next question; whether there is something new to show. `wake` is
    /// asked for once for each question, for a window whose loop can be woken from another thread.
    pub fn look(&mut self, wake: impl FnOnce() -> Wake) -> bool {
        let answer = self.running.as_ref().and_then(Running::look);
        let mut moved = answer.is_some();
        // What is typed is a size from now on, which may be there already.
        if self.typed.1.is_some_and(|at| at.elapsed() >= SETTLES) {
            self.typed.1 = None;
            moved = true;
        }
        if let Some(answer) = answer
            && let Some(running) = self.running.take()
        {
            self.landed(running.asked.clone(), answer);
        }
        let wanted = self.wanted();
        // What nobody wants any more is not waited for.
        if let Some(running) = &self.running
            && !wanted.contains(&running.asked)
        {
            self.running = None;
            moved = true;
        }
        if self.running.is_none()
            && let Some(next) = wanted.into_iter().next()
        {
            let password = self.password.as_ref().map(crate::password::copy);
            match Running::begin(next, self.bytes.clone(), password, wake()) {
                Ok(running) => self.running = Some(running),
                Err(why) => self.broken = Some(why),
            }
            return true;
        }
        if let Some((_, beside)) = &mut self.beside {
            moved |= beside.look();
        }
        moved | self.compare(wake)
    }

    /// Begins to hold the file that is chosen against the document, where there is one that is not yet;
    /// whether anything moved. What was compared of another file says nothing of this one and goes.
    fn compare(&mut self, wake: impl FnOnce() -> Wake) -> bool {
        let Some((way, file, announced)) = self.to_compare() else {
            let way = self.way();
            return self.beside.take_if(|(of, _)| Some(*of) != way).is_some();
        };
        let password = || self.password.as_ref().map(crate::password::copy);
        let was = One {
            bytes: self.bytes.clone(),
            password: password(),
        };
        let is = One {
            bytes: file,
            password: password(),
        };
        let beside = BeforeAndAfter::of(was, is, announced, wake());
        self.beside = Some((way, beside));
        true
    }

    /// The file that is chosen, which way it was made and how it was said to look different, where it is not
    /// compared yet.
    fn to_compare(&self) -> Option<(Way, pdf_syntax::FileBytes, Announced)> {
        let way = self.way().filter(|_| !self.stopped)?;
        if self.beside.as_ref().is_some_and(|(of, _)| *of == way) {
            return None;
        }
        let (file, came) = self.ready()?;
        Some((way, file.clone(), announced(way, came)))
    }

    /// Goes back from a page that is looked at to the rows; whether one was.
    pub fn goes_back(&mut self) -> bool {
        (self.beside.as_mut()).is_some_and(|(_, beside)| beside.goes_back())
    }

    /// How long to wait before looking again, or `None` where nothing is worked out.
    #[must_use]
    pub fn interval(&self) -> Option<Duration> {
        let settling = self.typed.1.is_some();
        let beside = (self.beside.as_ref()).is_some_and(|(_, beside)| beside.is_at_work());
        let asks = || !self.wanted().is_empty() || self.to_compare().is_some();
        (self.running.is_some() || settling || beside || asks()).then_some(crate::submit::LOOK)
    }

    /// Every question whose answer is wanted and not there, the first to be asked first: what takes the
    /// room, the way that is chosen, the three, and what drawing the heavy pages would give.
    fn wanted(&self) -> Vec<Asked> {
        if self.stopped || self.broken.is_some() {
            return Vec::new();
        }
        let Some(shares) = &self.shares else {
            return vec![Asked::Shares];
        };
        let mut wanted: Vec<Asked> = Vec::new();
        let chosen = self.way();
        let drawn = shares.may_be_heavy.then(|| self.way_drawn());
        let ways = chosen
            .into_iter()
            .chain(Loss::THREE.map(|loss| self.way_of(loss)))
            .chain(drawn);
        for way in ways {
            let has_it = match self.came_of(way) {
                None => false,
                // One whose file went to make room is wanted again where it is chosen.
                Some(Came::To {
                    size, file: None, ..
                }) => chosen != Some(way) || *size >= self.bytes.len(),
                Some(_) => true,
            };
            let asked = Asked::File(way);
            if !has_it && !wanted.contains(&asked) {
                wanted.push(asked);
            }
        }
        wanted
    }

    /// The way `loss` is made with the ticks as they stand.
    fn way_of(&self, loss: Loss) -> Way {
        Way {
            loss,
            grey: self.grey && loss.pictures().is_some(),
            draw: self.draw.then_some(self.dots),
        }
    }

    /// The way that says what drawing the heavy pages gives under what is chosen.
    fn way_drawn(&self) -> Way {
        let loss = match self.choice {
            Choice::Nothing => Loss::Nothing,
            Choice::Least => Loss::Least,
            Choice::Good | Choice::AtMost => Loss::Good,
        };
        Way {
            draw: Some(self.dots),
            ..self.way_of(loss)
        }
    }

    /// The way that is chosen; `None` where a size is wanted and none is typed, or it is typed still.
    fn way(&self) -> Option<Way> {
        let loss = match self.choice {
            Choice::Nothing => Loss::Nothing,
            Choice::Good => Loss::Good,
            Choice::Least => Loss::Least,
            Choice::AtMost => {
                if self.typed.1.is_some_and(|at| at.elapsed() < SETTLES) {
                    return None;
                }
                let most = megabytes(&self.typed.0)?;
                let lossless = self.way_of(Loss::Nothing);
                // What fits without loss is there already.
                match self.came_of(lossless) {
                    Some(Came::To { size, .. })
                        if u64::try_from(*size).is_ok_and(|size| size <= most) =>
                    {
                        Loss::Nothing
                    }
                    _ => Loss::AtMost(most),
                }
            }
        };
        Some(self.way_of(loss))
    }

    fn came_of(&self, way: Way) -> Option<&Came> {
        self.came
            .iter()
            .find_map(|(of, came)| (*of == way).then_some(came))
    }

    /// Takes in the answer to `asked`.
    fn landed(&mut self, asked: Asked, answer: Result<Answer, NoAnswer>) {
        let way = match (asked, answer) {
            (Asked::Shares, Ok(answer)) => {
                self.shares = Some(Shares::of(answer.facts));
                return;
            }
            (Asked::Shares, Err(why)) => {
                self.broken = Some(shown::no_answer(&why));
                return;
            }
            (Asked::File(way), Ok(answer)) => {
                self.came.retain(|(of, _)| *of != way);
                self.came.push((way, self.file_came(answer)));
                way
            }
            (Asked::File(way), Err(why)) => {
                self.came.push((way, Came::Nothing(why)));
                return;
            }
        };
        self.make_room(way);
    }

    /// What an answer with a file, or with how near one comes, is.
    fn file_came(&self, answer: Answer) -> Came {
        let (mut heavy, mut keeps, mut taken) = (Vec::new(), Vec::new(), None);
        for fact in answer.facts {
            match fact {
                Fact::Nearest(tried) => return Came::NoneFits(tried),
                Fact::Taken(tried) => taken = Some(tried),
                Fact::Keeps { page, why } => keeps.push((page, why)),
                Fact::Heavy {
                    page,
                    instructions,
                    before,
                    after,
                    stays,
                } => heavy.push(HeavyPage {
                    page,
                    instructions,
                    before,
                    after,
                    stays,
                }),
                _ => {}
            }
        }
        let file = answer.file.unwrap_or_default(); // not a repair: `answered` lets none through without one.
        let size = file.len();
        Came::To {
            size,
            // Nobody is offered a file that is not smaller.
            file: (size < self.bytes.len()).then(|| file.into()),
            heavy,
            keeps,
            taken,
        }
    }

    /// Lets the largest files go that are neither chosen nor `newest`, until what is kept is within
    /// [`MOST_KEPT`].
    fn make_room(&mut self, newest: Way) {
        let chosen = self.way();
        loop {
            let kept = |came: &Came| match came {
                Came::To {
                    file: Some(file), ..
                } => file.len(),
                _ => 0,
            };
            let all = self
                .came
                .iter()
                .map(|(_, came)| kept(came))
                .fold(0, usize::saturating_add);
            if all <= MOST_KEPT {
                return;
            }
            let largest = self
                .came
                .iter_mut()
                .filter(|(way, came)| *way != newest && Some(*way) != chosen && kept(came) > 0)
                .max_by_key(|(_, came)| kept(came));
            let Some((_, Came::To { file, .. })) = largest else {
                return;
            };
            *file = None;
        }
    }

    /// The file that is chosen, where it is there and smaller: what is saved.
    fn ready(&self) -> Option<(&pdf_syntax::FileBytes, &Came)> {
        match self.came_of(self.way()?)? {
            came @ Came::To {
                file: Some(file), ..
            } => Some((file, came)),
            _ => None,
        }
    }

    /// Whether [`GO`] has a file to save.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.ready().is_some()
    }

    /// Writes the file that is chosen at `place`, and answers what is said of it, and the file where it is written.
    #[must_use]
    pub fn saved(&self, place: &std::path::Path) -> (Saying, Option<Written>) {
        let Some((file, came)) = self.ready() else {
            return (
                about::not_smaller("Nothing was finished to be saved."),
                None,
            );
        };
        match crate::saving::copied_whole(place, file) {
            Ok(_) => {
                let written = Written {
                    path: place.to_owned(),
                    bytes: file.len(),
                    before: Some(self.bytes.len()),
                    made: Made::Smaller,
                };
                let lost = shown::lost(self.way(), came);
                (about::a_new_file(&written, &lost), Some(written))
            }
            Err(why) => (about::not_smaller(&why), None),
        }
    }
}

/// What was said of how the pages of a file made `way` look: pictures with fewer dots, and pages drawn as
/// pictures. *Lose nothing* said that there is nothing to see.
fn announced(way: Way, came: &Came) -> Announced {
    let Came::To { heavy, taken, .. } = came else {
        return Announced::default();
    };
    let for_a_size = || (taken.as_ref()).is_some_and(|tried| tried.setting.is_some());
    let pictures = way.loss.pictures().is_some() || for_a_size();
    let fewer = |everything| Expected::FewerDots {
        everything,
        grey: way.grey,
    };
    Announced {
        everywhere: if pictures {
            fewer(false)
        } else {
            Expected::Nothing
        },
        on: (heavy.iter())
            .filter(|page| page.stays.is_none())
            .filter_map(|page| Some((page.page.checked_sub(1)?, fewer(true))))
            .collect(),
    }
}

/// `typed` megabytes as bytes: a number with a point or a comma, more than nothing.
fn megabytes(typed: &str) -> Option<u64> {
    let typed = typed.trim().replace(',', ".");
    let (whole, part) = typed.split_once('.').unwrap_or((&typed, ""));
    let digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    if whole.len().saturating_add(part.len()) == 0 || !digits(whole) || !digits(part) {
        return None;
    }
    let number = |text: &str| match text {
        "" => Some(0),
        digits => digits.parse::<u64>().ok(),
    };
    let part: String = part.chars().chain("000000".chars()).take(6).collect();
    let bytes = number(whole)?
        .checked_mul(1_000_000)?
        .checked_add(number(&part)?)?;
    (bytes > 0).then_some(bytes)
}

#[cfg(test)]
mod tests;
