//! `CLAUDE.md`'s *ask* level in this window: §12.6.4.8's link, §12.6.4.3's file a document names,
//! §12.7.6.2's form sent to a server and an import fetched from one, put on a card the window draws
//! and answered by two keys (ADRs 2040, 2076).
//!
//! **The policy is `viewer_host`'s, and nothing here decides it.** [`viewer_host::link`] and
//! [`viewer_host::remote`] take the level and answer with a sentence to say, a file to supply or a
//! question to put, exactly as they answer the three windows that hold the viewer in process; what
//! is this window's is where the question goes — the flagship's [`viewer_ui::chrome::QuestionCard`],
//! over whatever the screen holds — and which key is the answer. Both acts are this side's: the
//! handler a link is given to runs out here, and the file a document named is read out here and
//! crosses to the worker as bytes inside `Command::SupplyFor`, which the confinement then parses as it
//! parses the document it was started with. The offer of a whole copy in place of a save (ADR 10331)
//! stands on the same card, and its bytes are written out here. A form is sent from out here too, and what the server
//! answered crosses inside `Command::Respond` for the same reason (`sending`).

use std::path::{Path, PathBuf};

use pdf_model::submission::Submission;
use viewer_core::{Command, CopyProtection, DocumentId, Event, Purpose, QuestionNumber, Wanted};
use viewer_host::question_queue::{ALREADY_ASKED, Kind, NOW_STOPPED, STOPPED, Turn};
use viewer_ui::chrome::Chrome;
use winit::keyboard::{Key, NamedKey};

use crate::Host;

/// What the card is asking about, held until a key answers it.
#[derive(Debug)]
pub(crate) enum Asked {
    /// §12.6.4.8's URI, resolved against the document's location.
    Link {
        /// The URI as `viewer_host::resolve_uri` left it.
        uri: String,
    },
    /// §12.6.4.3's file, or one of the three other purposes `viewer_host::under_remote_documents`
    /// puts under the same level.
    Remote {
        /// The request the worker's viewer is holding, which the answer goes back to.
        wanted: Wanted,
        /// The file as the document named it, for the sentence a decline prints.
        name: String,
        /// Where `viewer_host::resolve_import` put it, which is what would be read.
        path: PathBuf,
    },
    /// §12.7.6.2's request, composed by the worker, which a `yes` sends (ADR 2076).
    Submit {
        /// The document whose form it is, which the answer is imported into.
        document: DocumentId,
        /// The request, boxed for `Event::Submit`'s reason: the body travels with it.
        submission: Box<Submission>,
    },
    /// §12.6.4.6's launched document that is not a PDF, which a `yes` hands to this machine's own
    /// handler (ADR 2171).
    Launched {
        /// The file as the document named it, for the sentence either answer prints.
        name: String,
        /// Where `viewer_host::resolve_import` put it, which is what would be handed over.
        path: PathBuf,
    },
    /// Clause 13's media file, which a `yes` hands to this machine's player (ADR 3201).
    Media {
        /// The document's label, for the sentence either answer prints.
        document: String,
        /// What would be handed over, boxed because a clip's play parameters and window make it
        /// the largest thing a question holds by far.
        handed: Box<viewer_host::Handed>,
    },
    /// A request whose host resolved to an address on this machine or its network, which a `yes`
    /// sends again to those addresses (`doc/questions/A1755`, ADR 4436).
    Reach {
        /// The request, and the addresses the question names.
        unreached: Box<viewer_host::submit::Unreached>,
    },
    /// Table Annex O.4's `fdf`, or §12.7.6.4's file, named by an absolute URI, which a `yes`
    /// fetches (ADR 2076).
    Fetch {
        /// The request the worker's viewer is holding, which the data is imported for.
        wanted: Wanted,
        /// The URI, as the document named it.
        url: String,
    },
    /// A document's restriction at `ask`: one of the operations `--restrictions=` set to ask
    /// before it is performed, held by the worker until [`Command::Answer`] (ADR 3042).
    Restricted {
        /// The document whose restriction is asked about.
        document: DocumentId,
        /// The operation held.
        operation: pdf_model::restriction::Operation,
        /// Which of the viewer's questions it is.
        number: QuestionNumber,
    },
    /// The whole copy offered in place of a save the file cannot take, which a `yes` has the worker
    /// write (ADRs 4219, 10331).
    FreshCopy {
        /// The document the offer named, which the copy is of whichever is asked about later.
        document: DocumentId,
    },
    /// Where saves go, which nobody has said yet: a `yes` is into the file (ADR 11288).
    WhereToSave,
    /// What becomes of the changes an earlier sitting left unsaved, and whether this one's are written
    /// down (ADR 11293).
    LeftUnsaved(
        viewer_host::left_unsaved::Asks,
        viewer_host::restriction::Answers,
    ),
    /// §7.6.4.1's first prompt for a file, which has a card of its own: here only while it waits behind
    /// [`Self::GoOn`] (ADR 10706).
    Prompt {
        /// Which attempt the prompt is.
        attempt: u32,
        /// Of how many.
        of: u32,
    },
    /// Whether the document may go on asking, after three questions in a row (ADR 10445).
    GoOn {
        /// The question that waits for the answer, and is put on a yes.
        next: Box<(Asked, viewer_host::Question)>,
    },
}

impl Asked {
    /// What the two keys do about it.
    const fn answers(&self) -> viewer_host::restriction::Answers {
        match self {
            Self::WhereToSave => viewer_host::keeping::ANSWERS,
            Self::LeftUnsaved(_, answers) => *answers,
            _ => viewer_host::restriction::Answers::GO_AHEAD_OR_NOT,
        }
    }

    /// Whether the question goes with the file in this window, `event` having taken that file away.
    /// The processing §12.11.6 asks about is another file's, which has not opened; and a link and a
    /// composed request outlive a close, as `viewer_host::native_window::Asked::lost_its_asker`
    /// states it.
    fn goes_with_the_file(&self, event: &Event) -> bool {
        match self {
            Self::Restricted { operation, .. } => {
                !matches!(operation, pdf_model::restriction::Operation::Process)
            }
            Self::Link { .. } | Self::Submit { .. } | Self::Reach { .. } => {
                !matches!(event, Event::Closed(_))
            }
            Self::Remote { .. }
            | Self::Launched { .. }
            | Self::Media { .. }
            | Self::Fetch { .. }
            | Self::WhereToSave
            | Self::LeftUnsaved(..)
            | Self::FreshCopy { .. } => true,
            // The prompt's own card stays up too: it is about the file that was to come.
            Self::Prompt { .. } => false,
            Self::GoOn { next } => next.0.goes_with_the_file(event),
        }
    }
}

impl Host {
    /// Follows `event`: where the file in this window has gone — another in its place, or the worker
    /// started afresh — the card asking about it comes down and is said withdrawn, so that no key
    /// answers for a file the person is no longer looking at; and what is on the wire for it is
    /// imported into no other (ADR 9837).
    pub(crate) fn follow_the_file(&mut self, event: &Event) {
        let Some(document) = self.files.follow(event) else {
            return;
        };
        self.submitter.file_gone(document);
        if self
            .asked
            .as_ref()
            .is_some_and(|asked| asked.goes_with_the_file(event))
        {
            self.take_down_the_card();
        }
    }

    /// Takes down the card of a question nobody can answer any more, and says so.
    pub(crate) fn take_down_the_card(&mut self) {
        if self.asked.take().is_some() {
            viewer_host::say!("note: {}", viewer_host::asker::withdrawn(1));
            self.question.answered();
            self.card_changed();
        }
    }

    /// §12.6.4.8's URI, under the level this window was started at (ADRs 1155, 2040).
    pub(crate) fn open_uri(&mut self, uri: &str) {
        let uri = viewer_host::resolve_uri(Some(self.file.path()), uri);
        match viewer_host::link(&uri, self.links) {
            viewer_host::Link::Say(note) => viewer_host::say!("{note}"),
            viewer_host::Link::Ask(words) => self.put_the_question(Asked::Link { uri }, &words),
        }
    }

    /// A file a document named under [`viewer_host::RemoteDocuments`]' level (ADRs 1227, 2040).
    ///
    /// **Asked as a file that opens in place**, whatever Table 203's `/NewWindow` said: this window
    /// holds one document and reserves no name for a second, so the worker's viewer replaces the one
    /// showing and says so itself (ADR 1263), and the question says the same before it happens.
    pub(crate) fn needs_remote(&mut self, wanted: Wanted, name: &str) {
        let purpose = wanted.purpose;
        match viewer_host::remote(
            self.file.path().parent(),
            name,
            self.remote_documents,
            purpose,
            false,
        ) {
            viewer_host::Remote::Supply { path, note } => {
                self.supply_remote(wanted, name, path, note.as_ref());
            }
            viewer_host::Remote::Ask { path, question } => self.put_the_question(
                Asked::Remote {
                    wanted,
                    name: name.to_owned(),
                    path,
                },
                &question,
            ),
            viewer_host::Remote::Refuse(why) => {
                viewer_host::say!("note: {why}");
                self.dispatch(wanted.supplied(None));
            }
        }
    }

    /// Puts the question on the card, which then has the keyboard.
    ///
    /// The faces are loaded here the first time a card needs them, as the password card's are, so a
    /// document that asks nothing costs the launch no chrome (principle 2). **One question stands at
    /// a time**: a second that arrives while one is up is declined out loud rather than put over it,
    /// because a person answering a card is answering the words they read.
    pub(crate) fn put_the_question(&mut self, asked: Asked, words: &viewer_host::Question) {
        if self.chrome.is_none() {
            match Chrome::new() {
                Ok(chrome) => self.chrome = Some(chrome),
                Err(said) => {
                    // A build whose compiled-in faces will not parse cannot draw the card;
                    // declining by name is what is left (trap 5).
                    self.decline(
                        asked,
                        &format!("this build cannot draw the question ({said})"),
                    );
                    return;
                }
            }
        }
        if self.asked.is_some() {
            self.decline(asked, ALREADY_ASKED);
            return;
        }
        match self.in_a_row.next(Kind::Question) {
            Turn::Put => self.put_on_the_card(asked, words),
            Turn::Stopped => self.decline(asked, STOPPED),
            Turn::AskFirst => {
                let may_it = viewer_host::question_queue::may_go_on(&self.name());
                let next = Box::new((asked, words.clone()));
                self.put_on_the_card(Asked::GoOn { next }, &may_it);
            }
        }
    }

    /// Puts the question on the card, which is free.
    fn put_on_the_card(&mut self, asked: Asked, words: &viewer_host::Question) {
        let answers = asked.answers();
        self.asked = Some(asked);
        self.question.ask_with(
            &viewer_host::question_queue::in_sight(words.clone()),
            answers,
        );
        self.cards.put_up();
        self.card_changed();
    }

    /// A question that was never put, said with the reason and answered as a `no`.
    fn decline(&mut self, asked: Asked, why: &str) {
        match asked {
            Asked::Link { uri } => viewer_host::say!("{}", viewer_host::uri_note(&uri, Some(why))),
            Asked::Remote { wanted, name, .. } => {
                viewer_host::say!(
                    "note: {}",
                    viewer_host::remote_note(wanted.purpose, &name, Some(why))
                );
                self.dispatch(wanted.supplied(None));
            }
            // A submit not sent is a cancelled one, whose `postSubmit` the form still runs
            // (XFA 3.3 page 389, ADR 2764).
            Asked::Submit {
                document,
                submission,
            } => {
                viewer_host::say!(
                    "{}",
                    viewer_host::policy::submission_note(&submission, Some(why))
                );
                self.dispatch(Command::Unanswered { document });
            }
            Asked::Reach { unreached } => {
                viewer_host::say!("{}", unreached.declined(why));
                if let Some(command) = unreached.ended() {
                    self.dispatch(command);
                }
            }
            Asked::Fetch { wanted, url } => {
                viewer_host::say!("{}", viewer_host::fetch_note(&url, Some(why)));
                self.dispatch(wanted.supplied(None));
            }
            Asked::Launched { name, .. } => viewer_host::say!(
                "note: {}",
                viewer_host::remote_note(Purpose::LaunchDocument, &name, Some(why))
            ),
            Asked::Media { document, handed } => viewer_host::say!(
                "note: {}",
                viewer_host::policy::media_note(&document, &handed.describe(), why)
            ),
            Asked::Restricted {
                document,
                operation,
                number,
            } => {
                viewer_host::say!("note: {} ({why})", viewer_host::declined(operation));
                let answer = Command::Answer {
                    document,
                    proceed: false,
                };
                self.dispatch(answer.in_answer_to(number));
            }
            Asked::FreshCopy { .. } => viewer_host::say!(
                "note: no copy was offered — {why}; your changes are still unsaved, and the next \
                 save offers it again"
            ),
            Asked::LeftUnsaved(..) => viewer_host::say!(
                "note: nothing was done with the changes that are not saved — {why}"
            ),
            Asked::WhereToSave => viewer_host::say!("note: nothing was saved — {why}; save again"),
            Asked::Prompt { .. } => self.the_prompt_is_not_put(why),
            Asked::GoOn { next } => self.decline(next.0, why),
        }
    }

    /// A key press while the question has the keyboard: Enter goes ahead, Escape does not.
    ///
    /// Every key is taken, for the password card's reason: the card is modal, and Escape is the
    /// question's `no` rather than [`Host::abort`], because what the person is declining is the act
    /// and not the worker. The two keys are named on the card itself (ADR 1145).
    pub(crate) fn question_key(&mut self, key: &Key<&str>) {
        match key {
            Key::Named(NamedKey::Enter) => self.question_answered(true),
            Key::Named(NamedKey::Escape) => self.question_answered(false),
            _ => {}
        }
    }

    /// §7.6.4.1's prompt in its turn, counted among the questions the document has put in a row: a worker
    /// that meets each declined prompt with the next would otherwise hold every key of the window
    /// (ADR 10706). A password asked for again is the answer to the person, and has an end of its own.
    pub(crate) fn put_the_prompt(&mut self, attempt: u32, of: u32) {
        let turn = if attempt > 1 {
            Turn::Put
        } else {
            self.in_a_row.next(Kind::Password)
        };
        match turn {
            Turn::Put => {
                self.cards.put_up();
                self.password.ask(viewer_host::password::prompt(
                    self.file.prompted_for(),
                    attempt,
                    of,
                ));
                self.card_changed();
            }
            Turn::Stopped => self.the_prompt_is_not_put(STOPPED),
            // The question that is up is not taken from the person who reads it.
            Turn::AskFirst if self.asked.is_some() => self.the_prompt_is_not_put(ALREADY_ASKED),
            Turn::AskFirst => {
                let may_it = viewer_host::question_queue::may_go_on(&self.name());
                let next = Box::new((Asked::Prompt { attempt, of }, may_it.clone()));
                self.put_on_the_card(Asked::GoOn { next }, &may_it);
            }
        }
    }

    /// Whether a prompt is up, or waits behind the question whether the document may go on.
    pub(crate) fn a_prompt_stands(&self) -> bool {
        self.password.shown
            || matches!(&self.asked, Some(Asked::GoOn { next }) if matches!(next.0, Asked::Prompt { .. }))
    }

    /// The prompt is answered as if it had been cancelled, and `why` is said.
    pub(crate) fn the_prompt_is_not_put(&mut self, why: &str) {
        viewer_host::say!("note: {why}");
        if self.decline_the_prompted() {
            return;
        }
        self.heading = format!("{} — {why}", self.name());
        self.retitle();
    }

    /// The card was answered: the act carried out, or the sentence saying it was not.
    fn question_answered(&mut self, proceed: bool) {
        self.question.answered();
        self.card_changed();
        let Some(asked) = self.asked.take() else {
            return;
        };
        match asked {
            Asked::Link { uri } => viewer_host::say!("{}", viewer_host::answered(&uri, proceed)),
            Asked::Remote { wanted, name, path } if proceed => {
                self.supply_remote(wanted, &name, path, None);
            }
            Asked::Remote { wanted, name, .. } => {
                viewer_host::say!(
                    "note: {}",
                    viewer_host::remote_declined(wanted.purpose, &name)
                );
                self.dispatch(wanted.supplied(None));
            }
            Asked::Submit {
                document,
                submission,
            } if proceed => self.send_form(document, *submission, None),
            Asked::Submit {
                document,
                submission,
            } => {
                viewer_host::say!(
                    "{}",
                    viewer_host::policy::submission_note(&submission, Some(&you_did_not()))
                );
                self.dispatch(Command::Unanswered { document });
            }
            Asked::Reach { unreached } if proceed => self.resend(*unreached),
            Asked::Reach { unreached } => {
                viewer_host::say!("{}", unreached.declined(&you_did_not()));
                if let Some(command) = unreached.ended() {
                    self.dispatch(command);
                }
            }
            Asked::Fetch { wanted, url } if proceed => {
                self.start_fetch(wanted, url, None);
            }
            Asked::Fetch { wanted, url } => {
                viewer_host::say!("{}", viewer_host::fetch_note(&url, Some(&you_did_not())));
                self.dispatch(wanted.supplied(None));
            }
            Asked::Launched { name, path } if proceed => {
                hand_over(&name, &path, &viewer_host::policy::handed(&name));
            }
            Asked::Launched { name, .. } => viewer_host::say!(
                "note: {}",
                viewer_host::remote_declined(Purpose::LaunchDocument, &name)
            ),
            Asked::Media { document, handed } if proceed => {
                viewer_host::say!(
                    "note: {}",
                    viewer_host::hand_over_media(&document, &handed, None)
                );
            }
            Asked::Media { document, handed } => viewer_host::say!(
                "note: {}",
                viewer_host::policy::media_declined(&document, &handed)
            ),
            Asked::Restricted {
                document,
                operation,
                number,
            } => {
                if !proceed {
                    viewer_host::say!("note: {}", viewer_host::declined(operation));
                }
                self.dispatch(Command::Answer { document, proceed }.in_answer_to(number));
            }
            Asked::LeftUnsaved(asks, _) => self.left_unsaved_answered(asks, proceed),
            Asked::WhereToSave => self.where_to_save_answered(proceed),
            Asked::FreshCopy { document } if proceed => {
                self.dispatch(Command::SaveFreshCopy {
                    document,
                    protection: CopyProtection::Carried,
                });
            }
            Asked::FreshCopy { .. } => {
                viewer_host::say!("note: no copy was written, and your changes are still unsaved");
            }
            // Never on this card by itself.
            Asked::Prompt { attempt, of } if proceed => self.put_the_prompt(attempt, of),
            Asked::Prompt { .. } => self.the_prompt_is_not_put(viewer_host::password::CANCELLED),
            Asked::GoOn { next } => {
                self.in_a_row.answered(proceed);
                let (asked, words) = *next;
                if proceed {
                    if let Asked::Prompt { attempt, of } = asked {
                        self.put_the_prompt(attempt, of);
                    } else {
                        self.put_the_question(asked, &words);
                    }
                } else {
                    self.decline(asked, STOPPED);
                    viewer_host::say!("note: {NOW_STOPPED}");
                }
            }
        }
    }

    /// A media clip the worker judged viable and handed this window, under `--media-files=`:
    /// handed to this machine's player through the desktop portal by this unconfined side, put to
    /// the person, or declined — the worker's system calls are not touched (ADR 3201).
    pub(super) fn media(&mut self, content_type: Option<&str>, media: viewer_core::Media) {
        let label = self.name();
        match viewer_host::handing(
            &label,
            self.file.path().parent(),
            content_type,
            media,
            self.media_files,
            viewer_host::policy::DESKTOP_PORTAL,
        ) {
            viewer_host::Handing::Hand { handed, note } => viewer_host::say!(
                "note: {}",
                viewer_host::hand_over_media(&label, &handed, note.as_ref())
            ),
            viewer_host::Handing::Ask { handed, question } => self.put_the_question(
                Asked::Media {
                    document: label,
                    handed: Box::new(handed),
                },
                &question,
            ),
            viewer_host::Handing::Refuse(said) => viewer_host::say!("note: {said}"),
        }
    }

    /// §12.6.4.6's launched file once read: where it is not a PDF, what `--launched-documents=`
    /// does with it — a program started never, a document handed over or not (ADR 2171). The bytes
    /// still cross to the worker, whose sentence says the link opened nothing in this reader.
    fn launched_elsewhere(&mut self, name: &str, path: &Path, read: &[u8]) {
        match viewer_host::policy::launched(
            path,
            name,
            read,
            self.launched_documents,
            viewer_host::URI_HANDLER,
        ) {
            None => {}
            Some(viewer_host::Launched::Program(said) | viewer_host::Launched::Refuse(said)) => {
                viewer_host::say!("note: {said}");
            }
            Some(viewer_host::Launched::Hand { warning }) => hand_over(
                name,
                path,
                &viewer_host::Said::with(viewer_host::policy::handed(name), warning.as_ref())
                    .into_words(),
            ),
            Some(viewer_host::Launched::Ask(question)) => self.put_the_question(
                Asked::Launched {
                    name: name.to_owned(),
                    path: path.to_owned(),
                },
                &question,
            ),
        }
    }

    /// Reads a file a document named and hands it to the worker, or says why it could not.
    ///
    /// Read rather than opened as a descriptor because `Command::SupplyFor` carries bytes; this side
    /// reads them and never parses one, and the worker opens them under its own limits (ADR 1358).
    /// `note` is what [`viewer_host::RemoteDocuments::Warn`] adds, said once the file was read.
    fn supply_remote(
        &mut self,
        wanted: Wanted,
        name: &str,
        path: PathBuf,
        note: Option<&viewer_host::Warning>,
    ) {
        let purpose = wanted.purpose;
        let bytes = match viewer_host::policy::read_linked(purpose, &path) {
            Ok((file, bytes)) => {
                if let Some(note) = note {
                    viewer_host::say!("note: {note}");
                }
                if purpose == Purpose::LaunchDocument {
                    self.launched_elsewhere(name, &path, &bytes);
                }
                self.file.offer(purpose, path, file);
                Some(bytes)
            }
            Err(error) => {
                viewer_host::say!(
                    "note: {}",
                    viewer_host::remote_note(purpose, name, Some(&error.to_string()))
                );
                None
            }
        };
        self.dispatch(wanted.supplied(bytes));
    }

    /// The prompt was cancelled or ran out of attempts. Whether it was about a file a document
    /// named: the worker is still holding that file for the password, and `Command::Supply` with
    /// no bytes under the purpose it was supplied for is what ends the hold (ADR 1345).
    pub(crate) fn decline_the_prompted(&mut self) -> bool {
        let Some(purpose) = self.file.declined() else {
            return false;
        };
        // The next prompt is about another file, whose attempts start from nothing.
        self.asking = viewer_host::Asking::new();
        self.dispatch(Command::Supply {
            purpose,
            bytes: None,
        });
        true
    }
}

/// The reason a `no` on the card gives, in the words the other three windows say it in.
fn you_did_not() -> String {
    format!("you answered \"{}\"", viewer_host::restriction::DO_NOT)
}

/// Hands `path` to this machine's own handler, printing `said` once it is started and the reason
/// where it could not be (ADR 2171).
fn hand_over(name: &str, path: &Path, said: &str) {
    match viewer_host::policy::hand_over(path) {
        Ok(()) => viewer_host::say!("note: {said}"),
        Err(error) => viewer_host::say!(
            "note: {}",
            viewer_host::policy::not_handed(name, &error.to_string())
        ),
    }
}
