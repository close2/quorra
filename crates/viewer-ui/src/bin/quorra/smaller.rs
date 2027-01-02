//! *Make Smaller…* and the three steps of an archive copy in this window (ADRs 11586, 11587, 11667): the
//! document's bytes become the card, its answers wake the loop, and the file that is chosen goes to the place typed in the line.
//! What is asked, worked out and said is `viewer_host::smaller`'s, as in every window.

use std::time::Instant;

use viewer_core::{Command, DocumentId};
use viewer_host::archiving::steps::{Of, Steps};
use viewer_host::clean::{CopyTo, Copying};
use viewer_host::message_line::about;
use viewer_host::smaller::{Did, InRows, Making};
use viewer_ui::chrome::SmallerPress;
use winit::keyboard::Key;

use crate::app::App;
use crate::filing::Asks;

impl App {
    /// *Make Smaller…*: the card is there with the document's bytes. Nothing is asked where the document
    /// is not to be changed, which has then been said (ADR 11373).
    pub(crate) fn make_smaller(&mut self) {
        if self.told_of_a_copy().is_none() {
            return;
        }
        self.copy_to = Some(CopyTo {
            document: self.documents.focused(),
            place: std::path::PathBuf::new(),
            copying: Some(Copying::Smaller),
        });
        self.dispatch(Command::Save);
    }

    /// The card, over `bytes` of `document`, which a save would have written.
    pub(crate) fn begin_the_smaller(
        &mut self,
        document: DocumentId,
        bytes: Result<pdf_syntax::FileBytes, String>,
    ) {
        if self.documents.focused() != document {
            viewer_host::tell!("note: {}", viewer_host::asker::ASKER_GONE);
            return;
        }
        let bytes = match bytes {
            Ok(bytes) => bytes,
            Err(why) => {
                viewer_host::tell!("note: {}", crate::said(&why));
                self.raise(about::not_smaller(&why));
                return;
            }
        };
        let Some(told) = self.told_of_a_copy() else {
            return;
        };
        let password = self.kept.lend(document);
        let making = Making::of(document, told, self.dirty, bytes, password);
        self.put_up_in_rows(InRows::Smaller(Box::new(making)));
    }

    /// The card of rows with `up` in it.
    pub(crate) fn put_up_in_rows(&mut self, up: InRows) {
        self.close_the_find_bar();
        self.close_filing();
        self.cards.put_up();
        self.smaller_card.show(up.shown());
        self.smaller = Some(up);
        let _ = self.look_at_the_smaller();
        self.redraw();
    }

    /// ISO 19005's conversion: to what was chosen before or by `--archive`, and in the three steps where
    /// nothing was (ADRs 1954, 11667).
    pub(crate) fn archive_or_choose(&mut self) {
        match viewer_host::archiving::pressed(self.archive.as_ref()) {
            viewer_host::archiving::Pressed::Convert(command) => {
                // Steps that were asked for and not granted are not what this key asks for.
                self.archive_steps_for = None;
                self.dispatch(command);
            }
            viewer_host::archiving::Pressed::Choose(_) => self.archive_in_steps(),
        }
    }

    /// The three steps, which begin on what this window holds. The document's bytes come with the grant of
    /// the level its reader set, which is asked first.
    pub(crate) fn archive_in_steps(&mut self) {
        let asked = self
            .archive
            .clone()
            .unwrap_or_else(|| viewer_host::archiving::Choosing::new().chosen());
        self.archive_steps_for = Some(self.documents.focused());
        self.dispatch(Command::Archive(asked));
    }

    /// The card of the three steps, over `bytes` of `document`.
    pub(crate) fn begin_the_steps(&mut self, document: DocumentId, bytes: pdf_syntax::FileBytes) {
        if self.documents.focused() != document {
            viewer_host::tell!("note: {}", viewer_host::asker::ASKER_GONE);
            return;
        }
        let of = Of {
            document,
            bytes,
            password: self.kept.lend(document),
            unsaved: self.dirty,
            path: self.path.clone(),
            is_read_here: true,
        };
        let kept = self.archive_kept.clone().map(|(of, kept)| {
            if of == document {
                kept
            } else {
                kept.without_the_answers()
            }
        });
        let steps = Steps::of(of, self.archive.as_ref(), kept.as_ref());
        self.put_up_in_rows(InRows::Archive(Box::new(steps)));
    }

    /// What the three steps hold of the person's is kept with the window, and where the worker is missing
    /// they end in the question whether this process may do its work (ADR 4443). Whether they did.
    fn keep_the_steps(&mut self) -> bool {
        let Some(InRows::Archive(steps)) = &self.smaller else {
            return false;
        };
        let document = steps.document();
        if let Some(kept) = steps.kept() {
            // A window that held a choice from its beginning converts to this one from now on (ADR 1985); in
            // any other the key opens the steps again.
            if let Some(held) = &mut self.archive {
                held.clone_from(kept.asked());
            }
            self.archive_kept = Some((document, kept));
        }
        let Some((bytes, asked)) = steps.is_without_the_worker() else {
            return false;
        };
        self.put_the_smaller_away();
        self.start_archiving(document, bytes, asked);
        true
    }

    /// Looks for an answer and asks the next question, and answers when to look again, where that is
    /// not when an answer wakes the loop. The work ends with the document in front, and with a line for the
    /// place that something else took the room of.
    pub(crate) fn look_at_the_smaller(&mut self) -> Option<Instant> {
        let waker = self.waker.is_some().then(|| self.conversion_waker());
        let front = self.documents.focused();
        let asks_where = matches!(&self.filing.files, Some(Asks::Copy(Some(copying))) if copying.is_made_first());
        let making = self.smaller.as_mut()?;
        if making.document() != front || !(self.smaller_card.shown() || asks_where) {
            self.put_the_smaller_away();
            return None;
        }
        let moved = making.look(|| waker.flatten());
        let again = making.interval();
        if self.keep_the_steps() {
            return None;
        }
        if moved && self.smaller_card.shown() {
            self.show_the_smaller();
        }
        Instant::now().checked_add(again?)
    }

    /// The card as it is now.
    pub(crate) fn show_the_smaller(&mut self) {
        if let Some(making) = &self.smaller {
            self.smaller_card.show(making.shown());
            self.redraw();
        }
    }

    /// The card goes, and with it what is being worked out.
    pub(crate) fn put_the_smaller_away(&mut self) {
        self.smaller = None;
        self.smaller_card.close();
        self.redraw();
    }

    /// A key while the card is up.
    pub(crate) fn smaller_key(&mut self, key: &Key<&str>) {
        let pressed = self.smaller_card.key(key);
        self.smaller_answered(pressed);
    }

    /// A key was let go of while the card is up.
    pub(crate) fn smaller_lets_go(&mut self) {
        let let_go = self.smaller_card.let_go();
        self.smaller_answered(let_go);
    }

    /// The wheel was turned while the card is up.
    pub(crate) fn wheel_the_smaller(&mut self, down: bool) {
        let went = self.smaller_card.wheel(down);
        self.smaller_answered(went);
    }

    /// The pointer pressed at `at` while the card is up, or let go.
    pub(crate) fn pressed_the_smaller(
        &mut self,
        at: (f32, f32),
        element: winit::event::ElementState,
    ) {
        let Some((window, chrome)) = self.window().zip(self.chrome.as_ref()) else {
            return;
        };
        let pressed = if element == winit::event::ElementState::Pressed {
            self.smaller_card.press(chrome, at, window)
        } else {
            self.smaller_card.let_go()
        };
        self.smaller_answered(pressed);
    }

    fn smaller_answered(&mut self, pressed: SmallerPress) {
        match pressed {
            SmallerPress::Nothing => {}
            SmallerPress::Moved => self.redraw(),
            SmallerPress::Did(did) => self.smaller_did(did),
            SmallerPress::Back => {
                if self.smaller.as_mut().is_some_and(InRows::goes_back) {
                    self.show_the_smaller();
                } else {
                    self.put_the_smaller_away();
                }
            }
            SmallerPress::Closed => self.put_the_smaller_away(),
            SmallerPress::Goes => {
                let Some(up) = &mut self.smaller else {
                    return;
                };
                if up.goes_on() {
                    let _ = self.look_at_the_smaller();
                    self.show_the_smaller();
                    return;
                }
                // The line has the keys while it is up; the card is back where it is put away.
                let copying = up.copying();
                self.smaller_card.close();
                self.ask_for_a_copy(Some(copying));
            }
        }
    }

    fn smaller_did(&mut self, did: Did) {
        if let Some(making) = &mut self.smaller {
            making.did(did);
            if let Some(copied) = making.for_the_clipboard() {
                self.put_on_the_clipboard(copied);
            }
        }
        let _ = self.look_at_the_smaller();
        self.show_the_smaller();
    }

    /// Writes the file that is chosen at `place`. One that is not written leaves the card, for another
    /// place.
    pub(crate) fn save_the_smaller(&mut self, place: &std::path::Path) {
        let Some(making) = &self.smaller else {
            return;
        };
        let (document, copying) = (making.document(), making.copying());
        let (saying, written) = making.saved(place);
        viewer_host::clean::withdraw_the_answered(
            &mut self.messages,
            document,
            &copying,
            &saying,
            written.is_some(),
        );
        viewer_host::tell!(
            "note: {} {}",
            crate::said(&saying.sentence),
            crate::said(&saying.longer)
        );
        if let Some(written) = written {
            self.put_the_smaller_away();
            self.raise_the_end(document, written, saying);
        } else {
            self.show_the_smaller();
            self.raise_about(document, saying);
        }
    }

    pub(crate) fn smaller_list(&self, width: u32, height: u32) -> Option<pdf_render::DisplayList> {
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        self.smaller_card
            .draw(self.chrome.as_ref()?, (width, height, scale))
    }
}
