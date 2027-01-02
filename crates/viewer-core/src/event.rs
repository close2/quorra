//! What the viewer tells its host.
//!
//! Everything here is either a fact about the document that the host could not have worked out
//! for itself, or a job the host has to do. Nothing here is advice.

use std::sync::Arc;

use pdf_render::{DisplayList, Rect, TargetSpec};

use crate::command::Purpose;
use crate::questions::QuestionNumber;
use crate::viewer::{DocumentId, RenderToken};

/// One thing the viewer tells its host.
#[derive(Debug)]
pub enum Event {
    /// A document opened, and this is how many pages it has.
    Opened {
        /// The identity the host gave it.
        document: DocumentId,
        /// How many pages, counting §12.7.8.3.3's imported template pages.
        pages: usize,
    },
    /// A document could not be opened, and this is why.
    ///
    /// Distinct from [`Self::PasswordRequired`], which is not a failure: one is a file this
    /// program cannot read and the other is a file it has not been given the key to.
    OpenFailed {
        /// The identity the host gave it.
        document: DocumentId,
        /// What went wrong, in the words `pdf_syntax` used.
        reason: String,
    },
    /// §7.6.4.1: the document is encrypted and neither the empty password nor the one supplied
    /// opens it.
    ///
    /// The host prompts and sends [`crate::Command::Open`] again with what it was told. The
    /// viewer keeps nothing in the meantime — an unopened document is not an open one — so a
    /// host that never asks has simply not opened a file.
    ///
    /// Raised also about a collection the host opened whose §12.3.5.1 initial document asks for
    /// a password: the container stays open under this name, and the same retry — this name, the
    /// container's bytes, the password — presents the child in its place (ADR 8759).
    ///
    /// Raised also about an open document when a person reaches an embedded file whose crypt
    /// filter states §7.6.6 Table 25's `/AuthEvent /EFOpen` and the document opened without its
    /// key: the document stays open, the file is held, and the same retry — this name, the
    /// document's bytes, the password — hands the file over (ADR 9022).
    PasswordRequired {
        /// The identity the host gave it.
        document: DocumentId,
    },
    /// §7.6.5.1: the document is encrypted by a public-key security handler and no recipient list
    /// names the certificate the host supplied — or the host supplied none.
    ///
    /// [`Self::PasswordRequired`]'s public-key counterpart, and for the same reason not an
    /// [`Self::OpenFailed`]: the clause has the reader "attempt to find a match with a certificate
    /// that belongs to the user", and finding none is a file this reader has not been given the
    /// key to. The host answers by supplying another certificate with [`crate::Command::Recipient`]
    /// and sending [`crate::Command::Open`] again. A certificate that matches and a key that does
    /// not open the envelope is not this event: it is an [`Self::OpenFailed`] whose reason is
    /// [`pdf_syntax::SyntaxError::RecipientKey`]'s, because another prompt would not help it.
    ///
    /// Raised also about an open document whose embedded file wants a public-key crypt filter's
    /// key the document opened without, as [`Self::PasswordRequired`] is for a password (ADR 9022).
    RecipientRequired {
        /// The identity the host gave it.
        document: DocumentId,
    },
    /// A document closed and everything derived from it was dropped.
    Closed(DocumentId),
    /// The focused document is showing a different page, or the same one of another number of
    /// pages, an import having added some or an undo taken them back (ADR 10228).
    ///
    /// Carries §12.4.2's label as well as the index, because "\[p]age labels and page indices
    /// need not coincide": a page of front matter is *iv*, and a host that showed only the
    /// index would be contradicting the document.
    PageChanged {
        /// Which document.
        document: DocumentId,
        /// The zero-based index.
        index: usize,
        /// §12.4.2's label, where the document states one for this page.
        label: Option<String>,
        /// How many pages there are.
        of: usize,
        /// §12.3.3's outline section covering this page, where the outline names one.
        section: Option<String>,
    },
    /// Rasterise this, and send [`crate::Command::RenderReady`] back with the token.
    NeedsRender(RenderRequest),
    /// This part of the viewport, in device pixels, no longer shows what it should.
    ///
    /// A tier-1 host blits the frame [`crate::Query::Frame`] hands it; a tier-2 host re-renders
    /// the request it kept. The rectangle is a bound on what changed and not a promise that
    /// everything inside it did.
    Damage(Rect),
    /// §12.6.4.8: a link asks for this URI to be resolved.
    ///
    /// Handed over rather than opened, and that is not squeamishness: the string is one the
    /// *document* controls, and handing it to a browser is a decision about this machine. The
    /// URI arrives resolved — against the document's `/Base` where it states one, and with
    /// `/IsMap`'s cursor coordinates already appended.
    OpenUri {
        /// Which document asked.
        document: DocumentId,
        /// The resolved URI.
        uri: String,
    },
    /// §12.7.6.2: a form asks to be submitted. Transmit it, or decline and say so.
    ///
    /// Handed over rather than sent, for [`Self::OpenUri`]'s reason with one thing added: the
    /// clause's `shall` is "transmit the names and values of selected interactive form fields
    /// to a specified uniform resource locator (URL)", and *which* names and values is a
    /// question about the document that `pdf_model::submission::compose` has already answered.
    /// What is left is the network request, which no crate under principle 3's sandbox makes
    /// and which is a decision about this machine rather than about the file (ADR 1062).
    ///
    /// Everything the action asked for that the composition did not do is already in
    /// [`Self::Reported`]'s notes, so a host that only prints events still tells a person the
    /// difference between what the document asked for and what was made.
    Submit {
        /// Which document asked.
        document: DocumentId,
        /// The request, composed: where to, how, in what format, and the bytes.
        submission: Box<pdf_model::submission::Submission>,
    },
    /// The document asks for a file. Answer with [`crate::Command::SupplyFor`] and its name, or
    /// with [`crate::Command::Supply`] where one document is all a host opens.
    ///
    /// The name is the document's own words and is **not** a path: resolving it — or refusing
    /// to — is the host's decision, because a document naming a file is a document asking this
    /// machine for something and this crate has no filesystem (rule 2).
    NeedsFile {
        /// Which document asked.
        document: DocumentId,
        /// What the bytes are wanted for.
        purpose: Purpose,
        /// The file specification's name, as the document wrote it.
        name: String,
        /// Whether the action asked for the file's document in a window of its own.
        ///
        /// Table 203's `/NewWindow true` for [`Purpose::RemoteDocument`] and Table 204's for
        /// [`Purpose::TargetRoot`], and `false` for every other purpose, whose tables state no such
        /// entry. Carried on the question because a host asking a person whether to open the file
        /// owes them where it would open: beside the document they are reading, where the host
        /// offers [`crate::Command::Beside`] a name, or in place of it (ADR 1335).
        beside: bool,
        /// Which question this is, for [`crate::Wanted::supplied`]'s answer to it (ADR 9837).
        number: QuestionNumber,
    },
    /// §12.8.3.4.4: a signature names a server where a copy of its policy document is published.
    /// Fetch it, or decline and say so.
    ///
    /// §12.8.3.4.4 makes ETSI EN 319 122-1 clause 5.2.9's rules apply to a `PAdES-E-EPES`
    /// signature, and that clause's URL qualifier says where a copy of the policy document can be
    /// obtained. **Handed over rather than fetched**, for [`Self::Submit`]'s reason: a GET to that
    /// server tells it this document is being validated here, which is a decision about this
    /// machine, and no crate under principle 3's sandbox has a network. What a host does is
    /// `viewer_host::policy::may_fetch_signature_policy` at the reader's submissions level, and
    /// then `fetch_signature_policy`, whose comparison with the digest the signer signed decides
    /// whether the copy is shown as theirs (ADRs 1728, 1738).
    ///
    /// Sent once per [`crate::Command::Report`], after the [`Self::Reported`] whose sentences name
    /// the policy, and only where at least one signature names a URL.
    SignaturePoliciesPublished {
        /// Which document's signatures.
        document: DocumentId,
        /// Every URL a signature names, with the identifier and the digest the signer committed
        /// to, in signature order; one a second signature names under the same commitment is
        /// listed once.
        policies: Vec<pdf_signature::policy::PublishedPolicy>,
    },
    /// §12.4.4: show the page using this transition.
    ///
    /// Named rather than played, because a transition is a sequence of frames and this crate has
    /// no clock (rule 3). A host with one plays it; a host without one draws the page, which is
    /// the transition's own end state.
    Transition {
        /// Which document.
        document: DocumentId,
        /// Table 164's style, duration and direction.
        transition: pdf_model::navigation::Transition,
    },
    /// Whether the document now differs from the file it was opened from.
    ///
    /// Sent when the answer changes and not on every edit, because what a host does with it is
    /// mark a window and ask before closing.
    Dirty {
        /// Which document.
        document: DocumentId,
        /// Whether anything is unsaved.
        dirty: bool,
    },
    /// An [`Undo`](crate::Command::Undo), a [`Redo`](crate::Command::Redo) or a
    /// [`BackTo`](crate::Command::BackTo) that crossed no edit of a person's: it took back or gave back what the document did to its own fields, or there was
    /// nothing to undo.
    ///
    /// For a host that keeps its person's edits to make them again elsewhere: an undo of a button's
    /// reset counted among them would take back an edit instead (ADR 10167).
    PassedNoEdit {
        /// Which document.
        document: DocumentId,
    },
    /// A [`TakeOut`](crate::Command::TakeOut) that took nothing out, and why.
    HeldInPlace {
        /// Which document.
        document: DocumentId,
        /// Why the entry cannot be taken out by itself.
        by: crate::HeldBy,
    },
    /// The document, with §7.5.6's update appended. Write it somewhere.
    ///
    /// The whole file, for a document held in memory: it has no file of its own for a host to copy.
    /// The original bytes are the first part of it, unchanged. A document on disk is answered with
    /// [`Self::Appended`].
    Saved {
        /// Which document.
        document: DocumentId,
        /// Which save, for [`crate::Command::Written`] once the bytes are on disk.
        save: crate::SaveNumber,
        /// The file.
        bytes: Vec<u8>,
    },
    /// §7.5.6's update of a document on disk. Copy the document's file, and write this after it.
    ///
    /// The update alone, because the host holds the file: it opened it, and a save that carried the
    /// file back would hold a document of any length two times over and send it through a confined
    /// worker's pipe to say what was typed into one field (ADR 10158). **The host does not
    /// concatenate by hand**: [`crate::Prefix::copy`] copies the file and refuses one that is no
    /// longer the one this update was written over. In process, [`crate::Viewer::file_of`] is the
    /// file to give it.
    Appended {
        /// Which document.
        document: DocumentId,
        /// Which save, for [`crate::Command::Written`] once the bytes are on disk.
        save: crate::SaveNumber,
        /// The bytes to append, and what they follow.
        update: crate::Appended,
    },
    /// §7.5.6's update was refused and a whole copy can be written instead: no update keys this
    /// file the way it was keyed (ADRs 4172 and 4219), or its cross-reference table was rebuilt and
    /// an update has none to chain to (ADR 10241).
    ///
    /// The answer to [`crate::Command::Save`] for a file encrypted at revision 2, 3 or 4 whose
    /// trailer states no `/ID`, and for one this reader found the objects of by searching. Nothing was written and the document's dirty mark stands; a host
    /// offers the copy, and [`crate::Command::SaveFreshCopy`] writes it, under the document's
    /// own handler or at revision 6 (ADR 4331).
    FreshCopyOffered {
        /// Which document.
        document: DocumentId,
        /// Why the update was refused, in a sentence naming the clause, and what a copy holds
        /// where that is only what a search of the file found.
        refusal: String,
        /// The weakest cipher the document's own handler encrypts under, which a copy under
        /// [`crate::CopyProtection::Carried`] keeps: what a host names when it offers that copy
        /// beside revision 6. `None` where the document is not encrypted or its handler encrypts
        /// nothing, and the copy is not either.
        carried: Option<crate::HandlerCipher>,
    },
    /// The document and everything the log holds, written whole with a new file identifier and,
    /// where the document is encrypted, encrypted afresh under its own handler (ADR 4219). Write it
    /// to the file the person chose.
    ///
    /// The answer to [`crate::Command::SaveFreshCopy`]. It opens with the passwords the document
    /// opened with, or with the two the command carried at revision 6.
    FreshCopy {
        /// Which document.
        document: DocumentId,
        /// Which save, for [`crate::Command::Written`] once the bytes are on disk.
        save: crate::SaveNumber,
        /// The file.
        bytes: Vec<u8>,
    },
    /// §7.11.4's embedded file, decoded. Write it somewhere — or do not; see [`Extraction`].
    ///
    /// The answer to [`crate::Command::Extract`], and the bytes are the file itself rather than
    /// the stream: §7.4's filters are undone here, because a host that had to decode them would
    /// be a second reader of the document.
    Extracted {
        /// Which document it came out of.
        document: DocumentId,
        /// What asked for it, which is the only thing that decides whether to ask a person first.
        asked: Extraction,
        /// Table 43's `/UF` or `/F` where the specification states one, and the
        /// `/EmbeddedFiles` key otherwise. **A name and not a path**: it is the document's own
        /// words, and turning it into somewhere on this machine is the host's decision (rule 2)
        /// — §7.11.4's own note is that `/F` is "a platform-dependent encoding".
        name: String,
        /// The file.
        bytes: Vec<u8>,
        /// The rest of the URI's fragment, where Annex O's `ef` is what asked for this file and
        /// something follows it. Undecoded, exactly as [`crate::Command::Open`]'s is.
        ///
        /// §O.2.1, Table Annex O.3's `ef` row:
        ///
        /// > Any remaining parameters after this parameter apply to the selected embedded file.
        ///
        /// **A host that opens these bytes as a document hands this straight back** as
        /// `Command::Open`'s `fragment`, and the sentence is carried out: the page, the search or
        /// the highlight after `ef` applies to the file that came out rather than to the one it
        /// came out of. A host that does not open embedded files ignores it and loses nothing it
        /// had — `Event::Reported` has already said, in words, that the fragment continued.
        ///
        /// It is here rather than left to a host to split for itself because splitting it is
        /// §O.2's grammar, and six consumers re-deriving that grammar is six chances to disagree
        /// about where a parameter ends. `None` for [`crate::Command::Extract`] and for
        /// §12.5.6.15's annotation, which have no URI behind them at all. ADR 0431.
        fragment: Option<String>,
    },
    /// §13.2.4.2's media clip data, which §13.2.2 called viable, handed over for a player.
    ///
    /// **What `CLAUDE.md`'s clause 13 entry admits and no more**: the media file "handed to this
    /// machine's own player under *A document's restrictions are the reader's to set*". Handed
    /// over rather than played, for [`Self::OpenUri`]'s reason — starting a program on a document's
    /// word is a decision about this machine — and sent only after the reader's level for
    /// `pdf_model::restriction::Operation::HandOverMedia` let it through. A host that starts no
    /// player says so; the [`Self::Reported`] before this one has already said what the clip is and
    /// why it was chosen. ADR 1961.
    ///
    /// A sound whose object holds its own samples carries them as well, in `sound`: a window that
    /// plays §13.3's sounds itself, behind the same level, decodes those rather than the file
    /// written for a player (ADR 3301).
    Media {
        /// Which document.
        document: DocumentId,
        /// Table 285's `/CT`, the type a player is chosen by.
        content_type: Option<String>,
        /// The clip's data.
        media: Media,
        /// §13.3's own samples, where the clip is a sound object holding them — `None` for every
        /// other clip. Boxed so that a field most clips leave empty does not widen every event.
        sound: Option<Box<SoundData>>,
    },
    /// §12.6.4.14's rendition action asked to stop, pause or resume "any rendition being played in
    /// association with the annotation specified by AN" (Table 218's `/OP` 1, 2 and 3).
    ///
    /// **The window holds the association, so the window performs it.** A rendition plays in the
    /// window's own player or is handed to this machine's, and only the window knows which, and
    /// whether it still plays: a sound it plays carries its annotation in
    /// [`SoundData::rendition`], and the window acts on that sound where it is the one associated,
    /// and says the clause's "there is no effect" where none is. A clip handed to this machine's
    /// player left this program's reach when it was handed over; a host that handed it to a player
    /// it can command may do the same with it. ADR 3433.
    OperateMedia {
        /// Which document.
        document: DocumentId,
        /// Table 218's `/AN`, which the action names.
        annotation: pdf_syntax::ObjectId,
        /// What to do with the rendition associated with it.
        operation: MediaOperation,
    },
    /// §13.4's Table 306 `/Poster` `true` on a movie annotation of a page that came onto the
    /// screen: "the poster image shall be retrieved from the movie file".
    ///
    /// **The picture is the window's to decode**, as a movie this program plays is: the page
    /// renderer decodes no video, so the movie's file crosses here once for each annotation while
    /// its document is open, and a window that shows video
    /// ([`crate::Command::ShowsVideoHere`]) decodes its first picture in the media worker and draws
    /// it over the annotation's rectangle ([`crate::Query::Screen`]) until the movie plays, and
    /// again after it stops. Raised only for a movie that window would play — an embedded MP4
    /// file of `video/` type — and every other `/Poster` `true` is said in the page's report.
    /// Not a hand-over, so no reader's level stands in front of it: a poster is what the page
    /// shows, and the movie's file never leaves this program (ADR 3609).
    Poster {
        /// Which document.
        document: DocumentId,
        /// The movie annotation, whose `/Rect` the poster is drawn in.
        annotation: pdf_syntax::ObjectId,
        /// The movie file, an MP4 file read only by the media worker.
        movie: Vec<u8>,
        /// How the picture is fitted to the rectangle: the fit the movie plays with, so the poster
        /// stands where the movie's first picture will.
        fit: pdf_model::media::Fit,
        /// Table 306's `/Rotate` in clockwise quarter turns, which turns the poster as it turns
        /// the movie (`pdf_model::media::Playing::quarter_turns`, ADR 3817).
        quarter_turns: u8,
    },
    /// An operation was not performed, because the document restricts it and this reader is
    /// obeying (§7.6.4.2, §12.8.2.2, §12.8.6).
    ///
    /// **Not [`Self::Reported`]**, and the difference is the point: `Reported` says what the
    /// *document* could not do, and this says what the *reader's own policy* did. Telling a
    /// person that a document is defective when what happened is that their program obeyed it
    /// would be a false statement about the file.
    ///
    /// It carries the operation as well as the sentences, so that it can become a **question**
    /// — and it has (ADR 0814): [`Self::Asking`] is the
    /// same list under [`crate::RestrictionLevel::Ask`] and [`Self::Warned`] under
    /// [`crate::RestrictionLevel::Warn`]. **This one is the answer of exactly one level**,
    /// [`crate::RestrictionLevel::On`], which is how the level is named on it; the bit is named in
    /// the notes, by `pdf_model::restriction::Bit::position`, where §7.6.4.2's Table 22 is what
    /// withheld it.
    ///
    /// [`crate::Command::Restrict`] with [`crate::RestrictionLevel::Off`] is what stops it.
    Refused {
        /// Which document.
        document: DocumentId,
        /// What was not done.
        operation: pdf_model::restriction::Operation,
        /// One sentence per restriction that applied, already worded for a person.
        ///
        /// Every one of them rather than the first: §12.8.6 makes a permission granted only if
        /// "allowed by each permission handler that is present in the permissions dictionary as
        /// well as by the security handler", so two clauses can withhold one operation and a
        /// person being asked is owed both reasons.
        notes: Vec<String>,
    },
    /// An operation the document restricts is waiting on the person's answer — the answer of
    /// [`crate::RestrictionLevel::Ask`], and the *ask before the operation* level of `CLAUDE.md`'s
    /// four.
    ///
    /// The host puts the notes to the person and sends [`crate::Command::Answer`]; the viewer
    /// holds the edit, resolved, in the meantime, and nothing is done — not the edit, not
    /// [`Self::Dirty`] — until a `yes` arrives. A host that cannot ask answers `false`, out loud,
    /// which is what a closed dialogue means everywhere else; going ahead unasked would be
    /// [`crate::RestrictionLevel::Off`] under another name. The shape is
    /// [`Self::PasswordRequired`]'s. ADR 0814.
    Asking {
        /// Which document.
        document: DocumentId,
        /// What is waiting.
        operation: pdf_model::restriction::Operation,
        /// One sentence per restriction that applied, worded as a question's reasons.
        notes: Vec<String>,
        /// Which question this is, for [`crate::Command::InAnswerTo`] (ADR 9837).
        number: QuestionNumber,
    },
    /// A document's first script is waiting on the person's answer — RFC 0008 section 6.3's *ask*
    /// level, put once per document at the first trigger that would run one.
    ///
    /// The host puts the script and its first line to the person and sends
    /// [`crate::Command::AnswerScripts`]. Until then nothing of the document's runs and every
    /// script says it is waiting; a host that cannot ask answers `false`, which is what a closed
    /// dialogue means everywhere else (ADR 1616).
    AskingToRunScripts {
        /// Which document.
        document: DocumentId,
        /// Who runs the first script the document handed over — `the calculate script of Total`.
        script: String,
        /// That script's first line that says anything, cut where a card can show it.
        first_line: String,
        /// Which question this is, for [`crate::Command::InAnswerTo`] (ADR 9837).
        number: QuestionNumber,
    },
    /// A document's script asks the person something — Adobe's `app.alert` or `app.response`,
    /// which RFC 0008 section 4.2 gives a host the way every other question here has one.
    ///
    /// The host puts the question on a dialogue whose title names the document, with the buttons
    /// [`crate::AlertButtons::buttons`] lists or an entry holding the default, and sends
    /// [`crate::Command::AnswerScript`]; a dialogue closed without a press answers
    /// [`crate::ScriptAnswer::dismissed`]. A host with no dialogue answers
    /// [`crate::ScriptAnswer::Unanswerable`] and says so — never silence, which would hold the
    /// script until its wait ran out (ADR 1628).
    ScriptAsking {
        /// Which document's script asks.
        document: DocumentId,
        /// What it asks.
        question: crate::ScriptQuestion,
        /// Which question this is, for [`crate::Command::InAnswerTo`] (ADR 9837).
        number: QuestionNumber,
    },
    /// The question [`Self::ScriptAsking`] put for this document is no longer asked: its wait ran
    /// out, and the runner answered it as a closed dialogue answers (ADR 1627) — so the host drops
    /// the dialogue or the card it shows, and an answer the person gives it afterwards reaches
    /// nothing.
    ///
    /// Sent before a later question of the same document's, so that a host reading events in order
    /// drops the old card before it puts the new one. A host that holds the window open without
    /// any command arriving sends [`crate::Command::Tick`] of no time when the wait would run out,
    /// which is what makes the viewer ask (ADR 1643).
    ScriptQuestionWithdrawn {
        /// Which document's question.
        document: DocumentId,
    },
    /// A document's script asked for a sound: `app.beep`, one of the reference's five (ADR 1702).
    ///
    /// The sound is the host's to play, as a dialogue is the host's to draw. A host whose toolkit
    /// plays one system sound plays it for all five; a host with none says so by name — never
    /// silence, which would leave a script that signals a person by sound signalling nobody.
    Beep {
        /// Which document's script.
        document: DocumentId,
        /// Which sound it asked for.
        sound: pdf_model::view::Sound,
    },
    /// A document's script asked something of the host's console: `console.show`, `hide` or
    /// `clear` (ADRs 1762, 1771).
    ///
    /// The console is the host's, as a sound is: a host that shows script lines in a pane carries
    /// the request out against [`pdf_model::view::ConsoleRequest::at`], and one whose console is
    /// its log says what it did with it — never silence.
    Console {
        /// Which document's script.
        document: DocumentId,
        /// What it asked, and at which of the document's script sentences.
        request: pdf_model::view::ConsoleRequest,
    },
    /// An operation the document restricts was performed, and this is what the document said —
    /// the answer of [`crate::RestrictionLevel::Warn`], and the *warn before the operation* level
    /// of `CLAUDE.md`'s four.
    ///
    /// Sent **after** the edit and after the [`Self::Dirty`] it caused, so that a host reading
    /// events in order sees the state change and then the sentence about it; the sentence says
    /// the operation was done anyway, so that it cannot be read as a refusal. ADR 0814.
    Warned {
        /// Which document.
        document: DocumentId,
        /// What was done.
        operation: pdf_model::restriction::Operation,
        /// One sentence per restriction that applied, worded for after the fact.
        notes: Vec<String>,
    },
    /// [`crate::Command::Copy`] went ahead: the selected text, in both of §14.8.2.5's orders.
    ///
    /// **An event rather than an answer, because a copy is an operation and a readback is not.**
    /// §7.6.4.2's bit 5 restricts taking text out of the document, so a copy has to be able to be
    /// refused, asked about and warned of like every other operation — which a
    /// [`crate::Query`] cannot be, since a query produces no events and nothing can wait on one.
    /// A copy at [`crate::RestrictionLevel::On`] sends [`Self::Refused`] and this event does not
    /// arrive; at `Ask` it arrives only after [`crate::Command::Answer`] says to proceed.
    ///
    /// **Both orders, because the choice between them is the host's and is already made once.**
    /// §14.8.2.5.1 defines a page content order and a logical content order and says they
    /// "should" coincide without requiring it; `viewer_host::copied` is the one place in this
    /// tree that decides which a clipboard gets, and it takes exactly these two values. Nothing
    /// is sent where nothing is selected.
    Copied {
        /// Which document.
        document: DocumentId,
        /// §14.8.2.5's logical content order, where the structure tree reaches every byte of the
        /// selection — `None` otherwise, which is [`crate::Query::LogicalSelection`]'s own rule
        /// and not a failure.
        logical: Option<String>,
        /// The same characters in page content order, which is what
        /// [`crate::Query::Selection`] answers with and what a host falls back to.
        page_order: String,
    },
    /// Display the drop-down list of the choice field `field` now: the grant of
    /// [`crate::Command::OpeningList`], once the list's opening has run its document's scripts
    /// (XFA 3.3 page 392's `preOpen`).
    ///
    /// **A grant, and an event, for [`Self::Printing`]'s reason**: a hybrid form's `preOpen`
    /// script may set `$event.cancelAction`, which page 399 says cancels "whatever action fired
    /// the event", and the reader's level for `fill` decides whether that keeps the list closed,
    /// so the opening has to be refusable, askable and warnable. At
    /// [`crate::RestrictionLevel::On`] after a cancelling script this does not arrive and
    /// [`Self::Refused`] does; at `Ask` it arrives only after [`crate::Command::Answer`] says to
    /// proceed. For every other field and document it arrives at once. A host displays the list
    /// when this arrives and not before, and then sends [`crate::Command::OpenedList`] (ADR 2791).
    ListOpens {
        /// Which document.
        document: DocumentId,
        /// §12.7.4.2's fully qualified name of the choice field whose list to display.
        field: pdf_model::view::QualifiedName,
    },
    /// [`crate::Command::Print`] went ahead: the document is interpreted for paper until
    /// [`crate::Printing::Finish`].
    ///
    /// **The grant, and an event rather than an answer for [`Self::Copied`]'s reason**: §7.6.4.2's
    /// bit 3 restricts printing, so the operation has to be refusable, askable and warnable, and
    /// only an event arrives after a person has answered a question. At
    /// [`crate::RestrictionLevel::On`] with the bit withheld this does not arrive and
    /// [`Self::Refused`] does; at `Ask` it arrives only after [`crate::Command::Answer`] says to
    /// proceed.
    ///
    /// From here until [`crate::Printing::Finish`], §8.11.4.5's `Print` usage applications are in
    /// force, Table 167's bit 3 decides which annotations are drawn, and §12.5.6.22's watermarks
    /// are placed against the sheet — on the pages [`crate::Query::PrintPage`] hands out *and* on
    /// the ones already on the screen, which is what makes the window a preview of its own output.
    Printing {
        /// Which document.
        document: DocumentId,
        /// How many pages it has, so that a dialogue can offer a range without a second query.
        ///
        /// The same number [`crate::Query::PageCount`] answers, sent because a print dialogue
        /// needs it at exactly this moment and §12.2's `/PrintPageRange` is stated against it.
        pages: usize,
        /// What §7.6.4.2's Table 22 bit 12 leaves of the job.
        ///
        /// **Carried on the grant rather than asked for afterwards**, because the two facts are
        /// decided together and a host that had to ask could open its dialogue on a destination
        /// the document withholds. [`crate::Fidelity::Degraded`] arrives with an
        /// [`Self::Refused`] naming
        /// `pdf_model::restriction::Operation::PrintFaithfully` beside it — the printing is
        /// granted and the fidelity is not, which is the pair Table 22 states. ADR 1203.
        fidelity: crate::Fidelity,
        /// Whether the dialogue's print scaling is held to the document's `/PrintScaling`.
        ///
        /// §12.2, Table 147's `/Enforce` asks that the preference "shall not be overridden by
        /// subsequent selections in the application user interface", and `true` is the reader's
        /// level for `pdf_model::restriction::Operation::OverridePreference` obeying it — `on`, or
        /// a `no` at `ask` — so a host offers the document's scaling only, or says it cannot hold
        /// its toolkit's control to it. `false` leaves the choice the reader's (ADR 2840).
        scaling_held: bool,
    },
    /// [`crate::Command::Archive`] went ahead: here is the file, and the host runs the converter.
    ///
    /// **The grant, for [`Self::Printing`]'s reason**: Table 22's bit 11 restricts assembling a
    /// document into a new one, so at [`crate::RestrictionLevel::On`] with the bit withheld this
    /// does not arrive and [`Self::Refused`] does, and at `Ask` it arrives only after
    /// [`crate::Command::Answer`] says to proceed. Having arrived, the reader's level has been
    /// answered, so the host converts with the restriction level off rather than asking a second
    /// time (ADR 1954).
    ///
    /// **The bytes are the file as it was opened**, not the window's unsaved edits: what is
    /// converted is what a producer wrote, the immutable `pdf_syntax::Document` this crate reads,
    /// and an edit a person wants in the archive is saved first and the saved file converted.
    /// A `FileBytes` is a handle, so carrying it copies nothing.
    Archiving {
        /// Which document.
        document: DocumentId,
        /// The file, as this crate opened it.
        bytes: pdf_syntax::FileBytes,
        /// What the person asked for, as [`crate::Command::Archive`] stated it.
        asked: crate::Archiving,
    },
    /// The files [`crate::Query::Attachments`] and [`crate::Query::ExternalFiles`] answer are not
    /// what they last answered: a file was attached or detached, an undo or a redo crossed such an
    /// edit, or the page in view became another and one of the two carries files of its own —
    /// §14.13.4's `/AF`, and what its annotations carry. Ask again.
    ///
    /// A turn between two pages that carry none says nothing, which is every turn of most
    /// documents: the document's own files are the same on every page (ADR 9766).
    ///
    /// A fact a host cannot work out for itself, which is the test this vocabulary applies to a
    /// message: a host sent the edit, but it did not send the *verdict* — an attach under
    /// [`crate::RestrictionLevel::On`] changed nothing — and an undo names no edit at all. Sent
    /// once per command that moved the list, however many entries it moved by. ADR 0814.
    AttachmentsChanged {
        /// Which document.
        document: DocumentId,
    },
    /// The file a link in `document` named opens under `into`, in another viewer, which is told
    /// [`crate::Command::ReachedBy`] with this `link` and handed the file that was supplied.
    ///
    /// Raised only where [`crate::Command::OpensElsewhere`] offered the name (ADR 11718).
    ReachedElsewhere {
        /// The document the link is in.
        document: DocumentId,
        /// The name it opens under.
        into: DocumentId,
        /// The link: the file's name, and the place in it.
        link: Box<pdf_model::action::RemoteGoTo>,
    },
    /// The pages are in another order than they were, or are others: a number a host keeps for a page,
    /// a picture it drew of one and the outline it shows are of what was open before. Ask again. The
    /// page in front follows in [`Self::PageChanged`] (ADR 11675).
    PagesRearranged {
        /// Which document.
        document: DocumentId,
        /// Where each page that was open stands now, by the place it had, or nothing where it went: what a
        /// host holds of a page can follow it (ADR 11705).
        went: Vec<Option<usize>>,
        /// What led to the pages a person just took out. Empty for anything else, an Undo or a Redo among it.
        led: crate::LedThere,
    },
    /// The list [`crate::Query::Layers`] answers, or the state of a group in it, is not what it
    /// last was. Ask again.
    ///
    /// Sent once a command has ended, whatever moved a group: the panel's own switch, the others
    /// Table 99's `/RBGroups` turned off with it, §12.6.4.13's set-OCG-state action, a script, or
    /// §8.11.4.4's readjustment to the magnification — and where `/ListMode` is `VisiblePages`, a
    /// change of the pages on the screen. Never sent by a command that moved nothing, so a panel
    /// whose switch a level refused or is still asking about has to be put back by the host that
    /// moved it (ADR 9769).
    LayersChanged {
        /// Which document.
        document: DocumentId,
    },
    /// What could not be drawn on the page that was just interpreted.
    ///
    /// Trap 5's channel: every layer of this program reports what it could not handle rather
    /// than falling back to something plausible, and this is where that reaches a person. An
    /// empty list is never sent — a page with nothing to report sends no event at all.
    Reported {
        /// Which document.
        document: DocumentId,
        /// Which page, zero-based, or `None` for something said about the document itself.
        ///
        /// Both exist and they are different statements. §12.11's requirements, §12.8's
        /// signatures and §7.11.4's attachments are claims about the *file*, and a person
        /// deciding whether to trust what they are looking at needs them before any page is
        /// drawn; everything else here is about the page on the screen.
        page: Option<usize>,
        /// One sentence per distinct thing, already worded for a person.
        notes: Vec<String>,
    },
    /// A step of [`crate::Command::Find`] read one page, and what it found there.
    ///
    /// **The only event a host has to pump.** A search's answer is not known until the pages have
    /// been read and this crate has neither a thread nor a clock to read them with (rules 3 and
    /// 4), so a step reads one page and says how many are left; a host sends
    /// [`crate::Find::Continue`] until `remaining` is zero, at whatever rate its own repaint
    /// allows.
    ///
    /// Three answers, and a host needs all three: `found` set is the occurrence, which is by then
    /// the selection and on the page being shown; `found` empty with `remaining` above zero is a
    /// search still going; and `found` empty with `remaining` zero is a document that does not
    /// contain the string.
    Searched {
        /// Which document.
        document: DocumentId,
        /// Where the occurrence is, or `None` where this step found none.
        found: Option<Found>,
        /// How many pages are still to be read before the search has an answer.
        ///
        /// What a progress indicator counts down, and what says whether to pump again.
        remaining: usize,
        /// Whether the scan has passed the end of the document and come round to the beginning.
        ///
        /// A fact only this crate holds — a host knows neither where the search began nor which
        /// pages it has read — and the one every find bar puts into words.
        /// [`crate::Command::Find`] started from Annex O's `search` never wraps, so this is
        /// always `false` for it.
        wrapped: bool,
    },
}

/// What asked for §7.11.4's bytes, and the reason [`Event::Extracted`] carries it.
///
/// **The annex that made this necessary is the one that says why.** ISO 32000-2 §O.2.1, Table
/// Annex O.3's `ef`:
///
/// > Security should be strongly considered when opening an embedded file. When opening a file
/// > that is not from a trusted source, a PDF processor may choose to prompt the user or even
/// > prevent opening of the file.
///
/// That sentence is attached to that parameter and to no other, and §O.1 says why: a fragment
/// identifier is "useful primarily when referring to them from external to the PDF such as a web
/// page or web API". A URI is somebody else's sentence far more often than a click is, so the two
/// are not the same request even though they produce the same bytes — and a host that wrote a file
/// to disk for one has to be able to decline for the other. ADR 0310.
///
/// This crate takes no view of which is safe. It says which happened, once, where a host can see
/// it; the four levels `doc/todo/38` describes are built on top of this rather than inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extraction {
    /// A person who chose the file: [`crate::Command::Extract`], a row of the files panel.
    Asked,
    /// Annex O's `ef` parameter: the URI the document was opened from named the file, and nobody
    /// pressed anything.
    Fragment,
    /// A click on an annotation that carries files — §12.5.6.15's `/FS`, §14.13.9's `/AF`,
    /// §13.7.2.3.2's rich media assets — which extracts them and offers each, and stores none.
    ///
    /// ISO 32000-2 §12.5.6.15: "activating the annotation extracts the embedded file and gives
    /// the user an opportunity to view it or store it in the file system". The extraction is the
    /// click's and the store is a second act, so a host shows what was offered and writes nothing
    /// until a person chooses the file, which arrives as [`Self::Asked`] (ADR 4032).
    Activated,
}

/// A sound as the document holds it, after Table 5's filters and before any decoding: what
/// [`Event::Media`] carries beside the clip for a window that plays the sound itself.
///
/// Undecoded on purpose: the samples are the document's bytes, and a window decodes them only in
/// its confined media worker (ADR 3297), so this crate hands them over as they stand (ADR 3301).
#[derive(Debug, Clone, PartialEq)]
pub struct SoundData {
    /// The bytes, and what they are.
    pub recording: Recording,
    /// How it is played: §13.2.5's play parameters — Table 291's for a rendition's clip, Table
    /// 212's for a sound action's sound, the defaults for every other source (ADRs 3341, 3350).
    pub playing: pdf_model::media::Playing,
    /// Where it plays on the page: the screen annotation a rendition action's Table 218 `/AN`
    /// names and Table 294's background for its rectangle, where the rendition plays in that
    /// rectangle (`/W` 3); `None` for a hidden window and for every sound no rendition plays. A
    /// window hands it back in [`crate::Command::PlayingIn`] while the sound plays (ADR 3407).
    pub screen: Option<Screen>,
    /// The screen annotation a rendition action associated the sound with — Table 218's `/AN` —
    /// whatever its window type, so that a later action naming the annotation reaches it
    /// ([`Event::OperateMedia`]); `None` for a sound no rendition action plays (ADR 3433).
    pub rendition: Option<Associated>,
    /// The floating or full-screen window of the host's own a clip's pictures are shown in —
    /// Table 294's `/W` 0 or 1 — for a host that said it opens one
    /// ([`crate::Command::OpensMediaWindows`]); `None` for every other sound (ADR 3585).
    pub window: Option<pdf_model::media::Window>,
}

/// A sound's association with the screen annotation a rendition action named (ISO 32000-2
/// §12.6.4.14, Table 218's `/AN`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Associated {
    /// The screen annotation (§12.5.6.18).
    pub annotation: pdf_syntax::ObjectId,
    /// Whether the action was Table 218's `/OP` 4 — "\[i]f a rendition is already associated
    /// with the annotation, resume the rendition if it is paused; otherwise, do nothing" — rather
    /// than `/OP` 0, which stops the one already associated and plays this one.
    pub or_resume: bool,
    /// Whether the annotation is a rich media annotation whose activation invoked a view naming a
    /// snapshot: ISO 32000-2 §13.7.2.3.5's "If the Snapshot entry exists, the image it describes
    /// shall be displayed in place of the current artwork". The page draws the image while a
    /// player holds the clip ([`crate::Command::InHand`], ADR 3889), so a player that holds one
    /// holds its pictures back and draws its controller bar over the image (ADR 4080).
    pub snapshot: bool,
}

/// Table 218's `/OP` 1, 2 and 3: what [`Event::OperateMedia`] asks of the rendition associated with
/// an annotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaOperation {
    /// `1`: "Stop any rendition being played in association with the annotation specified by AN,
    /// and remove the association. If no rendition is being played, there is no effect."
    Stop,
    /// `2`: "Pause any rendition being played in association with the annotation specified by AN.
    /// If no rendition is being played, there is no effect."
    Pause,
    /// `3`: "Resume any rendition being played in association with the annotation specified by AN.
    /// If no rendition is being played or the rendition is not paused, there is no effect."
    Resume,
}

impl MediaOperation {
    /// Table 218's `/OP` value, for a sentence.
    #[must_use]
    pub const fn op(self) -> u8 {
        match self {
            Self::Stop => 1,
            Self::Pause => 2,
            Self::Resume => 3,
        }
    }

    /// The verb, for a sentence.
    #[must_use]
    pub const fn verb(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::Pause => "pause",
            Self::Resume => "resume",
        }
    }
}

/// A screen annotation a sound plays in, and what is painted over its rectangle meanwhile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    /// The screen annotation (ISO 32000-2 §12.5.6.18).
    pub annotation: pdf_syntax::ObjectId,
    /// Table 294's `/B` and `/O`.
    pub background: pdf_model::media::Background,
}

/// What a [`SoundData`]'s bytes are.
#[derive(Debug, Clone, PartialEq)]
pub enum Recording {
    /// §13.3's sound object holding its own samples.
    Samples {
        /// Table 305's `/R`, `/C`, `/B` and `/E`, read.
        format: pdf_model::media::SampleFormat,
        /// The sound object's data after Table 5's filters.
        data: Vec<u8>,
    },
    /// §13.2.4.2's embedded RIFF WAVE file, a media rendition's clip: the whole file, whose header
    /// only the confined media worker reads (ADRs 3349, 3350).
    Wave(Vec<u8>),
    /// §13.2.4.2's embedded MP4 file of sound alone, a media rendition's clip: the whole file, whose
    /// boxes and AAC stream only the confined media worker reads (ADRs 3381, 3384).
    Mp4(Vec<u8>),
    /// §13.2.4.2's embedded MP4 file of `video/` type, a media rendition's clip judged for a host
    /// that shows video itself (`Command::ShowsVideoHere`): the whole file, whose boxes, H.264
    /// pictures and AAC sound only the confined media worker reads (ADR 3538).
    Mp4Video(Vec<u8>),
}

impl Recording {
    /// How many bytes it is, for a sentence.
    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Self::Samples { data, .. } => data.len(),
            Self::Wave(file) | Self::Mp4(file) | Self::Mp4Video(file) => file.len(),
        }
    }

    /// Whether it holds no bytes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// What [`Event::Media`] hands over: Table 285's `/D`, in the form a player is given it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Media {
    /// §7.11.4's embedded file, decoded. **A name and not a path**, as [`Event::Extracted`]'s.
    Embedded {
        /// Table 43's `/UF` or `/F`.
        name: String,
        /// The file.
        bytes: Vec<u8>,
    },
    /// §7.11.5's URL, which a player is given as it stands.
    Url(String),
    /// A file outside the document, named by its specification — the document's words, not a
    /// path, which turning into one is the host's decision as `Event::NeedsFile`'s name is.
    File(String),
}

impl Media {
    /// What is handed over, in a phrase for a host's sentence.
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::Embedded { name, bytes } => format!("{name:?}, {} bytes", bytes.len()),
            Self::Url(url) => url.clone(),
            Self::File(name) => format!("the file {name:?}"),
        }
    }
}

/// Where a [`crate::Command::Find`] landed.
///
/// The page and the range, and deliberately not the shapes: the occurrence is now the selection,
/// so [`crate::Query::Selection`] answers with the quadrilaterals over it in the host's own
/// colour, exactly as it does for a drag. A find bar draws every occurrence on the page from
/// [`crate::Query::Find`] and lets the selection mark which one is current, which is why this
/// carries no second kind of highlight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    /// Which page it is on, zero-based. The page being shown by the time this arrives.
    pub page: usize,
    /// The byte range of that page's readback it covers — [`crate::Query::Selection`]'s offsets.
    ///
    /// Half-open, `from` first. The same string [`crate::Selected::text`] is a slice of.
    pub range: (usize, usize),
}

/// A page, resolved to drawing commands, and the resolution to draw it at.
///
/// Self-contained on purpose: everything a worker needs is here, so it can be sent to another
/// thread or another process without reaching back into the viewer for anything. That is what
/// makes rule 4 hold — the viewer hands out work rather than lending out state.
#[derive(Debug, Clone)]
pub struct RenderRequest {
    /// Identifies this request. Send it back unchanged.
    ///
    /// A [`crate::Command::RenderReady`] whose token is not the one outstanding is dropped, so
    /// a worker that is slow costs a wasted render and never a wrong frame.
    pub token: RenderToken,
    /// Which document the page belongs to.
    pub document: DocumentId,
    /// Which page, zero-based.
    pub page: usize,
    /// The page's drawing commands, resolution-independent.
    ///
    /// Shared rather than owned because the viewer keeps it: a zoom or a scroll produces a new
    /// [`TargetSpec`] over the same list, which is the difference between re-rasterising and
    /// re-interpreting.
    pub list: Arc<DisplayList>,
    /// What to draw into, and the transform from page space to it.
    pub target: TargetSpec,
    /// Which state of the document's ink [`Self::list`] was interpreted against.
    ///
    /// **Two lists of the same page under the same ink are the same picture**, and this is the
    /// only thing that says so. [`Self::list`] identifies an *interpretation*: a page that leaves
    /// the arrangement and comes back is interpreted again and arrives as a different `Arc` over
    /// the same commands, which is indistinguishable — by the `Arc` alone — from a page whose ink
    /// genuinely changed. A host holding pixels of a page it drew earlier has to be able to tell
    /// those apart, and no host can derive the answer: what changes the ink is §8.11's layer
    /// switch, §12.5.5's appearance under the pointer, §12.7.5's field value, §6.3.2.2's
    /// delegated widgets and §12.6.4's actions, and which of a host's commands reaches one of
    /// those is this crate's business rather than a host's.
    ///
    /// It counts changes rather than naming them, and it is per document — `crate::open::Open`
    /// increments it in the one place that already decides what "the ink is stale" means. So the
    /// identity of a page's picture is `(document, page, ink)`: equal means the same commands,
    /// different means a picture to throw away, and [`Self::first_look`] is the one thing beside it.
    /// A page read while the document changed is asked for
    /// under the older ink it was read under until it is read again (ADR 10181,
    /// [`crate::Viewer::is_behind`]), so two requests made at once may carry two inks.
    ///
    /// It says nothing about the *target*: the same ink at a new magnification is the same
    /// picture at a different size, which is exactly the case [`Self::list`] is shared for.
    pub ink: u64,
    /// Whether [`Self::list`] is the page's first look, with a slow picture of it still coarse
    /// ([`crate::Viewer::takes_a_first_look`], ADR 10665).
    ///
    /// The page itself is asked for next, **under the same ink**, so the two are different pictures
    /// that [`Self::ink`] alone does not tell apart: a host draws this one and keeps nothing of it, no
    /// picture to stand in for the page later and no price of drawing it.
    pub first_look: bool,
}

impl Event {
    /// The save whose bytes this event hands over, for [`crate::Command::Written`], or `None` for
    /// an event that hands over none (ADR 10548).
    #[must_use]
    pub const fn save(&self) -> Option<crate::SaveNumber> {
        match self {
            Self::Saved { save, .. }
            | Self::Appended { save, .. }
            | Self::FreshCopy { save, .. } => Some(*save),
            _ => None,
        }
    }
}
