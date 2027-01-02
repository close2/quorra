//! The dialogues that are a list, for a caller to put up: the ticks of *Save a Clean Copy…* (ADR
//! 11330), the states of *Earlier States…* (ADR 11332), the lines of *Save a Copy with a Password…* and
//! what one without it means (ADRs 11375 and 11420), the people of *Save a Copy for Certain People…* (ADR 11549), the last files of *Open Recent…* (ADR 11442), what
//! *Take Out What Is Marked…* says before it does it (ADR 11495), and the rows of *Settings…* and of
//! *What This Document May Do…* (ADRs 11346 and 11419). Their words and what an answer means are
//! `viewer_host::list_dialogue`'s and `viewer_host::settings_dialogue`'s.

use viewer_core::{Answer, Query, Secret};
use viewer_host::asker::ASKER_GONE;
use viewer_host::for_people::{Choosing, ENDINGS, Next};
use viewer_host::list_dialogue::{Judged, ListAnswer, ListAsked, ListOf, ListRow, Role, Typed};
use viewer_host::native_window::{NativeWindow as _, Sitting};
use viewer_host::settings_dialogue::{
    CHOOSE, CHOOSE_TITLE, Given, Holds, Page, Row, TextKind, Which,
};

use super::Window;
use crate::Status;
use crate::keyboard::ActKind;

/// What is read of a list, of a row of it or of a page: `QUORRA_LIST_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ListTextKind {
    /// The dialogue's title.
    Title = 0,
    /// The sentences over the list, one on a line.
    About = 1,
    /// What the button says that takes the answer; empty where each row is taken as it is changed.
    Go = 2,
    /// A row's name.
    Row = 3,
    /// The sentence under it.
    RowSentence = 4,
    /// What the row holds, in words.
    RowValue = 5,
    /// Why the row cannot be changed; empty where it can.
    RowFixed = 6,
    /// What is written in a row of text, which its value says otherwise where it is empty.
    RowText = 7,
    /// What an empty text of the row means.
    RowEmpty = 8,
    /// The heading that begins at the row; empty where none does.
    Heading = 9,
    /// The sentence under that heading.
    HeadingSentence = 10,
    /// Why what was last given for the row was not taken; empty where it was.
    Refused = 11,
    /// The name of a page, whose number stands in the place of the row's.
    Page = 12,
    /// The button that gives a page back what it had at first; empty in a list without one.
    Back = 13,
    /// What that button does, in one sentence.
    BackTip = 14,
    /// The button that leads to the other list, `quorra_list_leads`; empty in a list without one.
    Leads = 15,
    /// The button beside a row for a folder.
    Choose = 16,
    /// What the chooser that button opens is called. In a list with one answer it is the second button that
    /// opens it, and empty where that button does something else.
    ChooseTitle = 17,
    /// The second button, which does something else with the row that is chosen; empty without one.
    Other = 18,
    /// The endings of the files the chooser that [`Self::ChooseTitle`] names is for, one on a line and each
    /// without its dot; empty where it is for none or for any.
    ChooseEndings = 19,
}

impl ListTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Title,
            1 => Self::About,
            2 => Self::Go,
            3 => Self::Row,
            4 => Self::RowSentence,
            5 => Self::RowValue,
            6 => Self::RowFixed,
            7 => Self::RowText,
            8 => Self::RowEmpty,
            9 => Self::Heading,
            10 => Self::HeadingSentence,
            11 => Self::Refused,
            12 => Self::Page,
            13 => Self::Back,
            14 => Self::BackTip,
            15 => Self::Leads,
            16 => Self::Choose,
            17 => Self::ChooseTitle,
            18 => Self::Other,
            19 => Self::ChooseEndings,
            _ => return None,
        })
    }
}

/// Which control a row is: `QUORRA_LISTED_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ListedKind {
    /// One of a list that one row is chosen from.
    Choice = 0,
    /// A tick, answered with the others.
    Tick = 1,
    /// A line a password is typed in, which shows none of it.
    Password = 2,
    /// A tick that makes the passwords readable while it is set.
    Shows = 3,
    /// What brings the rows that are further into sight, and puts them away.
    More = 4,
    /// One of some words, `quorra_list_word`.
    Words = 5,
    /// On or off.
    Switch = 6,
    /// A text a person writes.
    Text = 7,
    /// A whole number a person writes.
    Number = 8,
    /// A folder of this machine, written or found with a chooser.
    Folder = 9,
    /// One of a list that one row is chosen from, whose thing is gone: only the second button takes it.
    Gone = 10,
}

/// The numbers of a row, `quorra_list_row`'s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listed {
    /// Which control it is.
    pub kind: ListedKind,
    /// The page it stands on; the first in a list without pages.
    pub page: usize,
    /// Whether it is out of sight until the person asks for more.
    pub further: bool,
    /// Whether it is ticked or on, or the place of the word that stands.
    pub held: usize,
    /// How many words it chooses from.
    pub words: usize,
}

/// A list as it was asked.
#[derive(Debug)]
pub struct AskedList(Asked);

#[derive(Debug)]
enum Asked {
    /// A list with one answer, and the document it was asked of.
    Once {
        of: ListOf,
        asked: ListAsked,
        sitting: Sitting,
        /// What stands in its lines, one for each row that is typed in from the top. It is wiped with
        /// the list.
        typed: Typed,
    },
    /// Rows that hold as they are changed.
    Settings {
        which: Which,
        pages: Vec<Page>,
        /// The row whose last word was not taken, and why.
        refused: Option<(usize, String)>,
    },
}

/// The row at `row` of `pages` from the top of the first, and the page it stands on.
fn on_its_page(pages: &[Page], row: usize) -> Result<(usize, &Row), Status> {
    pages
        .iter()
        .enumerate()
        .flat_map(|(at, page)| page.rows.iter().map(move |row| (at, row)))
        .nth(row)
        .ok_or(Status::OutOfRange)
}

/// The numbers of a row of settings on the page at `page`.
fn listed(page: usize, row: &Row) -> Listed {
    let (kind, held, words) = match &row.holds {
        Holds::Choice { words, chosen } => (ListedKind::Words, *chosen, words.len()),
        Holds::Switch(on) => (ListedKind::Switch, usize::from(*on), 0),
        Holds::Text { kind, .. } => (
            match kind {
                TextKind::Words => ListedKind::Text,
                TextKind::Number => ListedKind::Number,
                TextKind::Folder => ListedKind::Folder,
            },
            0,
            0,
        ),
    };
    Listed {
        kind,
        page,
        further: false,
        held,
        words,
    }
}

/// The words of `part` in a list of settings.
fn of_settings(
    (which, pages): (Which, &[Page]),
    refused: Option<&(usize, String)>,
    part: ListTextKind,
    row: usize,
) -> Result<String, Status> {
    let of_a_row = |said: fn(&Row) -> &str| Ok(said(on_its_page(pages, row)?.1).to_owned());
    match part {
        ListTextKind::Title => Ok(which.title().to_owned()),
        ListTextKind::About
        | ListTextKind::Go
        | ListTextKind::Other
        | ListTextKind::ChooseEndings => Ok(String::new()),
        ListTextKind::Row => of_a_row(|row| row.title),
        ListTextKind::RowSentence => of_a_row(|row| row.sentence),
        ListTextKind::RowValue => of_a_row(Row::value),
        ListTextKind::RowFixed => of_a_row(|row| row.fixed.as_deref().unwrap_or_default()),
        ListTextKind::RowText => of_a_row(|row| match &row.holds {
            Holds::Text { text, .. } => text,
            _ => "",
        }),
        ListTextKind::RowEmpty => of_a_row(|row| match &row.holds {
            Holds::Text { empty, .. } => empty,
            _ => "",
        }),
        ListTextKind::Heading => of_a_row(|row| row.under.map_or("", |(heading, _)| heading)),
        ListTextKind::HeadingSentence => {
            of_a_row(|row| row.under.map_or("", |(_, sentence)| sentence))
        }
        ListTextKind::Refused => on_its_page(pages, row).map(|_| {
            refused
                .filter(|(at, _)| *at == row)
                .map_or_default(|(_, why)| why.clone())
        }),
        ListTextKind::Page => pages
            .get(row)
            .map(|page| page.title.to_owned())
            .ok_or(Status::OutOfRange),
        ListTextKind::Back => Ok(which.back().0.to_owned()),
        ListTextKind::BackTip => Ok(which.back().1.to_owned()),
        ListTextKind::Leads => Ok(which.leads().map_or("", |(label, _)| label).to_owned()),
        ListTextKind::Choose => Ok(CHOOSE.to_owned()),
        ListTextKind::ChooseTitle => Ok(CHOOSE_TITLE.to_owned()),
    }
}

/// The words of `part` in a list with one answer, which has one page without a name.
fn of_one_answer(asked: &ListAsked, part: ListTextKind, row: usize) -> Result<String, Status> {
    let at = |row: usize| asked.rows.get(row).ok_or(Status::OutOfRange);
    Ok(match part {
        ListTextKind::Title => asked.title.clone(),
        ListTextKind::About => asked.about.join("\n"),
        ListTextKind::Go => asked.go.clone(),
        ListTextKind::Other => asked.other.clone().unwrap_or_default(),
        ListTextKind::ChooseTitle => asked.files_title().unwrap_or_default().to_owned(),
        ListTextKind::ChooseEndings if asked.files_title().is_some() => ENDINGS.join("\n"),
        ListTextKind::Row => at(row)?.title.clone(),
        ListTextKind::RowSentence => at(row)?.sentence.clone(),
        _ => String::new(),
    })
}

/// [`AskedList::given`] in the list of the people a copy is for.
fn given_of_people(
    choosing: &mut Choosing,
    asked: &mut ListAsked,
    row: usize,
    held: usize,
    typed: Option<&str>,
) -> Result<(), Status> {
    if let Some(files) = typed {
        if choosing.files_title().is_none() {
            return Err(Status::WrongKind);
        }
        let files: Vec<&str> = files.lines().filter(|file| !file.is_empty()).collect();
        choosing.add(&files);
        *asked = choosing.asked();
        return Ok(());
    }
    match &mut asked.rows.get_mut(row).ok_or(Status::OutOfRange)?.role {
        Role::Tick(ticked) => *ticked = held != 0,
        _ => return Err(Status::WrongKind),
    }
    let ticked = asked.rows.iter().filter_map(|row| match row.role {
        Role::Tick(ticked) => Some(ticked),
        _ => None,
    });
    *choosing = choosing.ticked_as(ticked.collect());
    Ok(())
}

/// How many ticks an answer has.
fn ticks(asked: &ListAsked) -> usize {
    asked
        .rows
        .iter()
        .filter(|row| matches!(row.role, Role::Tick(_)))
        .count()
}

/// The numbers of a row of a list with one answer.
fn asked_row(row: &ListRow) -> Listed {
    let (kind, held) = match row.role {
        Role::Choice => (ListedKind::Choice, false),
        Role::Gone => (ListedKind::Gone, false),
        Role::Tick(ticked) => (ListedKind::Tick, ticked),
        Role::Password => (ListedKind::Password, false),
        Role::Line => (ListedKind::Text, false),
        Role::Shows => (ListedKind::Shows, false),
        Role::More => (ListedKind::More, false),
    };
    Listed {
        kind,
        page: 0,
        further: row.further,
        held: usize::from(held),
        words: 0,
    }
}

/// Whose settings a list of them shows and changes: a window's, or what is stated before there is one.
pub(crate) trait HoldsSettings {
    /// The pages as they are now.
    fn pages_now(&mut self, which: Which) -> Vec<Page>;

    /// A person changed `name`. What is answered beside the row of a change that holds is why it will be
    /// forgotten.
    fn changed(
        &mut self,
        which: Which,
        name: viewer_host::kept_settings::Name,
        given: Given<'_>,
    ) -> Result<Option<String>, String>;

    /// Every row on the page at `page` is as it was before anybody changed it.
    fn given_back(&mut self, which: Which, page: usize) -> Option<String>;
}

impl HoldsSettings for Window {
    fn pages_now(&mut self, which: Which) -> Vec<Page> {
        let pages = self.settings_pages(which);
        self.settle();
        pages
    }

    fn changed(
        &mut self,
        which: Which,
        name: viewer_host::kept_settings::Name,
        given: Given<'_>,
    ) -> Result<Option<String>, String> {
        // The window says by itself what it could not keep.
        self.setting_given(which, name, given).map(|()| None)
    }

    fn given_back(&mut self, which: Which, page: usize) -> Option<String> {
        self.page_as_delivered(which, page);
        None
    }
}

impl AskedList {
    /// *Settings…* of `of`.
    pub(crate) fn of_settings(of: &mut impl HoldsSettings, which: Which) -> Self {
        Self(Asked::Settings {
            which,
            pages: of.pages_now(which),
            refused: None,
        })
    }

    /// The rows of a list of settings as `of` has them now.
    ///
    /// # Errors
    ///
    /// [`Status::WrongKind`] for a list that is no such one.
    pub(crate) fn again(&mut self, of: &mut impl HoldsSettings) -> Result<(), Status> {
        let Asked::Settings { which, pages, .. } = &mut self.0 else {
            return Err(Status::WrongKind);
        };
        *pages = of.pages_now(*which);
        Ok(())
    }

    /// A person changed the row at `row` of a list of `of`'s settings: to the word at `held`, on or off
    /// as `held` is not 0, or to `typed`. It holds from now on, and the list is as it is afterwards.
    ///
    /// The list of the people a copy is for takes its ticks so too, where it is to be shown again, and in
    /// `typed` the files its second button's chooser gave, one on a line; `row` is nothing then.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where it was not taken, for [`ListTextKind::Refused`]'s reason;
    /// [`Status::NullArgument`] for a row of text without one; [`Status::OutOfRange`] past the rows or
    /// the words; and [`Status::WrongKind`] for any other list that is answered once.
    pub(crate) fn given(
        &mut self,
        of: &mut impl HoldsSettings,
        row: usize,
        held: usize,
        typed: Option<&str>,
    ) -> Result<(), Status> {
        let (which, pages, refused) = match &mut self.0 {
            Asked::Settings {
                which,
                pages,
                refused,
            } => (which, pages, refused),
            Asked::Once {
                of: ListOf::ForPeople(choosing),
                asked,
                ..
            } => return given_of_people(choosing, asked, row, held, typed),
            Asked::Once { .. } => return Err(Status::WrongKind),
        };
        let (_, changed) = on_its_page(pages, row)?;
        let given = match &changed.holds {
            Holds::Choice { words, .. } if held < words.len() => Given::Word(held),
            Holds::Choice { .. } => return Err(Status::OutOfRange),
            Holds::Switch(_) => Given::Switch(held != 0),
            Holds::Text { .. } => Given::Text(typed.ok_or(Status::NullArgument)?),
        };
        let taken = of.changed(*which, changed.name, given);
        let answer = taken.as_ref().map(|_| ()).map_err(|_| Status::NoAnswer);
        *refused = match taken {
            Ok(said) => said,
            Err(why) => Some(why),
        }
        .map(|why| (row, why));
        *pages = of.pages_now(*which);
        answer
    }

    /// Every row on the page at `page` is what it was before anybody changed it, save what the
    /// organisation fixed.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the pages, and [`Status::WrongKind`] for a list that is answered
    /// once.
    pub(crate) fn back(&mut self, of: &mut impl HoldsSettings, page: usize) -> Result<(), Status> {
        let Asked::Settings {
            which,
            pages,
            refused,
        } = &mut self.0
        else {
            return Err(Status::WrongKind);
        };
        if page >= pages.len() {
            return Err(Status::OutOfRange);
        }
        let first = pages.iter().take(page).map(|page| page.rows.len()).sum();
        *refused = of.given_back(*which, page).map(|why| (first, why));
        *pages = of.pages_now(*which);
        Ok(())
    }

    /// How many rows it has.
    #[must_use]
    pub fn len(&self) -> usize {
        match &self.0 {
            Asked::Once { asked, .. } => asked.rows.len(),
            Asked::Settings { pages, .. } => pages.iter().map(|page| page.rows.len()).sum(),
        }
    }

    /// Whether it has none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The numbers of the row at `row`.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows.
    pub fn listed(&self, row: usize) -> Result<Listed, Status> {
        match &self.0 {
            Asked::Once { asked, .. } => {
                asked.rows.get(row).map(asked_row).ok_or(Status::OutOfRange)
            }
            Asked::Settings { pages, .. } => {
                on_its_page(pages, row).map(|(page, row)| listed(page, row))
            }
        }
    }

    /// The words of `part`; `row` is read for those that are a row's, and is a page for
    /// [`ListTextKind::Page`].
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows, or past the pages.
    pub fn text(&self, part: ListTextKind, row: usize) -> Result<String, Status> {
        match &self.0 {
            Asked::Once { asked, .. } => of_one_answer(asked, part, row),
            Asked::Settings {
                which,
                pages,
                refused,
            } => of_settings((*which, pages), refused.as_ref(), part, row),
        }
    }

    /// The word at `word` of those the row at `row` chooses from.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows or the words, which a row of another kind has none of.
    pub fn word(&self, row: usize, word: usize) -> Result<&str, Status> {
        let Asked::Settings { pages, .. } = &self.0 else {
            return Err(Status::OutOfRange);
        };
        match &on_its_page(pages, row)?.1.holds {
            Holds::Choice { words, .. } => words
                .get(word)
                .map(String::as_str)
                .ok_or(Status::OutOfRange),
            _ => Err(Status::OutOfRange),
        }
    }

    /// What stands in the line at `row`, a [`ListedKind::Password`] or a [`ListedKind::Text`], as it is
    /// typed.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows, and [`Status::WrongKind`] for a row that is no such line.
    pub fn type_in(&mut self, row: usize, words: Secret) -> Result<(), Status> {
        let Asked::Once { asked, typed, .. } = &mut self.0 else {
            return Err(Status::WrongKind);
        };
        if !asked
            .rows
            .get(row)
            .ok_or(Status::OutOfRange)?
            .role
            .is_typed()
        {
            return Err(Status::WrongKind);
        }
        let of_rows = |rows: &[ListRow]| rows.iter().filter(|row| row.role.is_typed()).count();
        let line = of_rows(asked.rows.get(..row).unwrap_or_default());
        typed
            .0
            .resize_with(of_rows(&asked.rows).max(typed.0.len()), Secret::new);
        if let Some(stands) = typed.0.get_mut(line) {
            *stands = words;
        }
        Ok(())
    }

    /// What is said of the answer as it stands, with `ticked` for each [`ListedKind::Tick`] row, and
    /// whether the button takes it.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where `ticked` has not one for each such row, and [`Status::WrongKind`]
    /// for a list whose rows hold as they are changed.
    pub fn judged(&self, ticked: Vec<bool>) -> Result<Judged, Status> {
        let Asked::Once { asked, typed, .. } = &self.0 else {
            return Err(Status::WrongKind);
        };
        if ticked.len() != ticks(asked) {
            return Err(Status::OutOfRange);
        }
        Ok(asked.judged(&ListAnswer {
            ticked,
            row: 0,
            typed: typed.clone(),
            other: false,
        }))
    }

    /// The list [`ListTextKind::Leads`]' button leads to, and the page of it.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] in a list without such a button.
    pub fn leads(&self) -> Result<(ActKind, usize), Status> {
        match &self.0 {
            Asked::Settings { which, .. } => which
                .leads()
                .map(|(_, page)| (ActKind::Preferences, page))
                .ok_or(Status::NoAnswer),
            Asked::Once { .. } => Err(Status::NoAnswer),
        }
    }
}

impl Window {
    /// The list that `act` asks for: of the document in front, but for *Settings…*, which are every
    /// document's.
    ///
    /// # Errors
    ///
    /// [`Status::WrongKind`] for an act that asks none, and [`Status::NoAnswer`] where no document is
    /// open, and, each of them said, where the one in front is not to be changed and its reader obeys
    /// that, where no file is remembered and where nothing is marked to be taken out.
    pub fn list_of(&mut self, act: ActKind) -> Result<AskedList, Status> {
        match act {
            ActKind::Preferences => return Ok(self.settings_list(Which::Settings)),
            ActKind::Restrictions
            | ActKind::CleanCopy
            | ActKind::EarlierStates
            | ActKind::LockedCopy
            | ActKind::UnlockedCopy
            | ActKind::CopyForPeople
            | ActKind::OpenRecent
            | ActKind::NextErrand
            | ActKind::PageRange
            | ActKind::TakeOut => {}
            _ => return Err(Status::WrongKind),
        }
        if !matches!(
            self.state.viewer.query(Query::CurrentPage),
            Answer::Page { .. }
        ) {
            return Err(Status::NoAnswer);
        }
        let of = match act {
            ActKind::CleanCopy => self.clean_copy_of_the_front(),
            ActKind::EarlierStates => ListOf::EarlierStates,
            ActKind::PageRange => {
                let front = self.state.documents.focused();
                let pages =
                    viewer_host::page_choice::in_a_window::by_name(&self.state.viewer, front)
                        .map_err(|_| Status::NoAnswer)?;
                ListOf::PageRange(pages)
            }
            ActKind::OpenRecent => {
                let recent = self.remembered(viewer_host::remembered::Wants::List);
                self.settle();
                recent.ok_or(Status::NoAnswer)?
            }
            ActKind::TakeOut => {
                let marked = viewer_host::blackout::in_a_window::act(
                    self,
                    viewer_host::blackout::Act::TakeOut,
                );
                self.settle();
                marked.ok_or(Status::NoAnswer)?
            }
            ActKind::LockedCopy | ActKind::UnlockedCopy => {
                let locked = self.locked_copy_of_the_front(act == ActKind::UnlockedCopy);
                self.settle();
                locked.ok_or(Status::NoAnswer)?
            }
            ActKind::NextErrand => {
                let sitting = self.state.showing.sitting();
                let next = self.next_list.take().filter(|(of, _)| *of == sitting);
                next.ok_or(Status::NoAnswer)?.1
            }
            ActKind::CopyForPeople => {
                let sitting = self.state.showing.sitting();
                match self.next_list.take() {
                    Some((of, next)) if of == sitting => next,
                    _ => {
                        let people = self.copy_for_people_of_the_front();
                        self.settle();
                        people.ok_or(Status::NoAnswer)?
                    }
                }
            }
            _ => return Ok(self.settings_list(Which::ThisDocument)),
        };
        Ok(AskedList(Asked::Once {
            asked: self.list_asked(&of),
            of,
            sitting: self.state.showing.sitting(),
            typed: Typed::default(),
        }))
    }

    fn settings_list(&mut self, which: Which) -> AskedList {
        self.settings_offered(which);
        AskedList::of_settings(self, which)
    }

    /// The rows of a list of settings as they are now: after [`crate::OwedKind::Settings`], and after
    /// whatever else may have changed one while the list is up.
    ///
    /// # Errors
    ///
    /// [`Status::WrongKind`] for a list that is no such one.
    pub fn list_again(&mut self, list: &mut AskedList) -> Result<(), Status> {
        list.again(self)
    }

    /// A person changed the row at `row` of a list of settings: to the word at `held`, on or off as
    /// `held` is not 0, or to `typed`. It holds from now on, and the list is as it is afterwards.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where it was not taken, for [`ListTextKind::Refused`]'s reason;
    /// [`Status::NullArgument`] for a row of text without one; [`Status::OutOfRange`] past the rows or
    /// the words; and [`Status::WrongKind`] for a list that is answered once.
    pub fn list_given(
        &mut self,
        list: &mut AskedList,
        row: usize,
        held: usize,
        typed: Option<&str>,
    ) -> Result<(), Status> {
        let taken = list.given(self, row, held, typed);
        self.settle();
        taken
    }

    /// Every row on the page at `page` is what it was before anybody changed it, save what the
    /// organisation fixed.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the pages, and [`Status::WrongKind`] for a list that is answered
    /// once.
    pub fn list_back(&mut self, list: &mut AskedList, page: usize) -> Result<(), Status> {
        let taken = list.back(self, page);
        self.settle();
        taken
    }

    /// The list was answered: `ticked` for each row of ticks, `row` in a list of none. The caller does
    /// next what is handed back: [`ActKind::SaveCopy`] for the place of a copy that is made, whose
    /// [`Self::copy_name`] is that copy's, and [`Self::save_copy`] writes it; and [`ActKind::CopyForPeople`]
    /// for the next step of that list, which [`Self::list_of`] reads.
    ///
    /// Where another document took the front meanwhile nothing is done, which is said (ADR 9993).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where the answer has not a tick for each row of ticks, or names a row
    /// past the list, [`Status::NoAnswer`] where [`AskedList::judged`] says that the button does not take
    /// it, and [`Status::WrongKind`] for a list whose rows hold as they are changed.
    pub fn list_answered(
        &mut self,
        list: &AskedList,
        ticked: Vec<bool>,
        row: usize,
    ) -> Result<ActKind, Status> {
        self.answered(list, ticked, row, false)
    }

    /// The button [`ListTextKind::Other`] names was pressed, on the row at `row`. Whoever was taken off the
    /// list of the people that are kept, the list for [`ActKind::CopyForPeople`] is put up again.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows, and [`Status::WrongKind`] for a list without that button.
    pub fn list_other(&mut self, list: &AskedList, row: usize) -> Result<(), Status> {
        self.answered(list, Vec::new(), row, true).map(|_| ())
    }

    fn answered(
        &mut self,
        list: &AskedList,
        ticked: Vec<bool>,
        row: usize,
        other: bool,
    ) -> Result<ActKind, Status> {
        let Asked::Once {
            of,
            asked,
            sitting,
            typed,
        } = &list.0
        else {
            return Err(Status::WrongKind);
        };
        if other && asked.other.is_none() {
            return Err(Status::WrongKind);
        }
        let answered = if asked.is_a_choice() {
            row < asked.rows.len()
        } else {
            ticked.len() == ticks(asked)
        };
        if !answered {
            return Err(Status::OutOfRange);
        }
        let answer = ListAnswer {
            ticked,
            row,
            typed: typed.clone(),
            other,
        };
        if !asked.judged(&answer).good {
            return Err(Status::NoAnswer);
        }
        let mut next = ActKind::Nothing;
        if let ListOf::Recent(listed) = of {
            // It is about no document, so another one in front changes nothing.
            self.recent_chosen(listed, &answer);
        } else if self.state.showing.sitting() == *sitting {
            if *of == ListOf::EarlierStates {
                self.earlier_state_chosen(&answer);
            } else if let ListOf::PageRange(pages) = of {
                viewer_host::page_choice::in_a_window::range_chosen(self, pages, &answer);
            } else if let ListOf::Next(written) = of {
                self.next_chosen(written, &answer);
            } else if let ListOf::ForPeople(choosing) = of {
                next = match choosing.answered(&answer) {
                    Next::Place(copying) => {
                        self.copying = Some(copying);
                        ActKind::SaveCopy
                    }
                    Next::Ask(choosing) | Next::Files(choosing) => {
                        self.next_list = Some((*sitting, ListOf::ForPeople(Box::new(choosing))));
                        ActKind::CopyForPeople
                    }
                };
            } else if let Some(copying) = of.copying(&answer) {
                self.copying = Some(copying);
                next = ActKind::SaveCopy;
            }
        } else {
            self.say(ASKER_GONE);
        }
        self.settle();
        Ok(next)
    }
}
