//! What a dialogue that is a list shows: the ticks of *Save a Clean Copy…* ([`crate::clean`]), the
//! states of *Earlier States…* ([`crate::earlier_states`]), the lines of *Save a Copy with a
//! Password…* ([`crate::locked`]), the people of *Save a Copy for Certain People…*
//! ([`crate::for_people`]), the places of *Take Out What Is Marked…* ([`crate::blackout`]) and the documents of *Open Recent…* ([`crate::remembered`]). One shape, so that a window has one dialogue for all of them and no
//! words of its own.

use viewer_core::Secret;

use crate::clean::Copying;

/// What a row is to the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// One of a list that one is chosen from.
    Choice,
    /// One of such a list that cannot be chosen any more, which a window shows fainter: what the other
    /// button does can be done with it ([`ListAsked::other`]).
    Gone,
    /// A tick, set or not.
    Tick(bool),
    /// A line a password is typed in, which shows none of it.
    Password,
    /// A line something is typed in that everybody may read.
    Line,
    /// A tick that makes the passwords readable while it is set.
    Shows,
    /// What brings the rows that are [`ListRow::further`] into sight, and puts them away.
    More,
}

impl Role {
    /// Whether something is typed in the row, for which [`Typed`] has a line.
    #[must_use]
    pub const fn is_typed(self) -> bool {
        matches!(self, Self::Password | Self::Line)
    }
}

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListRow {
    /// Its name.
    pub title: String,
    /// The sentence under it; empty for a row whose name says it all.
    pub sentence: String,
    /// What it is.
    pub role: Role,
    /// Whether it is out of sight until the person asks for more.
    pub further: bool,
}

/// The dialogue.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListAsked {
    /// Its title.
    pub title: String,
    /// The sentences over the list.
    pub about: Vec<String>,
    /// The list.
    pub rows: Vec<ListRow>,
    /// What the button says that takes the answer.
    pub go: String,
    /// What a second button says that does something else with the row chosen; `None` for a dialogue
    /// that has none.
    pub other: Option<String>,
    /// Whom a copy is for, in the dialogue about that, which judges its own answers.
    pub people: Option<Box<crate::for_people::Choosing>>,
    /// The pages of a range, in the dialogue that asks for one, which judges its own answers.
    pub pages: Option<crate::page_choice::PagesByName>,
}

impl ListAsked {
    /// Whether one of its rows is chosen, rather than any number of them ticked or filled.
    #[must_use]
    pub fn is_a_choice(&self) -> bool {
        self.rows
            .iter()
            .any(|row| matches!(row.role, Role::Choice | Role::Gone))
    }

    /// Whether passwords are typed in it, so that [`Self::judged`] has something to say.
    #[must_use]
    pub fn has_passwords(&self) -> bool {
        self.passwords() > 0
    }

    fn passwords(&self) -> usize {
        let lines = self.rows.iter().filter(|row| row.role == Role::Password);
        lines.count()
    }

    /// Whether something may be said of an answer that is not given yet, so that a window keeps room for it
    /// under the rows.
    #[must_use]
    pub fn says_something(&self) -> bool {
        self.passwords() > 1 || self.people.is_some() || self.pages.is_some()
    }

    /// What the chooser for files is called that the second button opens; `None` where it does something
    /// else.
    #[must_use]
    pub fn files_title(&self) -> Option<&'static str> {
        self.people.as_ref()?.files_title()
    }

    /// What is said of `answer` as it stands, under the lines, and whether the button can take it. A
    /// window asks after every key.
    #[must_use]
    pub fn judged(&self, answer: &ListAnswer) -> Judged {
        // One line is a password that is there already, for a file that is to be opened: typed once, and
        // judged by whether it opens it.
        if self.passwords() == 1 {
            return Judged {
                says: String::new(),
                good: !answer.typed.line(0).is_empty(),
            };
        }
        if self.has_passwords() {
            return crate::locked::judged(answer);
        }
        if let Some(people) = &self.people {
            return people.judged(answer);
        }
        if let Some(pages) = &self.pages {
            return pages.judged(answer.typed.line(0));
        }
        // Its row says that it is gone, so there is nothing to say under it.
        let chosen = self.rows.get(answer.row).map(|row| row.role);
        Judged {
            says: String::new(),
            good: answer.other || chosen != Some(Role::Gone),
        }
    }
}

/// What is said of an answer that is not given yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    /// The sentence.
    pub says: String,
    /// Whether the button takes the answer as it is.
    pub good: bool,
}

/// What was typed, a line for each row that is typed in ([`Role::is_typed`]) from the top. They are wiped as this goes,
/// and it prints none of them.
#[derive(Default)]
pub struct Typed(pub Vec<Secret>);

impl Typed {
    /// The password in line `index`, empty where nothing is typed.
    #[must_use]
    pub fn line(&self, index: usize) -> &str {
        self.0.get(index).map_or("", Secret::reveal)
    }
}

impl Clone for Typed {
    fn clone(&self) -> Self {
        Self(self.0.iter().map(crate::password::copy).collect())
    }
}

impl PartialEq for Typed {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self
                .0
                .iter()
                .zip(&other.0)
                .all(|(one, other)| one.reveal() == other.reveal())
    }
}

impl Eq for Typed {}

impl std::fmt::Debug for Typed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Typed")
    }
}

/// What was answered.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListAnswer {
    /// For each [`Role::Tick`] row, from the top, whether it is ticked.
    pub ticked: Vec<bool>,
    /// The row chosen in a list of [`Role::Choice`].
    pub row: usize,
    /// What was typed.
    pub typed: Typed,
    /// Whether the other button was pressed, rather than the one that goes on.
    pub other: bool,
}

/// What a list asks, for the window to know what its answer means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListOf {
    /// What a clean copy leaves out ([`crate::clean::Choosing::answered`]).
    CleanCopy(crate::clean::Choosing),
    /// The password of a copy ([`crate::locked::chosen`]).
    LockedCopy(crate::locked::Told),
    /// That a copy is to have none.
    UnlockedCopy(crate::locked::Told),
    /// Whom a copy is for, one step of it ([`crate::for_people::Choosing::answered`]).
    ForPeople(Box<crate::for_people::Choosing>),
    /// That what is marked is taken out into a new file ([`crate::blackout::TakingOut`]).
    TakeOut(crate::blackout::TakingOut),
    /// Which state is to be opened ([`crate::earlier_states::answered`]).
    EarlierStates,
    /// Which of the last documents is to be opened, or forgotten ([`crate::remembered::asked`]).
    Recent(Vec<crate::remembered::Listed>),
    /// Which errand is next with the file that was written ([`crate::errand::ending::Written::next_asked`]).
    Next(crate::errand::ending::Written),
    /// Which pages are to be chosen ([`crate::page_choice::in_a_window::range_chosen`]).
    PageRange(crate::page_choice::PagesByName),
}

impl ListOf {
    /// The copy that `answer` asks for, whose place is asked for next; `None` for a list that asks for
    /// none, for one with steps of its own ([`Self::ForPeople`]), and for an answer its button would not have taken.
    #[must_use]
    pub fn copying(&self, answer: &ListAnswer) -> Option<Copying> {
        match self {
            Self::CleanCopy(choosing) => Some(Copying::Clean(choosing.answered(answer))),
            Self::LockedCopy(_) => crate::locked::chosen(answer).map(Copying::Locked),
            Self::UnlockedCopy(_) => Some(Copying::Unlocked),
            Self::TakeOut(_) => Some(Copying::BlackedOut),
            Self::ForPeople(_)
            | Self::EarlierStates
            | Self::Recent(_)
            | Self::Next(_)
            | Self::PageRange(_) => None,
        }
    }
}
