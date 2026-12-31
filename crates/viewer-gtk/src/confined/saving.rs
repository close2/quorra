//! §7.5.6's save from the confined window: the worker writes the update's bytes, this side writes
//! the file (ADR 5167).
//!
//! **The seam is the in-process window's.** A save is `Command::Save` with Table 166's clock
//! before it ([`viewer_host::modification::before`]) and, where the document claims ISO 14289 and
//! the save writes text the person typed, the language they type in: the reader's word, or the
//! question put once with GTK's own dialogue ([`crate::host::typing_question`]) and remembered for
//! the window's life ([`viewer_host::typing::Typing`], ADR 5125). Whether the save would read it is
//! the worker's viewer's answer to `Query::SaveReadsTypingLanguage`, which the courier asks with
//! each exchange while the document holds an unsaved edit.
//!
//! **The broker writes, the worker never opens a path.** `Event::Appended` carries what the update
//! appends across the pipe and nothing of the document, and [`viewer_host::saving::save_update`]
//! copies the file the worker was handed and writes the update after it, into the document's own
//! file or beside it (ADRs 10158, 11289). A document held in memory has no file to copy, and its
//! `Event::Saved` is the file whole, which [`viewer_host::saving::saved_update`] writes only where
//! it begins with the document's own bytes, as §7.5.6 makes every update do (review 2385's W01, ADR
//! 4039): a worker's answer is untrusted, and `quorra-confined` checks it the same way (ADR 5415).
//! The worker's confinement is unchanged: it can name no file and was given none.

use gtk4::prelude::*;
use viewer_core::{Answer, Command, Query};
use viewer_host::answering::Answering as _;
use viewer_host::keeping;
use viewer_host::kept_settings::Value;
use viewer_host::native_window::saves;
use viewer_host::open_file::OpenFile;
use viewer_host::saving::AsSaved;
use viewer_host::typing::Step;

use super::ConfinedWindow;
use super::filling::later;

impl ConfinedWindow {
    /// A person asked to save: the clock, the language where it is stated, and the save, to the
    /// worker in that order — or the save held while the person is asked.
    pub(super) fn save(&mut self) {
        if self.asks_where() {
            return;
        }
        let reads = matches!(
            self.heard.query(Query::SaveReadsTypingLanguage),
            Answer::SaveReadsTypingLanguage(true)
        );
        let step = self
            .strip
            .typing
            .borrow_mut()
            .ahead(&Command::Save, || reads);
        match step {
            Step::Run(language) => {
                if let Some(clock) = viewer_host::modification::before(&Command::Save) {
                    self.dispatch(clock);
                }
                if let Some(language) = language {
                    self.dispatch(language);
                }
                self.dispatch(Command::Save);
            }
            Step::Ask(question) => self.ask_typing_language(&question),
            Step::Waiting => {
                self.say("the save waits for the language you type in; answer the question first");
            }
        }
    }

    /// Reads what the person keeps about saving, where no tab has yet: page one is up, or a save came
    /// before it.
    pub(super) fn read_the_rest_of_the_settings(&mut self) {
        let (news, said) = self.strip.keeper.borrow_mut().the_rest();
        for value in &news {
            self.strip.setting_holds(value);
            self.setting_holds(value);
        }
        self.strip.others_hold(&self.me, news);
        for said in said {
            self.say(&said);
        }
    }

    /// Whether this save has to wait, because nobody has said yet where saves go: the question is
    /// put, and its answer is kept and makes the save (ADR 11288).
    fn asks_where(&mut self) -> bool {
        self.read_the_rest_of_the_settings();
        if self.copy_to.is_some()
            || !keeping::asks_where(
                self.strip.save.get(),
                self.edits.unsaved(),
                self.file.handed(),
            )
        {
            return false;
        }
        let me = self.me.clone();
        let standing = self.kept.standing();
        let answer = std::rc::Rc::new(move |into: bool| {
            later(&me, move |window| {
                let to = keeping::answered(into);
                window.strip.save.set(to);
                let kept = window
                    .strip
                    .keeper
                    .borrow_mut()
                    .keep_or_say(Value::Save(to));
                if let Some(said) = kept {
                    window.say(&said);
                }
                if window.kept.standing() == standing {
                    window.save();
                } else {
                    window.say(viewer_host::asker::ASKER_GONE);
                }
            });
        });
        self.put_the_question_of(
            keeping::QUESTION_TITLE,
            &keeping::question(),
            keeping::ANSWERS,
            answer,
        );
        true
    }

    /// *Save a Copy…*: the in-process window's dialogue, which is this process's, for the document
    /// here now and for no other that took its place while the dialogue was up (ADR 9993).
    pub(super) fn ask_for_a_copy(&mut self) {
        let me = self.me.clone();
        let standing = self.kept.standing();
        crate::host::annotating::choose_a_copy(
            self.window.upcast_ref(),
            (saves::COPY_TITLE, saves::copy_begins(self.file.path())),
            move |chosen| {
                later(&me, move |window| match chosen {
                    Ok(place) if window.kept.standing() == standing => {
                        if viewer_host::saving::is_the_file(window.file.path(), &place) {
                            window.say("that file is open here, so the copy needs another name; nothing was written");
                            return;
                        }
                        window.copy_to = Some(place);
                        window.save();
                    }
                    Ok(_) => window.say(saves::COPY_OF_ANOTHER),
                    Err(said) => window.say(&said),
                });
            },
        );
    }

    /// The language question, over this window, its answers given back to this document.
    fn ask_typing_language(&self, question: &viewer_host::typing::Question) {
        let me = self.me.clone();
        let standing = self.kept.standing();
        let answered = move |text: String| {
            later(&me, move |window| {
                window.typing_language_answered(&text, standing);
            });
        };
        let me = self.me.clone();
        let withdrawn = move || later(&me, ConfinedWindow::typing_language_withdrawn);
        crate::host::typing_question(self.window.upcast_ref(), question, answered, withdrawn);
    }

    /// The person answered with `answer`: the window keeps it and says so, and makes the save
    /// that asked; a tag of the wrong shape puts the question again with the reason
    /// (`NativeWindow::typing_language_answered`'s steps). A save asked for in the document that was
    /// `standing` here is made in no other (ADR 9993).
    pub(super) fn typing_language_answered(&mut self, answer: &str, standing: u64) {
        let answered = self.strip.typing.borrow_mut().answered(answer);
        match answered {
            Ok((said, held)) => {
                self.say(&said);
                if held && self.kept.standing() == standing {
                    self.save();
                } else if held {
                    self.say(viewer_host::asker::ASKER_GONE);
                }
            }
            Err(again) => {
                self.say(&again.refused);
                self.ask_typing_language(&again);
            }
        }
    }

    /// The question was closed unanswered: nothing is saved, and the next save asks again.
    fn typing_language_withdrawn(&mut self) {
        let held = self.strip.typing.borrow_mut().withdrawn();
        if held {
            self.say(
                "not saved: the language you type in was not answered, and the next save asks again",
            );
        }
    }

    /// The events of a save: the update written, ADR 4219's offer of a whole copy, and the copy.
    pub(super) fn saving(&mut self, event: viewer_core::Event) {
        match event {
            viewer_core::Event::Saved {
                document,
                save,
                bytes,
            } => self.saved((document, save), &bytes),
            viewer_core::Event::Appended {
                document,
                save,
                update,
            } => self.appended((document, save), &update),
            viewer_core::Event::FreshCopyOffered {
                document,
                refusal,
                carried,
            } => self.fresh_copy_offered(document, &refusal, carried),
            viewer_core::Event::FreshCopy {
                document,
                save,
                bytes,
            } => self.fresh_copy((document, save), &bytes),
            _ => {}
        }
    }

    /// `Event::Saved`: the update the worker's viewer wrote, written beside the document by
    /// [`viewer_host::saving::saved_update`] on this side, once the update is checked to extend the
    /// file. One the person did not ask for never arrives (ADR 10442).
    /// The worker is told once the update is on disk, which takes its unsaved mark off
    /// (ADR 8415).
    pub(super) fn saved(
        &mut self,
        save: (viewer_core::DocumentId, viewer_core::SaveNumber),
        bytes: &[u8],
    ) {
        self.write_the_save(save, |file, copy, handed| {
            match copy {
                Some(place) => viewer_host::saving::copied_update(place, handed, bytes),
                None => viewer_host::saving::saved_update(file.path(), handed, bytes),
            }
            .map(|said| (said, None))
        });
    }

    /// `Event::Appended`: [`Self::saved`], for a document this window opened on disk. The worker
    /// sent what the update appends, and [`viewer_host::saving::save_update`] copies the file it was
    /// handed under it, into the file itself or beside it (ADRs 10158, 11289).
    fn appended(
        &mut self,
        save: (viewer_core::DocumentId, viewer_core::SaveNumber),
        update: &viewer_core::Appended,
    ) {
        let to = self.strip.save.get();
        self.write_the_save(save, |file, copy, handed| {
            if let Some(place) = copy {
                let said = viewer_host::saving::copied_with_an_update(place, handed, update)?;
                return Ok((said, None));
            }
            viewer_host::saving::save_update(file.path(), handed, update, to, file.stands())
                .map(|landed| (landed.sentence(), landed.stands))
        });
    }

    /// The save the person asked for, written by `write` from the document's file, the place chosen
    /// for a copy where one was, and the bytes the worker was handed.
    fn write_the_save(
        &mut self,
        (document, save): (viewer_core::DocumentId, viewer_core::SaveNumber),
        write: impl FnOnce(
            &OpenFile,
            Option<&std::path::Path>,
            &pdf_syntax::FileBytes,
        ) -> Result<(String, Option<AsSaved>), String>,
    ) {
        let copy = self.copy_to.take();
        let Some(handed) = self.file.handed() else {
            self.say("a saved document arrived before it was asked for, and nothing was written");
            return;
        };
        match write(&self.file, copy.as_deref(), handed) {
            Ok((said, stands)) => {
                if stands.is_some() {
                    self.file.saved_into(stands);
                }
                self.kept.saved(save);
                self.dispatch(Command::Written { document, save });
                self.say(&said);
            }
            Err(refusal) => self.say(&refusal),
        }
    }
}
