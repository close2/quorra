//! What a document asks of this machine, carried out under the levels the window holds, and the one
//! question a person answers at `CLAUDE.md`'s *ask* level (ADRs 1155, 1227, 1291, 1331, 1527, 1616,
//! 1738, 2171; written once for the three windows by ADR 2105).
//!
//! **Every decision here was already this crate's** — `may_submit`, `link`, `remote`,
//! `may_open_extracted` and the rest say whether an act happens and in what words. What this module
//! adds is the carrying-out of the answer: the act, the sentence on the status line, and the
//! question put to the person as an [`Asked`]. `viewer-gtk`, `viewer-qt` and `viewer-ffi`'s
//! `quorra_window` each held that carrying-out beside their own dialogue, line for line, and the
//! third copy is where this crate takes a rule (`doc/todo/30`, habit 131).
//!
//! What stays a toolkit's is the dialogue: [`NativeWindow::put_the_question`] puts an [`Asked`] in
//! front of the person however the toolkit does that — reached through [`NativeWindow::ask`], which
//! holds it while the window presents full screen (ADR 2309) — and hands the answer to
//! [`NativeWindow::answer_the_question`]. Whether a second question may stand beside the first is
//! the toolkit's to state ([`NativeWindow::question_waiting`]), because GTK puts each in a window of
//! its own and the other two have one dialogue.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use viewer_core::{Command, DocumentId, Purpose, QuestionNumber, Wanted};

use super::NativeWindow;
use crate::asker::{Asker, Files, Whereabouts};

/// What the one outstanding question is about, at `CLAUDE.md`'s *ask* level.
///
/// **Closed**, so that a subject cannot be answered by another's branch (ADR 1155), and carried by
/// value to the dialogue and back, so that the answer acts on exactly what was asked.
///
/// **A subject a document raised names the file that asked**, not its tab alone: an [`Asker`], and
/// beside it the viewer's own [`QuestionNumber`] where the viewer holds what is asked about. A yes
/// to a file that has gone since is refused ([`Asked::lost_its_asker`], ADR 9837).
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// An operation the viewer is holding, answered by `viewer_core::Command::Answer`.
    Restricted {
        /// The file it is holding it for.
        asker: Asker,
        /// Which operation the document restricts.
        operation: pdf_model::restriction::Operation,
        /// Which of the viewer's questions it is.
        number: QuestionNumber,
    },
    /// §12.6.4.8's resolved URI, which no core is holding: starting a program is the host's act.
    Link {
        /// The file whose link or script it is.
        asker: Asker,
        /// The URI as `crate::resolve_uri` left it.
        uri: String,
    },
    /// §12.7.6.2's composed request, answered by sending it or by saying it was not (ADR 1291).
    Submit {
        /// The file whose form it is, which is where an FDF answer goes.
        asker: Asker,
        /// The request exactly as `pdf_model::submission::compose` made it.
        submission: Box<pdf_model::submission::Submission>,
    },
    /// An import's form data named by an absolute URI, answered by fetching it (ADR 1527).
    Fetch {
        /// The file that asked, which is where the answer is imported.
        asker: Asker,
        /// The request the viewer is holding.
        wanted: Wanted,
        /// The URI as the fragment or the action named it.
        url: String,
    },
    /// A signature policy's published copy, answered by fetching it (ADR 1738).
    Policy {
        /// The file whose signature named it, which a bound copy opens beside.
        asker: Asker,
        /// The URL, the identifier and the digest the signer committed to.
        policy: Box<crate::PublishedPolicy>,
    },
    /// The European Union's trusted lists, answered by fetching them into the directory the
    /// reader named (ADR 2886). No document asked, so none is carried; the lists the focused
    /// document's signature policies reference are, because the question named them and a yes
    /// fetches what it named (ADR 2936).
    TrustedLists {
        /// The locations `viewer_core::Query::TrustedListReferences` answered with when asked.
        references: Vec<String>,
    },
    /// The focused document's signers' revocation status, answered by fetching it from each
    /// location their certificates name (ADR 4216). A document never asks; the reader pressed the
    /// key, and the question named every location, so a yes fetches what it named.
    Revocation {
        /// The file whose certificates name them, which each answer is handed to.
        asker: Asker,
        /// The locations `viewer_core::Query::RevocationLocations` answered with when asked.
        locations: Vec<String>,
    },
    /// A file a document named, answered by reading it and supplying it (ADRs 1227, 1239).
    RemoteDocument {
        /// The file that named it, whose directory it was looked for in.
        asker: Asker,
        /// The request the viewer is holding, which the file is supplied to.
        wanted: Wanted,
        /// The file as the *document* named it, for the sentence a decline says.
        name: String,
        /// Where `crate::remote` put it, which is what would be read.
        path: PathBuf,
    },
    /// §12.6.4.6's launched document that is not a PDF, answered by handing it to this machine's
    /// own handler (ADR 2171).
    LaunchedDocument {
        /// The file whose link named it.
        asker: Asker,
        /// The file as the *document* named it, for the sentence either answer says.
        name: String,
        /// Where `crate::remote` put it, which is what would be handed over.
        path: PathBuf,
    },
    /// §O.2.1's embedded document, answered by opening it in a tab of its own (ADR 1331).
    Embedded {
        /// The file holding it.
        asker: Asker,
        /// The name the document filed it under.
        name: String,
        /// Its bytes, out of the holding document.
        bytes: Vec<u8>,
        /// What followed `ef` in the fragment, which applies to it.
        fragment: Option<String>,
    },
    /// Clause 13's media file, answered by handing it to this machine's player (ADR 3201), or by
    /// playing a sound in this window (ADR 3329).
    Media {
        /// The file it is in: its tab's label is the sentence's, and a sound played on a `yes`
        /// stops when it closes.
        asker: Asker,
        /// What would be handed over.
        handed: crate::Handed,
    },
    /// §12.7.6.4's file beside the document, answered by reading it and supplying it (ADR 3991).
    Import {
        /// The file that asked, whose directory the data is looked for in and whose fields it
        /// fills.
        asker: Asker,
        /// The request the viewer is holding: §12.7.6.4's import is the one
        /// [`crate::policy::importing`] puts a question about.
        wanted: Wanted,
        /// The file as the *document* named it.
        name: String,
    },
    /// Table 29's `/PageMode /FullScreen`, answered by presenting full screen (ADR 3991).
    FullScreen {
        /// The file whose catalog asked.
        asker: Asker,
    },
    /// A request whose host resolved to an address on this machine or its network, answered by
    /// sending it again to those addresses (`doc/questions/A1755`, ADR 4436).
    Reach {
        /// The file it was sent for.
        asker: Asker,
        /// The request, and the addresses the question names.
        unreached: Box<crate::submit::Unreached>,
    },
    /// RFC 0008 section 6.3's one question per document, answered by
    /// `viewer_core::Command::AnswerScripts` (ADR 1616).
    Scripts {
        /// The file whose scripts are waiting.
        asker: Asker,
        /// Which of the viewer's questions it is.
        number: QuestionNumber,
    },
    /// A conversion to ISO 19005 whose confined worker is missing, answered by running it in this
    /// process, unconfined, or not at all (ADR 4443). The conversion itself is held by
    /// `crate::archiving::Converter`, which is one per window.
    Unconfined {
        /// The document the conversion was granted for.
        document: DocumentId,
    },
    /// A close over work that is in no file, asked for by the person and answered by closing
    /// without saving or by leaving everything open (ADR 10054).
    Close {
        /// What would close.
        closing: crate::unsaved::Closing,
        /// The document that was in front, which is the one [`crate::unsaved::Closing::Tab`]
        /// closes.
        document: DocumentId,
        /// What it would leave behind, which has the question's title and its buttons.
        subject: crate::Subject,
    },
    /// Whether a document that has put one question after another may go on, asked by the window before
    /// the next ([`crate::question_queue::InARow`]).
    InARow {
        /// The document that asks.
        document: DocumentId,
    },
}

impl Asked {
    /// What the question's window is called by, which is what it is about.
    #[must_use]
    pub const fn subject(&self) -> crate::Subject {
        match self {
            Self::Restricted {
                operation: pdf_model::restriction::Operation::BreakCertification,
                ..
            } => crate::Subject::Certified,
            Self::Restricted { .. } => crate::Subject::Restricted,
            Self::Link { .. } => crate::Subject::Link,
            Self::Submit { .. } => crate::Subject::Submission,
            Self::Fetch { .. } => crate::Subject::Fetch,
            Self::Policy { .. } => crate::Subject::Policy,
            Self::TrustedLists { .. } => crate::Subject::TrustedLists,
            Self::Revocation { .. } => crate::Subject::Revocation,
            Self::RemoteDocument { .. } | Self::LaunchedDocument { .. } => crate::Subject::Document,
            Self::Embedded { .. } => crate::Subject::Embedded,
            Self::Scripts { .. } => crate::Subject::Scripts,
            Self::Media { .. } => crate::Subject::Media,
            Self::Import { .. } => crate::Subject::Import,
            Self::FullScreen { .. } => crate::Subject::FullScreen,
            Self::Reach { unreached, .. } => unreached.subject(),
            Self::Unconfined { .. } => crate::Subject::Unconfined,
            Self::Close { subject, .. } => *subject,
            Self::InARow { .. } => crate::Subject::InARow,
        }
    }

    /// The file that asked, or `None` where what is asked about is not the file in a tab: a file
    /// §12.11.6 asks about before it is opened, which the viewer's number alone knows; and an act
    /// the window carries whole, whoever stands in a tab by then — the reader's own refresh of the
    /// trusted lists, a conversion already granted its bytes, and the window's own question about all that a
    /// document asks.
    #[must_use]
    pub const fn asker(&self) -> Option<Asker> {
        match self {
            Self::Restricted {
                operation: pdf_model::restriction::Operation::Process,
                ..
            }
            | Self::TrustedLists { .. }
            | Self::Close { .. }
            | Self::InARow { .. }
            | Self::Unconfined { .. } => None,
            Self::Restricted { asker, .. }
            | Self::Link { asker, .. }
            | Self::Submit { asker, .. }
            | Self::Reach { asker, .. }
            | Self::Fetch { asker, .. }
            | Self::Policy { asker, .. }
            | Self::Revocation { asker, .. }
            | Self::RemoteDocument { asker, .. }
            | Self::LaunchedDocument { asker, .. }
            | Self::Embedded { asker, .. }
            | Self::Media { asker, .. }
            | Self::Import { asker, .. }
            | Self::FullScreen { asker }
            | Self::Scripts { asker, .. } => Some(*asker),
        }
    }

    /// Whether carrying out this answer brings the asking document to the front, or opens one
    /// there: a print, whose job is drawn from the document in front; a field's list, displayed on
    /// its page; a file opened in the asker's place; a document presented full screen; and one
    /// §12.11.6 asks about before it opens.
    #[must_use]
    pub fn takes_the_front(&self, proceed: bool) -> bool {
        match self {
            Self::Restricted { operation, .. } => takes_the_front(*operation, proceed),
            Self::RemoteDocument { wanted, .. } => proceed && wanted.purpose.is_a_jump(),
            Self::FullScreen { .. } => proceed,
            _ => false,
        }
    }

    /// Whether the file that asked has gone, so that a yes is no longer an answer to anything
    /// (ADR 9837).
    ///
    /// A link and a composed request outlive a *close*, and nothing else does: ISO 32000-2 Table
    /// 200's `/WC` runs before the document closes, its script may ask for either, and the question
    /// is put as the document goes (ADR 7253). Neither needs the document that asked, and both say
    /// in their own words what they would do.
    #[must_use]
    pub fn lost_its_asker(&self, files: &Files) -> bool {
        let Some(asker) = self.asker() else {
            return false;
        };
        match files.whereabouts(asker) {
            Whereabouts::Here => false,
            Whereabouts::Closed => !matches!(
                self,
                Self::Link { .. } | Self::Submit { .. } | Self::Reach { .. }
            ),
            Whereabouts::Replaced => true,
        }
    }
}

/// Whether an answer about `operation` may grant a print. A `no` does too where the question was how
/// the job is printed and not whether: Table 22's bit 12 then asks for the degraded job, and §12.2's
/// `/Enforce` for the document's own scaling (ADRs 1203, 2840).
#[must_use]
pub fn prints(operation: pdf_model::restriction::Operation, proceed: bool) -> bool {
    use pdf_model::restriction::Operation;
    match operation {
        Operation::Print => proceed,
        Operation::PrintFaithfully | Operation::OverridePreference => true,
        _ => false,
    }
}

/// [`Asked::takes_the_front`] for an answer about `operation`: a print; a field whose list a yes
/// may display; and a file asked about before it opens.
#[must_use]
pub fn takes_the_front(operation: pdf_model::restriction::Operation, proceed: bool) -> bool {
    use pdf_model::restriction::Operation;
    prints(operation, proceed)
        || (proceed && matches!(operation, Operation::FillInForm | Operation::Process))
}

/// What the person answered.
///
/// The decline is said out loud, because `viewer-core` says nothing on a `no` (ADR 0814) and a
/// person is still owed the fact that what they asked for did not happen.
pub(super) fn answer<W: NativeWindow + ?Sized>(window: &mut W, about: Asked, proceed: bool) {
    let refused = || format!("you answered \"{}\"", crate::restriction::DO_NOT);
    if proceed && about.lost_its_asker(window.state().pump.files()) {
        window.tell(&gone(&about));
        return;
    }
    // The job on the paper is the document in front's, so an act that would bring another there
    // waits for it to end, as a tab chosen or a file arriving does (ADRs 4363, 9789).
    if window.state().printing.is_some() && about.takes_the_front(proceed) {
        window.say(crate::printing::HELD);
        window
            .state_mut()
            .answered_during_the_print
            .push_back((about, proceed));
        return;
    }
    match about {
        // §O.2.1: the act is the host's own, so the answer decides whether the file opens at all
        // (ADR 1331).
        Asked::Embedded {
            asker,
            name,
            bytes,
            fragment,
        } => {
            if proceed {
                window.open_embedded(asker.document(), &name, bytes, fragment);
            } else {
                window.say(&crate::embedded_declined(&name));
            }
        }
        Asked::Restricted {
            asker,
            operation,
            number,
        } => {
            restricted_answered(window, asker, operation, number, proceed);
        }
        // §12.6.4.8: the act is the host's own rather than an edit the core is holding, so what
        // the answer decides is whether the URI reaches another program (ADR 1155).
        Asked::Link { uri, .. } => link_answered(window, &uri, proceed),
        // RFC 0008 section 6.3: the viewer holds the document's scripts, so the answer goes to it
        // whichever it is (ADR 1616).
        Asked::Scripts { asker, number } => {
            window.say(&crate::scripts_answered(proceed));
            let answer = Command::AnswerScripts {
                document: asker.document(),
                proceed,
            };
            window.dispatch(answer.in_answer_to(number));
        }
        // §12.7.6.2: the answer decides whether the request leaves this machine at all (ADR 1291).
        Asked::Submit { asker, submission } => submit_answered(window, asker, *submission, proceed),
        // Table Annex O.4's `fdf` from a server: a `no` fetches nothing, and the core is told so
        // the import says it declined (ADR 1527).
        Asked::Fetch { wanted, url, .. } => {
            if proceed {
                start_fetch(window, wanted, url, None);
            } else {
                window.say(&crate::fetch_note(&url, Some(&refused())));
                window.dispatch(wanted.supplied(None));
            }
        }
        // A signature policy's copy from a server: a `no` fetches nothing and says so (ADR 1738).
        Asked::Policy { asker, policy } => {
            if proceed {
                window.start_policy_fetch(asker.document(), *policy, None);
            } else {
                window.say(&crate::policy::signature_policy_declined(
                    &policy,
                    &refused(),
                ));
            }
        }
        // §12.6.4.3: the act is opening a document in place of this one, so a `no` supplies
        // nothing and the core says the link declined (ADR 1227).
        Asked::RemoteDocument {
            wanted, name, path, ..
        } => {
            let mut queue = VecDeque::new();
            if proceed && is_open(window, wanted.document) {
                supply_remote(window, wanted, &name, &path, None, &mut queue);
            } else {
                window.say(&if proceed {
                    crate::policy::asker_closed(&name)
                } else {
                    crate::remote_declined(wanted.purpose, &name)
                });
                queue.push_back(wanted.supplied(None));
            }
            window.drain(queue);
        }
        // §12.6.4.6: the act is the host's own, handing a file to another program, so the answer
        // decides whether it is handed over at all (ADR 2171).
        // Clause 13: the act is the host's own, starting this machine's player on a file a document
        // supplied, so the answer decides whether it is handed over at all (ADR 3201).
        Asked::Media { asker, handed } => {
            media_answered(window, asker.document(), handed, proceed);
        }
        // §12.7.6.4's file and Table 29's full screen (ADR 3991), the two fetches a reader starts
        // with a key (ADRs 2886, 4216) and the question about a reserved address (ADR 4436).
        about @ (Asked::Import { .. }
        | Asked::FullScreen { .. }
        | Asked::TrustedLists { .. }
        | Asked::Revocation { .. }
        | Asked::Reach { .. }) => acted(window, about, proceed),
        // The conversion is the window's own act, so the answer decides whether it runs here
        // at all (ADR 4443).
        Asked::Unconfined { .. } => window.unconfined_answered(proceed),
        Asked::Close {
            closing, document, ..
        } => {
            super::closing::answered(window, closing, document, proceed);
        }
        Asked::InARow { document } => {
            crate::presentation_pump::may_go_on(window, document, proceed);
        }
        Asked::LaunchedDocument { name, path, .. } => {
            launched_answered(window, &name, &path, proceed);
        }
    }
}

/// The answer to an operation the viewer holds, sent to the document it was asked about.
fn restricted_answered<W: NativeWindow + ?Sized>(
    window: &mut W,
    asker: Asker,
    operation: pdf_model::restriction::Operation,
    number: QuestionNumber,
    proceed: bool,
) {
    let document = asker.document();
    window.say(&if proceed {
        crate::went_ahead(operation)
    } else {
        crate::declined(operation)
    });
    // A host draws the job of the document in front, so the one whose print this may
    // grant is there before it does (ADR 9789).
    if prints(operation, proceed) && is_open(window, document) {
        let mut queue = VecDeque::new();
        bring_forward(window, document, &mut queue);
        window.drain(queue);
    }
    window.dispatch(Command::Answer { document, proceed }.in_answer_to(number));
    // §12.11.6's `no` puts the document down unopened, so one on its way to a tab never
    // arrives and the next may start.
    if !proceed && operation == pdf_model::restriction::Operation::Process {
        window.given_up(document);
    }
}

/// The third answer, which one question has: the change whoever certified the document forbids is not
/// made, and a copy without signatures is to be worked on (ADR 11520). For every other question it is a
/// no.
pub(super) fn answer_instead<W: NativeWindow + ?Sized>(window: &mut W, about: Asked) {
    if about.subject().answers().instead.is_none() {
        answer(window, about, false);
        return;
    }
    let Asked::Restricted { asker, number, .. } = about else {
        return;
    };
    let document = asker.document();
    let leave = Command::Answer {
        document,
        proceed: false,
    };
    window.dispatch(leave.in_answer_to(number));
    if window.state().pump.files().whereabouts(asker) == Whereabouts::Here
        && window.state().documents.focused() == document
    {
        window.choose_where(crate::clean::Copying::Unsigned);
    } else {
        window.say(crate::asker::ASKER_GONE);
    }
}

/// The question `submit` put, answered: a yes sends the request as it was composed, and a no says
/// it was not sent and ends it.
fn submit_answered<W: NativeWindow + ?Sized>(
    window: &mut W,
    asker: Asker,
    submission: pdf_model::submission::Submission,
    proceed: bool,
) {
    if proceed {
        window.send_form(asker.document(), submission, None);
        return;
    }
    let why = format!("you answered \"{}\"", crate::restriction::DO_NOT);
    window.say(&crate::policy::submission_note(&submission, Some(&why)));
    // The `postSubmit` it owes is the file's that composed it.
    if window.state().pump.files().whereabouts(asker) == Whereabouts::Here {
        window.dispatch(Command::Unanswered {
            document: asker.document(),
        });
    }
}

/// What is said of a yes about a file that has gone from its tab.
fn gone(about: &Asked) -> String {
    match about {
        Asked::Import { name, .. } | Asked::RemoteDocument { name, .. } => {
            crate::policy::asker_closed(name)
        }
        Asked::FullScreen { .. } => crate::policy::PRESENTED_DOCUMENT_CLOSED.to_owned(),
        _ => crate::asker::ASKER_GONE.to_owned(),
    }
}

/// §12.6.4.6's launched document answered: a `yes` hands it to this machine's own handler, a `no`
/// says it was not (ADR 2171).
fn launched_answered<W: NativeWindow + ?Sized>(
    window: &mut W,
    name: &str,
    path: &Path,
    proceed: bool,
) {
    if proceed {
        window.hand_launched_over(name, path, None);
    } else {
        window.say(&crate::remote_declined(Purpose::LaunchDocument, name));
    }
}

/// Clause 13's question answered: a `yes` hands the clip to this machine's player or plays the
/// sound here, a `no` keeps it, and either is said (ADRs 3201, 3329).
fn media_answered<W: NativeWindow + ?Sized>(
    window: &mut W,
    id: DocumentId,
    handed: crate::Handed,
    proceed: bool,
) {
    let document = window.state().documents.label_of(id);
    if !proceed {
        window.say(&crate::policy::media_declined(&document, &handed));
        return;
    }
    match handed {
        crate::Handed::Here { name, sound } => window.play_here(id, &document, &name, sound, None),
        handed => window.hand_media_over(&document, &handed, None),
    }
}

/// §12.7.6.2's composed request, under the level the window holds (ADR 1291).
pub(super) fn submit<W: NativeWindow + ?Sized>(
    window: &mut W,
    document: DocumentId,
    submission: pdf_model::submission::Submission,
) {
    match crate::may_submit(&submission, window.state().restrictions.submissions()) {
        crate::Sending::Send => window.send_form(document, submission, None),
        crate::Sending::Warn(note) => window.send_form(document, submission, Some(note)),
        crate::Sending::Ask(words) => window.ask(
            Asked::Submit {
                asker: window.state().asker(document),
                submission: Box::new(submission),
            },
            &words,
        ),
        // A submit not sent is a cancelled one, whose `postSubmit` the form still runs (XFA 3.3
        // page 389, ADR 2764).
        crate::Sending::Refuse(why) => {
            window.tell(&crate::policy::submission_note(&submission, Some(&why)));
            window.dispatch(Command::Unanswered { document });
        }
    }
}

/// A signature policy's published copy, under the level the window holds (ADR 1738).
///
/// **A policy that would be asked about while another question waits is declined with that
/// reason** rather than put in its place, which would leave the first unanswered and unsaid; a
/// toolkit that puts each question in a window of its own has none waiting.
pub(super) fn fetch_policy<W: NativeWindow + ?Sized>(
    window: &mut W,
    document: DocumentId,
    policy: crate::PublishedPolicy,
) {
    use crate::policy::{
        asked_to_fetch_policy, may_fetch_signature_policy, signature_policy_declined,
    };
    match may_fetch_signature_policy(&policy, window.state().restrictions.submissions()) {
        crate::Sending::Send => window.start_policy_fetch(document, policy, None),
        crate::Sending::Warn(note) => window.start_policy_fetch(document, policy, Some(note)),
        crate::Sending::Ask(_) if window.question_waiting() => {
            window.say(&signature_policy_declined(
                &policy,
                "another question was already waiting for your answer",
            ));
        }
        crate::Sending::Ask(_) => {
            let words = asked_to_fetch_policy(&policy);
            window.ask(
                Asked::Policy {
                    asker: window.state().asker(document),
                    policy: Box::new(policy),
                },
                &words,
            );
        }
        crate::Sending::Refuse(why) => window.tell(&signature_policy_declined(&policy, &why)),
    }
}

/// The European Union's trusted lists, fetched into the directory the reader named at the level
/// the window holds — `crate::trusted_list_fetch::may_fetch_trusted_lists`'s one answer (ADR
/// 2886).
///
/// **Asked while another question waits, it is declined with that reason** rather than put in the
/// first's place, as [`fetch_policy`] declines.
///
/// **The lists the focused document's signature policies reference go with them** (ADR 2936):
/// ETSI TS 119 172-2 clause 4.22.2.1 b) determines those trust points' anchors from the referenced
/// list, so the core is asked for the locations, the question names each, and the refresh is given
/// them. The level is the reader's for both; a document adds locations to a refresh the person
/// asked for, and never starts one.
pub(super) fn trusted_lists<W: NativeWindow + ?Sized>(window: &mut W) {
    use crate::trusted_list_fetch::{
        may_fetch_trusted_lists, referenced_lists, trusted_lists_declined,
    };
    let directory = window.state().trusting.trusted_lists.clone();
    let Ok(references) = referenced_lists(&window.state().viewer) else {
        window.say(&trusted_lists_declined(crate::answering::NOT_ANSWERED_YET));
        return;
    };
    match may_fetch_trusted_lists(
        directory.as_deref(),
        &references,
        window.state().restrictions.submissions(),
    ) {
        crate::Sending::Send => start_refresh(window, references, None),
        crate::Sending::Warn(note) => start_refresh(window, references, Some(note)),
        crate::Sending::Ask(_) if window.question_waiting() => window.say(&trusted_lists_declined(
            "another question was already waiting for your answer",
        )),
        crate::Sending::Ask(words) => window.ask(Asked::TrustedLists { references }, &words),
        crate::Sending::Refuse(why) => window.tell(&trusted_lists_declined(&why)),
    }
}

/// The answer to [`trusted_lists`]' question: a yes fetches what it named, and a `no` fetches
/// nothing and says the lists held stay (ADR 2886).
fn trusted_lists_answered<W: NativeWindow + ?Sized>(
    window: &mut W,
    references: Vec<String>,
    proceed: bool,
) {
    if proceed {
        start_refresh(window, references, None);
    } else {
        window.say(&crate::trusted_list_fetch::trusted_lists_declined(
            &format!("you answered \"{}\"", crate::restriction::DO_NOT),
        ));
    }
}

/// Puts the refresh on a `fetch-trusted-lists` thread of its own, looked for as a submission's
/// answer is, at this machine's clock.
fn start_refresh<W: NativeWindow + ?Sized>(
    window: &mut W,
    references: Vec<String>,
    warned: Option<crate::Warning>,
) {
    let trusting = window.state().trusting.clone();
    if let Some(directory) = &trusting.trusted_lists {
        window.say(&crate::trusted_list_fetch::refresh_note(
            directory,
            &references,
        ));
    }
    let first = !window.state().looking();
    if let Err(sentence) =
        window
            .state_mut()
            .refresher
            .start(trusting, crate::policy::now(), references, warned, None)
    {
        window.say(&sentence);
        return;
    }
    if first {
        window.look_for_answers();
    }
}

/// [`crate::WindowAct::FetchRevocation`]: the locations the focused document's certificates name,
/// fetched at the level the window holds — refused and said, put to the person naming each, or
/// fetched (ADRs 4202, 4216).
///
/// **A question that would wait behind another is declined with that reason**, as
/// [`trusted_lists`] declines, so that neither is left unanswered and unsaid.
pub(super) fn revocation<W: NativeWindow + ?Sized>(window: &mut W) {
    use crate::revocation_fetch::{may_fetch_revocation, revocation_locations};
    let document = window.state().documents.focused();
    let Ok(locations) = revocation_locations(&window.state().viewer) else {
        window.say(&revocation_declined(crate::answering::NOT_ANSWERED_YET));
        return;
    };
    let locations = window.state().issuers.places(document, locations);
    let sending = may_fetch_revocation(&locations, window.state().restrictions.submissions());
    // The question names what the bound left out itself; a fetch that asks nothing says it here
    // (ADR 8367).
    if matches!(sending, crate::Sending::Send | crate::Sending::Warn(_))
        && let Some(left_out) = locations.left_out()
    {
        window.say(&left_out);
    }
    let locations = locations.urls;
    if matches!(sending, crate::Sending::Refuse(_)) {
        window.raise(
            Some(document),
            crate::message_line::about::issuers_not_asked(locations.is_empty()),
        );
    }
    match sending {
        crate::Sending::Send => start_revocation_fetch(window, document, locations, None),
        crate::Sending::Warn(note) => {
            start_revocation_fetch(window, document, locations, Some(&note));
        }
        crate::Sending::Ask(_) if window.question_waiting() => window.say(&revocation_declined(
            "another question was already waiting for your answer",
        )),
        crate::Sending::Ask(words) => window.ask(
            Asked::Revocation {
                asker: window.state().asker(document),
                locations,
            },
            &words,
        ),
        crate::Sending::Refuse(why) => window.tell(&revocation_declined(&why)),
    }
}

/// The answer to [`revocation`]'s question: a yes fetches every location it named, and a `no`
/// fetches none and says so (ADR 4216).
fn revocation_answered<W: NativeWindow + ?Sized>(
    window: &mut W,
    document: DocumentId,
    locations: Vec<String>,
    proceed: bool,
) {
    if proceed {
        start_revocation_fetch(window, document, locations, None);
    } else {
        window.say(&revocation_declined(&format!(
            "you answered \"{}\"",
            crate::Subject::Revocation.answers().no
        )));
    }
}

/// The sentence a revocation fetch that did not happen is said in.
fn revocation_declined(why: &str) -> String {
    format!("revocation: not fetched — {why}")
}

/// One `fetch-revocation` thread per location, each answer looked for as a submission's is and
/// handed to `document` as `viewer_core::Command::RevocationMaterial` (ADR 4202). The warning a
/// `warn` level gave is said with the first answer, which is when something was sent.
fn start_revocation_fetch<W: NativeWindow + ?Sized>(
    window: &mut W,
    document: DocumentId,
    locations: Vec<String>,
    warned: Option<&crate::Warning>,
) {
    // The line above the page says it in a person's words.
    window.note(&format!(
        "revocation: fetching {} location(s): {}",
        locations.len(),
        locations.join(", ")
    ));
    let first = !window.state().looking();
    let mut started = 0_usize;
    for (index, url) in locations.into_iter().enumerate() {
        let warned = if index == 0 { warned.cloned() } else { None };
        match window
            .state_mut()
            .submitter
            .fetch_revocation(document, url, warned, None)
        {
            Ok(()) => started = started.saturating_add(1),
            Err(sentence) => window.say(&sentence),
        }
    }
    if started > 0 {
        window.state_mut().issuers.begun(document, started);
        window.raise(Some(document), crate::message_line::about::issuers_asked());
    }
    if first && started > 0 {
        window.look_for_answers();
    }
}

/// §12.6.4.8's URI, resolved against this document's location and then said, or put to the
/// person, at the level the window holds (ADR 1155).
pub(super) fn link<W: NativeWindow + ?Sized>(window: &mut W, document: DocumentId, uri: &str) {
    let uri = crate::resolve_uri(Some(&window.state().showing.path), uri);
    let level = window.state().restrictions.links();
    let opener = window.opener();
    match crate::link_through(&uri, level, opener, |uri| window.hand_link_over(uri)) {
        crate::Link::Say(note) => window.tell(&note),
        crate::Link::Ask(words) => {
            let asker = window.state().asker(document);
            window.ask(Asked::Link { asker, uri }, &words);
        }
    }
}

/// The person's answer to a §12.6.4.8 link's question, carried out through the window's own
/// opener (ADR 3280) and said.
fn link_answered<W: NativeWindow + ?Sized>(window: &mut W, uri: &str, proceed: bool) {
    let said = crate::answered_through(uri, proceed, |uri| window.hand_link_over(uri));
    window.say(&said);
}

/// A file a *document* named, routed by which policy decides it: a second PDF to parse under the
/// remote-documents level, an import named by an absolute URI fetched under the level a submission
/// is sent at (ADR 1527), and any other import read (ADRs 1227, 1239).
pub(super) fn needs_file<W: NativeWindow + ?Sized>(
    window: &mut W,
    wanted: Wanted,
    name: &str,
    beside: bool,
    queue: &mut VecDeque<Command>,
) {
    if crate::under_remote_documents(wanted.purpose) {
        remote(window, wanted, name, beside, queue);
    } else if wanted.purpose == Purpose::ImportData && crate::import_is_fetched(name) {
        fetch_import(window, wanted, name.to_owned(), queue);
    } else {
        import(window, wanted, name, queue);
    }
}

/// §7.11.4's bytes came out: a document §O.2.1's `ef` asked to be opened, or a file to write.
///
/// ISO 32000-2 §O.2.1, Table Annex O.3's `ef` row:
///
/// > When used as part of a PDF open parameter, the PDF processor shall open the embedded file
/// > contained within the EmbeddedFiles name tree identified by name .
///
/// The embedded document opens in a tab of its own and the document holding it keeps its tab; what
/// follows `ef` in the fragment goes with it as its own fragment. It waits in `crate::Arrivals` like
/// any document a reader named, so a password it asks for is asked about it, and it starts once
/// the loop that extracted it has finished (ADR 1275). Whether it opens at all is
/// `crate::may_open_extracted`'s answer at the level the window holds (ADR 1331).
pub(super) fn extracted<W: NativeWindow + ?Sized>(
    window: &mut W,
    document: DocumentId,
    asked: viewer_core::Extraction,
    name: &str,
    bytes: Vec<u8>,
    fragment: Option<String>,
) {
    if !crate::opens_as_document(asked, &bytes) {
        window.write_extracted(document, asked, name, &bytes);
        return;
    }
    match crate::may_open_extracted(
        asked,
        name,
        window.state().restrictions.embedded_documents(),
    ) {
        crate::Unpacking::Open => window.open_embedded(document, name, bytes, fragment),
        crate::Unpacking::Warn(note) => {
            window.warn(&note);
            window.open_embedded(document, name, bytes, fragment);
        }
        crate::Unpacking::Refuse(why) => window.tell(&why),
        crate::Unpacking::Ask(question) => window.ask(
            Asked::Embedded {
                asker: window.state().asker(document),
                name: name.to_owned(),
                bytes,
                fragment,
            },
            &question,
        ),
    }
}

/// Table Annex O.4's `fdf` naming an absolute URI, under the level a submission is sent at (ADR
/// 1527). A refusal is said and supplied as `None`, so the core says the import declined; a fetch
/// arrives as `Command::Respond` by document, whichever is in front by then.
fn fetch_import<W: NativeWindow + ?Sized>(
    window: &mut W,
    wanted: Wanted,
    url: String,
    queue: &mut VecDeque<Command>,
) {
    let document = wanted.document;
    match crate::may_fetch_import(&url, window.state().restrictions.submissions()) {
        crate::Sending::Send => start_fetch(window, wanted, url, None),
        crate::Sending::Warn(note) => start_fetch(window, wanted, url, Some(note)),
        crate::Sending::Ask(words) => {
            let asker = window.state().asker(document);
            window.ask(Asked::Fetch { asker, wanted, url }, &words);
        }
        crate::Sending::Refuse(why) => {
            window.tell(&crate::fetch_note(&url, Some(&why)));
            queue.push_back(wanted.supplied(None));
        }
    }
}

/// The question about a reserved address answered: a yes sends the request again to the addresses
/// it named, a no says so and ends the request (`doc/questions/A1755`).
fn reach_answered<W: NativeWindow + ?Sized>(
    window: &mut W,
    asker: Asker,
    unreached: crate::submit::Unreached,
    proceed: bool,
) {
    let here = window.state().pump.files().whereabouts(asker) == Whereabouts::Here;
    if proceed {
        resend(window, unreached, here);
    } else {
        window.speak(
            &unreached.declined(&format!("you answered \"{}\"", crate::restriction::DO_NOT)),
        );
        if here && let Some(command) = unreached.ended() {
            window.dispatch(command);
        }
    }
}

/// Sends a request again to the reserved addresses the person agreed to, looked for as every
/// answer is; a thread that could not start ends the request as a no would.
///
/// `here` is whether the file that asked still stands in its tab: a request sent for one that has
/// left ends no other file's submission.
fn resend<W: NativeWindow + ?Sized>(
    window: &mut W,
    unreached: crate::submit::Unreached,
    here: bool,
) {
    let first = !window.state().looking();
    let follow_up = unreached.ended().filter(|_| here);
    let unreached = if here { unreached } else { unreached.left() };
    if let Err(sentence) = window.state_mut().submitter.resend(unreached, None) {
        window.say(&sentence);
        if let Some(command) = follow_up {
            window.dispatch(command);
        }
        return;
    }
    if first {
        window.look_for_answers();
    }
}

/// Puts the GET on a `fetch-import` thread of its own, looked for as a submission's answer is.
fn start_fetch<W: NativeWindow + ?Sized>(
    window: &mut W,
    wanted: Wanted,
    url: String,
    warned: Option<crate::Warning>,
) {
    window.say(&crate::fetch_note(&url, None));
    let first = !window.state().looking();
    if let Err(sentence) = window
        .state_mut()
        .submitter
        .fetch(wanted, url, warned, None)
    {
        window.say(&sentence);
        return;
    }
    if first {
        window.look_for_answers();
    }
}

/// §12.7.6.4's file, at the level the window holds and under the narrowest policy that performs
/// the action.
///
/// The level decides whether the act happens at all (`doc/questions/A1157`, ADR 3991), and what is
/// admitted is still the one rule `crate::policy::read_import` states at every level — a relative
/// path to a file in or below the open document's directory. A refusal is told rather than
/// swallowed (trap 5), so it reaches the status line in full screen too (ADR 3981).
fn import<W: NativeWindow + ?Sized>(
    window: &mut W,
    wanted: Wanted,
    name: &str,
    queue: &mut VecDeque<Command>,
) {
    match crate::policy::importing(
        wanted.purpose,
        name,
        window.state().restrictions.import_data(),
    ) {
        crate::policy::Importing::Read(warned) => {
            if let Some(warned) = warned {
                window.tell(&warned);
            }
            read_and_supply(window, wanted, name, queue);
        }
        crate::policy::Importing::Ask(question) => window.ask(
            Asked::Import {
                asker: window.state().asker(wanted.document),
                wanted,
                name: name.to_owned(),
            },
            &question,
        ),
        crate::policy::Importing::Refuse(why) => {
            window.tell(&why);
            queue.push_back(wanted.supplied(None));
        }
    }
}

/// The person's answer about one of the two acts ADR 3991 gave levels to, or one of the two
/// fetches a reader starts with a key (ADRs 2886, 4216).
fn acted<W: NativeWindow + ?Sized>(window: &mut W, about: Asked, proceed: bool) {
    match about {
        // §12.7.6.4: the act is reading a file on this machine, so a `no` supplies nothing and the
        // core says the import declined.
        Asked::Import { wanted, name, .. } => import_answered(window, wanted, &name, proceed),
        // Table 29: a `yes` presents the document full screen as the catalog asked, and a `no`
        // leaves it in the window.
        Asked::FullScreen { asker } => full_screen_answered(window, asker.document(), proceed),
        Asked::TrustedLists { references } => {
            trusted_lists_answered(window, references, proceed);
        }
        // A yes fetches every location the question named, and a `no` fetches none (ADR 4216).
        Asked::Revocation { asker, locations } => {
            revocation_answered(window, asker.document(), locations, proceed);
        }
        // A reserved address: a yes sends the request to the addresses named, a no says so and
        // ends a submission as a cancelled one (`doc/questions/A1755`).
        Asked::Reach { asker, unreached } => reach_answered(window, asker, *unreached, proceed),
        _ => {}
    }
}

/// The person's answer to §12.7.6.4's question: a `yes` reads the file, a `no` supplies nothing so
/// the core says the import declined (ADR 3991).
fn import_answered<W: NativeWindow + ?Sized>(
    window: &mut W,
    wanted: Wanted,
    name: &str,
    proceed: bool,
) {
    let mut queue = VecDeque::new();
    if proceed && is_open(window, wanted.document) {
        read_and_supply(window, wanted, name, &mut queue);
    } else {
        window.say(&if proceed {
            crate::policy::asker_closed(name)
        } else {
            crate::policy::import_declined(name)
        });
        queue.push_back(wanted.supplied(None));
    }
    window.drain(queue);
}

/// The person's answer to Table 29's question: a `yes` presents the document full screen, a `no`
/// leaves it in the window and says so (ADR 3991).
///
/// What is presented is the document that asked, so it comes to the front to be (ADR 9742).
fn full_screen_answered<W: NativeWindow + ?Sized>(
    window: &mut W,
    document: DocumentId,
    proceed: bool,
) {
    if !proceed {
        window.say(&crate::policy::full_screen_declined());
        return;
    }
    if !is_open(window, document) {
        window.say(crate::policy::PRESENTED_DOCUMENT_CLOSED);
        return;
    }
    let mut queue = VecDeque::new();
    bring_forward(window, document, &mut queue);
    window.drain(queue);
    window.enter_the_documents_full_screen();
}

/// Whether a tab still holds `document`: a question waits for its answer longer than a tab need
/// stand.
fn is_open<W: NativeWindow + ?Sized>(window: &W, document: DocumentId) -> bool {
    window.state().documents.index_of(document).is_some()
}

/// Brings `document`'s tab to the front where another stands there, because what is about to
/// happen to it happens on the page the reader is looking at. The fields of the one that stood
/// there are finished with while the core and the window both have it in front (ADR 9752).
pub(super) fn bring_forward<W: NativeWindow + ?Sized>(
    window: &mut W,
    document: DocumentId,
    queue: &mut VecDeque<Command>,
) {
    if window.state().documents.focused() != document {
        window.leave_the_fields();
        window.bring_to_front(document, queue);
    }
}

/// Reads §12.7.6.4's file under `crate::policy::read_import`'s rule and supplies it, or says why
/// not and supplies nothing.
fn read_and_supply<W: NativeWindow + ?Sized>(
    window: &mut W,
    wanted: Wanted,
    name: &str,
    queue: &mut VecDeque<Command>,
) {
    let read = crate::policy::read_import(window.directory_of(wanted.document).as_deref(), name);
    let bytes = match read {
        Ok(bytes) => Some(bytes),
        Err(refusal) => {
            window.say(&crate::policy::supply_note(
                wanted.purpose,
                &refusal.to_string(),
            ));
            None
        }
    };
    queue.push_back(wanted.supplied(bytes));
}

/// §12.6.4.3's file, under the level the window holds now (ADR 6693).
///
/// The policy is `crate::remote`'s, so a level a reader sets is a value there rather than three
/// windows' worth of editing — ADR 1079's shape and ADR 1155's, one clause along (ADR 1227).
fn remote<W: NativeWindow + ?Sized>(
    window: &mut W,
    wanted: Wanted,
    name: &str,
    beside: bool,
    queue: &mut VecDeque<Command>,
) {
    let decided = crate::remote(
        window.directory_of(wanted.document).as_deref(),
        name,
        window.state().restrictions.remote_documents(),
        wanted.purpose,
        beside,
    );
    match decided {
        crate::Remote::Supply { path, note } => {
            supply_remote(window, wanted, name, &path, note.as_ref(), queue);
        }
        crate::Remote::Ask { path, question } => window.ask(
            Asked::RemoteDocument {
                asker: window.state().asker(wanted.document),
                wanted,
                name: name.to_owned(),
                path,
            },
            &question,
        ),
        crate::Remote::Refuse(why) => {
            window.tell(&why);
            queue.push_back(wanted.supplied(None));
        }
    }
}

/// Reads the file at `path` that `document` named as `name` and supplies it to that document,
/// saying `note` once it was read. A jump brings the document to the front first, and the name
/// Table 203's `/NewWindow` may open under is offered beside it there (ADRs 1263, 9742).
fn supply_remote<W: NativeWindow + ?Sized>(
    window: &mut W,
    wanted: Wanted,
    name: &str,
    path: &Path,
    note: Option<&crate::Warning>,
    queue: &mut VecDeque<Command>,
) {
    let Wanted {
        document, purpose, ..
    } = wanted;
    let bytes = read_remote(window, purpose, name, path);
    if let Some(read) = bytes.as_deref() {
        if let Some(note) = note {
            window.warn(note);
        }
        if purpose.is_a_jump() {
            bring_forward(window, document, queue);
        }
        window.offer_a_name(path, read, (document, purpose), queue);
        if purpose == Purpose::LaunchDocument {
            launched_elsewhere(window, document, name, path, read);
        }
    }
    queue.push_back(wanted.supplied(bytes));
}

/// §12.6.4.6's launched file once read: where it is not a PDF, what the reader's level does with it
/// — a program started never, a document handed to this machine's own handler or not (ADR 2171).
///
/// The bytes still go to the core, whose sentence says the link opened nothing in this reader; what
/// this adds is what became of the file outside it.
fn launched_elsewhere<W: NativeWindow + ?Sized>(
    window: &mut W,
    document: DocumentId,
    name: &str,
    path: &Path,
    read: &[u8],
) {
    let level = window.state().restrictions.launched_documents();
    match crate::policy::launched(path, name, read, level, window.opener()) {
        None => {}
        Some(crate::Launched::Program(said) | crate::Launched::Refuse(said)) => window.tell(&said),
        Some(crate::Launched::Hand { warning }) => {
            window.hand_launched_over(name, path, warning.as_ref());
        }
        Some(crate::Launched::Ask(question)) => window.ask(
            Asked::LaunchedDocument {
                asker: window.state().asker(document),
                name: name.to_owned(),
                path: path.to_owned(),
            },
            &question,
        ),
    }
}

/// The bytes of a file `crate::remote` has already decided on, or the sentence saying why there
/// are none.
fn read_remote<W: NativeWindow + ?Sized>(
    window: &mut W,
    purpose: Purpose,
    name: &str,
    path: &Path,
) -> Option<Vec<u8>> {
    match crate::policy::read_linked(purpose, path) {
        Ok((_, bytes)) => Some(bytes),
        Err(refusal) => {
            window.say(&crate::remote_note(
                purpose,
                name,
                Some(&refusal.to_string()),
            ));
            None
        }
    }
}
