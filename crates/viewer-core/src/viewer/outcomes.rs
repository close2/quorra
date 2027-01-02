//! What an interaction asked of the host and what the host answered: files, passwords and the work
//! held behind them.

use pdf_model::action::{RemoteAct, RemoteGoTo};
use pdf_syntax::{FileBytes, SyntaxError};

use super::{Arriving, DocumentId, Hold, Route, Standing, Turn, Viewer};
#[cfg(doc)]
use crate::Command;
use crate::awaited::Requested;
use crate::command::Purpose;
use crate::event::Event;
use crate::interact;
use crate::open::Open;
use crate::questions::Settled;

/// What a link says that would have replaced a document holding edits no save has written.
pub(super) const UNSAVED: &str = "this link was not followed: its destination would replace this \
     document, whose changes are not saved — save it or undo them, and follow the link again";

/// Where a document an action reached opens, and what is said of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Under the name in reserve.
    Beside(&'static str),
    /// In place of the document the action was in.
    Instead(Option<&'static str>),
    /// Nowhere: the document the action was in holds the one place, and edits.
    Nowhere,
}

impl Place {
    /// What a person is told of it.
    const fn said(self) -> Option<&'static str> {
        match self {
            Self::Beside(said) => Some(said),
            Self::Instead(said) => said,
            Self::Nowhere => Some(UNSAVED),
        }
    }
}

impl Viewer {
    /// Takes the bytes a host was asked for on `id`'s behalf, or says that it declined: for the
    /// request `settled` found, which is the one the answer is to (ADR 9838).
    ///
    /// The document in front takes the whole of what follows. One behind it takes form data, a
    /// named page and a decline where it stands ([`Self::deliver`]); a jump moves what the reader
    /// sees, so the document comes to the front to make one (ADR 9742).
    pub(super) fn supply(
        &mut self,
        id: DocumentId,
        purpose: Purpose,
        settled: Settled,
        bytes: Option<&[u8]>,
        events: &mut Vec<Event>,
    ) {
        if !self.documents.contains_key(&id) {
            return;
        }
        if bytes.is_some() && purpose.is_a_jump() && self.focused != Some(id) {
            self.focused = Some(id);
            self.announce_page(events);
        }
        // A decline that finds a file held for §7.6.4.1's password is about that file: its prompt
        // was cancelled or ran out of attempts, and the hold ends here rather than waiting for
        // the next open of any name (ADR 1345). One that answers a request is about that request.
        if settled == Settled::AsItSays
            && bytes.is_none()
            && let Some(hold) = self
                .locked
                .take_if(|hold| hold.source == id && hold.locked.purpose() == Some(purpose))
        {
            self.withdraw(&hold, events);
            return;
        }
        let elsewhere = self.elsewhere.take();
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        let requested = match settled {
            Settled::Request(place) => open.awaited.take(purpose, place),
            Settled::AsItSays | Settled::OfTheOpenFile => None,
        };
        if let (Some(Requested::Document(link)), Some(bytes), Some(into)) =
            (&requested, bytes, elsewhere)
            && self.reached_elsewhere(id, link, bytes, into, events)
        {
            return;
        }
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        let outcome = match (requested, bytes) {
            // §12.7.8's named page in a second file, whose references wait in the view state
            // (ADR 1239).
            (Some(Requested::NamedPage(file)), Some(bytes)) => {
                match interact::read_named_pages(open, file, bytes) {
                    Ok(arrived) => {
                        self.named_pages_arrived(id, &arrived, events);
                        return;
                    }
                    Err(outcome) => *outcome,
                }
            }
            (Some(Requested::NamedPage(file)), None) => {
                interact::decline_named_page(open, &file, interact::NOT_SUPPLIED)
            }
            (Some(Requested::Import(import)), Some(bytes)) => {
                self.import(id, import, bytes, interact::Arrival::Action, events);
                return;
            }
            // §12.6.4.4's suspended walk, resumed against the root that arrived.
            (Some(Requested::Root(target)), Some(bytes)) => {
                interact::resume_root(open, &target, bytes)
            }
            // §12.6.4.3's jump, made against the file Table 203's `/F` named.
            // §12.6.4.6's launch runs the same route, and `resume_remote` reads the bytes'
            // header before it opens anything (ADR 1358).
            (Some(Requested::Document(remote)), Some(bytes)) => {
                interact::resume_remote(open, remote, bytes)
            }
            // §12.6.4.7's thread in another file (ADR 1239).
            (Some(Requested::Thread(threaded)), Some(bytes)) => {
                interact::resume_threaded(open, threaded, bytes)
            }
            // Bytes nothing asked for.
            (None, Some(_)) => return,
            // Trap 5 on the one path where a *host* declines: a click that silently does
            // nothing is indistinguishable from a click on nothing.
            (requested, None) => interact::decline(purpose, requested.as_ref()),
        };
        self.deliver(id, outcome, events);
    }

    /// Applies §12.7.8's form data a server answered a submission or a fetched import with —
    /// [`Command::Respond`].
    ///
    /// The document in front takes the whole of [`Self::apply`], exactly as an import-data action's
    /// file does. One behind it takes the values and the sentences, and is drawn again when it next
    /// comes to the front; what it cannot take is Table 253's second file, because
    /// [`Command::Supply`] answers the document in front, so that is declined out loud rather than
    /// asked for on behalf of a document nobody is looking at.
    pub(super) fn respond(
        &mut self,
        document: DocumentId,
        answers: crate::Answered,
        import: pdf_model::action::ImportData,
        bytes: &[u8],
        events: &mut Vec<Event>,
    ) {
        // Whatever becomes of the answer, the request it answers is held no longer.
        if answers == crate::Answered::Submission
            && let Some(open) = self.documents.get_mut(&document)
        {
            open.submitted.ended();
        }
        // A signed revision's view is read-only (ADR 3992): §12.7.8's values from a server would
        // be values nobody signed shown under the signature's name, so they are refused out loud
        // as a typed value is (ADR 8183).
        if let Some(refused) =
            self.read_only(document, pdf_model::restriction::Operation::FillInForm)
        {
            events.push(refused);
            return;
        }
        let Some(open) = self.documents.get_mut(&document) else {
            return;
        };
        // A fetched import reads as the import it is, whichever route asked for it, so that the
        // same parameter says the same sentence whether its file was beside the document or on a
        // server (ADR 1527).
        let arrival = match answers {
            crate::Answered::Submission => {
                // XFA 3.3 page 389: `postSubmit` fires once the returned data is marshalled and
                // before it is merged back, so that a script may examine it first (ADR 2702).
                open.view.activate_form_after_submit(&open.document, None);
                interact::Arrival::Answer
            }
            crate::Answered::Import => interact::Arrival::Action,
        };
        self.import(document, import, bytes, arrival, events);
    }

    /// §12.7.6.4's form data, read, asked about once at the reader's level, and applied or held
    /// (ADRs 8327, 8357; `CLAUDE.md` § *A document's restrictions are the reader's to set*).
    ///
    /// Four verdicts and four arms, [`Self::edit`]'s shape: *proceed* applies; *refuse* says why and
    /// applies nothing; *warn* applies and then says why; *ask* holds the file read — nothing of it
    /// applied, not one of Table 248's scripts run — for [`crate::Command::Answer`], with the
    /// question naming every annotation of the page the import would replace.
    fn import(
        &mut self,
        document: DocumentId,
        import: pdf_model::action::ImportData,
        bytes: &[u8],
        arrival: interact::Arrival,
        events: &mut Vec<Event>,
    ) {
        let Some(open) = self.documents.get_mut(&document) else {
            return;
        };
        let (held, outcome) = interact::read_import(open, import, bytes, arrival);
        let Some(held) = held else {
            self.deliver(document, outcome, events);
            return;
        };
        let (operation, standing) = self.import_standing(document, &held);
        match standing {
            Standing::Proceed => self.release_import(document, &held, outcome, events),
            Standing::Refuse(refused) => {
                self.deliver(document, outcome, events);
                events.push(refused);
            }
            Standing::Warn(notes) => {
                self.release_import(document, &held, outcome, events);
                events.push(Event::Warned {
                    document,
                    operation,
                    notes,
                });
            }
            Standing::Ask(notes) => {
                self.deliver(document, outcome, events);
                if let Some(open) = self.documents.get_mut(&document) {
                    super::editing::ask(
                        document,
                        open,
                        crate::open::Held::Import(Box::new(held)),
                        operation,
                        notes,
                        events,
                    );
                }
            }
        }
    }

    /// What the reader's levels say of applying `held`, asked once for the whole import.
    ///
    /// Its field values are filling in the form, asked as
    /// [`pdf_model::restriction::Operation::FillInForm`]; its annotations are annotating, asked as
    /// [`pdf_model::restriction::Operation::Annotate`] with Table 167's bit 8 on every annotation
    /// of the page a replacement takes away, as a deletion's are (ADR 8125), or puts under a new
    /// primary (ADR 10034); its pages are
    /// assembling, asked as [`pdf_model::restriction::Operation::Assemble`] with what a
    /// certification says of page templates (ADR 10040). Where it does more than one, the strictest
    /// verdict is the one carried out and a question carries the sentences of each that asks
    /// (ADR 4007), so a person is asked once.
    fn import_standing(
        &self,
        document: DocumentId,
        held: &interact::HeldImport,
    ) -> (pdf_model::restriction::Operation, Standing) {
        use pdf_model::restriction::{Operation, asserted, locked_in_place};
        let Some(open) = self.documents.get(&document) else {
            return (Operation::FillInForm, Standing::Proceed);
        };
        let policy = self.restrictions.under(open.restrictions);
        let fields = held
            .fills_fields()
            .then(|| Self::filling_in(document, open, policy));
        let annotations = held.places_annotations().then(|| {
            let replaced = open.view.import_replacements(&open.document, &held.data);
            // Bit 8 withholds a deletion and a change of "properties" alike, and a subordinate that
            // is pointed at its new primary has one changed (ADR 10034).
            let changed: Vec<pdf_syntax::ObjectId> = replaced
                .iter()
                .flat_map(|replacement| replacement.gone.iter().chain(&replacement.regrouped))
                .copied()
                .collect();
            let mut restrictions = asserted(&open.document, Operation::Annotate, None, None);
            restrictions.extend(locked_in_place(&open.document, &open.view, &changed));
            let level = policy.level(Operation::Annotate).level();
            let standing =
                match Self::worded(document, Operation::Annotate, level.verdict(restrictions)) {
                    // The question names what a `yes` takes away (ADR 8327).
                    Standing::Ask(mut notes) => {
                        notes.extend(replaced.iter().map(|replacement| {
                            interact::replacement_sentence(held.word(), replacement, true)
                        }));
                        Standing::Ask(notes)
                    }
                    other => other,
                };
            (Operation::Annotate, standing)
        });
        let pages = held
            .adds_pages()
            .then(|| Self::adding_template_pages(document, open, policy));
        [fields, annotations, pages]
            .into_iter()
            .flatten()
            .reduce(super::editing::stricter)
            .unwrap_or((Operation::FillInForm, Standing::Proceed))
    }

    /// Filling in `open`'s form, at the reader's level for it.
    fn filling_in(
        document: DocumentId,
        open: &Open,
        policy: crate::RestrictionPolicy,
    ) -> (pdf_model::restriction::Operation, Standing) {
        use pdf_model::restriction::{Operation, asserted};
        let operation = Operation::FillInForm;
        let restrictions = asserted(&open.document, operation, None, None);
        let level = policy.level(operation).level();
        (
            operation,
            Self::worded(document, operation, level.verdict(restrictions)),
        )
    }

    /// Adding §12.7.7's template pages to `open`, at the reader's level for assembling (ADR 10040).
    fn adding_template_pages(
        document: DocumentId,
        open: &Open,
        policy: crate::RestrictionPolicy,
    ) -> (pdf_model::restriction::Operation, Standing) {
        use pdf_model::restriction::{Operation, asserted_of_template_pages};
        let operation = Operation::Assemble;
        let restrictions = asserted_of_template_pages(&open.document);
        let level = policy.level(operation).level();
        (
            operation,
            Self::worded(document, operation, level.verdict(restrictions)),
        )
    }

    /// Table 253's second file, read: asked about at the reader's level of this moment, which may
    /// not be the one its import was let through at, and applied, declined or held (ADR 10046).
    ///
    /// What is asked is what its pages do: one added is assembling, and an appearance for a field's
    /// widget or a value for this document's own field is filling in the form, the strictest
    /// verdict carried out as [`Self::import_standing`]'s is.
    fn named_pages_arrived(
        &mut self,
        document: DocumentId,
        arrived: &interact::ArrivedPages,
        events: &mut Vec<Event>,
    ) {
        let Some(open) = self.documents.get_mut(&document) else {
            return;
        };
        let policy = self.restrictions.under(open.restrictions);
        let wanted = open.view.pages_awaited_of(&arrived.file);
        let fields = wanted
            .fills_fields
            .then(|| Self::filling_in(document, open, policy));
        let pages = wanted
            .adds_pages
            .then(|| Self::adding_template_pages(document, open, policy));
        let Some((operation, standing)) = [fields, pages]
            .into_iter()
            .flatten()
            .reduce(super::editing::stricter)
        else {
            self.named_pages_answered(document, arrived, true, events);
            return;
        };
        match standing {
            Standing::Proceed => self.named_pages_answered(document, arrived, true, events),
            Standing::Refuse(refused) => {
                self.named_pages_answered(document, arrived, false, events);
                events.push(refused);
            }
            Standing::Warn(notes) => {
                self.named_pages_answered(document, arrived, true, events);
                events.push(Event::Warned {
                    document,
                    operation,
                    notes,
                });
            }
            Standing::Ask(notes) => {
                let held = crate::open::Held::NamedPages(arrived.clone());
                if !super::editing::ask(document, open, held, operation, notes, events) {
                    self.named_pages_answered(document, arrived, false, events);
                }
            }
        }
    }

    /// The pages of a second file the reader's level let through, or did not: applied, or the
    /// references into the file declined by name. The next file waited for is asked for either way.
    pub(super) fn named_pages_answered(
        &mut self,
        document: DocumentId,
        arrived: &interact::ArrivedPages,
        proceed: bool,
        events: &mut Vec<Event>,
    ) {
        let Some(open) = self.documents.get_mut(&document) else {
            return;
        };
        let outcome = if proceed {
            interact::apply_named_pages(open, arrived)
        } else {
            interact::decline_named_page(open, &arrived.file, interact::NOT_LET_IN)
        };
        self.deliver(document, outcome, events);
    }

    /// The import [`Event::Asking`] held, answered `yes`: the file read when the question was
    /// asked is the one applied (ADR 8357).
    pub(super) fn import_answered(
        &mut self,
        document: DocumentId,
        held: &interact::HeldImport,
        events: &mut Vec<Event>,
    ) {
        self.release_import(document, held, interact::Outcome::default(), events);
    }

    /// Applies an import the reader's level let through, or the person answered `yes` to.
    fn release_import(
        &mut self,
        document: DocumentId,
        held: &interact::HeldImport,
        mut outcome: interact::Outcome,
        events: &mut Vec<Event>,
    ) {
        let Some(open) = self.documents.get_mut(&document) else {
            return;
        };
        interact::apply_import(open, held, &mut outcome);
        // Its field values are no entry of the log and its annotations are one, and a save writes
        // both (ADRs 1661, 8357).
        super::editing::say_the_mark(document, open, events);
        self.deliver(document, outcome, events);
    }

    /// An outcome about `document`: the whole of [`Self::apply`] for the document in front, and
    /// [`Self::apply_behind`] for one behind it.
    fn deliver(
        &mut self,
        document: DocumentId,
        outcome: interact::Outcome,
        events: &mut Vec<Event>,
    ) {
        if self.focused == Some(document) {
            self.apply(document, outcome, events);
        } else if let Some(open) = self.documents.get_mut(&document) {
            Self::apply_behind(document, open, outcome, events);
        }
    }

    /// [`Command::Unanswered`]: a submission that ended with no form data to import fires the
    /// `postSubmit` events XFA 3.3 page 447 runs "\[w]hether or not the submit succeeded" (ADR
    /// 2764).
    ///
    /// The document need not be the one in front, for [`Self::respond`]'s reason; what a script
    /// changed is drawn when it next is, and nothing else follows from it.
    pub(super) fn unanswered(&mut self, document: DocumentId) {
        let Some(open) = self.documents.get_mut(&document) else {
            return;
        };
        // Before the events, which may submit again.
        open.submitted.ended();
        if open.view.activate_form_after_submit(&open.document, None) {
            open.stale();
        }
    }

    /// What an outcome about a document behind the one in front can still do: its values, its
    /// sentences, and a redraw when it next comes to the front.
    ///
    /// Table 253's second file is declined out loud rather than asked for, because a question on
    /// behalf of a document nobody is looking at is one nobody can place.
    fn apply_behind(
        document: DocumentId,
        open: &mut Open,
        mut outcome: interact::Outcome,
        events: &mut Vec<Event>,
    ) {
        if outcome.redraw {
            open.stale();
        }
        // Each decline may name the next file an import waits for, which is declined as well.
        let mut wanted = std::mem::take(&mut outcome.needs_file);
        while let Some(requested) = wanted.pop() {
            let declined = match &requested {
                Requested::NamedPage(file) => {
                    interact::decline_named_page(open, file, interact::NOT_SUPPLIED)
                }
                other => interact::decline(other.purpose(), Some(other)),
            };
            outcome.notes.extend(declined.notes);
            wanted.extend(declined.needs_file);
        }
        if !outcome.notes.is_empty() {
            events.push(Event::Reported {
                document,
                page: Some(open.page_index),
                notes: outcome.notes,
            });
        }
    }

    /// §12.7.8's named page whose file asked for §7.6.4.1's password, retried with one.
    ///
    /// The file is read under the bounds of the document that named it and drawn into that
    /// document, which is the only one it was ever for. Nothing opens under the name the prompt was
    /// raised under, so where that name is not the source's own it is closed, which is how a host
    /// holding it for the file learns the file has been read (ADR 1335).
    pub(super) fn supply_held(
        &mut self,
        hold: Hold,
        bytes: FileBytes,
        password: Option<&crate::Secret>,
        events: &mut Vec<Event>,
    ) {
        let interact::Held::NamedPage(file) = &hold.locked.held else {
            return;
        };
        let file = file.clone();
        let read = Open::read(bytes, password, self.recipient.as_ref(), hold.locked.limits);
        if matches!(read, Err(SyntaxError::PasswordRequired)) {
            let asked = hold.asked;
            self.locked = Some(hold);
            events.push(Event::PasswordRequired { document: asked });
            return;
        }
        if hold.asked != hold.source {
            events.push(Event::Closed(hold.asked));
        }
        // The document that named the file, where it is still waiting for this one: a file whose
        // references were declined meanwhile has nothing left to give.
        let Some(open) = self
            .documents
            .get_mut(&hold.source)
            .filter(|open| open.view.file_awaited() == Some(file.as_str()))
        else {
            return;
        };
        match interact::named_pages_read(open, file, read) {
            Ok(arrived) => self.named_pages_arrived(hold.source, &arrived, events),
            Err(outcome) => self.deliver(hold.source, *outcome, events),
        }
    }

    /// A file held for §7.6.4.1's password, declined by the host that was asking about it.
    ///
    /// The name the prompt was raised under is given back where it is not the source's own, as
    /// after a named page's password was right, so a host holding it learns the file is settled
    /// either way. What the decline says and leaves is [`interact::withdraw`]'s (ADR 1345).
    fn withdraw(&mut self, hold: &Hold, events: &mut Vec<Event>) {
        if hold.asked != hold.source {
            events.push(Event::Closed(hold.asked));
        }
        let Some(open) = self.documents.get_mut(&hold.source) else {
            return;
        };
        let outcome = interact::withdraw(open, &hold.locked);
        self.apply(hold.source, outcome, events);
    }

    /// Where the document an outcome brings goes, answered as the name it opens under when that is
    /// not `id`'s own, and what is said of the place. One with nowhere to go is taken out of the outcome, with the word of its
    /// landing.
    ///
    /// Table 203's and Table 204's `/NewWindow` is decided here because this is where the two halves
    /// meet: `interact` read the entry, and whether this program has a second place to put a
    /// document is the name `Command::Beside` left in reserve. Every answer but the plain one is
    /// said out loud — a person who asked for a second window and got one view is owed the
    /// difference, and so is one who got a second tab they did not ask this program for (trap 5,
    /// ADRs 1263, 9569).
    fn place(
        &mut self,
        id: DocumentId,
        outcome: &mut interact::Outcome,
    ) -> (Option<DocumentId>, Option<&'static str>) {
        let arrives = outcome.replacement.is_some()
            || outcome
                .locked
                .as_ref()
                .is_some_and(|locked| locked.opens_a_document());
        if !arrives {
            return (None, None);
        }
        let place = self.place_for(id, outcome.new_window);
        let into = match place {
            Place::Beside(_) => self.beside.take(),
            Place::Instead(_) => None,
            Place::Nowhere => {
                outcome.replacement = None;
                outcome.locked = None;
                outcome.landed = None;
                None
            }
        };
        (into, place.said())
    }

    /// §12.11.6's question about the document an outcome of `id` brings, before anything of it runs or
    /// is said: `CLAUDE.md`'s levels are asked however a document is reached (ADR 10044).
    ///
    /// One that may not be processed is taken out of the outcome with the word of its landing, and
    /// `said`, which is of the place it would have opened in, with it. A refusal is said of the document the action was in, which stays; a question is under
    /// `target`, the name the document would open under. Answers the warning, where that is the
    /// level.
    fn admit_the_replacement(
        &mut self,
        id: DocumentId,
        target: DocumentId,
        outcome: &mut interact::Outcome,
        said: &mut Option<&'static str>,
        events: &mut Vec<Event>,
    ) -> Option<Vec<String>> {
        let replacement = outcome.replacement.as_mut()?;
        // Every host-supplied value applies to "every open document and to every one opened
        // afterwards", which a document reached through an action is: it is shown in this window,
        // by this reader, under the answers they gave (ADR 1263).
        self.adopt(replacement);
        match self.admission(id, replacement) {
            Standing::Proceed => None,
            Standing::Warn(notes) => Some(notes),
            Standing::Refuse(refused) => {
                outcome.replacement = None;
                outcome.landed = None;
                *said = None;
                // The name held out for it is still nobody's.
                if target != id {
                    self.beside = Some(target);
                }
                events.push(refused);
                None
            }
            Standing::Ask(notes) => {
                let open = *outcome.replacement.take()?;
                let arriving = Arriving::of(open, None, Route::Link, outcome.landed.take());
                self.hold_for_an_answer(target, arriving, notes, events);
                None
            }
        }
    }

    /// Shows the document an action reached under `target`: in the place of the one open under that
    /// name, or beside the one showing.
    pub(super) fn show_the_replacement(
        &mut self,
        target: DocumentId,
        mut replacement: Open,
        events: &mut Vec<Event>,
    ) {
        let pages = replacement.page_count;
        // The host's mark is about the document that goes, so what it was told goes along and the next
        // word about it is said against that.
        if let Some(replaced) = self.documents.get(&target) {
            replacement.mark.told = replaced.mark.told;
        }
        self.documents.insert(target, replacement);
        // A document that opens beside the one showing is *focused*, which is `Command::Open`'s own
        // rule and not a second decision: a person who followed a link asking for a new window asked
        // to be reading the destination. A host that wants the source back in front says so with
        // `Command::Focus`, and it knows which document arrived from the name on the event below.
        self.opened_over = self.focused.replace(target);
        events.push(Event::Opened {
            document: target,
            pages,
        });
        // What the replacement says about itself waits for `Command::Report`, exactly as the document
        // it replaced did: an embedded go-to is an open, and an open draws a page before it digests a
        // signature (ADR 1044).
        self.announce_page(events);
        // Table 29's `/OpenAction` is performed "when the document is opened", by whatever opened it,
        // and before page one's events as at `Self::process` (ADR 9987).
        self.perform_the_open_action(target, events);
        self.page_events(target, None, events);
    }

    /// Turns what a click asked for into events, and does the parts that are this crate's.
    pub(super) fn apply(
        &mut self,
        id: DocumentId,
        mut outcome: interact::Outcome,
        events: &mut Vec<Event>,
    ) {
        let page = self.focused().map(|open| open.page_index);
        let (into, mut said) = self.place(id, &mut outcome);
        let target = into.unwrap_or(id);
        let warned = self.admit_the_replacement(id, target, &mut outcome, &mut said, events);
        outcome.notes.extend(said.map(str::to_owned));
        outcome.notes.extend(outcome.landed.take());
        if !outcome.notes.is_empty() {
            events.push(Event::Reported {
                document: id,
                page,
                notes: outcome.notes,
            });
        }
        for uri in outcome.uris {
            events.push(Event::OpenUri { document: id, uri });
        }
        for submission in outcome.submissions {
            events.push(Event::Submit {
                document: id,
                submission: Box::new(submission),
            });
        }
        self.ask_for_files(id, outcome.needs_file, events);
        self.media_requests(id, outcome.media, events);
        if let Some(locked) = outcome.locked {
            self.hold(id, into, locked, events);
        }
        for transition in outcome.transitions {
            if let Some(note) = crate::transition::note(&transition) {
                events.push(Event::Reported {
                    document: id,
                    page,
                    notes: vec![note],
                });
            }
            events.push(Event::Transition {
                document: id,
                transition,
            });
        }

        // §12.6.4.4 replaces the document every other request was about, so a page named by one
        // of them is a page of a document that is no longer open — unless the action asked for a
        // window of its own and this host reserved a name for one, in which case the document
        // that was open is still open and still focused.
        if let Some(replacement) = outcome.replacement {
            self.show_the_replacement(target, *replacement, events);
            events.extend(warned.map(|notes| super::opening::warned_of(target, notes)));
            return;
        }

        let (viewport, scale) = (self.viewport, self.scale);
        let presenting = self.presenting == crate::PresentationMode::On;
        let Some(open) = self.focused_mut() else {
            return;
        };
        if outcome.redraw {
            open.stale();
        }
        // A destination followed is a jump, and the view it leaves goes into the window's history
        // (ADR 2805) — except in §12.4.4's presentation, where every turn is a navigation node's
        // action and the turns are steps through the slides rather than jumps away from them.
        let jumps = outcome.view.is_some()
            || outcome
                .target
                .is_some_and(|target| target != open.page_index);
        if jumps && !presenting {
            open.leave();
        }
        // Even a destination naming the page already showing states where to look at it, which
        // is what an outline item pointing at a heading half way down a page is for.
        if let Some(view) = outcome.view {
            open.pending_views = vec![view];
        }
        if let Some(target) = outcome.target
            && target != open.page_index
        {
            let left = open.page_index;
            open.retain_corner(viewport, scale);
            open.page_index = target;
            open.scroll = (0.0, 0.0);
            // §12.4.4.1's clock is the page's, and an action that jumped has changed the page.
            open.shown_for = 0.0;
            self.announce_page(events);
            self.page_events(id, Some(left), events);
            // §12.4.4.2 names this one: "the navigation request was for random access (such as by
            // clicking on a link)", which the clause treats as forward.
            self.arrive(id, true, Turn::Requested, events);
        } else if outcome.pages_added && self.focused == Some(id) {
            // The page is the one it was and is one of more, which the turn above says of itself.
            self.announce_page(events);
        }
    }

    /// Whether the file `link` names opens under `into` in another viewer, which is then said. The
    /// place is chosen as for a name held here ([`Self::place_for`]); a file a launch names that is no
    /// PDF opens nowhere and is this viewer's to speak of.
    fn reached_elsewhere(
        &self,
        id: DocumentId,
        link: &RemoteGoTo,
        bytes: &[u8],
        into: DocumentId,
        events: &mut Vec<Event>,
    ) -> bool {
        let Place::Beside(said) = self.place_with(id, link.new_window, true) else {
            return false;
        };
        if link.act == RemoteAct::Launch && !interact::states_a_pdf_header(bytes) {
            return false;
        }
        events.push(Event::Reported {
            document: id,
            page: self.focused().map(|open| open.page_index),
            notes: vec![said.to_owned()],
        });
        events.push(Event::ReachedElsewhere {
            document: id,
            into,
            link: Box::new(link.clone()),
        });
        true
    }

    /// Where a document an action in `id` reached opens, by the action's `/NewWindow` (Tables 203,
    /// 204 and 207) and what this program holds: a name in reserve, and edits not saved (ADR 9569).
    ///
    /// **A document holding edits no save has written is never replaced by a link.** The entry
    /// absent leaves the choice to this program — ISO 32000-2 §12.6.4.3, Table 203:
    ///
    /// > If this entry is absent, the interactive PDF processor should behave in accordance with
    /// > its preference.
    ///
    /// — and its preference is then the reserve. With no reserve, or an entry that says `false`,
    /// the one place left is the one the edits are in, so the link is declined and says how it is
    /// followed.
    fn place_for(&self, id: DocumentId, new_window: Option<bool>) -> Place {
        self.place_with(id, new_window, self.beside.is_some())
    }

    /// [`Self::place_for`], where whether there is a name in reserve is `reserve`.
    fn place_with(&self, id: DocumentId, new_window: Option<bool>, reserve: bool) -> Place {
        let unsaved = self.documents.get(&id).is_some_and(Open::dirty);
        match (new_window, reserve, unsaved) {
            (Some(true), true, _) => Place::Beside(
                "this link asks for a new window: the destination opens beside the document it \
                 was reached from",
            ),
            (None, true, true) => Place::Beside(
                "this document has unsaved changes, so the destination opens beside it",
            ),
            (_, _, true) => Place::Nowhere,
            (Some(true), false, false) => Place::Instead(Some(
                "this link asks for a new window; this view has one, so the destination replaces \
                 what was open",
            )),
            (Some(false) | None, _, false) => Place::Instead(None),
        }
    }

    /// Every file an outcome asked a host for, as `Event::NeedsFile`, and the action each one waits
    /// for kept until it is answered (ADR 9838).
    ///
    /// Where the file would open travels on the question, so that a host asking a person about it can
    /// say so (ADR 1335): beside, for Table 203's, 204's and 207's `/NewWindow true`, and for an action
    /// that states no preference out of a document holding edits no save has written, which is never
    /// replaced ([`Self::place_for`]). Table 209's thread action has no such entry. **The name in
    /// reserve is not asked about here**, because a host offers it with the file and not before; one
    /// that offers none is told at the answer (ADR 10607).
    ///
    /// A go-to that says `false` out of such a document has nowhere to go whatever is offered, so its
    /// file is not asked for: the person would be asked about a file that is then declined. **A launch
    /// is asked for all the same**: of its `/NewWindow` Table 207 says "This entry shall be ignored if
    /// the file designated by the F entry is not a PDF document.", and only the bytes tell which it is.
    pub(super) fn ask_for_files(
        &mut self,
        id: DocumentId,
        files: Vec<Requested>,
        events: &mut Vec<Event>,
    ) {
        for requested in files {
            let new_window = match &requested {
                Requested::Document(remote) => Some(remote.new_window),
                Requested::Root(target) => Some(target.new_window),
                Requested::Thread(_) => Some(None),
                Requested::Import(_) | Requested::NamedPage(_) => None,
            };
            let unsaved = self.documents.get(&id).is_some_and(Open::dirty);
            if unsaved
                && new_window == Some(Some(false))
                && requested.purpose() != Purpose::LaunchDocument
            {
                events.push(Event::Reported {
                    document: id,
                    page: None,
                    notes: Place::Nowhere
                        .said()
                        .map(str::to_owned)
                        .into_iter()
                        .collect(),
                });
                continue;
            }
            let beside = new_window.is_some_and(|new_window| new_window.unwrap_or(unsaved));
            events.push(Event::NeedsFile {
                document: id,
                purpose: requested.purpose(),
                name: requested.name().to_owned(),
                beside,
                number: crate::QuestionNumber::UNNUMBERED,
            });
            // Kept where the question is raised and nowhere else, which is what lets a question's
            // place name its request.
            if let Some(open) = self.documents.get_mut(&id) {
                open.awaited.push(requested);
            }
        }
    }

    /// Holds a file that asked for §7.6.4.1's password, and raises the prompt about it.
    ///
    /// The prompt is under the name the file would open under: for a jump, `into` — the reserve,
    /// where the action asked for a window of its own and the host offered one — and the document
    /// it was reached from otherwise, which is what `/NewWindow false` replaces (ADR 1332).
    /// §12.7.8's named page opens under no name, so it is asked about under the reserve where the
    /// host offered one — a name no tab has, which the retry then closes — and under the source
    /// otherwise (ADR 1335).
    fn hold(
        &mut self,
        id: DocumentId,
        into: Option<DocumentId>,
        locked: Box<interact::Locked>,
        events: &mut Vec<Event>,
    ) {
        let asked = if locked.opens_a_document() {
            into.unwrap_or(id)
        } else {
            self.beside.take().unwrap_or(id)
        };
        self.locked = Some(Hold {
            asked,
            source: id,
            locked,
        });
        events.push(Event::PasswordRequired { document: asked });
    }
}
