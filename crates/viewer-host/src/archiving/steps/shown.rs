//! What the dialogue of the three steps shows at any moment: its sentences, its rows and what is said under
//! them (ADR 11667).

use pdf_archive::{Level, Target};
use pdf_archive_convert::Loss;
use pdf_archive_convert::facts::{Answer, NO_FILE, is_announced};
use pdf_transform::smaller::size;

use super::super::own::{self, Keeping, Line};
use super::{Came, FIRST, FIRST_PROFILES, NEXT, Problem, Row, Step, Steps, TITLE};
use crate::before_and_after::BeforeAndAfter;
use crate::message_line::about;
use crate::smaller::{GO, Id, Kind, Row as Shows, Shown};
use crate::untrusted;

/// The most bytes of a sentence of the converter's, which can hold a name the document gave.
const SAID_BYTES: usize = 400;

/// The most pages a row names one by one.
const MOST_NAMED: usize = 6;

/// Why an untagged document reaches no target that is read aloud.
pub(super) const UNTAGGED: &str = "This document does not say what is a heading, a list or a table, and we \
                                   do not guess it.";

/// What a target is for, and what is told under it.
fn words_of(target: Target) -> (&'static str, &'static str) {
    match target {
        Target::Two(Level::B) => (
            "It looks the same in fifty years",
            "PDF/A-2b. Everything it takes to show the pages is in the file.",
        ),
        Target::Two(Level::U) => (
            "And its text can be found",
            "PDF/A-2u. Every letter can also be searched for and copied.",
        ),
        Target::Two(Level::A) => (
            "And it can be read aloud",
            "PDF/A-2a. The file also says what is a heading, a list or a table.",
        ),
        Target::Four(pdf_archive::Flavour::F) => (
            "Newer kind, with attached files",
            "PDF/A-4f. Files of any kind stay attached. Programs older than 2020 may not know it.",
        ),
        Target::Four(pdf_archive::Flavour::E) => (
            "Newer kind, for technical drawings",
            "PDF/A-4e. Models in three dimensions stay in the file, and attached files too.",
        ),
        Target::Four(_) => (
            "Newer kind",
            "PDF/A-4. It looks the same in fifty years. Programs older than 2020 may not know it.",
        ),
    }
}

/// What a profile this program ships is called for a person, where its name is no name for one.
fn profile_named(name: &str) -> String {
    match name {
        "no-data-loss" => "No loss at all".to_owned(),
        "as-shown" => "As shown".to_owned(),
        "at-least-a-scan" => "Whatever it takes".to_owned(),
        other => crate::settings_dialogue::capital(&other.replace('-', " ")),
    }
}

/// What stands in the way, in a sentence.
pub(super) fn stands(problem: &Problem) -> &'static str {
    if let Some(loss) = problem.losses.iter().next() {
        return loss.in_short().stands;
    }
    if problem.first == NO_FILE {
        return "This kind of archive holds attached files, and this document has none.";
    }
    match problem.first.split('/').next() {
        Some("fonts") => "A font of this document cannot go into an archive as it is.",
        Some("graphics") => "Something is drawn or coloured in a way an archive does not allow.",
        Some("annotations") => "A comment or a field is not as an archive asks for it.",
        Some("actions") => "A button or a link does something an archive may not do.",
        Some("forms") => "The form is not as an archive asks for it.",
        Some("signatures") => "A signature is not as an archive asks for it.",
        Some("metadata") => "What the document says about itself is not as an archive asks for it.",
        Some("embedded-files") => "An attached file is not as an archive asks for it.",
        Some("optional-content") => "The layers are not as an archive asks for them.",
        Some("logical-structure") => {
            "The description for reading aloud is not as this kind of archive asks for it."
        }
        Some("implementation-limits") => "Something in the file is larger than an archive allows.",
        _ => "The file is not built as an archive asks for it.",
    }
}

/// Every loss in one sentence, for the line that says the file is written.
pub(super) fn all_lost(lost: &[(Loss, usize, Vec<usize>)]) -> String {
    if lost.is_empty() {
        return "Nothing is lost.".to_owned();
    }
    let lost: Vec<String> = lost
        .iter()
        .map(|(loss, count, _)| loss.in_short().lost(*count))
        .collect();
    format!("What is lost: {}.", lost.join("; "))
}

/// The pages a thing is on, as a person names them; empty where none is known.
fn on_pages(pages: &[usize]) -> String {
    let named: Vec<String> = pages
        .iter()
        .take(MOST_NAMED)
        .map(ToString::to_string)
        .collect();
    let more = match pages.len().saturating_sub(MOST_NAMED) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    match pages.len() {
        0 => String::new(),
        1 => format!("page {}", named.join("")),
        _ => format!("pages {}{more}", named.join(", ")),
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

/// How an answer is called, and what it costs.
fn answer_named(answer: Answer, problem: &Problem) -> (String, String) {
    match answer {
        Answer::Lose(losses) => {
            let (mut lost, mut means) = (Vec::new(), Vec::new());
            for loss in losses.iter() {
                let short = loss.in_short();
                lost.push(short.lost(problem.places));
                if !means.contains(&short.means) {
                    means.push(short.means);
                }
            }
            (format!("Go on: {}", lost.join("; ")), means.join(" "))
        }
        Answer::PageAtTheEnd => (
            "Show it on a page at the end".to_owned(),
            "What may not stay where it is can be seen on a page that is added after the last one."
                .to_owned(),
        ),
        Answer::PictureOfThePage => (
            "Keep the page as a picture".to_owned(),
            Loss::PageAsImage.in_short().means.to_owned(),
        ),
        Answer::PicturesOfAllPages => (
            "Keep every page as a picture".to_owned(),
            Loss::DocumentAsImages.in_short().means.to_owned(),
        ),
    }
}

impl Steps {
    /// What a window shows now.
    #[must_use]
    pub fn shown(&self) -> Shown {
        if let Some((rows, first)) = self.beside.as_ref().and_then(BeforeAndAfter::page) {
            return self.shown_of(Vec::new(), rows, first);
        }
        let mut rows = Vec::new();
        for (step, title) in Step::ALL.into_iter().zip([
            "1. For what?",
            "2. What may be lost?",
            "3. What will be lost",
        ]) {
            let mut heading = row(Row::Step(step), Kind::More(self.step == step), title, "");
            heading.value = self.chosen_at(step);
            rows.push(heading);
            if self.step == step {
                rows.extend(match step {
                    Step::For => self.rows_of_the_targets(),
                    Step::May => self.rows_of_the_profiles(),
                    Step::Will => self.rows_of_what_came(),
                });
            }
        }
        let mut about = vec![
            "An archive copy is saved where you say. This document stays as it is.".to_owned(),
        ];
        if self.of.unsaved {
            about.push("What you changed and have not saved is not in the copy.".to_owned());
        }
        let chosen = rows
            .iter()
            .find(|row| matches!(row.kind, Kind::Choice { on: true, .. }));
        let came_from = (self.beside.as_ref())
            .and_then(BeforeAndAfter::came_from)
            .filter(|_| self.step == Step::Will);
        let first = came_from
            .or(chosen.map(|row| row.id))
            .unwrap_or_else(|| Row::Step(self.step).id());
        self.shown_of(about, rows, first)
    }

    /// The dialogue around `rows`.
    fn shown_of(&self, about: Vec<String>, rows: Vec<Shows>, first: Id) -> Shown {
        Shown {
            title: TITLE,
            about,
            first,
            rows,
            says: self.says(),
            go: if self.step == Step::Will { GO } else { NEXT },
            good: match self.step {
                Step::For | Step::May => self.barred(self.target).is_none(),
                Step::Will => self.is_ready(),
            },
            works: self.works() || (self.beside.as_ref()).is_some_and(BeforeAndAfter::compares),
        }
    }

    /// What is chosen at a step that is passed, for its one row.
    fn chosen_at(&self, step: Step) -> String {
        if self.step <= step {
            return String::new();
        }
        match step {
            Step::For => words_of(self.target).0.to_owned(),
            Step::May => profile_named(&self.asked().profile),
            Step::Will => String::new(),
        }
    }

    fn rows_of_the_targets(&self) -> Vec<Shows> {
        let (first, rest): (Vec<_>, Vec<_>) = (0_usize..)
            .zip(Target::ALL)
            .partition(|(_, target)| FIRST.contains(target));
        let one = |(at, target): (usize, Target)| {
            let (title, sentence) = words_of(target);
            if let Some(why) = self.barred(target) {
                return row(Row::Target(at), Kind::Barred, title, why);
            }
            let on = self.target == target;
            row(Row::Target(at), Kind::Choice { on, of: 0 }, title, sentence)
        };
        let mut rows: Vec<Shows> = FIRST
            .into_iter()
            .filter_map(|target| first.iter().find(|(_, other)| *other == target).copied())
            .map(one)
            .collect();
        let more = Kind::More(self.more_targets);
        rows.push(row(Row::MoreTargets, more, "More", ""));
        if self.more_targets {
            rows.extend(rest.into_iter().map(one));
        }
        rows
    }

    fn rows_of_the_profiles(&self) -> Vec<Shows> {
        let one = |at: usize| {
            let profile = self.profiles.get(at)?;
            let kind = Kind::Choice {
                on: self.profile == at,
                of: 1,
            };
            let mut shows = if let Some(from) = &profile.from {
                let mut shows = row(Row::Profile(at), kind, profile.name.as_str(), "");
                shows.value = crate::place::shown(from).to_string();
                shows
            } else {
                row(Row::Profile(at), kind, profile_named(&profile.name), "")
            };
            shows.sentence = untrusted::said(&profile.sentence, SAID_BYTES);
            Some(shows)
        };
        let first = FIRST_PROFILES.into_iter().filter_map(|name| {
            self.profiles
                .iter()
                .position(|profile| profile.from.is_none() && profile.name == name)
        });
        let mut rows: Vec<Shows> = first.filter_map(one).collect();
        let more = Kind::More(self.more_profiles);
        rows.push(row(Row::MoreProfiles, more, "More", ""));
        if self.more_profiles {
            let rest = (0..self.profiles.len()).filter(|at| !self.is_a_first_profile(*at));
            rows.extend(rest.filter_map(one));
        }
        rows
    }

    /// The third step: what the archive lost, or what stands in its way with the answers to it.
    fn rows_of_what_came(&self) -> Vec<Shows> {
        match &self.came {
            None | Some(Came::Nothing(_) | Came::NoWorker) => Vec::new(),
            Some(Came::File(_, lost)) => self.rows_of_an_archive(lost),
            Some(Came::Stops(problems, pictures)) => {
                let mut rows = Vec::new();
                for (at, problem) in (0_usize..).zip(problems) {
                    rows.extend(self.rows_of_a_problem(at, problem));
                }
                if *pictures {
                    let all = (String::new(), Answer::PicturesOfAllPages);
                    let on = self.answers.contains(&all);
                    let (title, sentence) = match problems.first() {
                        Some(problem) => answer_named(all.1, problem),
                        None => return rows,
                    };
                    let kind = Kind::Choice { on, of: u8::MAX };
                    rows.push(row(Row::AllPictures, kind, title, sentence));
                }
                rows
            }
        }
    }

    /// What the archive lost, each with its pages to look at, and then which pages look different.
    fn rows_of_an_archive(&self, lost: &[(Loss, usize, Vec<usize>)]) -> Vec<Shows> {
        let mut rows: Vec<Shows> = (0_usize..)
            .zip(lost)
            .map(|(at, (loss, count, pages))| {
                let short = loss.in_short();
                let opens = self.beside.as_ref().is_some_and(|beside| {
                    let may_differ = || beside.compares() || !beside.different().is_empty();
                    !pages.is_empty() || (loss.may_be_seen() && may_differ())
                });
                let kind = if opens {
                    Kind::Opens { back: false }
                } else {
                    Kind::One
                };
                let mut shows = row(Row::Lost(at), kind, short.lost(*count), short.means);
                shows.value = on_pages(pages);
                shows
            })
            .collect();
        if rows.is_empty() {
            let nothing = "Nothing is lost that a person sees, reads or hears.";
            rows.push(row(Row::Words, Kind::Words, "", nothing));
        }
        if let Some(beside) = &self.beside {
            let lost = || lost.iter().map(|(loss, _, pages)| (*loss, &pages[..]));
            rows.extend(beside.rows(|page| is_announced(lost(), page)));
        }
        rows.extend(self.rows_of_the_answers());
        rows.extend(self.row_of_the_line());
        rows
    }

    /// The answers of this document as a profile for others (ADR 11697).
    fn rows_of_the_answers(&self) -> Option<Shows> {
        if let Keeping::Done(own) = &self.keeping {
            let title = "Your answers are kept as a profile";
            return Some(row(Row::Keep, Kind::One, title, own.name.as_str()));
        }
        // Without a place for a person's settings there is nothing to offer.
        own::folder()?;
        let name = self.with_the_answers()?.name();
        let title = "Keep my answers for other documents";
        let sentence = format!("They become a profile in step 2, called {name}.");
        let kind = Kind::Tick(matches!(self.keeping, Keeping::WithTheFile));
        Some(row(Row::Keep, kind, title, sentence))
    }

    /// The same as a line for the command line; none for a document that lies nowhere.
    fn row_of_the_line(&self) -> Option<Shows> {
        if !self.of.path.is_file() {
            return None;
        }
        let sentence = match &self.line {
            Line::Cannot(why) => untrusted::said(why, SAID_BYTES),
            Line::Copied => "The command is copied. It makes this same archive.".to_owned(),
            _ if self.answers.is_empty() || matches!(self.keeping, Keeping::Done(_)) => {
                "It makes this same archive where commands are typed.".to_owned()
            }
            _ => "It makes this same archive where commands are typed. Your answers are kept as a profile \
                  for it."
                .to_owned(),
        };
        let kind = Kind::Opens { back: false };
        Some(row(Row::Line, kind, "Copy as a command", sentence))
    }

    fn rows_of_a_problem(&self, at: usize, problem: &Problem) -> Vec<Shows> {
        // What nobody can answer is said in the converter's own words too: they are all there is to go by.
        let why = if problem.answers.is_empty() {
            untrusted::said(&problem.says, SAID_BYTES)
        } else {
            String::new()
        };
        let mut heading = row(Row::Problem(at), Kind::One, stands(problem), why);
        heading.value = on_pages(&problem.pages);
        let mut rows = vec![heading];
        let group = u8::try_from(at.saturating_add(2)).unwrap_or(u8::MAX); // not a repair: there are fewer.
        for (number, answer) in (0_usize..).zip(&problem.answers) {
            let on = problem.sites.iter().any(|site| {
                self.answers
                    .iter()
                    .any(|(to, held)| to == site && held == answer)
            });
            let (title, sentence) = answer_named(*answer, problem);
            let kind = Kind::Choice { on, of: group };
            rows.push(row(Row::Answer(at, number), kind, title, sentence));
        }
        rows
    }

    /// What is said under the rows.
    fn says(&self) -> String {
        match self.step {
            Step::For | Step::May => {
                return "Nothing is written before you have seen what is lost.".to_owned();
            }
            Step::Will => {}
        }
        match &self.came {
            _ if self.works() || self.wants_a_run() => {
                "The archive is being made. Nothing is written yet.".to_owned()
            }
            None => stopped(),
            Some(_) if self.stale => stopped(),
            // What was asked goes the way it goes without this dialogue, whose question is whether this process
            // may do it (ADR 4443).
            Some(Came::NoWorker) => {
                "The part of this program that makes the archive is missing.".to_owned()
            }
            Some(Came::File(file, _)) => {
                format!("The archive is ready and has {}.", size(file.len()))
            }
            Some(Came::Stops(problems, pictures)) => {
                let answered = *pictures || problems.iter().any(|one| !one.answers.is_empty());
                if answered {
                    "Something stands in the way. Choose what is to be done, or go back a step."
                } else {
                    "This document cannot become this kind of archive. Go back a step for another."
                }
                .to_owned()
            }
            Some(Came::Nothing(why)) => format!(
                "{} {}",
                about::no_archive_copy("").sentence,
                untrusted::said(why, SAID_BYTES)
            ),
        }
    }
}

/// What is said once the person has stopped the work.
fn stopped() -> String {
    let sentence = about::archive_copy_stopped().sentence;
    format!("{sentence} Press a step to go on.")
}
