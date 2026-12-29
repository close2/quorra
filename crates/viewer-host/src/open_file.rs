//! Which file a window on one confined worker has open, and the one place that changes (ADR 9567).
//!
//! # What the identity is
//!
//! A confined window's document is in another process, so what this side knows of it is the file it
//! handed over. Four things say which file that is, and each is wrong the moment it is about
//! another file than the rest:
//!
//! - **its path** — the name on the tab, the directory a save is written in and a relative name in
//!   the document is resolved against, and what a restarted worker is given;
//! - **its bytes**, where it came out of another document and has no file of its own (§O.2.1);
//! - **the bytes its worker was handed**, which §7.5.6 makes every update of it begin with, so that
//!   a save can be checked against them ([`crate::saving::saved_update`]);
//! - **the password** §7.6.4.1's prompt was answered with for it.
//!
//! They are one value, [`OpenFile`]'s own, and they change together.
//!
//! # When it changes
//!
//! **When the worker says it opened the file, and never before.** A link names a file, this side
//! reads it and supplies it, and any of four things can follow: the worker opens it, asks for its
//! password, declines it in a sentence, or dies. Until the first of them, the window shows the
//! document it showed, a save is that document's, and a restart opens that document. So a supplied
//! file is an `Offer`: carried by one command, taken by the [`viewer_core::Event::Opened`] that
//! answers that command, kept for the prompt by the [`viewer_core::Event::PasswordRequired`] that
//! does, and spent by any other answer.
//!
//! Which answer belongs to an offer is a matter of order, because an event names the window's
//! document and not the file: [`OpenFile::sent`] is told of each command as it goes out, and
//! [`OpenFile::answered`] when all of its events have been seen.

use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pdf_syntax::FileBytes;
use viewer_core::{Command, Purpose, Secret};

use crate::saving::AsSaved;
use crate::stamp::Stamp;

/// One file as this side knows it: the four things the module's introduction names.
#[derive(Debug)]
struct File {
    /// Where it is, or where it would be beside the document it came out of.
    path: PathBuf,
    /// The path's last component, as the tab and the title show it.
    name: String,
    /// Its bytes, where it has no file of its own.
    held: Option<Arc<[u8]>>,
    /// The bytes a worker was handed for it.
    handed: Option<FileBytes>,
    /// Which file those bytes were, as the file system told it apart when they were handed over.
    stamp: Option<Stamp>,
    /// What this program last wrote into it, where it saved into the file itself.
    saved: Option<AsSaved>,
    /// The password last typed for it.
    password: Option<Secret>,
}

impl File {
    /// The file at `path`, which no worker has been handed.
    fn at(path: PathBuf, held: Option<Arc<[u8]>>) -> Self {
        let name = path.file_name().map_or_else(
            || path.to_string_lossy().into_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        Self {
            path,
            name,
            held,
            handed: None,
            stamp: None,
            saved: None,
            password: None,
        }
    }

    /// `bytes` are the ones a worker is handed for it.
    fn hand(&mut self, bytes: FileBytes) {
        self.stamp = Stamp::of(&bytes);
        self.handed = Some(bytes);
    }
}

/// A file a document named, supplied to the worker, and what it was supplied for.
#[derive(Debug)]
struct Offer {
    /// What the worker's viewer asked for it for, which is what it is declined under.
    purpose: Purpose,
    /// The file.
    file: File,
}

/// The file a confined window has open, with what a link has offered in its place.
#[derive(Debug)]
pub struct OpenFile {
    /// The window's document.
    file: File,
    /// Whether the worker that is running has opened it.
    in_the_worker: bool,
    /// Whether the worker was handed the same file as the one before it.
    same: bool,
    /// One entry per command not yet sent that carries a document's bytes, in the order they go
    /// out: the file offered, or `None` for a command about the window's own.
    waiting: VecDeque<Option<Offer>>,
    /// The file the command now in the worker carries.
    carried: Option<Offer>,
    /// The file read and not opened, because the person is asked whether to go on (§12.11.6).
    questioned: Option<Offer>,
    /// The file §7.6.4.1's prompt is about, where it is not the window's own.
    prompting: Option<Offer>,
}

impl OpenFile {
    /// A window on the file at `path`, whose bytes are `held` where it has no file of its own.
    #[must_use]
    pub fn at(path: PathBuf, held: Option<Arc<[u8]>>) -> Self {
        Self {
            file: File::at(path, held),
            in_the_worker: false,
            same: false,
            waiting: VecDeque::new(),
            carried: None,
            questioned: None,
            prompting: None,
        }
    }

    /// Where the window's file is.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.file.path
    }

    /// The name the tab and the title show.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.file.name
    }

    /// Whether the document has no file of its own.
    #[must_use]
    pub fn is_embedded(&self) -> bool {
        self.file.held.is_some()
    }

    /// The bytes the worker was handed, which its saves are checked against rather than the path
    /// opened again (review 2470's V03, ADR 8415).
    #[must_use]
    pub fn handed(&self) -> Option<&FileBytes> {
        self.file.handed.as_ref()
    }

    /// The password the file was opened with, in a buffer of its own; `None` where it opened
    /// without one. [`crate::password::Kept`] says why a window keeps it.
    #[must_use]
    pub fn password(&self) -> Option<Secret> {
        self.file.password.as_ref().map(crate::password::copy)
    }

    /// The file read as it is now, for a program that is not the worker.
    ///
    /// # Errors
    ///
    /// The file system's, where the file cannot be opened.
    pub fn read(&self) -> io::Result<FileBytes> {
        match &self.file.held {
            Some(held) => Ok(FileBytes::from(Arc::clone(held))),
            None => FileBytes::on_disk(&self.file.path),
        }
    }

    /// A save of the document went into its own file, which is as `stands` says now. What a person
    /// did stays an answer to the file as it was handed over, so another worker is handed that one
    /// ([`Self::for_a_new_worker`]).
    pub fn saved_into(&mut self, stands: Option<AsSaved>) {
        self.file.saved = stands;
    }

    /// The file holds a save of an earlier sitting, as `stands` says, and is to be worked on as it was
    /// before that save: another worker is handed that part of it ([`Self::for_a_new_worker`]).
    ///
    /// # Errors
    ///
    /// The file system's, where that part cannot be held.
    pub fn before_a_save(&mut self, stands: AsSaved) -> io::Result<()> {
        if let Some(handed) = &self.file.handed {
            let before = handed.prefix(stands.parts()[0].length)?;
            self.file.hand(before);
            self.file.saved = Some(stands);
        }
        Ok(())
    }

    /// What this program last wrote into the file itself, where it did.
    #[must_use]
    pub const fn stands(&self) -> Option<&AsSaved> {
        self.file.saved.as_ref()
    }

    /// The file read for a worker that has opened nothing yet, whose saves are checked against
    /// these bytes. What the last worker was offered went with it.
    ///
    /// Where a save went into the file itself, that is the file as it was before the save, which is
    /// still held: what a person did is made again in it, the saved half and the rest (ADR 11289).
    /// Where another program has written to the file since, it is that program's.
    ///
    /// # Errors
    ///
    /// The file system's, where the file cannot be opened.
    pub fn for_a_new_worker(&mut self) -> io::Result<FileBytes> {
        let before = self.file.handed.clone().filter(|_| {
            self.file
                .saved
                .as_ref()
                .is_some_and(|saved| saved.stands_at(&self.file.path))
        });
        let bytes = if let Some(before) = before {
            before
        } else {
            self.file.saved = None;
            self.read()?
        };
        self.handed_to_a_new_worker(bytes.clone());
        Ok(bytes)
    }

    /// [`Self::for_a_new_worker`], for a window whose worker was handed `bytes` on another thread.
    pub fn handed_to_a_new_worker(&mut self, bytes: FileBytes) {
        let before = self.file.stamp.take();
        self.file.hand(bytes);
        self.same = before.is_some() && before == self.file.stamp;
        self.in_the_worker = false;
        self.waiting.clear();
        self.carried = None;
        self.questioned = None;
        self.prompting = None;
    }

    /// Whether the worker was last handed the file the worker before it was, as it was: no other
    /// program has written to it or put another in its place. `false` where that is not known.
    ///
    /// What a person did to the document is made again only in that file: an edit names a field, an
    /// annotation's number or a place on a page, each of which another file may have as well.
    #[must_use]
    pub const fn is_the_same_again(&self) -> bool {
        self.same
    }

    /// A file a document named for `purpose`, read from `path` as `bytes`, goes to the worker in a
    /// `Command::Supply` sent after this.
    pub fn offer(&mut self, purpose: Purpose, path: PathBuf, bytes: FileBytes) {
        let mut file = File::at(path, None);
        file.hand(bytes);
        self.waiting.push_back(Some(Offer { purpose, file }));
    }

    /// Whether `command` carries a file the worker may open, so that its answer is about that file:
    /// a file supplied, and a document opened. §12.7.6.4's form data opens nothing.
    ///
    /// And the answer that lets one go on opening ([`Self::asked_about`]).
    #[must_use]
    pub fn carries_a_file(&self, command: &Command) -> bool {
        match command.bare() {
            Command::Supply { purpose, bytes } | Command::SupplyFor { purpose, bytes, .. } => {
                bytes.is_some() && *purpose != Purpose::ImportData
            }
            Command::Open { .. } => true,
            Command::Answer { .. } => self.questioned.is_some(),
            _ => false,
        }
    }

    /// Whether `command` answers something the last worker asked, opens a file in it, or speaks of a
    /// save it made, and so is nothing to a worker that replaces it: what is held of these goes with
    /// the worker they were for. What a server answered is such an answer: the request was the last
    /// worker's.
    #[must_use]
    pub fn is_for_the_last_worker(command: &Command) -> bool {
        matches!(
            command,
            Command::InAnswerTo { .. }
                | Command::Supply { .. }
                | Command::SupplyFor { .. }
                | Command::Open { .. }
                | Command::Answer { .. }
                | Command::AnswerScripts { .. }
                | Command::AnswerScript { .. }
                | Command::Respond { .. }
                | Command::Unanswered { .. }
                | Command::PolicyCopy { .. }
                | Command::RevocationMaterial { .. }
                | Command::Written { .. }
        )
    }

    /// `command` goes to the worker, and the events that answer it are the next ones seen.
    pub fn sent(&mut self, command: &Command) {
        self.carried = match command.bare() {
            Command::Answer { proceed, .. } => self.questioned.take().filter(|_| *proceed),
            _ if self.carries_a_file(command) => self.waiting.pop_front().flatten(),
            _ => None,
        };
    }

    /// `Event::Asking` about `operation`: where it is the processing of the file carried (§12.11.6),
    /// that file has not opened and waits for the person, so the answer is what carries it on.
    pub fn asked_about(&mut self, operation: pdf_model::restriction::Operation) {
        if operation == pdf_model::restriction::Operation::Process {
            self.questioned = self.carried.take();
        }
    }

    /// Every event answering the command last sent has been seen: a file it carried that nothing
    /// took opened nothing, and no later open is mistaken for it.
    pub fn answered(&mut self) {
        self.carried = None;
    }

    /// `Event::Opened`: the file carried is the window's now, whole. Answers whether there was one.
    pub fn opened(&mut self) -> bool {
        self.in_the_worker = true;
        let Some(offer) = self.carried.take() else {
            return false;
        };
        self.file = offer.file;
        true
    }

    /// Whether the worker that is running has opened the window's document, so that a file it could
    /// not open is a file beside it and not the end of the window's reading.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.in_the_worker
    }

    /// The name of the file the command now answered carried, which is the one an
    /// `Event::OpenFailed` is about, or the window's own.
    #[must_use]
    pub fn answered_about(&self) -> &Path {
        self.carried
            .as_ref()
            .map_or(self.path(), |offer| offer.file.path.as_path())
    }

    /// `Event::PasswordRequired`: the prompt is about the file carried, where there is one.
    pub fn locked(&mut self) {
        self.prompting = self.carried.take();
    }

    /// A `PasswordRequired` that came while a prompt was up: the prompt stays about its own file, and
    /// the file carried is not asked about. `Some` where there was one, which the worker holds for
    /// its password until it is told that none comes, as [`Self::declined`] says.
    pub fn locked_behind_the_prompt(&mut self) -> Option<Purpose> {
        self.carried.take().map(|offer| offer.purpose)
    }

    /// Whether the prompt is about a file a document named rather than the window's own.
    #[must_use]
    pub fn prompts_for_an_offer(&self) -> bool {
        self.prompting.is_some()
    }

    /// The name of the file §7.6.4.1's prompt is about.
    #[must_use]
    pub fn prompted_for(&self) -> &str {
        self.prompting
            .as_ref()
            .map_or(self.name(), |offer| &offer.file.name)
    }

    /// The prompt was answered with `password`: the bytes of the file it is about, to go with it in
    /// a `Command::Open` sent after this.
    ///
    /// The bytes are those the worker was handed, so what the password opens is what was asked
    /// about whatever has been written to the path since.
    ///
    /// The password is kept with its file. Where the window's own document is open and no file was
    /// offered, the prompt is about one embedded in it, which is no file of the window's: the next
    /// worker opens the document around it, whose password this is not.
    ///
    /// # Errors
    ///
    /// The file system's, where the window's own file was never handed over and cannot be opened.
    pub fn retried(&mut self, password: &Secret) -> io::Result<FileBytes> {
        let is_a_files = self.prompting.is_some() || !self.in_the_worker;
        let file = self
            .prompting
            .as_mut()
            .map_or(&mut self.file, |offer| &mut offer.file);
        let bytes = if let Some(handed) = &file.handed {
            handed.clone()
        } else {
            let bytes = FileBytes::on_disk(&file.path)?;
            file.hand(bytes.clone());
            bytes
        };
        if is_a_files {
            file.password = Some(crate::password::copy(password));
        }
        self.waiting.push_back(self.prompting.take());
        Ok(bytes)
    }

    /// The prompt was closed or its attempts are used up. `Some` where it was about a file a
    /// document named: the worker still holds that file for its password, and `Command::Supply`
    /// with no bytes under this purpose is what ends the hold (ADR 1345).
    pub fn declined(&mut self) -> Option<Purpose> {
        if let Some(offer) = self.prompting.take() {
            return Some(offer.purpose);
        }
        // One embedded in the window's document, once that is open, and not the document itself.
        if !self.in_the_worker {
            self.file.password = None;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use pdf_model::restriction::Operation;
    use pdf_syntax::FileBytes;
    use viewer_core::{Command, DocumentId, Purpose, Secret};

    use super::OpenFile;

    const OWN: &str = "/documents/own.pdf";
    const LINKED: &str = "/documents/linked.pdf";

    /// A window whose own file, `own`, is open in its worker.
    fn a_window() -> OpenFile {
        let mut file = OpenFile::at(PathBuf::from(OWN), None);
        file.handed_to_a_new_worker(FileBytes::from(b"own".to_vec()));
        assert!(!file.is_open());
        assert!(!file.opened(), "its own file is no offer");
        file.answered();
        assert!(file.is_open());
        file
    }

    fn a_supply(bytes: Option<&[u8]>) -> Command {
        Command::Supply {
            purpose: Purpose::RemoteDocument,
            bytes: bytes.map(<[u8]>::to_vec),
        }
    }

    fn an_open(bytes: FileBytes) -> Command {
        Command::Open {
            id: DocumentId(0),
            bytes,
            password: None,
            fragment: None,
        }
    }

    /// **A worker started again has the same file only where nothing touched it**: the file as it
    /// was is the same, and the file written to, or another put in its place at the same length, is
    /// not (ADR 9823).
    #[test]
    fn a_restart_knows_whether_the_file_is_the_one_it_was() {
        let path =
            std::env::temp_dir().join(format!("viewer-host-same-{}.pdf", std::process::id()));
        let beside = path.with_extension("other");
        std::fs::write(&path, b"own").expect("written");
        let mut file = OpenFile::at(path.clone(), None);
        file.for_a_new_worker().expect("opens");
        assert!(!file.is_the_same_again(), "there was no worker before");
        file.for_a_new_worker().expect("opens");
        assert!(file.is_the_same_again());

        std::fs::write(&path, b"own, and written to").expect("written");
        file.for_a_new_worker().expect("opens");
        assert!(!file.is_the_same_again(), "written to");
        file.for_a_new_worker().expect("opens");
        assert!(file.is_the_same_again(), "as it was the last time");

        std::fs::write(&beside, b"OWN, AND WRITTEN TO").expect("written");
        std::fs::rename(&beside, &path).expect("renamed over it");
        file.for_a_new_worker().expect("opens");
        assert!(!file.is_the_same_again(), "another file of the same length");

        #[cfg(unix)]
        {
            let written = std::fs::metadata(&path)
                .and_then(|metadata| metadata.modified())
                .expect("a time of writing");
            // Past the file system's own tick, so that the record's time can have moved.
            std::thread::sleep(std::time::Duration::from_millis(20));
            std::fs::write(&path, b"own, and written TO").expect("written");
            std::fs::File::options()
                .write(true)
                .open(&path)
                .and_then(|file| file.set_modified(written))
                .expect("the time put back");
            file.for_a_new_worker().expect("opens");
            assert!(!file.is_the_same_again(), "the time of writing put back");
        }
        std::fs::remove_file(&path).expect("removed");
    }

    /// Bytes the window holds itself are the same for every worker.
    #[test]
    fn an_embedded_document_is_the_same_for_every_worker() {
        let mut file = OpenFile::at(PathBuf::from(OWN), Some(b"embedded".as_slice().into()));
        file.for_a_new_worker().expect("held");
        file.for_a_new_worker().expect("held");
        assert!(file.is_the_same_again());
    }

    fn whole(bytes: &FileBytes) -> Vec<u8> {
        bytes.read(0..bytes.len()).to_vec()
    }

    fn is_whole(file: &OpenFile, path: &str, bytes: &[u8]) {
        assert_eq!(file.path(), Path::new(path));
        assert_eq!(Some(file.name()), path.rsplit('/').next());
        assert_eq!(file.handed().map(whole).as_deref(), Some(bytes));
    }

    /// The linked file, offered and sent.
    fn offered(file: &mut OpenFile) {
        file.offer(
            Purpose::RemoteDocument,
            PathBuf::from(LINKED),
            FileBytes::from(b"linked".to_vec()),
        );
        is_whole(file, OWN, b"own");
        file.sent(&a_supply(Some(b"linked")));
    }

    /// The path, the name, the bytes a save is checked against and the password move together, and
    /// at the open.
    #[test]
    fn a_file_offered_becomes_the_windows_when_it_opens() {
        let mut file = a_window();
        file.declined();
        offered(&mut file);
        is_whole(&file, OWN, b"own");
        assert!(file.opened());
        file.answered();
        is_whole(&file, LINKED, b"linked");
        assert!(file.password().is_none());
    }

    #[test]
    fn a_file_nothing_opened_is_spent() {
        let mut file = a_window();
        offered(&mut file);
        assert_eq!(file.answered_about(), Path::new(LINKED));
        file.answered();
        assert_eq!(file.answered_about(), Path::new(OWN));
        assert!(!file.opened(), "a later open is not the offer's");
        is_whole(&file, OWN, b"own");
        assert!(file.is_open());
    }

    /// The events of a command sent before the one that carries the file are not about it.
    #[test]
    fn an_offer_waits_for_its_own_command() {
        let mut file = a_window();
        file.offer(
            Purpose::RemoteDocument,
            PathBuf::from(LINKED),
            FileBytes::from(b"linked".to_vec()),
        );
        file.sent(&Command::Report);
        assert!(!file.opened(), "another command's answer");
        file.answered();
        is_whole(&file, OWN, b"own");
        file.sent(&a_supply(Some(b"linked")));
        assert!(file.opened());
        is_whole(&file, LINKED, b"linked");
    }

    /// The prompt is about the file offered, each attempt sends its bytes, and the password that
    /// opened it comes with it; the window's own stays until then.
    #[test]
    fn a_locked_offer_is_retried_with_its_own_bytes() {
        let mut file = a_window();
        offered(&mut file);
        file.locked();
        file.answered();
        for password in ["wrong", "right"] {
            assert_eq!(file.prompted_for(), "linked.pdf");
            is_whole(&file, OWN, b"own");
            let bytes = file
                .retried(&Secret::from(password.to_owned()))
                .expect("its bytes are held");
            assert_eq!(whole(&bytes), b"linked");
            file.sent(&an_open(bytes));
            if password == "wrong" {
                file.locked();
            } else {
                assert!(file.opened());
            }
            file.answered();
        }
        is_whole(&file, LINKED, b"linked");
        assert_eq!(
            file.password().map(|kept| kept.reveal().to_owned()),
            Some("right".to_owned())
        );
    }

    /// A decline is about the file prompted for: the linked one under its purpose, and the window's
    /// own as nothing the worker holds.
    #[test]
    fn a_prompt_declined_names_the_purpose_of_the_file_it_was_about() {
        let mut file = a_window();
        offered(&mut file);
        file.locked();
        file.answered();
        assert_eq!(file.declined(), Some(Purpose::RemoteDocument));
        assert_eq!(file.prompted_for(), "own.pdf");
        assert_eq!(file.declined(), None);
        is_whole(&file, OWN, b"own");
    }

    /// The window's own file asked for a password: its retry is not an offer, and the password is
    /// lent to the worker that replaces a dead one.
    #[test]
    fn the_windows_own_password_is_kept_with_its_file() {
        let mut file = OpenFile::at(PathBuf::from(OWN), None);
        file.handed_to_a_new_worker(FileBytes::from(b"own".to_vec()));
        file.locked();
        file.answered();
        assert_eq!(file.prompted_for(), "own.pdf");
        let bytes = file
            .retried(&Secret::from("mine".to_owned()))
            .expect("its bytes are held");
        file.sent(&an_open(bytes.clone()));
        assert!(!file.opened());
        file.answered();
        file.handed_to_a_new_worker(bytes);
        assert!(!file.is_open());
        assert_eq!(
            file.password().map(|kept| kept.reveal().to_owned()),
            Some("mine".to_owned())
        );
        offered(&mut file);
        assert!(file.opened());
        assert!(file.password().is_none(), "never another file's");
    }

    /// **The password of a document embedded in the window's is not the window's own** (ADR 10010):
    /// the next worker opens the document around it, with the password that opened it. The prompt
    /// for the embedded one, answered or closed, leaves that as it was.
    #[test]
    fn an_embedded_documents_password_does_not_replace_the_one_around_it() {
        for answered in [true, false] {
            let mut file = OpenFile::at(PathBuf::from(OWN), None);
            file.handed_to_a_new_worker(FileBytes::from(b"own".to_vec()));
            file.locked();
            let bytes = file
                .retried(&Secret::from("the container's".to_owned()))
                .expect("its bytes are held");
            file.sent(&an_open(bytes));
            assert!(!file.opened());
            file.answered();

            file.locked();
            if answered {
                let bytes = file
                    .retried(&Secret::from("the embedded one's".to_owned()))
                    .expect("its bytes are held");
                file.sent(&an_open(bytes));
                assert!(!file.opened());
            } else {
                assert_eq!(file.declined(), None);
            }
            file.answered();
            assert_eq!(
                file.password().map(|kept| kept.reveal().to_owned()),
                Some("the container's".to_owned()),
                "answered {answered}"
            );
        }
    }

    /// A question about going on with the file offered (§12.11.6) keeps the offer until it is
    /// answered: a yes opens it, and a no leaves the window its own.
    #[test]
    fn an_offer_asked_about_waits_for_the_answer() {
        for proceed in [true, false] {
            let mut file = a_window();
            offered(&mut file);
            file.asked_about(Operation::Process);
            file.answered();
            is_whole(&file, OWN, b"own");
            let answer = Command::Answer {
                document: DocumentId(0),
                proceed,
            };
            assert!(file.carries_a_file(&answer));
            file.sent(&answer);
            assert_eq!(file.opened(), proceed);
            file.answered();
            is_whole(
                &file,
                if proceed { LINKED } else { OWN },
                if proceed { b"linked" } else { b"own" },
            );
            assert!(!file.carries_a_file(&answer), "it is answered");
        }
    }

    /// Form data opens nothing, so the command that carries it takes no offer.
    #[test]
    fn form_data_carries_no_file_to_open() {
        let file = a_window();
        assert!(!file.carries_a_file(&Command::Supply {
            purpose: Purpose::ImportData,
            bytes: Some(b"%FDF-1.2".to_vec()),
        }));
        assert!(!file.carries_a_file(&a_supply(None)));
        assert!(file.carries_a_file(&a_supply(Some(b"linked"))));
    }
}
