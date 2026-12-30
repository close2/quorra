//! The dialogue that is a list: the ticks of *Save a Clean Copy…* (ADR 11330) and the states of
//! *Earlier States…* (ADR 11332). Its words are `viewer_host::list_dialogue`'s; the C++ side places
//! them and hands back which rows are ticked and which is chosen.

use viewer_host::OpenedOver;
use viewer_host::list_dialogue::{ListAnswer, ListAsked, ListOf};
use viewer_host::native_window::NativeWindow;

use super::Host;

impl Host {
    /// *Earlier States…*: the list of them, from which one is opened.
    pub(super) fn ask_for_an_earlier_state(&mut self) {
        self.ask_a_list(ListOf::EarlierStates);
    }

    /// Holds the list and asks the C++ side for its dialogue, for the file in front now and for no other
    /// that took the front while it was up (ADR 9993).
    pub(super) fn ask_a_list(&mut self, of: ListOf) {
        let asked = self.list_asked(of);
        self.list = Some((OpenedOver::now(self, |_| of), asked));
        self.update.list = true;
    }

    fn asked_list(&self) -> Option<&ListAsked> {
        self.list.as_ref().map(|(_, asked)| asked)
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

    /// Whether the rows are ticks, none of them set at first.
    pub(crate) fn list_is_ticks(&self) -> bool {
        self.asked_list().is_some_and(ListAsked::is_ticks)
    }

    /// What the button says that takes the answer.
    pub(crate) fn list_go(&self) -> String {
        self.asked_list().map_or_default(|asked| asked.go.clone())
    }

    /// The dialogue was closed, and `row` is the row chosen: negative for one that was not answered.
    /// `ticked` holds 1 for each row that is ticked, and 0 for each that is not.
    pub(crate) fn list_answer(&mut self, row: i32, ticked: &[u8]) {
        let Some((of, _)) = self.list.take() else {
            return;
        };
        let Ok(row) = usize::try_from(row) else {
            return;
        };
        let answer = ListAnswer {
            ticked: ticked.iter().map(|ticked| *ticked != 0).collect(),
            row,
        };
        let Some(of) = of.take(self, viewer_host::asker::ASKER_GONE) else {
            return;
        };
        match of {
            ListOf::CleanCopy(choosing) => self.ask_for_a_copy(Some(choosing.answered(&answer))),
            ListOf::EarlierStates => self.earlier_state_chosen(&answer),
        }
    }
}
