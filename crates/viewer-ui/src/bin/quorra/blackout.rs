//! The places marked to be blacked out, in this window (ADRs 11410 to 11412): what each command does, the
//! line that stands while there are marks, and the questions before a save.
//!
//! What is remembered and said is [`viewer_host::blackout`]'s, as in the toolkits' windows.

use std::time::Instant;

use viewer_core::{Command, DocumentId, Edit};
use viewer_host::annotating::{FRAME_BY_KEY, Keyed};
use viewer_host::answering::NOT_ANSWERED_YET;
use viewer_host::blackout::{self, Act, BlackOut, Here, Making, TakingOut, every_place};
use viewer_host::clean::{CopyTo, Copying};
use viewer_host::message_line::about;
use viewer_host::smaller::InRows;
use viewer_host::unsaved::Closing;
use viewer_host::{Key, Modifiers, tell};

use crate::app::App;

impl App {
    /// `does` with what this window holds of the marks of the document in front.
    fn with_the_marks<T>(
        &mut self,
        does: impl FnOnce(&mut BlackOut, &mut Here<'_>, &mut Option<CopyTo>) -> T,
    ) -> T {
        let document = self.documents.focused();
        let name = self.documents.label_of(document);
        let before = self.messages.changes();
        let mut here = Here {
            viewer: &mut self.viewer,
            messages: &mut self.messages,
            document,
            name: &name,
        };
        let done = does(&mut self.black_out, &mut here, &mut self.copy_to);
        if self.messages.changes() != before {
            self.redraw();
        }
        done
    }

    /// The line brought up to the marks, once a page was seen.
    pub(crate) fn mind_the_marks(&mut self) {
        if self.presented.is_some() && !self.waits_for_its_document() {
            self.with_the_marks(|black_out, here, _| black_out.attend(here));
        }
    }

    /// Whether this save waits for a word about the marks (ADR 11411).
    pub(crate) fn asks_about_the_marks(&mut self) -> bool {
        if self.presenting.full_screen() {
            let front = self.documents.focused();
            if self.viewer.marks(front).any() {
                tell!("note: {}", about::SAVED_WITH_MARKS);
            }
            return false;
        }
        self.with_the_marks(BlackOut::holds_a_save)
    }

    /// The answer to it.
    pub(crate) fn save_marked(&mut self, yes: bool) {
        if self.with_the_marks(|black_out, here, copy| black_out.save_answered(here, copy, yes)) {
            self.dispatch(Command::Save);
        }
    }

    /// The answer to what was found on every page.
    pub(crate) fn mark_the_found(&mut self, yes: bool) {
        let fill = self.arranging.fill();
        let marks =
            self.with_the_marks(|black_out, here, _| black_out.found_answered(here, fill, yes));
        if let Some(command) = marks {
            self.dispatch(command);
        }
    }

    /// Looks at the search for every place, and answers when to look again.
    pub(crate) fn look_for_places(&mut self) -> Option<Instant> {
        if !self.black_out.is_looking() || self.waits_for_its_document() {
            return None;
        }
        self.with_the_marks(|black_out, here, _| black_out.look(here));
        self.black_out
            .is_looking()
            .then(|| Instant::now().checked_add(every_place::LOOK))
            .flatten()
    }

    /// One of the commands of the *Edit* menu.
    pub(crate) fn black_out_act(&mut self, act: Act) {
        self.put_the_bar_away();
        if self.waits_for_its_document() {
            tell!("note: {}", viewer_host::in_order::NOT_THERE_ANY_MORE);
            return;
        }
        match act {
            Act::Mark if self.words_are_marked() => {
                for command in blackout::the_selected(self.arranging.fill()) {
                    self.dispatch(command);
                }
            }
            Act::Mark => {
                tell!("note: {}", self.arranging.toggle_black_out());
            }
            Act::EveryPlace => match self.the_word() {
                Some(word) => {
                    self.with_the_marks(|black_out, here, _| black_out.look_for(here, &word));
                }
                None => tell!("note: {}", blackout::NO_WORD),
            },
            Act::TakeOut => self.ask_what_to_take_out(),
            Act::Discard => self.dispatch(Command::Edit(Edit::DiscardRedactions)),
            Act::Fill(fill) => self.arranging.fill_with(fill),
        }
        self.redraw();
    }

    /// *Take Out What Is Marked…*: the document's bytes, with the marks in them as a save would write them, become
    /// the card ([`Self::begin_to_take_out`]).
    fn ask_what_to_take_out(&mut self) {
        if self.what_to_take_out().is_none() {
            return;
        }
        self.copy_to = Some(CopyTo {
            document: self.documents.focused(),
            place: std::path::PathBuf::new(),
            copying: Some(Copying::BlackedOut),
        });
        self.dispatch(Command::Save);
    }

    /// What is marked, on every page. Where nothing is, or the document is not to be changed, that is said.
    fn what_to_take_out(&mut self) -> Option<TakingOut> {
        let told = self.told_of_a_copy()?;
        let Ok(marked) = self.viewer.marked_pages(self.documents.focused()) else {
            self.raise(about::why_not(NOT_ANSWERED_YET));
            return None;
        };
        let taking = TakingOut::of(marked, told, &self.path);
        if taking.is_none() {
            self.raise(about::why_not(blackout::NOTHING_MARKED));
        }
        taking
    }

    /// The card, over `bytes` of `document`, which a save would have written.
    pub(crate) fn begin_to_take_out(
        &mut self,
        document: DocumentId,
        bytes: Result<pdf_syntax::FileBytes, String>,
    ) {
        if self.documents.focused() != document {
            tell!("note: {}", viewer_host::asker::ASKER_GONE);
            return;
        }
        let bytes = match bytes {
            Ok(bytes) => bytes,
            Err(why) => {
                tell!("note: {}", crate::said(&why));
                self.raise(about::no_copy(&Copying::BlackedOut, &why));
                return;
            }
        };
        let Some(taking) = self.what_to_take_out() else {
            return;
        };
        let password = self.kept.lend(document);
        let making = Making::of(document, taking, bytes, password);
        self.put_up_in_rows(InRows::BlackOut(Box::new(making)));
    }

    /// The word *Black Out Every Place…* would look for.
    pub(crate) fn the_word(&self) -> Option<String> {
        blackout::the_word(&self.viewer, &self.find.needle)
    }

    /// A key while *Black Out…* is in the hand. Whether the tool took it.
    pub(crate) fn black_out_key(&mut self, key: Key, held: Modifiers) -> bool {
        if self.waits_for_its_document() {
            return false;
        }
        let Some((width, height, _)) = self.window() else {
            return false;
        };
        let viewport = (
            width.saturating_sub(self.inset()),
            height.saturating_sub(self.room.row()),
        );
        match self.arranging.key(&self.viewer, viewport, key, held) {
            None => return false,
            Some(Keyed::Framed { came: true }) => tell!("note: {FRAME_BY_KEY}"),
            Some(Keyed::Framed { came: false } | Keyed::NotYet) => {}
            Some(Keyed::Marks(command)) => self.dispatch(command),
        }
        self.redraw();
        true
    }

    /// The names of the documents `closing` closes in which the person marked places, in the strip's
    /// order.
    pub(crate) fn marked_in(&mut self, closing: Closing) -> Vec<String> {
        let front = self.documents.focused();
        let marked = |black_out: &BlackOut| black_out.marks().mine > 0;
        let open: Vec<_> = self
            .documents
            .iter()
            .map(|(id, label)| (id, label.to_owned()))
            .collect();
        open.into_iter()
            .filter(|(id, _)| {
                if *id == front {
                    marked(&self.black_out)
                } else {
                    closing == Closing::Window
                        && self
                            .documents
                            .parked_mut(*id)
                            .is_some_and(|parked| marked(&parked.black_out))
                }
            })
            .map(|(_, label)| label)
            .collect()
    }
}
