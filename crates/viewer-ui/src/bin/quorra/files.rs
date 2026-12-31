//! What this host does with the filesystem, which `viewer-core`'s rule 2 says is a host's alone.
//!
//! Four decisions, each of them a document asking this machine for something: a file to import
//! (§12.7.6.4), an embedded file to write out (§7.11.4, §O.2.1), §7.5.6's update to save, and an
//! operation the document says its reader may not perform. Two of the four are the same decision
//! all three hosts make and are stated once in `viewer_host::policy`; what stays here is the
//! sentence a person in a terminal reads, because that part is this window's.

use std::path::Path;

use viewer_core::{Command, Printing, Purpose};
use viewer_host::message_line::{Reply, Subject, about};

use crate::app::App;

impl App {
    /// What this window does with §7.11.4's bytes when they arrive: opens them, or writes them.
    ///
    /// **Annex O's `ef` is a `shall` about *opening*, and this is where it is carried out.**
    /// ISO 32000-2 §O.2.1, Table Annex O.3:
    ///
    /// > When used as part of a PDF open parameter, the PDF processor shall open the embedded file
    /// > contained within the EmbeddedFiles name tree identified by name .
    ///
    /// > Any remaining parameters after this parameter apply to the selected embedded file.
    ///
    /// `viewer-core` has no `Command::Open` of its own to send (rule 2), so it hands the bytes and
    /// the rest of the fragment over and a host composes the two — which is the whole of the second
    /// sentence: `Command::Open` with those bytes and that fragment applies `page`, `search` or
    /// `highlight` to the file that came out rather than to the one it came out of.
    ///
    /// **The embedded document opens in a tab of its own, in front**, and the document that named
    /// it keeps its tab: the annex states no window rule, a reader following the URI asked to read
    /// the file that came out, and replacing the document a person had open is the one choice that
    /// loses something (`viewer_host::Arrivals::wait_held`). The three windows do the same.
    ///
    /// **Only a PDF**, because this window can show nothing else: an embedded spreadsheet is handed
    /// to [`Self::write_extracted`] and its policy, which is where a person can still get at it.
    /// `viewer_host::opens_as_document` is the test, §7.5.2's header, checked rather than by trying
    /// an open and printing a failure a person did not ask for.
    ///
    /// It terminates without a counter: each open consumes at least one `ef=…` from the fragment,
    /// so a document embedding itself under a name its own fragment repeats still runs out of
    /// fragment. See `pdf_model::fragment::Fragment::after_embedded_file`.
    pub(crate) fn extracted(
        &mut self,
        document: viewer_core::DocumentId,
        asked: viewer_core::Extraction,
        name: &str,
        bytes: Vec<u8>,
        fragment: Option<String>,
    ) {
        if !viewer_host::opens_as_document(asked, &bytes) {
            self.write_extracted(document, asked, name, &bytes);
            return;
        }
        // The other half of §O.2.1's row, asked once and in the place all three hosts ask it, at
        // the level the menu holds (ADR 1331).
        match viewer_host::may_open_extracted(asked, name, self.restrictions.embedded_documents()) {
            viewer_host::Unpacking::Open => self.open_embedded(document, name, bytes, fragment),
            viewer_host::Unpacking::Warn(note) => {
                viewer_host::tell!("note: {note}");
                self.open_embedded(document, name, bytes, fragment);
            }
            viewer_host::Unpacking::Refuse(why) => viewer_host::tell!("note: {why}"),
            viewer_host::Unpacking::Ask(question) => self.put_a_question(
                crate::app::Pending::Embedded {
                    document,
                    name: name.to_owned(),
                    bytes,
                    fragment,
                },
                &question,
            ),
        }
    }

    /// §O.2.1's embedded document, on its way to a tab of its own beside the one holding it.
    pub(crate) fn open_embedded(
        &mut self,
        document: viewer_core::DocumentId,
        name: &str,
        bytes: Vec<u8>,
        fragment: Option<String>,
    ) {
        viewer_host::tell!(
            "note: {}",
            viewer_host::opening_embedded(name, fragment.as_deref())
        );
        let directory = self.directory_of(document);
        let named = viewer_host::Named::embedded(directory.as_deref(), name, fragment);
        let behind = document != self.documents.focused();
        self.arrivals.wait_held(named, bytes.into(), behind);
        // Started from `about_to_wait`, never from inside the pump that extracted it (ADR 1275).
        self.arrival_due = true;
    }

    /// Writes an extracted embedded file beside the `document` it came out of (ADR 9789).
    ///
    /// **Rule 2 in the other direction**: the core produced the bytes and the host decides where
    /// they go — beside the open document and nowhere else, which is the mirror of the policy
    /// §12.7.6.4's import takes. `viewer_host::saving::extracted` is the one writer every window
    /// uses: the name cleaned, a new file never over anything, and never the document (ADR 4031).
    pub(crate) fn write_extracted(
        &mut self,
        document: viewer_core::DocumentId,
        asked: viewer_core::Extraction,
        name: &str,
        bytes: &[u8],
    ) {
        let (directory, path) = (self.directory_of(document), self.path_of(document));
        match viewer_host::saving::extracted(
            asked,
            directory.as_deref(),
            path.as_deref(),
            name,
            bytes,
        ) {
            Ok(said) => viewer_host::tell!("{said}"),
            Err(refusal) => viewer_host::tell!("note: {refusal}"),
        }
    }

    /// §7.5.6's update of a `document` that has no file of its own, written beside the one it came
    /// from, by the writer every window uses (ADR 4031), or as the copy asked for. Answers whether the bytes are on disk, which is
    /// what takes the unsaved mark off (ADR 8415).
    pub(crate) fn write_saved(&mut self, document: viewer_core::DocumentId, bytes: &[u8]) -> bool {
        let Some(path) = self.path_of(document) else {
            viewer_host::tell!("note: {}", viewer_host::asker::ASKER_GONE);
            return false;
        };
        let said = match self.copy_place(document) {
            Some(copy) if copy.copying.is_some() => {
                self.make_the_copy(copy, Ok(bytes.into()));
                return false;
            }
            Some(copy) => viewer_host::saving::copied(&copy.place, bytes),
            None => {
                let said = viewer_host::saving::saved(&path, bytes);
                if said.is_ok() {
                    self.ask_of_the_saved(document, || Ok(bytes.into()));
                }
                said
            }
        };
        self.said_of_a_save(said)
    }

    /// The place chosen for the save of `document` that is being written, once.
    pub(crate) fn copy_place(
        &mut self,
        document: viewer_core::DocumentId,
    ) -> Option<viewer_host::clean::CopyTo> {
        self.copy_to.take_if(|copy| copy.document == document)
    }

    /// A document on disk saved: its file is copied from the handle the viewer reads it by, and the
    /// update written after it (ADR 10158), into the file itself, beside it or as a copy
    /// (`viewer_host::saving::save_update`, ADR 11289).
    pub(crate) fn write_appended(
        &mut self,
        document: viewer_core::DocumentId,
        update: &viewer_core::Appended,
    ) -> bool {
        let Some((path, original)) = self.path_of(document).zip(self.viewer.file_of(document))
        else {
            viewer_host::tell!("note: {}", viewer_host::asker::ASKER_GONE);
            return false;
        };
        if let Some(copy) = self.copy_place(document) {
            if copy.copying.is_some() {
                let whole = viewer_host::saving::with_an_update(&original, update);
                self.make_the_copy(copy, whole);
                return false;
            }
            let said = viewer_host::saving::copied_with_an_update(&copy.place, &original, update);
            return self.said_of_a_save(said);
        }
        self.messages.withdraw(Some(document), Subject::WhereToSave);
        let to = self.look.save;
        let Some(keeping) = self.keeping_of(document) else {
            return false;
        };
        let stands = keeping.stands.as_ref();
        match viewer_host::saving::save_update(&path, &original, update, to, stands) {
            Ok(landed) => {
                if landed.whither == viewer_host::saving::Whither::Into {
                    keeping.stands.clone_from(&landed.stands);
                }
                self.raise(about::landed(&landed));
                viewer_host::tell!("{}", landed.sentence());
                self.say_what_is_still_there(document);
                self.ask_of_the_saved(document, || {
                    viewer_host::saving::with_an_update(&original, update)
                });
                true
            }
            Err(refusal) => self.said_of_a_save(Err(refusal)),
        }
    }

    /// What the window holds of `document`, in front or parked.
    pub(crate) fn keeping_of(
        &mut self,
        document: viewer_core::DocumentId,
    ) -> Option<&mut viewer_host::keeping::Keeping> {
        if self.documents.focused() == document {
            return Some(&mut self.keeping);
        }
        self.documents
            .parked_mut(document)
            .map(|showing| &mut showing.keeping)
    }

    /// After a save: that what was changed or taken away is still in the file, until the person
    /// wants no more word of it (ADR 11290).
    fn say_what_is_still_there(&mut self, document: viewer_core::DocumentId) {
        if !self.look.earlier_text_known
            && viewer_host::past::leaves_earlier_text(&self.viewer.past(document))
        {
            let front = self.documents.focused();
            self.messages.withdraw(Some(front), Subject::Saved);
            self.raise(about::earlier_text());
        }
    }

    /// Reads the settings page one did not need, where nothing has yet: page one is up, or a save or their
    /// own card came before it.
    pub(crate) fn read_the_rest_of_the_settings(&mut self) {
        let (news, said) = self.keeper.the_rest();
        for value in &news {
            self.setting_holds(value);
        }
        for said in said {
            viewer_host::say!("note: {said}");
        }
    }

    /// Whether this save has to wait, because nobody has said yet where saves go: then the question
    /// stands in the line, and its answer makes the save (ADR 11288).
    pub(crate) fn asks_where(&mut self) -> bool {
        self.read_the_rest_of_the_settings();
        let front = self.documents.focused();
        let file = self.viewer.file_of(front);
        if self.copy_to.is_some()
            || self.presenting.full_screen()
            || !viewer_host::keeping::asks_where(self.look.save, self.dirty, file.as_ref())
        {
            return false;
        }
        self.save_held_for = Some(front);
        self.raise(about::where_to_save());
        true
    }

    /// Whether a print on `sheet` has to wait, because the document is not what was signed any more: then
    /// the line says so, and an answer prints it or shows what was signed (ADR 11491).
    pub(crate) fn is_not_what_was_signed(&mut self, sheet: viewer_core::Sheet) -> bool {
        if self.presenting.full_screen() {
            return false;
        }
        let front = self.documents.focused();
        let Some(question) = self.on_paper.asks(&self.viewer, front, sheet) else {
            return false;
        };
        self.raise(question);
        true
    }

    /// The person answered a line that asks something.
    pub(crate) fn replied(&mut self, reply: Reply) {
        let front = self.documents.focused();
        match reply {
            Reply::SaveTo(to) => {
                self.save_goes(to);
                if self.save_held_for.take() == Some(front) {
                    self.dispatch(Command::Save);
                }
            }
            Reply::EarlierTextKnown => {
                self.look.earlier_text_known = true;
                self.messages.withdraw(Some(front), Subject::EarlierText);
                self.keep_setting(viewer_host::kept_settings::Value::EarlierText(false));
            }
            Reply::ShowSigned(place) => self.show_as_signed(place),
            Reply::PrintAsItIs => {
                self.messages.withdraw(Some(front), Subject::OnPaper);
                if let Some(sheet) = self.on_paper.goes_as_it_is(front) {
                    self.dispatch(Command::Print(Printing::Start(sheet)));
                }
            }
            Reply::StopCleanCopy => {
                self.cleaner.stop();
            }
            Reply::PutBack => self.want_the_changes_back(),
            Reply::ThrowAway => self.throw_the_changes_away(),
            Reply::KeepAnyway => self.keep_the_changes_anyway(),
            Reply::SaveMarked(yes) => self.save_marked(yes),
            Reply::MarkFound(yes) => self.mark_the_found(yes),
            Reply::OpenTheNewFile => {
                let front = self.documents.focused();
                self.messages.withdraw(Some(front), Subject::CleanCopy);
                if let Some(path) = self.cleaner.new_file_of(front) {
                    self.open_one(path);
                }
            }
            Reply::CopyTheCommand => {
                let source = self.path_of(front);
                let line = source.and_then(|source| self.cleaner.command_of(front, &source));
                if let Some(line) = line {
                    self.raise(about::command_copied(&line));
                    self.put_on_the_clipboard(line);
                }
            }
            Reply::RememberFiles(on) => self.remember_files(on),
            Reply::GoToPage(page) => self.go_where_the_person_stopped(page),
        }
    }

    /// Saves go to `to` from now on.
    pub(crate) fn save_goes(&mut self, to: viewer_host::saving::SaveTo) {
        self.look.save = to;
        let front = self.documents.focused();
        self.messages.withdraw(Some(front), Subject::WhereToSave);
        self.keep_setting(viewer_host::kept_settings::Value::Save(to));
    }

    /// Says what a save came to, and answers whether the bytes are on disk.
    pub(crate) fn said_of_a_save(&mut self, said: Result<String, String>) -> bool {
        self.raise(about::written(said.as_deref().map_err(String::as_str)));
        match said {
            Ok(said) => {
                viewer_host::tell!("{said}");
                true
            }
            Err(refusal) => {
                viewer_host::tell!("note: {refusal}");
                false
            }
        }
    }

    /// What this window does about an operation the document restricted.
    ///
    /// Said rather than swallowed, and said as the *reader's* doing rather than as the
    /// document's: this host obeys what a file asserts unless it was started with
    /// `--ignore-restrictions`, and a person whose keystroke did nothing is owed both the clause
    /// and the way out. Trap 5 on the one path where this program declines on somebody else's
    /// instructions rather than on its own.
    ///
    /// **This is not a user interface for the levels**, which `CLAUDE.md` says is not to be built
    /// yet. It is the sentence a person needs, in the terminal this program already prints to.
    ///
    /// **The wording is `viewer_host::refused`'s since ADR 0604**, and this host wrote it for
    /// itself until then. The other two wrote it too, identically, naming a flag neither of their
    /// argument parsers took — so the third copy of a sentence turned out to be where two hosts
    /// stop agreeing not with each other but with *themselves*.
    pub(crate) fn say_refused(notes: &[String]) {
        viewer_host::tell!("note: {}", crate::said(&viewer_host::refused(notes)));
    }

    /// The bytes of §12.6.4.3's file, from a path `viewer_host::remote` has already decided on.
    ///
    /// Separate from [`Self::supply`] because the decision is separate: that one resolves and
    /// reads in one step under the import policy, and this one is the read that follows a policy
    /// with four levels, which may have put a question in between. Every failure is printed,
    /// which is trap 5 on a path a person clicked (ADR 1227).
    pub(crate) fn read_remote(purpose: Purpose, name: &str, path: &Path) -> Option<Vec<u8>> {
        match viewer_host::policy::read_linked(purpose, path) {
            Ok((_, bytes)) => Some(bytes),
            Err(refusal) => {
                viewer_host::tell!(
                    "note: {}",
                    viewer_host::remote_note(purpose, name, Some(&refusal.to_string()))
                );
                None
            }
        }
    }

    /// §12.7.6.4's file, under the narrowest policy that still performs the action.
    ///
    /// The clause says a processor "shall import data … from a specified file" and specifies
    /// nothing about *which* files a document may name, because that is a property of the
    /// processor. So this states the policy, and it is a host's to state:
    ///
    /// - the name must be a relative path to a file in or below the document's directory, so `../…`
    ///   and any absolute path are refused (§7.11.2.2, ADR 1369);
    /// - it is resolved against the directory `document` is in, and nowhere else.
    ///
    /// Both rules, and how much of a file is read, are `viewer_host::read_import`'s, which is where
    /// the hosts keep the one decision rather than a copy each; what is this window's is the sentence below,
    /// because a terminal is the only place this host has to say anything.
    ///
    /// Every refusal is printed, which is trap 5 on the one path where a click can decline.
    pub(crate) fn supply(
        &mut self,
        document: viewer_core::DocumentId,
        purpose: Purpose,
        name: &str,
    ) -> Option<Vec<u8>> {
        match viewer_host::read_import(self.directory_of(document).as_deref(), name) {
            Ok(bytes) => Some(bytes),
            Err(refusal) => {
                viewer_host::tell!(
                    "{}",
                    viewer_host::supply_note(purpose, &refusal.to_string())
                );
                None
            }
        }
    }
}
