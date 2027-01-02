//! The dialogues of this window that are a list on a card: *Save a Clean Copy…* (ADR 11330), *Earlier
//! States…* (ADR 11332), the copies with a password and without one (ADR 11375), and the one for certain people (ADR 11547). The words and what they mean are `viewer_host`'s, as in every window.

use viewer_core::DocumentId;
use viewer_host::answering::NOT_ANSWERED_YET;
use viewer_host::clean::{Choosing as Cleaning, CopyTo};
use viewer_host::errand::ending::Written;
use viewer_host::errand::hands;
use viewer_host::for_people::{Choosing, Next};
use viewer_host::list_dialogue::{ListAsked, ListOf};
use viewer_host::locked::Told;
use viewer_host::message_line::{Reply, Saying, Subject, about};
use viewer_host::{archiving, clean, earlier_states, for_people};
use viewer_ui::chrome::ListPress;
use winit::keyboard::Key;

use crate::app::App;

impl App {
    /// *Save a Clean Copy…*: the ticks. The line for the place follows them.
    pub(crate) fn ask_for_a_clean_copy(&mut self) {
        let front = self.documents.focused();
        let choosing = Cleaning::of(clean::is_signed(&self.viewer), self.kept.holds(front));
        self.put_up_the_list(ListOf::CleanCopy(choosing), choosing.asked());
    }

    /// *Save a Copy with a Password…*, or where `without` the one that leaves it out: nothing is asked
    /// where the document is not to be changed, and that is said (ADR 11373).
    pub(crate) fn ask_for_a_lock(&mut self, without: bool) {
        match self.told_of_a_copy() {
            Some(told) if without => {
                self.put_up_the_list(ListOf::UnlockedCopy(told), told.asked_without());
            }
            Some(told) => self.put_up_the_list(ListOf::LockedCopy(told), told.asked()),
            None => {}
        }
    }

    /// What is said of the document in front before a copy is locked in another way; `None` where it is
    /// not to be changed, which is said.
    pub(crate) fn told_of_a_copy(&mut self) -> Option<Told> {
        let modify = pdf_model::restriction::Operation::Modify;
        let Ok(allowed) = self.viewer.allowed(modify) else {
            self.raise(about::why_not(NOT_ANSWERED_YET));
            return None;
        };
        let told = Told::of(
            clean::is_signed(&self.viewer),
            self.kept.holds(self.documents.focused()),
            allowed,
        );
        match told {
            Ok(told) => Some(told),
            Err(why) => {
                for reason in &why {
                    viewer_host::tell!("note: {}", crate::said(reason));
                }
                self.raise(about::not_allowed(&why));
                None
            }
        }
    }

    /// *Save a Copy for Certain People…*, at its first step. Whoever is kept on this machine is read now
    /// (ADR 11548).
    pub(crate) fn ask_for_the_people(&mut self) {
        if let Some(told) = self.told_of_a_copy() {
            let folder = for_people::folder(&self.remembered, self.look.remember);
            self.choose_the_people(Choosing::of(told, &self.viewer, folder));
        }
    }

    /// The card for one step of that.
    fn choose_the_people(&mut self, choosing: Choosing) {
        let asked = choosing.asked();
        self.put_up_the_list(ListOf::ForPeople(Box::new(choosing)), asked);
    }

    /// The line for the file of a certificate was answered with `file`, or put away, which chose none: the
    /// card is up again.
    pub(crate) fn a_certificate_chosen(&mut self, mut choosing: Choosing, file: Option<&str>) {
        if let Some(file) = file {
            choosing.add(&[file]);
        }
        self.choose_the_people(choosing);
    }

    /// *Earlier States…*: the states the file in front was saved in.
    pub(crate) fn list_the_earlier_states(&mut self) {
        let listed = self.viewer.earlier_states(self.documents.focused());
        self.put_up_the_list(ListOf::EarlierStates, earlier_states::asked(&listed));
    }

    pub(crate) fn put_up_the_list(&mut self, asks: ListOf, asked: ListAsked) {
        self.close_the_find_bar();
        self.cards.put_up();
        self.list_asks = Some((self.documents.focused(), asks));
        self.list_card.show(asked);
        self.redraw();
    }

    /// A key while the card is up.
    pub(crate) fn list_key(&mut self, key: &Key<&str>) {
        let pressed = self.list_card.key(key);
        self.list_answered(pressed);
    }

    /// The pointer pressed at `at` while the card is up. The release does nothing.
    pub(crate) fn pressed_the_list(&mut self, at: (f32, f32), element: winit::event::ElementState) {
        let Some((window, chrome)) = self.window().zip(self.chrome.as_ref()) else {
            return;
        };
        if element == winit::event::ElementState::Pressed {
            let pressed = self.list_card.press(chrome, at, window);
            self.list_answered(pressed);
        }
    }

    fn list_answered(&mut self, pressed: ListPress) {
        let answer = match pressed {
            ListPress::Nothing => return,
            ListPress::Moved => return self.redraw(),
            ListPress::Closed => {
                self.list_asks = None;
                return self.redraw();
            }
            ListPress::Chosen(answer) => answer,
        };
        self.redraw();
        let Some((document, asks)) = self.list_asks.take() else {
            return;
        };
        if document != self.documents.focused() {
            viewer_host::tell!("note: {}", viewer_host::asker::ASKER_GONE);
            return;
        }
        if let ListOf::ForPeople(choosing) = &asks {
            match choosing.answered(&answer) {
                Next::Ask(choosing) => self.choose_the_people(choosing),
                Next::Files(choosing) => self.ask_for_a_certificate(choosing),
                Next::Place(copying) => self.ask_for_a_copy(Some(copying)),
            }
        } else if let Some(copying) = asks.copying(&answer) {
            self.ask_for_a_copy(Some(copying));
        } else if let ListOf::Recent(listed) = &asks {
            self.recent_chosen(listed, &answer);
        } else if let ListOf::PageRange(of) = &asks {
            self.page_range_chosen(of, &answer);
        } else if let ListOf::Next(written) = &asks {
            if let Some(errand) = written.next_chosen(&answer)
                && let Err(why) = hands::begin(errand, &written.path, &[])
            {
                self.raise(about::why_not(&why));
            }
        } else if asks == ListOf::EarlierStates {
            let many = self.viewer.states_of(document);
            if let Some(state) = earlier_states::answered(&answer, many) {
                self.show_earlier_state(document, state);
            }
        }
    }

    /// State `state` of `of`, opened in a tab of its own to be read.
    fn show_earlier_state(&mut self, of: DocumentId, state: usize) {
        let named = viewer_host::Named::earlier_state(&self.path, state.saturating_add(1));
        self.arrivals.wait_earlier(named, None, of, state);
        self.open_the_next();
    }

    /// The card, drawn over the page.
    pub(crate) fn list_card_list(
        &self,
        width: u32,
        height: u32,
    ) -> Option<pdf_render::DisplayList> {
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        self.list_card
            .draw(self.chrome.as_ref()?, (width, height, scale))
    }

    /// Makes the copy `copy`, clean or with a password or without one, of `bytes`, which a save of the document would have written.
    pub(crate) fn make_the_copy(
        &mut self,
        copy: CopyTo,
        bytes: Result<pdf_syntax::FileBytes, String>,
    ) {
        let Some(copying) = copy.copying.clone() else {
            return;
        };
        if copying == clean::Copying::Smaller {
            self.begin_the_smaller(copy.document, bytes);
            return;
        }
        if copying == clean::Copying::BlackedOut {
            self.begin_to_take_out(copy.document, bytes);
            return;
        }
        let password = self.kept.lend(copy.document);
        let wake = self.conversion_waker();
        let started = bytes.and_then(|bytes| self.cleaner.start(copy, bytes, password, wake));
        let saying = match started {
            Ok(()) => about::copy_begun(&copying),
            Err(why) => about::no_copy(&copying, &why),
        };
        viewer_host::tell!("note: {}", crate::said(&saying.sentence));
        self.raise(saying);
    }

    /// The copy that has come, written and said.
    pub(crate) fn look_for_the_made_copy(&mut self) {
        let Some(finished) = self.cleaner.collect() else {
            return;
        };
        let (saying, written) = clean::landed(&finished);
        clean::withdraw_the_answered(
            &mut self.messages,
            finished.document,
            &finished.copying,
            &saying,
            written.is_some(),
        );
        viewer_host::tell!(
            "note: {} {}",
            crate::said(&saying.sentence),
            crate::said(&saying.longer)
        );
        match written {
            Some(written) => self.raise_the_end(finished.document, written, saying),
            None => self.raise_about(finished.document, saying),
        }
    }

    /// `saying` of `document`, which was made into `written`, with what can be done with that (ADR 11658).
    pub(crate) fn raise_the_end(&mut self, document: DocumentId, written: Written, saying: Saying) {
        let saying = self.endings.ended(document, written, saying);
        self.raise_about(document, saying);
    }

    /// The archive copy of the document at `path` is made: it is written beside it, and said.
    pub(crate) fn archive_copy_finished(
        &mut self,
        path: &std::path::Path,
        converted: &archiving::Converted,
    ) {
        let document = converted.document;
        match archiving::put_beside(path, converted) {
            Ok(written) => {
                viewer_host::tell!("note: {}", archiving::wrote(&written, converted));
                let saying = about::a_new_file(&written, &archiving::kind_of(converted));
                self.raise_the_end(document, written, saying);
            }
            Err(why) => {
                viewer_host::tell!("note: {}", crate::said(&why));
                self.raise_about(document, about::no_archive_copy(&why));
            }
        }
    }

    /// What is done with the file that was written of the document in front: a button of the line at its end.
    pub(crate) fn with_the_written(&mut self, reply: Reply) {
        let front = self.documents.focused();
        let Some(written) = self.endings.of(front).cloned() else {
            return;
        };
        let done = match reply {
            Reply::OpenTheNewFile => {
                self.messages.withdraw(Some(front), Subject::CleanCopy);
                self.open_one(written.path);
                return;
            }
            Reply::NextErrand => {
                let asked = written.next_asked();
                return self.put_up_the_list(ListOf::Next(written), asked);
            }
            Reply::ShowInFolder => hands::show_in_folder(&written.path),
            Reply::SendTheFile => hands::send(&written.path),
            _ => return,
        };
        if let Err(why) = done {
            self.raise(about::why_not(&why));
        }
    }

    /// Whether `notes` say that there was nothing to save, while the save is the first step of a copy
    /// the worker makes.
    pub(crate) fn is_only_the_first_step(&self, document: DocumentId, notes: &[String]) -> bool {
        notes == [viewer_core::NOTHING_TO_SAVE]
            && self
                .copy_to
                .as_ref()
                .is_some_and(|copy| copy.document == document && copy.copying.is_some())
    }
}
