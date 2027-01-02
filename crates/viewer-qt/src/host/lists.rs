//! The dialogue that is a list: the ticks of *Save a Clean Copy…* (ADR 11330), the states of
//! *Earlier States…* (ADR 11332) and the lines of *Save a Copy with a Password…* (ADR 11375) and
//! the people of *Save a Copy for Certain People…* (ADR 11547). Its words are `viewer_host::list_dialogue`'s; the C++ side places
//! them and hands back which rows are ticked, what is typed and which row is chosen.

use viewer_host::OpenedOver;
use viewer_host::for_people::Next;
use viewer_host::list_dialogue::ListOf;
use viewer_host::native_window::NativeWindow;

use super::Host;
use crate::asked::AList;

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
            WindowAct::ChoosePages(which) => {
                if !self.state.showing.grid.is_open() {
                    self.show_panel(viewer_host::Tab::Pages);
                }
                if let Some(of) = viewer_host::page_choice::in_a_window::choose(self, which) {
                    self.ask_a_list(of);
                }
            }
            WindowAct::AllPages => viewer_host::page_grid::all_pages(self),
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
        self.list = Some((OpenedOver::now(self, |_| of), asked));
        self.update.list = true;
    }

    /// The dialogue the C++ side was asked for.
    pub(crate) fn a_list(&self) -> Box<AList> {
        let asked = self.list.as_ref().map(|(_, asked)| asked.clone());
        Box::new(asked.map_or_default(AList::of))
    }

    /// The dialogue was closed: `answered` where it was not dismissed, and `list` holds with what.
    pub(crate) fn list_answer(&mut self, list: Box<AList>, answered: bool) {
        let Some((of, _)) = self.list.take() else {
            return;
        };
        if !answered {
            return;
        }
        let (answer, files) = list.into_parts();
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
        } else if let ListOf::Next(written) = &of {
            self.next_chosen(written, &answer);
        } else if let ListOf::PageRange(pages) = &of {
            viewer_host::page_choice::in_a_window::range_chosen(self, pages, &answer);
        } else if of == ListOf::EarlierStates {
            self.earlier_state_chosen(&answer);
        }
    }
}
