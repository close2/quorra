//! The files a person opened ([`viewer_host::remembered`]), in this window: when each is written down,
//! what is asked, and what the commands about them do. The windows with a toolkit's controls have the
//! same in `viewer_host::native_window`.

use std::path::PathBuf;

use viewer_core::{Command, DocumentId, PageTarget};
use viewer_host::kept_settings::Value;
use viewer_host::list_dialogue::{ListAnswer, ListOf};
use viewer_host::message_line::{Subject, about};
use viewer_host::remembered::{self, Listed, Place, Remember, Sum, Wants};
use viewer_host::unsaved::Closing;

use crate::app::App;

impl App {
    /// Where `document` lies, where it is a file on the disk and nothing that came out of another one, nor
    /// an earlier state.
    fn on_disk(&mut self, document: DocumentId) -> Option<PathBuf> {
        self.viewer.file_of(document)?.metadata().ok().flatten()?;
        std::path::absolute(self.path_of(document)?).ok()
    }

    fn sum_of(&self, document: DocumentId) -> Option<Sum> {
        remembered::sum(&self.viewer.identifier_of(document)?)
    }

    /// Page one of the document in front is up.
    pub(crate) fn remember_the_file_in_front(&mut self) {
        let front = self.documents.focused();
        let (Some((page, pages)), Some(path)) = (self.viewer.page_of(front), self.on_disk(front))
        else {
            return;
        };
        let sum = self.sum_of(front);
        let seen = self
            .remembered
            .seen(front, &path, page, self.look.remember, || sum);
        if seen.asks {
            self.raise(about::remember_files());
        }
        // A page that a link or a command named is the one the person wants.
        let named = self.fragment.is_some() || page > 0;
        if let Some(stopped) = seen.stopped.filter(|at| !named && *at < pages) {
            self.raise(about::stopped_at(stopped));
        }
        // One may have opened behind it before its page was up.
        let tabs: Vec<DocumentId> = self.documents.iter().map(|(tab, _)| tab).collect();
        for tab in tabs {
            self.remember_one_behind(tab);
        }
        self.picture_the_files();
        // Its signatures may have been checked before its page was up.
        self.use_kept_answers(front);
        self.say_what_went_wrong_with_the_files();
    }

    /// A document opened that may stay behind the one in front. Nothing before the first page of the
    /// window's first document is up.
    pub(crate) fn remember_one_behind(&mut self, document: DocumentId) {
        if !self.remembered.is_begun() {
            return;
        }
        if let Some(path) = self.on_disk(document) {
            let sum = self.sum_of(document);
            self.remembered
                .arrived(document, &path, self.look.remember, sum);
            self.picture_the_files();
        }
    }

    /// Has the small pictures drawn that the window without a document shows.
    fn picture_the_files(&mut self) {
        let tabs = self.documents.iter().map(|(tab, _)| tab);
        self.remembered
            .picture(&self.viewer, tabs, self.look.remember);
    }

    /// `document` shows `page`, from zero.
    pub(crate) fn remember_the_page(&mut self, document: DocumentId, page: usize) {
        if self.remembered.turned(document, page, self.look.remember) {
            self.messages.withdraw(Some(document), Subject::StoppedAt);
        }
    }

    /// `closing` goes ahead.
    pub(crate) fn remember_where_it_closed(&mut self, closing: Closing) {
        // The last tab goes with its window, whose files are what was open the last time.
        if closing == Closing::Tab && self.documents.len() > 1 {
            self.remembered
                .tab_closed(self.documents.focused(), self.look.remember);
        } else {
            self.remembered.window_closed();
        }
    }

    /// The person answered whether files are to be remembered, or moved the switch.
    pub(crate) fn remember_files(&mut self, on: bool) {
        let remember = if on { Remember::On } else { Remember::Off };
        self.files_are_remembered(remember);
        self.keep_setting(Value::RememberFiles(remember));
        self.raise(about::remembers(on));
    }

    /// Whether files are remembered is `remember` from now on, wherever the word comes from: the
    /// command, the dialogue of settings, the file of settings or another window.
    pub(crate) fn files_are_remembered(&mut self, remember: Remember) {
        if self.look.remember == remember {
            return;
        }
        self.look.remember = remember;
        let tabs: Vec<DocumentId> = self.documents.iter().map(|(tab, _)| tab).collect();
        for tab in tabs {
            self.messages.withdraw(Some(tab), Subject::RememberFiles);
        }
        if remember == Remember::On {
            // The desktop's own list is for windows that have one.
            let _open = self.remembered.begins();
            self.picture_the_files();
            // What another window kept is read from now on here too.
            self.use_kept_answers(self.documents.focused());
        } else {
            self.remembered.ends();
        }
        self.say_what_went_wrong_with_the_files();
    }

    /// Goes to the page the person stopped at.
    pub(crate) fn go_where_the_person_stopped(&mut self, page: usize) {
        let front = self.documents.focused();
        self.messages.withdraw(Some(front), Subject::StoppedAt);
        self.dispatch(Command::GoTo(PageTarget::Index(page)));
        // To look at something on the page is to read it.
        self.give_the_pages_their_place(false);
    }

    /// One of the commands about the files that are remembered.
    pub(crate) fn wanted_of_the_files(&mut self, wants: Wants) {
        let kept = self.look.remember;
        match wants {
            Wants::List => {
                let listed = self.remembered.listed(kept);
                if listed.is_empty() {
                    self.raise(about::of_the_files(remembered::NOTHING_LISTED));
                } else {
                    let asked = remembered::asked(&listed);
                    self.put_up_the_list(ListOf::Recent(listed), asked);
                }
            }
            Wants::ReopenTab => {
                let closed = self.remembered.reopen();
                self.open_the_places(closed.into_iter().collect());
            }
            Wants::LastTime => {
                let places = self.remembered.last_time(kept);
                if places.is_empty() {
                    self.raise(about::of_the_files(remembered::NOTHING_WAS_OPEN));
                }
                self.open_the_places(places);
            }
            Wants::Remember => self.remember_files(kept != Remember::On),
            Wants::ForgetThis => {
                let said = match self.on_disk(self.documents.focused()) {
                    Some(path) => self.remembered.forget(&path),
                    None => remembered::NO_FILE.to_owned(),
                };
                self.raise(about::of_the_files(&said));
            }
            Wants::ForgetAll => {
                let said = self.remembered.forget_all();
                self.raise(about::of_the_files(&said));
            }
        }
        self.say_what_went_wrong_with_the_files();
    }

    /// *Open Recent…* was answered: the document chosen opens, or is forgotten.
    pub(crate) fn recent_chosen(&mut self, listed: &[Listed], answer: &ListAnswer) {
        let Some(row) = listed.get(answer.row) else {
            return;
        };
        let path = row.path.clone();
        if answer.other {
            let said = self.remembered.forget(&path);
            self.raise(about::of_the_files(&said));
        } else {
            self.open_one(path);
        }
    }

    /// Opens the file at `path`. Its page is offered once it is up, as for a file opened in any other
    /// way.
    pub(crate) fn open_one(&mut self, path: PathBuf) {
        self.open_the_places(vec![Place { path, page: 0 }]);
    }

    /// Opens `places` as tabs, the first of them in front.
    fn open_the_places(&mut self, places: Vec<Place>) {
        if places.is_empty() {
            return;
        }
        for (index, place) in places.into_iter().enumerate() {
            self.arrivals.wait(place.named(), index > 0);
        }
        self.open_the_next();
    }

    fn say_what_went_wrong_with_the_files(&mut self) {
        if let Some(wrong) = self.remembered.trouble() {
            viewer_host::say!("note: {wrong}");
        }
    }
}
