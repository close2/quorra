//! The dialogue that is a list: the ticks of *Save a Clean Copy…* (ADR 11330), the states of
//! *Earlier States…* (ADR 11332) and the lines of *Save a Copy with a Password…* (ADR 11375) and
//! the people of *Save a Copy for Certain People…* (ADR 11547). Its words are `viewer_host::list_dialogue`'s; the C++ side places
//! them and hands back which rows are ticked, what is typed and which row is chosen.

use viewer_host::OpenedOver;
use viewer_host::for_people::{ENDINGS, Next};
use viewer_host::list_dialogue::{Judged, ListAnswer, ListAsked, ListOf, ListRow, Role, Typed};
use viewer_host::native_window::NativeWindow;

use super::Host;

impl Host {
    /// *Earlier States…*: the list of them, from which one is opened.
    pub(super) fn ask_for_an_earlier_state(&mut self) {
        self.ask_a_list(ListOf::EarlierStates);
    }

    /// The commands that ask something before they do anything; any other does nothing here.
    pub(super) fn ask_first(&mut self, act: viewer_host::WindowAct) {
        use viewer_host::WindowAct;
        match act {
            WindowAct::SaveCopy => self.ask_for_a_copy(None),
            WindowAct::CleanCopy => self.ask_a_list(self.clean_copy_of_the_front()),
            WindowAct::LockedCopy => self.ask_for_a_lock(false),
            WindowAct::UnlockedCopy => self.ask_for_a_lock(true),
            WindowAct::CopyForPeople => self.ask_for_the_people(),
            WindowAct::EarlierStates => self.ask_for_an_earlier_state(),
            WindowAct::MakeSmaller => self.make_smaller(),
            WindowAct::Remembered(wants) => self.ask_what_is_wanted(wants),
            _ => {}
        }
    }

    /// *Save a Copy with a Password…*, or where `without` the one that leaves it out: nothing is asked
    /// where the document is not to be changed, which has then been said.
    pub(super) fn ask_for_a_lock(&mut self, without: bool) {
        if let Some(of) = self.locked_copy_of_the_front(without) {
            self.ask_a_list(of);
        }
    }

    /// *Save a Copy for Certain People…*: nothing is asked where the document is not to be changed, which
    /// has then been said.
    pub(super) fn ask_for_the_people(&mut self) {
        if let Some(of) = self.copy_for_people_of_the_front() {
            self.ask_a_list(of);
        }
    }

    /// What the chooser is called that the second button opens; empty where it does something else.
    pub(crate) fn list_files_title(&self) -> String {
        self.asked_list()
            .and_then(ListAsked::files_title)
            .unwrap_or_default()
            .to_owned()
    }

    /// The names of files that chooser shows first.
    #[expect(
        clippy::unused_self,
        reason = "a method because the bridge declares every call into the window's `Host` on it"
    )]
    pub(crate) fn list_files_shown(&self) -> String {
        ENDINGS.map(|ending| format!("*.{ending}")).join(" ")
    }

    /// A file was chosen there, before [`Self::list_answer`] closes the dialogue.
    pub(crate) fn list_file(&mut self, path: &str) {
        self.list_files.push(path.into());
    }

    /// A command about the files that are remembered: the list, or what is done at once.
    pub(super) fn ask_what_is_wanted(&mut self, wants: viewer_host::remembered::Wants) {
        if let Some(of) = self.remembered(wants) {
            self.ask_a_list(of);
        }
    }

    /// Holds the list and asks the C++ side for its dialogue, for the file in front now and for no other
    /// that took the front while it was up (ADR 9993).
    pub(super) fn ask_a_list(&mut self, of: ListOf) {
        let asked = self.list_asked(&of);
        self.list = Some((OpenedOver::now(self, |_| of), asked, ListAnswer::default()));
        self.update.list = true;
    }

    fn asked_list(&self) -> Option<&ListAsked> {
        self.list.as_ref().map(|(_, asked, _)| asked)
    }

    /// The dialogue's title.
    pub(crate) fn list_title(&self) -> String {
        self.asked_list()
            .map_or_default(|asked| asked.title.clone())
    }

    /// The sentences over the list.
    pub(crate) fn list_about(&self) -> Vec<String> {
        self.asked_list()
            .map_or_default(|asked| asked.about.clone())
    }

    /// The rows' names.
    pub(crate) fn list_rows(&self) -> Vec<String> {
        self.asked_list()
            .map_or_default(|asked| asked.rows.iter().map(|row| row.title.clone()).collect())
    }

    /// The rows' sentences, beside [`Self::list_rows`]'s names.
    pub(crate) fn list_sentences(&self) -> Vec<String> {
        self.asked_list()
            .map_or_default(|asked| asked.rows.iter().map(|row| row.sentence.clone()).collect())
    }

    /// What each row is, as the bridge numbers it.
    pub(crate) fn list_roles(&self) -> Vec<u8> {
        let number = |row: &ListRow| {
            let role = match row.role {
                Role::Choice => 0,
                Role::Tick(_) => 1,
                Role::Password => 2,
                Role::Shows => 3,
                Role::More => 4,
                Role::Gone => 5,
            };
            let ticked = row.role == Role::Tick(true);
            role | if row.further { 16 } else { 0 } | if ticked { 32 } else { 0 }
        };
        self.asked_list()
            .map_or_default(|asked| asked.rows.iter().map(number).collect())
    }

    /// What stands in the dialogue now: `ticked` holds 1 for each tick that is set and 0 for each that
    /// is not, and `lines` the passwords from the top, with a line's end between them.
    pub(crate) fn list_typed(&mut self, ticked: &[u8], lines: &str) {
        if let Some((_, _, answer)) = &mut self.list {
            answer.ticked = ticked.iter().map(|ticked| *ticked != 0).collect();
            answer.typed = Typed(
                lines
                    .split('\n')
                    .map(|line| {
                        let mut secret = viewer_core::Secret::new();
                        secret.push_str(line);
                        secret
                    })
                    .collect(),
            );
        }
    }

    fn list_judged(&self) -> Option<Judged> {
        self.list
            .as_ref()
            .map(|(_, asked, answer)| asked.judged(answer))
    }

    /// What is said of that, under the rows.
    pub(crate) fn list_says(&self) -> String {
        self.list_judged().map_or_default(|judged| judged.says)
    }

    /// Whether something may be said there.
    pub(crate) fn list_says_something(&self) -> bool {
        self.asked_list().is_some_and(ListAsked::says_something)
    }

    /// Whether the button takes it.
    pub(crate) fn list_good(&self) -> bool {
        self.list_judged().is_some_and(|judged| judged.good)
    }

    /// What the button says that takes the answer.
    pub(crate) fn list_go(&self) -> String {
        self.asked_list().map_or_default(|asked| asked.go.clone())
    }

    /// What a second button says; empty for a dialogue that has none.
    pub(crate) fn list_other(&self) -> String {
        self.asked_list()
            .and_then(|asked| asked.other.clone())
            .unwrap_or_default()
    }

    /// The dialogue stands on `row`.
    pub(crate) fn list_on(&mut self, row: i32) {
        if let Some((_, _, answer)) = &mut self.list {
            answer.row = usize::try_from(row).unwrap_or(0);
        }
    }

    /// The dialogue was closed, and `row` is the row chosen: negative for one that was not answered.
    /// `other` where the second button did it.
    pub(crate) fn list_answer(&mut self, row: i32, other: bool) {
        let files = std::mem::take(&mut self.list_files);
        let Some((of, _, mut answer)) = self.list.take() else {
            return;
        };
        let Ok(row) = usize::try_from(row) else {
            return;
        };
        answer.row = row;
        answer.other = other;
        let Some(of) = of.take(self, viewer_host::asker::ASKER_GONE) else {
            return;
        };
        if let ListOf::ForPeople(choosing) = &of {
            let next = match choosing.answered(&answer) {
                Next::Place(copying) => return self.ask_for_a_copy(Some(copying)),
                Next::Files(mut choosing) => {
                    choosing.add(&files);
                    choosing
                }
                Next::Ask(choosing) => choosing,
            };
            self.ask_a_list(ListOf::ForPeople(Box::new(next)));
        } else if let Some(copying) = of.copying(&answer) {
            self.ask_for_a_copy(Some(copying));
        } else if let ListOf::Recent(listed) = &of {
            self.recent_chosen(listed, &answer);
        } else if of == ListOf::EarlierStates {
            self.earlier_state_chosen(&answer);
        }
    }
}
