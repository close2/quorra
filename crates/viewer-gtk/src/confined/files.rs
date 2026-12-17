//! A file the document names — §12.6.4.3's remote go-to, §12.6.4.6's launch, §12.6.4.7's thread in
//! another file, §12.7.8's named page and §12.7.6.4's import — opened by this process under the
//! in-process window's policy, and only its bytes given to the worker (ADR 5190).
//!
//! The worker's viewer asks with `Event::NeedsFile` because it has no filesystem; the confined
//! worker has not even a descriptor to ask with. So the decision is `viewer_host::remote`'s and
//! `viewer_host::policy::importing`'s, the levels are the reader's, the path is
//! `viewer_host::resolve_import`'s rule against the document's own directory, the read is this
//! process's, and the answer crosses as `Command::Supply` — the worker never names a path.
//!
//! **No `Command::Beside`**: a tab here is a worker with one document, so a document a link opens
//! replaces the one it was reached from in that worker, which is what `Command::Beside`'s
//! documentation says a host that never offers a name gets, and the worker's viewer says so out
//! loud where the action asked for a window of its own. The tab then names the file it shows.
//!
//! **A launched file that is not a PDF is handed on from here** (ADR 5302): §12.6.4.6's file is
//! read on this side whatever it is, so `viewer_host::policy::launched` decides at the reader's
//! launched-documents level what this machine's own handler is given, exactly as the in-process
//! window decides it, and the bytes still go to the worker, whose viewer says the link opened
//! nothing in this reader.
//!
//! **Annex O.4's import named by a URL is fetched from here** (ADR 5303): at the reader's
//! submissions level, by `viewer_host::submit::Submitter` on a thread of its own, as the
//! in-process window fetches it, and the answer crosses as `Command::Respond` — the worker has no
//! network and never names a server it reaches.
//!
//! **§O.2.1's `ef` opens the embedded document in a tab of its own** (ADR 5318): the bytes the
//! worker extracted are opened by another worker, as any document in this window is, at the
//! reader's embedded-documents level by `viewer_host::may_open_extracted`, the in-process window's
//! decision. The tab has no file: its bytes are held on this side for its worker and for a restart,
//! and its name is `viewer_host::Named::embedded`'s, beside the holder.
//!
//! **§7.11.4's file comes the other way** (ADR 5301): `Event::Extracted` carries the bytes the
//! files panel's row asked for, and this process writes them beside the document by
//! `viewer_host::saving::extracted`, the in-process window's one writer, under a cleaned name and
//! never over anything. Table 45's `/CheckSum` was checked by the worker's viewer, which holds the
//! decoded stream, and its sentence arrives as `Event::Reported` beside the bytes; checking it
//! again here would compare two numbers the same process sent.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use viewer_core::{Command, Purpose};
use viewer_host::native_window::Asked;

use super::ConfinedWindow;

impl ConfinedWindow {
    /// `Event::NeedsFile`, routed as the in-process window routes it
    /// (`viewer_host::under_remote_documents`): a second PDF under the remote-documents level, any
    /// other file under the import level.
    pub(super) fn needs_file(&mut self, purpose: Purpose, name: &str, beside: bool) {
        if viewer_host::under_remote_documents(purpose) {
            self.remote(purpose, name, beside);
        } else if purpose == Purpose::ImportData && viewer_host::import_is_fetched(name) {
            self.fetch_import(name.to_owned());
        } else {
            self.import(purpose, name);
        }
    }

    /// §7.11.4's bytes, out of the worker: written beside the document as the in-process window
    /// writes them, or not written where `asked` stores nothing (§12.5.6.15's click offers a file
    /// and stores none, ADR 4032). §O.2.1's `ef` naming a PDF opens it in a tab of its own, at the
    /// reader's embedded-documents level (ADR 5318), with what followed `ef` as its own fragment.
    pub(super) fn extracted(
        &mut self,
        asked: viewer_core::Extraction,
        name: &str,
        bytes: Vec<u8>,
        fragment: Option<String>,
    ) {
        if viewer_host::opens_as_document(asked, &bytes) {
            self.unpack(asked, name, bytes, fragment);
            return;
        }
        let directory = self.directory();
        let said = viewer_host::saving::extracted(
            asked,
            directory.as_deref(),
            Some(&self.path),
            name,
            &bytes,
        );
        self.say(&said.unwrap_or_else(|refusal| refusal));
    }

    /// ISO 32000-2 §O.2.1, Table Annex O.3's `ef` row:
    ///
    /// > When used as part of a PDF open parameter, the PDF processor shall open the embedded file
    /// > contained within the EmbeddedFiles name tree identified by name .
    ///
    /// Decided by `viewer_host::may_open_extracted` at the reader's level, as the in-process window
    /// decides it (ADR 1331): opened, opened with the level's warning, asked about, or refused.
    fn unpack(
        &mut self,
        asked: viewer_core::Extraction,
        name: &str,
        bytes: Vec<u8>,
        fragment: Option<String>,
    ) {
        match viewer_host::may_open_extracted(asked, name, self.confining.embedded_documents) {
            viewer_host::Unpacking::Open => self.open_embedded(name, bytes, fragment, None),
            viewer_host::Unpacking::Warn(warning) => {
                self.open_embedded(name, bytes, fragment, Some(&warning));
            }
            viewer_host::Unpacking::Refuse(why) => self.say(&why),
            viewer_host::Unpacking::Ask(question) => {
                let me = self.me.clone();
                let name = name.to_owned();
                // A cell, so the one answer the dialogue gives moves the bytes out rather than
                // copying the document.
                let held = std::cell::Cell::new(Some((bytes, fragment)));
                crate::host::question_window(
                    &self.window,
                    viewer_host::Subject::Embedded.title(),
                    &question,
                    Rc::new(move |proceed| {
                        let Some(this) = me.upgrade() else {
                            return;
                        };
                        let mut this = this.borrow_mut();
                        match held.take() {
                            Some((bytes, fragment)) if proceed => {
                                this.open_embedded(&name, bytes, fragment, None);
                            }
                            _ => this.say(&viewer_host::embedded_declined(&name)),
                        }
                    }),
                );
            }
        }
    }

    /// Opens the embedded document in front, in a worker and a tab of its own, from an idle: this
    /// runs inside the exchange that brought the bytes, with this document borrowed, and the
    /// strip's switch to the new tab hands the device over from it.
    fn open_embedded(
        &mut self,
        name: &str,
        bytes: Vec<u8>,
        fragment: Option<String>,
        warning: Option<&viewer_host::Warning>,
    ) {
        let said = viewer_host::Said::with(
            viewer_host::opening_embedded(name, fragment.as_deref()),
            warning,
        );
        self.tell(&said);
        let directory = self.directory();
        let named = viewer_host::Named::embedded(directory.as_deref(), name, fragment);
        let bytes: std::sync::Arc<[u8]> = bytes.into();
        let strip = Rc::downgrade(&self.strip);
        gtk4::glib::idle_add_local_once(move || {
            if let Some(strip) = strip.upgrade()
                && !strip.closed.get()
            {
                let _ = strip.open_held(&named, Some(bytes), false);
            }
        });
    }

    /// The directory a name the document wrote is resolved against: the document's own.
    fn directory(&self) -> Option<PathBuf> {
        self.path.parent().map(Path::to_path_buf)
    }

    /// §12.6.4.3's, §12.6.4.6's, §12.6.4.7's or §12.7.8's second file, at the reader's
    /// remote-documents level.
    fn remote(&mut self, purpose: Purpose, name: &str, beside: bool) {
        let directory = self.directory();
        match viewer_host::remote(
            directory.as_deref(),
            name,
            self.confining.remote_documents,
            purpose,
            beside,
        ) {
            viewer_host::Remote::Supply { path, note } => {
                self.supply_remote(purpose, name, &path, note.as_ref());
            }
            viewer_host::Remote::Ask { path, question } => {
                let me = self.me.clone();
                let asked = Asked::RemoteDocument {
                    purpose,
                    name: name.to_owned(),
                    path: path.clone(),
                };
                let name = name.to_owned();
                crate::host::question_window(
                    &self.window,
                    asked.subject().title(),
                    &question,
                    Rc::new(move |proceed| {
                        let Some(this) = me.upgrade() else {
                            return;
                        };
                        let mut this = this.borrow_mut();
                        if proceed {
                            this.supply_remote(purpose, &name, &path, None);
                        } else {
                            this.say(&viewer_host::remote_declined(purpose, &name));
                            this.dispatch(Command::Supply {
                                purpose,
                                bytes: None,
                            });
                        }
                    }),
                );
            }
            viewer_host::Remote::Refuse(why) => {
                self.say(&why);
                self.dispatch(Command::Supply {
                    purpose,
                    bytes: None,
                });
            }
        }
    }

    /// Reads the file the decision named and gives the worker its bytes; a file that cannot be
    /// read is said and supplied as nothing, so the worker's viewer says the action declined.
    fn supply_remote(
        &mut self,
        purpose: Purpose,
        name: &str,
        path: &Path,
        note: Option<&viewer_host::Warning>,
    ) {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => Some(bytes),
            Err(error) => {
                self.say(&viewer_host::remote_note(
                    purpose,
                    name,
                    Some(&format!("cannot read {}: {error}", path.display())),
                ));
                None
            }
        };
        if let Some(read) = bytes.as_deref() {
            if let Some(note) = note {
                self.say(note.told());
            }
            // A launched file that is not a PDF opens nothing in the worker; what becomes of it is
            // decided here.
            let elsewhere =
                purpose == Purpose::LaunchDocument && self.launched_elsewhere(name, path, read);
            // Every other purpose but §12.7.8's named page puts the second file in front, in place
            // of the one the action was in; the named page draws into the document being read.
            if !elsewhere && purpose != Purpose::NamedPage {
                self.replacing = Some(path.to_owned());
            }
        }
        self.dispatch(Command::Supply { purpose, bytes });
    }

    /// §12.6.4.6's launched file once read: where it is not a PDF, what the reader's level does
    /// with it — a program started never, a document handed to this machine's own handler or
    /// not — by the in-process window's decision (ADR 2171, ADR 5302). Whether it was not a PDF,
    /// which the worker's viewer opens itself.
    fn launched_elsewhere(&mut self, name: &str, path: &Path, read: &[u8]) -> bool {
        match viewer_host::policy::launched(path, name, read, self.confining.launched_documents) {
            None => return false,
            Some(viewer_host::Launched::Program(said) | viewer_host::Launched::Refuse(said)) => {
                self.say(&said);
            }
            Some(viewer_host::Launched::Hand { warning }) => {
                self.hand_launched_over(name, path, warning.as_ref());
            }
            Some(viewer_host::Launched::Ask(question)) => {
                let me = self.me.clone();
                let asked = Asked::LaunchedDocument {
                    name: name.to_owned(),
                    path: path.to_owned(),
                };
                let (name, path) = (name.to_owned(), path.to_owned());
                crate::host::question_window(
                    &self.window,
                    asked.subject().title(),
                    &question,
                    Rc::new(move |proceed| {
                        let Some(this) = me.upgrade() else {
                            return;
                        };
                        let mut this = this.borrow_mut();
                        if proceed {
                            this.hand_launched_over(&name, &path, None);
                        } else {
                            this.say(&viewer_host::remote_declined(
                                Purpose::LaunchDocument,
                                &name,
                            ));
                        }
                    }),
                );
            }
        }
        true
    }

    /// Hands §12.6.4.6's launched document to this machine's own handler and says so, with the
    /// level's warning where it gave one, or says why it could not be (ADR 2171).
    fn hand_launched_over(
        &mut self,
        name: &str,
        path: &Path,
        warning: Option<&viewer_host::Warning>,
    ) {
        match viewer_host::policy::hand_over(path) {
            Ok(()) => {
                let said = viewer_host::Said::with(viewer_host::policy::handed(name), warning);
                self.tell(&said);
            }
            Err(error) => self.say(&format!(
                "Launch: {name} could not be handed over — {error}"
            )),
        }
    }

    /// Annex O.4's `fdf` naming an absolute URI, at the reader's submissions level, by the
    /// in-process window's decision (ADR 1527, ADR 5303): a refusal is said and supplied as nothing,
    /// so the worker's viewer says the import declined.
    fn fetch_import(&mut self, url: String) {
        match viewer_host::may_fetch_import(&url, self.confining.submissions) {
            viewer_host::Sending::Send => self.start_fetch(url, None),
            viewer_host::Sending::Warn(note) => self.start_fetch(url, Some(note)),
            viewer_host::Sending::Ask(words) => {
                let me = self.me.clone();
                let asked = Asked::Fetch {
                    document: super::DOCUMENT,
                    url: url.clone(),
                };
                crate::host::question_window(
                    &self.window,
                    asked.subject().title(),
                    &words,
                    Rc::new(move |proceed| {
                        let Some(this) = me.upgrade() else {
                            return;
                        };
                        let mut this = this.borrow_mut();
                        if proceed {
                            this.start_fetch(url.clone(), None);
                        } else {
                            this.say(&viewer_host::fetch_note(
                                &url,
                                Some(&format!(
                                    "you answered \"{}\"",
                                    viewer_host::restriction::DO_NOT
                                )),
                            ));
                            this.dispatch(Command::Supply {
                                purpose: Purpose::ImportData,
                                bytes: None,
                            });
                        }
                    }),
                );
            }
            viewer_host::Sending::Refuse(why) => {
                self.say(&viewer_host::fetch_note(&url, Some(&why)));
                self.dispatch(Command::Supply {
                    purpose: Purpose::ImportData,
                    bytes: None,
                });
            }
        }
    }

    /// Puts the GET on a `fetch-import` thread of its own, whose answer wakes this window as the
    /// courier's does; a thread that could not start is said and supplied as nothing.
    fn start_fetch(&mut self, url: String, warned: Option<viewer_host::Warning>) {
        self.say(&viewer_host::fetch_note(&url, None));
        let fetches = self
            .fetches
            .get_or_insert_with(viewer_host::submit::Submitter::new);
        if let Err(sentence) =
            fetches.fetch(super::DOCUMENT, url, warned, Some(Box::new(super::wake)))
        {
            self.say(&sentence);
            self.dispatch(Command::Supply {
                purpose: Purpose::ImportData,
                bytes: None,
            });
        }
    }

    /// Every fetched import that has arrived: its answers given to the worker's viewer as
    /// `Command::Respond`, which imports them as the in-process viewer imports a fetch, or the
    /// sentence saying why there are none.
    pub(super) fn take_the_fetches(&mut self) {
        let Some(fetches) = self.fetches.as_mut() else {
            return;
        };
        for returned in fetches.collect() {
            let url = returned.url.clone();
            match returned.reply() {
                viewer_host::submit::Reply::Import {
                    answers,
                    format,
                    bytes,
                    note,
                } => {
                    self.tell(&note);
                    self.dispatch(Command::Respond {
                        document: super::DOCUMENT,
                        answers,
                        source: url,
                        format,
                        bytes,
                    });
                }
                // `viewer_host::submit::fetched` answers an import with form data or a sentence, so
                // a document is a request this window never makes; said, should one arrive.
                viewer_host::submit::Reply::Document { note, .. }
                | viewer_host::submit::Reply::Say(note) => self.tell(&note),
                viewer_host::submit::Reply::Ask(unreached) => {
                    let words = unreached.question();
                    let me = self.me.clone();
                    crate::host::question_window(
                        &self.window,
                        Asked::Reach {
                            unreached: unreached.clone(),
                        }
                        .subject()
                        .title(),
                        &words,
                        Rc::new(move |proceed| {
                            let Some(this) = me.upgrade() else {
                                return;
                            };
                            let mut this = this.borrow_mut();
                            this.reach_answered((*unreached).clone(), proceed);
                        }),
                    );
                }
            }
        }
    }

    /// The question about a reserved address answered, as the in-process window answers it: a
    /// yes fetches again from the addresses it named, a no says so (`doc/questions/A1755`).
    fn reach_answered(&mut self, unreached: viewer_host::submit::Unreached, proceed: bool) {
        if !proceed {
            let said = unreached.declined(&format!(
                "you answered \"{}\"",
                viewer_host::restriction::DO_NOT
            ));
            self.tell(&said);
            return;
        }
        let fetches = self
            .fetches
            .get_or_insert_with(viewer_host::submit::Submitter::new);
        if let Err(sentence) = fetches.resend(unreached, Some(Box::new(super::wake))) {
            self.say(&sentence);
        }
    }

    /// §12.7.6.4's file beside the document, at the reader's import level, under
    /// `viewer_host::read_import`'s rule at every level (ADR 3991).
    fn import(&mut self, purpose: Purpose, name: &str) {
        match viewer_host::policy::importing(purpose, name, self.confining.import_data) {
            viewer_host::policy::Importing::Read(warned) => {
                if let Some(warned) = warned {
                    self.say(&warned);
                }
                self.read_and_supply(purpose, name);
            }
            viewer_host::policy::Importing::Ask(question) => {
                let me = self.me.clone();
                let asked = Asked::Import {
                    purpose,
                    name: name.to_owned(),
                };
                let name = name.to_owned();
                crate::host::question_window(
                    &self.window,
                    asked.subject().title(),
                    &question,
                    Rc::new(move |proceed| {
                        let Some(this) = me.upgrade() else {
                            return;
                        };
                        let mut this = this.borrow_mut();
                        if proceed {
                            this.read_and_supply(purpose, &name);
                        } else {
                            this.say(&viewer_host::policy::import_declined(&name));
                            this.dispatch(Command::Supply {
                                purpose,
                                bytes: None,
                            });
                        }
                    }),
                );
            }
            viewer_host::policy::Importing::Refuse(why) => {
                self.say(&why);
                self.dispatch(Command::Supply {
                    purpose,
                    bytes: None,
                });
            }
        }
    }

    /// Reads §12.7.6.4's file and supplies it, or says why not and supplies nothing.
    fn read_and_supply(&mut self, purpose: Purpose, name: &str) {
        let directory = self.directory();
        let bytes = match viewer_host::read_import(directory.as_deref(), name) {
            Ok(bytes) => Some(bytes),
            Err(why) => {
                self.say(&viewer_host::supply_note(purpose, &why.to_string()));
                None
            }
        };
        self.dispatch(Command::Supply { purpose, bytes });
    }

    /// The document a remote go-to supplied is open in the worker: the tab names it, and a save
    /// or a restart reads it (ADR 5190).
    pub(super) fn replaced(&mut self) {
        let Some(path) = self.replacing.take() else {
            return;
        };
        self.name = super::shown_name(&path);
        self.path = path;
        // The file the link named replaces the embedded bytes this tab was opened from.
        self.embedded = None;
        self.retitle();
    }
}
