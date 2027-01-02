//! *Make an Archive Copy…* in three steps: for what, what may be lost, and what will be lost, which is the
//! conversion itself, run into memory before any file is written (ADRs 11053, 11667).
//!
//! [`Steps`] is the whole of it, in the shape of [`crate::smaller`]: it holds what a person chose, runs the
//! conversion in `quorra-transform-worker` once the third step is reached ([`Steps::look`]), and says at any
//! moment what a dialogue shows ([`Steps::shown`]) in that dialogue's own rows. The windows draw those rows
//! already, so none has a drawing of its own for this.
//!
//! **One step is open at a time, and the others stand as one row each**, with what was chosen there. The
//! button goes on, with what stands there, so Enter three times is the archive of last time. Where the
//! conversion stops, the third step is the question what to do about it: every place that stands in the way,
//! in a sentence, with the answers it admits and what each costs. An answer runs it again. What is saved at
//! the end is the file whose losses are shown, and no second one is made.
//!
//! **The third step shows too what the archive looks like**: while its losses are read, every page is compared
//! with the document's ([`crate::before_and_after`]), and a loss opens its first page (ADRs 11054, 11695).

mod runner;
mod shown;

use std::path::Path;
use std::time::Duration;

use pdf_archive::{Level, Target};
use pdf_archive_convert::facts::{Answer, Fact, announced_pages, is_untagged_for};
use pdf_archive_convert::{Loss, Losses};
use viewer_core::{Archiving, DocumentId, Secret};

use pdf_difference_worker::{Announced, Expected, One};

use super::own::{self, Keeping, Line, Own};
use super::{Offered, Wake, offered};
use crate::before_and_after::BeforeAndAfter;
use crate::errand::ending::{Made, Written};
use crate::message_line::{Saying, about};
use crate::smaller::{Did, Id};
use runner::{NoAnswer, NotBegun, Running};

/// What the dialogue is called.
pub const TITLE: &str = "Make an Archive Copy";

/// What the dialogue for the place is called.
pub const PLACE_TITLE: &str = "Save the archive copy";

/// What the button says at the first two steps.
pub const NEXT: &str = "Next";

/// The targets that stand in the first step at once, in the order of what they give a reader.
const FIRST: [Target; 3] = [
    Target::Two(Level::B),
    Target::Two(Level::U),
    Target::Two(Level::A),
];

/// The profiles that stand in the second step at once.
const FIRST_PROFILES: [&str; 3] = ["no-data-loss", "as-shown", "at-least-a-scan"];

/// The most things standing in the way that are shown at once. What is past them comes when these are
/// answered.
const MOST_PROBLEMS: usize = 24;

/// Which step is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    /// *For what?*
    For,
    /// *What may be lost?*
    May,
    /// *What will be lost*.
    Will,
}

impl Step {
    const ALL: [Self; 3] = [Self::For, Self::May, Self::Will];
}

/// Which row a number of [`Id::Archive`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    /// A step's heading.
    Step(Step),
    /// One of [`Target::ALL`].
    Target(usize),
    /// Part 4's targets.
    MoreTargets,
    /// One of the profiles.
    Profile(usize),
    /// The profiles past the first three.
    MoreProfiles,
    /// The answers are kept as a profile.
    Keep,
    /// The line that does the same.
    Line,
    /// What is said of the third step while there is nothing else.
    Words,
    /// Every page as a picture.
    AllPictures,
    /// One loss.
    Lost(usize),
    /// One thing in the way.
    Problem(usize),
    /// An answer to it.
    Answer(usize, usize),
}

/// The most answers one thing in the way has room for among the numbers.
const MOST_ANSWERS: usize = 15;

impl Row {
    fn id(self) -> Id {
        let number = match self {
            Self::Step(step) => step as usize,
            Self::MoreTargets => 3,
            Self::MoreProfiles => 4,
            Self::Words => 5,
            Self::AllPictures => 6,
            Self::Keep => 7,
            Self::Line => 8,
            Self::Target(at) => at.saturating_add(10),
            Self::Profile(at) => at.saturating_add(100),
            Self::Lost(at) => at.saturating_add(300),
            Self::Problem(at) => at.saturating_mul(16).saturating_add(1000),
            Self::Answer(at, answer) => at
                .saturating_mul(16)
                .saturating_add(1001)
                .saturating_add(answer),
        };
        Id::Archive(u16::try_from(number).unwrap_or(u16::MAX)) // not a repair: every list is bounded below it.
    }

    fn of(id: Id) -> Option<Self> {
        let Id::Archive(number) = id else {
            return None;
        };
        let number = usize::from(number);
        Some(match number {
            0..=2 => Self::Step(*Step::ALL.get(number)?),
            3 => Self::MoreTargets,
            4 => Self::MoreProfiles,
            5 => Self::Words,
            6 => Self::AllPictures,
            7 => Self::Keep,
            8 => Self::Line,
            10..=99 => Self::Target(number.checked_sub(10)?),
            100..=299 => Self::Profile(number.checked_sub(100)?),
            300..=999 => Self::Lost(number.checked_sub(300)?),
            1000.. => {
                let past = number.checked_sub(1000)?;
                let at = past.checked_div(16)?;
                match past.checked_rem(16)? {
                    0 => Self::Problem(at),
                    answer => Self::Answer(at, answer.checked_sub(1)?),
                }
            }
            _ => return None,
        })
    }
}

/// Something that stands in the way, as a person is asked about it: every site that stops over the same
/// losses is one.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Problem {
    /// The sites that take an answer.
    sites: Vec<String>,
    /// The first of all its sites, by which it is described where nothing is lost.
    first: String,
    losses: Losses,
    places: usize,
    pages: Vec<usize>,
    /// The converter's own words for it.
    says: String,
    answers: Vec<Answer>,
}

/// What the conversion came to.
#[derive(Debug)]
enum Came {
    /// The archive, and what it lost: how often, and on which pages.
    File(pdf_syntax::FileBytes, Vec<(Loss, usize, Vec<usize>)>),
    /// What stands in the way, and whether every page can be kept as a picture instead.
    Stops(Vec<Problem>, bool),
    /// Nothing, and why.
    Nothing(String),
    /// Nothing, for the worker is missing.
    NoWorker,
}

/// How the conversion of the third step stands.
#[derive(Debug)]
enum Work {
    /// None runs: one is begun where the third step has nothing to show.
    Idle,
    Running(Running),
    /// The person wants nothing more to be worked out, until they do something else.
    Stopped,
}

/// What a person chose last, and what they answered for one document: what the dialogue begins on when it is
/// opened again in the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    asked: Archiving,
    answers: Vec<(String, Answer)>,
}

impl Kept {
    /// The target and the profile that were chosen.
    #[must_use]
    pub const fn asked(&self) -> &Archiving {
        &self.asked
    }

    /// The same for another document, to which the answers do not belong.
    #[must_use]
    pub fn without_the_answers(self) -> Self {
        Self {
            answers: Vec::new(),
            ..self
        }
    }
}

/// The document an archive is made of.
#[derive(Debug)]
pub struct Of {
    /// Which.
    pub document: DocumentId,
    /// Its bytes, as it was opened.
    pub bytes: pdf_syntax::FileBytes,
    /// The password it opened with, where it needed one.
    pub password: Option<Secret>,
    /// Whether it has changes that are in no file yet.
    pub unsaved: bool,
    /// Where it lies, for the line that does the same on the command line.
    pub path: std::path::PathBuf,
    /// Whether this process reads documents. Where a worker does, what the document lacks for a target is left
    /// to the conversion to say.
    pub is_read_here: bool,
}

/// The dialogue of one document, from when it is opened to when it is put away.
#[derive(Debug)]
pub struct Steps {
    of: Of,
    step: Step,
    target: Target,
    profiles: Vec<Offered>,
    profile: usize,
    more_targets: bool,
    more_profiles: bool,
    answers: Vec<(String, Answer)>,
    work: Work,
    came: Option<Came>,
    /// Whether [`Self::came`] is of another choice than the one that stands now.
    stale: bool,
    /// The targets this document cannot reach, and why: known from the beginning, or found by a conversion.
    beyond: Vec<(Target, String)>,
    /// The archive beside the document, from when there is one.
    beside: Option<BeforeAndAfter>,
    /// Whether the answers become a profile of the person's own.
    keeping: Keeping,
    line: Line,
}

impl Steps {
    /// The dialogue for the document `of`, on what was `kept` of the last one and with its answers, and otherwise on what the window `held` from its beginning.
    #[must_use]
    pub fn of(of: Of, held: Option<&Archiving>, kept: Option<&Kept>) -> Self {
        let last = kept.map(|kept| &kept.asked).or(held);
        let profiles = offered();
        let named = |name: &str| profiles.iter().position(|profile| profile.name == name);
        let profile = last
            .and_then(|asked| named(pdf_archive_convert::profiles::current_name(&asked.profile)))
            .or_else(|| named(FIRST_PROFILES[0]))
            .unwrap_or_default(); // not a repair: the first profile is the one that loses nothing.
        let untagged = of.is_read_here && is_untagged(&of);
        let described = |target: &Target| target.level() == Some(Level::A);
        let mut steps = Self {
            of,
            step: Step::For,
            target: last.map_or(FIRST[0], |asked| asked.target),
            profiles,
            profile,
            more_targets: false,
            more_profiles: false,
            answers: Vec::new(),
            work: Work::Idle,
            came: None,
            stale: false,
            beyond: (Target::ALL.into_iter())
                .filter(|target| untagged && described(target))
                .map(|target| (target, shown::UNTAGGED.to_owned()))
                .collect(),
            beside: None,
            keeping: Keeping::No,
            line: Line::Unasked,
        };
        // What is chosen is in sight.
        steps.more_targets = !FIRST.contains(&steps.target);
        steps.more_profiles = !steps.is_a_first_profile(steps.profile);
        if let Some(kept) = kept {
            steps.answers.clone_from(&kept.answers);
        }
        steps
    }

    /// The document it is about.
    #[must_use]
    pub const fn document(&self) -> DocumentId {
        self.of.document
    }

    /// The target and the profile as they are chosen now.
    #[must_use]
    pub fn asked(&self) -> Archiving {
        Archiving {
            target: self.target,
            profile: self
                .profiles
                .get(self.profile)
                .map_or_else(|| FIRST_PROFILES[0].to_owned(), |one| one.name.clone()),
        }
    }

    /// What was chosen and answered, once the person went past both choices: what the next dialogue in this
    /// window begins on.
    #[must_use]
    pub fn kept(&self) -> Option<Kept> {
        (self.step == Step::Will).then(|| Kept {
            asked: self.asked(),
            answers: self.answers.clone(),
        })
    }

    /// The document and what was asked of it, where the worker is missing and the dialogue can go no
    /// further: the conversion's own question is put then.
    #[must_use]
    pub fn is_without_the_worker(&self) -> Option<(pdf_syntax::FileBytes, Archiving)> {
        matches!(self.came, Some(Came::NoWorker)).then(|| (self.of.bytes.clone(), self.asked()))
    }

    /// Takes in what a person did.
    pub fn did(&mut self, did: &Did) {
        if let Some(beside) = &mut self.beside {
            beside.did(did);
        }
        let pressed = match did {
            Did::Stopped if !self.works() && self.beside.is_some() => {
                if let Some(beside) = &mut self.beside {
                    beside.stop();
                }
                return;
            }
            Did::Stopped => {
                self.work = Work::Stopped;
                return;
            }
            Did::Pressed(id) => Row::of(*id),
            Did::Typed(..) | Did::Held(..) => None,
        };
        let Some(row) = pressed else {
            return;
        };
        match row {
            Row::Step(step) => self.open(step),
            Row::MoreTargets => self.more_targets = !self.more_targets,
            Row::MoreProfiles => self.more_profiles = !self.more_profiles,
            Row::Target(at) => {
                let target = Target::ALL.get(at).copied();
                if let Some(target) = target.filter(|target| self.barred(*target).is_none()) {
                    self.chosen_anew(self.target != target);
                    self.target = target;
                }
            }
            Row::Profile(at) => {
                if at < self.profiles.len() {
                    self.chosen_anew(self.profile != at);
                    self.profile = at;
                }
            }
            Row::Answer(at, answer) => {
                let Some(Came::Stops(problems, _)) = &self.came else {
                    return;
                };
                let Some(problem) = problems.get(at) else {
                    return;
                };
                let Some(answer) = problem.answers.get(answer).copied() else {
                    return;
                };
                let sites = problem.sites.clone();
                self.answers.retain(|(site, _)| !sites.contains(site));
                self.answers
                    .extend(sites.into_iter().map(|site| (site, answer)));
                self.again();
            }
            Row::AllPictures => {
                let all = (String::new(), Answer::PicturesOfAllPages);
                if !self.answers.contains(&all) {
                    self.answers.push(all);
                }
                self.again();
            }
            Row::Lost(at) => {
                if let (Some(Came::File(_, lost)), Some(beside)) = (&self.came, &mut self.beside)
                    && let Some((_, _, pages)) = lost.get(at)
                {
                    // One that is a part of the file and not of a page is looked at where pages differ.
                    let pages = if pages.is_empty() {
                        beside.different()
                    } else {
                        pages.clone()
                    };
                    if let Some(first) = pages.first().copied() {
                        beside.open(first, pages, row.id());
                    }
                }
            }
            Row::Keep => match self.keeping {
                Keeping::No => self.keeping = Keeping::WithTheFile,
                Keeping::WithTheFile => self.keeping = Keeping::No,
                Keeping::Done(_) => {}
            },
            Row::Line => self.make_the_line(),
            Row::Words | Row::Problem(_) => {}
        }
    }

    /// Opens `step`. The third is opened by going on, which a target that cannot be reached does not.
    fn open(&mut self, step: Step) {
        if step == Step::Will && self.barred(self.target).is_some() {
            return;
        }
        self.step = step;
        if let Some(beside) = &mut self.beside {
            beside.goes_back();
        }
        self.goes_again();
    }

    /// Another target or profile is chosen: what came is of the one before, and so are its answers.
    fn chosen_anew(&mut self, other: bool) {
        if other {
            self.forget_the_line();
            self.keeping = Keeping::No;
            self.answers.clear();
            self.came = None;
            self.beside = None;
            self.work = Work::Idle;
            self.stale = false;
        }
        self.goes_again();
    }

    /// What was stopped may be worked out again.
    fn goes_again(&mut self) {
        if matches!(self.work, Work::Stopped) {
            self.work = Work::Idle;
        }
    }

    /// The conversion runs again with the answers as they are now; what it came to before stays in sight.
    fn again(&mut self) {
        self.forget_the_line();
        self.beside = None;
        self.work = Work::Idle;
        self.stale = true;
    }

    /// The button was pressed that goes on: the next step is opened, and whether there was one. At the third
    /// step there is none, and the place is asked for.
    pub fn goes_on(&mut self) -> bool {
        match self.step {
            Step::For => self.open(Step::May),
            Step::May => self.open(Step::Will),
            Step::Will => return false,
        }
        true
    }

    /// Looks for the conversion's end and begins it where the third step is open; whether there is
    /// something new to show. `wake` is asked for where one is begun, for a window whose loop can be woken
    /// from another thread.
    pub fn look(&mut self, wake: impl FnOnce() -> Wake) -> bool {
        let answer = match &self.work {
            Work::Running(running) => running.look(),
            Work::Idle | Work::Stopped => None,
        };
        let mut moved = answer.is_some();
        if let Some(answer) = answer {
            self.work = Work::Idle;
            self.landed(answer);
        }
        if let Some(beside) = &mut self.beside {
            moved |= beside.look();
        }
        if !self.wants_a_run() {
            self.compare(wake);
            return moved;
        }
        let password = self.of.password.as_ref().map(crate::password::copy);
        match Running::begin(
            &self.asked(),
            &self.answers,
            self.of.bytes.clone(),
            password,
            wake(),
        ) {
            Ok(running) => {
                self.work = Work::Running(running);
                return true;
            }
            Err(NotBegun::Missing) => self.came = Some(Came::NoWorker),
            Err(NotBegun::Said(why)) => self.came = Some(Came::Nothing(why)),
        }
        self.stale = false;
        true
    }

    /// Begins to compare the archive with the document, where there is one that is not compared yet.
    fn compare(&mut self, wake: impl FnOnce() -> Wake) {
        let (Some(Came::File(file, lost)), None, false) = (&self.came, &self.beside, self.stale)
        else {
            return;
        };
        let was = One {
            bytes: self.of.bytes.clone(),
            password: self.of.password.as_ref().map(crate::password::copy),
        };
        // An archive is never encrypted.
        let is = One {
            bytes: file.clone(),
            password: None,
        };
        let lost = lost.iter().map(|(loss, _, pages)| (*loss, &pages[..]));
        let (pages, behind) = announced_pages(lost);
        let may = |announced| {
            if announced {
                Expected::Anything
            } else {
                Expected::Nothing
            }
        };
        // Those that no loss announces are told too, where every page behind the last one named is.
        let final_page = pages.last().copied().unwrap_or_default();
        let announced = Announced {
            everywhere: may(behind),
            on: (1..=final_page)
                .map(|page| {
                    (
                        page.saturating_sub(1),
                        may(pages.binary_search(&page).is_ok()),
                    )
                })
                .collect(),
        };
        self.beside = Some(BeforeAndAfter::of(was, is, announced, wake()));
    }

    /// What was written and copied is of other answers than those that stand now.
    fn forget_the_line(&mut self) {
        if matches!(self.keeping, Keeping::Done(_)) {
            self.keeping = Keeping::No;
        }
        self.line = Line::Unasked;
    }

    /// The answers in the profile they were given to, where there are any.
    fn with_the_answers(&self) -> Option<Own> {
        Own::of(&self.asked(), &self.answers)
    }

    /// Makes the line that writes the same file on the command line. It names the answers' profile, which is
    /// kept for it.
    fn make_the_line(&mut self) {
        let config = if let Keeping::Done(kept) = &self.keeping {
            kept.from.clone()
        } else if let Some(own) = self.with_the_answers() {
            match own.keep() {
                Ok(kept) => {
                    let from = kept.from.clone();
                    if !self.profiles.contains(&kept) {
                        self.profiles.push(kept.clone());
                    }
                    self.keeping = Keeping::Done(kept);
                    from
                }
                Err(why) => {
                    self.line = Line::Cannot(why);
                    return;
                }
            }
        } else {
            (self.profiles.get(self.profile)).and_then(|one| one.from.clone())
        };
        self.line = own::line(&self.asked(), &self.of.path, config.as_deref()).map_or_else(
            || Line::Cannot("A name in it holds a sign that cannot stand in a command.".to_owned()),
            Line::Made,
        );
    }

    /// The line a person asked for, once: what the window puts on the clipboard.
    pub fn for_the_clipboard(&mut self) -> Option<String> {
        if !matches!(self.line, Line::Made(_)) {
            return None;
        }
        match std::mem::replace(&mut self.line, Line::Copied) {
            Line::Made(line) => Some(line),
            Line::Unasked | Line::Copied | Line::Cannot(_) => None,
        }
    }

    /// Goes back from a page that is looked at to the third step; whether one was.
    pub fn goes_back(&mut self) -> bool {
        self.beside.as_mut().is_some_and(BeforeAndAfter::goes_back)
    }

    /// Whether a conversion runs.
    const fn works(&self) -> bool {
        matches!(self.work, Work::Running(_))
    }

    fn wants_a_run(&self) -> bool {
        self.step == Step::Will
            && matches!(self.work, Work::Idle)
            && (self.came.is_none() || self.stale)
    }

    /// How long to wait before looking again, or `None` where nothing is worked out.
    #[must_use]
    pub fn interval(&self) -> Option<Duration> {
        let beside = (self.beside.as_ref()).is_some_and(BeforeAndAfter::is_at_work);
        (self.works() || self.wants_a_run() || beside).then_some(crate::submit::LOOK)
    }

    fn landed(&mut self, answer: Result<runner::Came, NoAnswer>) {
        self.stale = false;
        self.came = Some(match answer {
            Ok(runner::Came {
                file: Some(file),
                facts,
            }) => Came::File(file.into(), lost(facts)),
            Ok(runner::Came { file: None, facts }) => {
                let (problems, pictures) = problems(facts);
                self.note_what_is_beyond(&problems, pictures);
                Came::Stops(problems, pictures)
            }
            Err(NoAnswer::Died) => Came::Nothing(
                "This document needs more memory for it than this program allows, or it cannot be read."
                    .to_owned(),
            ),
            Err(NoAnswer::Said(why)) => {
                Came::Nothing(format!("This cannot be done with this document: {why}"))
            }
        });
    }

    /// A target whose conversion stops at something nobody can answer, and for which pictures of the pages
    /// are no way either, is one this document cannot reach, whatever is chosen after it.
    fn note_what_is_beyond(&mut self, problems: &[Problem], pictures: bool) {
        let unanswerable = problems.iter().find(|one| one.answers.is_empty());
        if let Some(problem) = unanswerable
            && !pictures
            && self.beyond.iter().all(|(target, _)| *target != self.target)
        {
            self.beyond
                .push((self.target, shown::stands(problem).to_owned()));
        }
    }

    /// Why `target` cannot be chosen, where it cannot.
    fn barred(&self, target: Target) -> Option<&str> {
        self.beyond
            .iter()
            .find_map(|(beyond, why)| (*beyond == target).then_some(why.as_str()))
    }

    fn is_a_first_profile(&self, at: usize) -> bool {
        self.profiles
            .get(at)
            .is_some_and(|one| one.from.is_none() && FIRST_PROFILES.contains(&one.name.as_str()))
    }

    /// Whether there is a file to save: the one of what is chosen now.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.step == Step::Will && !self.stale && matches!(self.came, Some(Came::File(..)))
    }

    /// The target it is made for.
    #[must_use]
    pub const fn target(&self) -> Target {
        self.target
    }

    /// Writes the archive at `place`, and answers what is said of it, and the file where it is written.
    #[must_use]
    pub fn saved(&self, place: &Path) -> (Saying, Option<Written>) {
        let Some(Came::File(file, lost)) = self.came.as_ref().filter(|_| self.is_ready()) else {
            let why = "Nothing was finished to be saved.";
            return (about::no_archive_copy(why), None);
        };
        match crate::saving::copied_whole(place, file) {
            Ok(_) => {
                let written = Written {
                    path: place.to_owned(),
                    bytes: file.len(),
                    before: Some(self.of.bytes.len()),
                    made: Made::Archive,
                };
                let mut saying = about::a_new_file(&written, &shown::all_lost(lost));
                // The archive is written whatever becomes of the profile.
                let keeps = matches!(self.keeping, Keeping::WithTheFile);
                if let Some(own) = self.with_the_answers().filter(|_| keeps) {
                    let (what, name) = match own.keep() {
                        Ok(kept) => (" Your answers are kept as the profile ", kept.name + "."),
                        Err(why) => (" Your answers are not kept as a profile. ", why),
                    };
                    saying.longer.extend([what, &name]);
                }
                (saying, Some(written))
            }
            Err(why) => (about::no_archive_copy(&why), None),
        }
    }
}

/// Whether the document is not described for reading aloud. One that cannot be opened here is left to the
/// conversion, which says why.
fn is_untagged(of: &Of) -> bool {
    let source = match &of.password {
        Some(password) => {
            pdf_transform::Source::with_password(of.bytes.clone(), crate::password::copy(password))
        }
        None => pdf_transform::Source::new(of.bytes.clone()),
    };
    source
        .document(pdf_transform::Budget::default().limits)
        .is_ok_and(|document| is_untagged_for(&document, Target::Two(Level::A)))
}

fn lost(facts: Vec<Fact>) -> Vec<(Loss, usize, Vec<usize>)> {
    facts
        .into_iter()
        .filter_map(|fact| match fact {
            Fact::Lost { loss, count, pages } => Some((loss, count, pages)),
            Fact::Stands { .. } | Fact::Admits { .. } => None,
        })
        .collect()
}

/// What stands in the way, a question for each set of losses, those that can be answered first; and whether
/// every page can be kept as a picture instead.
fn problems(facts: Vec<Fact>) -> (Vec<Problem>, bool) {
    let mut problems: Vec<Problem> = Vec::new();
    let mut pictures = false;
    // The one the next answer belongs to.
    let mut at = 0_usize;
    for fact in facts {
        match fact {
            Fact::Stands {
                site,
                places,
                pages,
                losses,
                says,
            } => {
                let same = problems
                    .iter()
                    .position(|one| !losses.is_empty() && one.losses == losses);
                at = same.unwrap_or(problems.len());
                let Some(problem) = problems.get_mut(at) else {
                    problems.push(Problem {
                        sites: Vec::new(),
                        first: site,
                        losses,
                        places,
                        pages,
                        says,
                        answers: Vec::new(),
                    });
                    continue;
                };
                problem.places = problem.places.max(places);
                problem.pages.extend(pages);
                problem.pages.sort_unstable();
                problem.pages.dedup();
            }
            Fact::Admits { site, answer } if site.is_empty() => {
                pictures |= answer == Answer::PicturesOfAllPages;
            }
            Fact::Admits { site, answer } => {
                let Some(problem) = problems.get_mut(at) else {
                    continue;
                };
                if !problem.sites.contains(&site) {
                    problem.sites.push(site);
                }
                if !problem.answers.contains(&answer) && problem.answers.len() < MOST_ANSWERS {
                    problem.answers.push(answer);
                }
            }
            Fact::Lost { .. } => {}
        }
    }
    problems.sort_by_key(|problem| problem.answers.is_empty());
    problems.truncate(MOST_PROBLEMS);
    (problems, pictures)
}

#[cfg(test)]
mod tests;
