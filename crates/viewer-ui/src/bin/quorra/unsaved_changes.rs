//! The list of what a person changed and has not saved (ADR 10983), in this window: when it is
//! written, and what becomes of one that was left behind.
//!
//! What is recorded is what goes through [`App::pump_what_waited`], the one way a person's command
//! takes to the viewer here.

use std::collections::VecDeque;
use std::time::Instant;

use viewer_core::{Answer, Command, DocumentId, Event, Query};
use viewer_host::keeping::OnItsWay;
use viewer_host::left_unsaved::{Fits, Source};
use viewer_host::message_line::{Subject, about};
use viewer_host::unsaved::Closing;

use crate::app::App;

impl App {
    /// `command` goes to the viewer: recorded, where the window has somewhere to keep it.
    pub(crate) fn goes_on_record(&mut self, command: &Command) -> Option<OnItsWay> {
        self.shelf.as_ref()?;
        let document = match command {
            Command::Written { document, .. } => *document,
            _ => self.documents.focused(),
        };
        let window = self.window_now();
        let levels = self.restrictions.window();
        let keeping = if self.documents.focused() == document {
            &mut self.keeping
        } else {
            &mut self.documents.parked_mut(document)?.keeping
        };
        keeping.goes(command, &self.viewer, window.as_ref(), levels)
    }

    /// What came of it, `events` the window has not acted on yet. What the document asks for while
    /// changes are made again is taken out of them: it was asked for when they were first made.
    pub(crate) fn came_of_it(&mut self, recorded: Option<&OnItsWay>, events: &mut Vec<Event>) {
        if self.shelf.is_none() {
            return;
        }
        if self.keeping.is_putting_back() {
            events.retain(|event| !self.keeping.passes_over(event));
        } else if let Some(recorded) = recorded {
            self.keeping.came(recorded, events, &self.viewer);
        }
    }

    /// The document in `tab`, as a list about it needs it; `None` where it has no file of its own.
    fn source_of(&self, tab: DocumentId, path: std::path::PathBuf) -> Option<Source> {
        Some(Source {
            path,
            file: self
                .viewer
                .file_of(tab)
                .filter(|file| file.metadata().is_ok_and(|found| found.is_some()))?,
            stands: None,
            locked: self.kept.lend(tab).is_some(),
        })
    }

    /// Writes the lists that are due, offers what a thread found, and answers when the window is to
    /// look again.
    pub(crate) fn look_at_the_unsaved_changes(&mut self) -> Option<Instant> {
        let lists = self.shelf.clone()?;
        let tabs: Vec<DocumentId> = self.documents.iter().map(|(tab, _)| tab).collect();
        let mut again = None;
        for tab in tabs {
            let source = self.path_of(tab).and_then(|path| self.source_of(tab, path));
            let Some(keeping) = self.keeping_of(tab) else {
                continue;
            };
            let said = keeping.look(&lists, |stands| {
                source.map(|source| Source { stands, ..source })
            });
            again = again.into_iter().chain(keeping.interval()).min();
            if let Some(saying) = said {
                self.raise_about(tab, saying);
            }
        }
        if self.keeping.is_wanted_back() && self.turning.is_none() {
            self.put_the_changes_back();
        }
        Instant::now().checked_add(again?)
    }

    /// Page one of the document in front is up: whether an earlier sitting left a list for it.
    pub(crate) fn ask_what_was_left(&mut self) {
        self.read_the_rest_of_the_settings();
        self.listen_for_the_settings();
        let Some(lists) = self.shelf.clone() else {
            return;
        };
        let source = self.source_of(self.documents.focused(), self.path.clone());
        self.keeping.first_page_is_up(&lists, || source);
    }

    /// The person wants them back. A document that was changed meanwhile has those changes taken
    /// back first: the ones offered begin where it was opened (ADR 11293).
    pub(crate) fn want_the_changes_back(&mut self) {
        if self.dirty || viewer_host::keeping::is_changed(&self.viewer, self.documents.focused()) {
            self.raise(about::undo_first());
            return;
        }
        self.keeping.wants_them_back();
        if self.turning.is_none() {
            self.put_the_changes_back();
        }
    }

    /// Puts them back: the document as it was before a save into its file, where there was one, and
    /// then each change as it was made.
    fn put_the_changes_back(&mut self) {
        let front = self.documents.focused();
        let Some((list, fits)) = self.keeping.take_back() else {
            return;
        };
        self.messages.withdraw(Some(front), Subject::LeftUnsaved);
        let hides = list.hides_words();
        let saved = matches!(fits, Fits::AsSaved(_));
        if let Fits::AsSaved(stands) = fits {
            // The bytes the changes were made in are the beginning of the file.
            let before = self
                .viewer
                .file_of(front)
                .and_then(|file| file.prefix(stands.parts()[0].length).ok());
            let Some(before) = before else { return };
            self.keeping.opens_again();
            self.keeping.stands = Some(stands);
            let mut again = VecDeque::from([Command::Open {
                id: front,
                bytes: before,
                password: self.kept.lend(front),
                fragment: None,
            }]);
            if let Answer::View(view) = self.viewer.query(Query::View) {
                again.push_back(Command::View(view));
            }
            self.pump(again);
        }
        let (window, levels) = (self.window_now(), self.restrictions.window());
        let around = (&self.viewer, window.as_ref(), levels);
        let commands = self.keeping.puts_back(list, saved, front, around);
        self.pump(commands);
        self.keeping.is_put_back();
        viewer_host::tell!("note: {}", viewer_host::left_unsaved::ARE_BACK);
        if hides {
            self.raise(about::type_it_again());
        }
    }

    /// The person wants none of them.
    pub(crate) fn throw_the_changes_away(&mut self) {
        self.keeping.throw_away();
        let front = self.documents.focused();
        self.messages.withdraw(Some(front), Subject::LeftUnsaved);
    }

    /// The person wants what they change in a document with a password written down.
    pub(crate) fn keep_the_changes_anyway(&mut self) {
        self.keeping.keep_anyway();
        let front = self.documents.focused();
        self.messages.withdraw(Some(front), Subject::NotKept);
    }

    /// `closing` goes ahead: nothing that closes is unsaved, or the person wants it so.
    pub(crate) fn let_the_changes_go(&mut self, closing: Closing) {
        self.remember_where_it_closed(closing);
        self.keeping.closes();
        if closing == Closing::Window {
            for parked in self.documents.every_parked_mut() {
                parked.keeping.closes();
            }
        }
    }
}
