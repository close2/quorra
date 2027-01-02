//! Printing and archiving: the pages a host is handed to print and the conversion a person asked
//! for.

use super::editing::ask;
use super::layout::damage;
use super::{DocumentId, Standing, Viewer};
use crate::Command;
use crate::command::Printing;
use crate::event::Event;
use crate::open::Open;

/// What is said of a server's answer that waits for a print job to end (ADR 4363).
const HELD_BY_THE_PRINT: &str = "an answer from a server waits until the print job ends, so that every page prints one state of the document";

impl Viewer {
    /// [`Command::Print`]: §7.6.4.2's bit 3 asked as an operation, and the intent if it is granted.
    ///
    /// The two ends of §8.11.4.5's print operation. [`Printing::Start`] asks the policy and, on a
    /// yes, puts the focused document into print intent; [`Printing::Finish`] takes it back out,
    /// which is the clause's own requirement that the changes "persist only for the duration of
    /// the print operation". Finishing asks nothing: a reader who is allowed to start is not asked
    /// again for permission to stop, and a `Finish` with no job running is a host tidying up.
    pub(super) fn print(&mut self, printing: Printing, events: &mut Vec<Event>) {
        use pdf_model::restriction::Operation;

        let Some(id) = self.focused else { return };
        let sheet = match printing {
            Printing::Start(sheet) => {
                // What is printed is the committed value, formatted, as a save writes it.
                if let Some(open) = self.documents.get_mut(&id) {
                    super::editing::commit_every_typing(id, open, events);
                }
                sheet
            }
            // A sheet the person chose after the grant. §12.5.6.22's media is the only thing it
            // changes, so the pages that already carry a watermark against the old one are
            // superseded and nothing else is.
            Printing::Paper(sheet) => {
                let Some(open) = self.documents.get_mut(&id) else {
                    return;
                };
                if open.printing.is_none() {
                    return;
                }
                open.printing = Some(sheet);
                open.view.set_paper(paper_of(sheet));
                open.stale();
                events.push(damage(self.viewport));
                return;
            }
            Printing::Hidden { annotation, hidden } => {
                if let Some(open) = self.documents.get_mut(&id)
                    && open.view.annotation_hidden(annotation) != Some(hidden)
                {
                    open.view.hide_by_action(annotation, hidden);
                    open.stale();
                    events.push(damage(self.viewport));
                }
                return;
            }
            // The device the job's pages are drawn for, which changes what a page that states
            // no blending space composites in, so every page read before it is superseded.
            Printing::OntoPress => {
                let Some(open) = self.documents.get_mut(&id) else {
                    return;
                };
                if open.printing.is_none()
                    || !open
                        .view
                        .set_output_device(pdf_model::view::OutputDevice::IntentPress)
                {
                    return;
                }
                open.stale();
                events.push(damage(self.viewport));
                return;
            }
            // Every document in print intent rather than the focused one: a job is one
            // document's, and a host that let the focus move during it must still end that
            // document's job, or it keeps §8.11.4.5's print state for the rest of its life
            // (ADR 4363).
            Printing::Finish => {
                self.documents.values_mut().for_each(Self::end_printing);
                events.push(damage(self.viewport));
                return;
            }
        };
        match self.standing(id, Operation::Print, None, None) {
            Standing::Refuse(refused) => events.push(refused),
            Standing::Proceed => {
                let policy = self.restrictions;
                let Some(open) = self.documents.get_mut(&id) else {
                    return;
                };
                let under = policy.under(open.restrictions);
                if let Some(fidelity) = Self::faithfulness(id, open, under, sheet, events) {
                    Self::begin_printing(id, open, under, (sheet, fidelity), events);
                }
            }
            Standing::Warn(notes) => {
                let policy = self.restrictions;
                let Some(open) = self.documents.get_mut(&id) else {
                    return;
                };
                let under = policy.under(open.restrictions);
                let granted = Self::faithfulness(id, open, under, sheet, events);
                if let Some(fidelity) = granted {
                    Self::begin_printing(id, open, under, (sheet, fidelity), events);
                }
                events.push(Event::Warned {
                    document: id,
                    operation: Operation::Print,
                    notes,
                });
            }
            Standing::Ask(notes) => {
                let Some(open) = self.documents.get_mut(&id) else {
                    return;
                };
                ask(
                    id,
                    open,
                    crate::open::Held::Print(sheet),
                    Operation::Print,
                    notes,
                    events,
                );
            }
        }
        events.push(damage(self.viewport));
    }

    /// [`Command::Archive`]: Table 22's bit 11 asked as an operation, and the file if it is
    /// granted.
    ///
    /// The conversion is not run here: `pdf_transform` depends on this crate, so the grant
    /// carries the file and the host runs the verb (ADR 1954). What this crate owns is the one
    /// place the reader's level for assembling a document is asked, exactly as a print's bit 3
    /// is asked by [`Self::print`].
    pub(super) fn archive(&mut self, asked: crate::Archiving, events: &mut Vec<Event>) {
        use pdf_model::restriction::Operation;

        let Some(id) = self.focused else { return };
        let standing = self.standing(id, Operation::Assemble, None, None);
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        match standing {
            Standing::Refuse(refused) => events.push(refused),
            Standing::Proceed => events.push(Self::archiving(id, open, asked)),
            Standing::Warn(notes) => {
                events.push(Self::archiving(id, open, asked));
                events.push(Event::Warned {
                    document: id,
                    operation: Operation::Assemble,
                    notes,
                });
            }
            Standing::Ask(notes) => {
                ask(
                    id,
                    open,
                    crate::open::Held::Archive(asked),
                    Operation::Assemble,
                    notes,
                    events,
                );
            }
        }
    }

    /// The grant [`Self::archive`] and a `yes` to its question both send.
    pub(super) fn archiving(id: DocumentId, open: &Open, asked: crate::Archiving) -> Event {
        Event::Archiving {
            document: id,
            bytes: open.document.bytes().clone(),
            asked,
        }
    }

    /// §7.6.4.2's Table 22 bit 12, asked of a print bit 3 has already let through.
    ///
    /// `None` is the *ask* level: the question is out and the job waits on
    /// [`Command::Answer`], which is the only one of the four verdicts that does not start a
    /// print. The other three all start one, at the fidelity they decided:
    ///
    /// - **`Proceed`** — the document withholds nothing, or this reader said not to obey it.
    /// - **`Refuse`** — the document withholds bit 12 and this reader obeys it, so the job goes
    ///   ahead degraded and [`Event::Refused`] names the *fidelity* that was withheld. Table 22
    ///   is what makes a refusal and a grant arrive together: "\[w]hen this bit is clear (and bit
    ///   3 is set), printing shall be limited to a low- level representation of the appearance,
    ///   possibly of degraded quality" — a limit on the job rather than the end of it.
    /// - **`Warn`** — the job is faithful and the document's reasons are said afterwards, which
    ///   is what that level means everywhere else in this crate.
    ///
    /// ADR 1203.
    pub(super) fn faithfulness(
        id: DocumentId,
        open: &mut Open,
        policy: crate::RestrictionPolicy,
        sheet: crate::Sheet,
        events: &mut Vec<Event>,
    ) -> Option<crate::Fidelity> {
        use pdf_model::restriction::Operation;

        let operation = Operation::PrintFaithfully;
        let standing = Self::verdict_of(
            id,
            policy.level(operation).level(),
            &open.document,
            operation,
            None,
            None,
        );
        match standing {
            Standing::Proceed => Some(crate::Fidelity::Faithful),
            Standing::Refuse(refused) => {
                events.push(refused);
                Some(crate::Fidelity::Degraded)
            }
            Standing::Warn(notes) => {
                events.push(Event::Warned {
                    document: id,
                    operation,
                    notes,
                });
                Some(crate::Fidelity::Faithful)
            }
            Standing::Ask(notes) => {
                ask(
                    id,
                    open,
                    crate::open::Held::PrintFaithfully(sheet),
                    operation,
                    notes,
                    events,
                );
                None
            }
        }
    }

    /// The scripts that run before a print, and the print if they do not decline it.
    ///
    /// Table 200's `/WP`, "before printing a document", and then XFA 3.3 page 388's `prePrint`,
    /// "just before rendering for print begins": both before the intent is set, so that what a
    /// script writes into a field is on the paper (ADRs 1614, 2777). **A `prePrint` script may
    /// decline the print**, by setting `$event.cancelAction`, which page 399 says cancels
    /// "whatever action fired the event", **and so may the form's validations**, where its
    /// `config` lists page 1340's `prePrint` and a test fails at the level `error`, which that
    /// page says cancels the pending action; each failure's message is reported whatever its
    /// level (ADR 7182). A print is the reader's own, so either is a document's restriction on its
    /// reader and is asked at the reader's level for
    /// `pdf_model::restriction::Operation::Print`, here, as a save's `preSave` is: `off` prints,
    /// `warn` prints and says so, `ask` holds the print for [`Command::Answer`], and `on` prints
    /// nothing, says why, and fires the `postPrint` page 400's cleanup owes the `prePrint` that
    /// fired.
    pub(super) fn begin_printing(
        id: DocumentId,
        open: &mut Open,
        policy: crate::RestrictionPolicy,
        (sheet, fidelity): (crate::Sheet, crate::Fidelity),
        events: &mut Vec<Event>,
    ) {
        use crate::notes::{Standing as Worded, restricted};
        use pdf_model::restriction::{Operation, Restriction, Verdict};

        let ran = open.view.run_document_scripts(
            &open.document,
            pdf_model::view::DocumentTrigger::WillPrint,
            open.page_index,
        );
        let before = open.view.activate_form_before_print(&open.document);
        if ran.changed || before.changed {
            open.stale();
        }
        // XFA 3.3 page 1340's `prePrint`: the form's own validations, over what its `prePrint`
        // scripts left in the fields (ADR 7182).
        let validated = pdf_model::xfa::before_print(&open.document, &open.view);
        events.extend(validated.messages.into_iter().map(|notes| Event::Reported {
            document: id,
            page: None,
            notes,
        }));
        let operation = Operation::Print;
        let mut asserted = Vec::new();
        if before.cancelled {
            asserted.push(Restriction::PrintCancelled);
        }
        if validated.erring {
            asserted.push(Restriction::PrintInvalid);
        }
        match policy.level(operation).level().verdict(asserted) {
            Verdict::Proceed => Self::print_intent(id, open, policy, (sheet, fidelity), events),
            Verdict::Warn(restrictions) => {
                Self::print_intent(id, open, policy, (sheet, fidelity), events);
                events.push(Event::Warned {
                    document: id,
                    operation,
                    notes: restricted(operation, &restrictions, Worded::Warned),
                });
            }
            Verdict::Refuse(restrictions) => {
                events.push(Event::Refused {
                    document: id,
                    operation,
                    notes: restricted(operation, &restrictions, Worded::Refused),
                });
                Self::not_printed(open);
            }
            Verdict::Ask(restrictions) => {
                if !ask(
                    id,
                    open,
                    crate::open::Held::PrintCancelled { sheet, fidelity },
                    operation,
                    restricted(operation, &restrictions, Worded::Asked),
                    events,
                ) {
                    Self::not_printed(open);
                }
            }
        }
    }

    /// A print the reader's level did not let go ahead after a `prePrint` script declined it:
    /// XFA 3.3 page 400's cleanup fires the `postPrint` the `prePrint` pushed, while Table 200's
    /// `/DP`, "after printing a document", does not run, since nothing was printed (ADR 2777).
    pub(super) fn not_printed(open: &mut Open) {
        if open.view.activate_form_after_print(&open.document) {
            open.stale();
        }
    }

    /// Puts one document into print intent, and says so.
    ///
    /// Three statements about the *output* rather than about the document, which is why they go
    /// through `ViewState` and nowhere else (`CLAUDE.md`'s rule 1): §8.11.4.5's event, which
    /// re-applies the `Print` usage application dictionaries over the states the reader has
    /// chosen; §12.5.6.22's target media; and, through the first of those, §12.5.3's device.
    /// Every page already interpreted was interpreted for a screen, so all of them are superseded
    /// — which is what `Open::stale` means and why a print operation redraws the window.
    ///
    /// `fidelity` is Table 22 bit 12's answer, decided by [`Self::faithfulness`] before this is
    /// reached and carried on the grant so that a host knows what its dialogue may offer.
    ///
    /// **And §12.2's `/Enforce` is asked here, last**, because what it restricts is a choice made
    /// in the dialogue the grant opens: Table 147's "shall not be overridden by subsequent
    /// selections in the application user interface". It never stops a print — the operation is
    /// the reader changing the scaling, not printing — so `off` and `warn` grant a scaling the
    /// reader chooses (`warn` saying what the document asked), `on` grants one held to the
    /// document's and says why, and `ask` waits on [`Command::Answer`] whose `no` holds it. The
    /// owner's default for it is `warn` (`doc/questions/A834`, ADR 2840).
    pub(super) fn print_intent(
        id: DocumentId,
        open: &mut Open,
        policy: crate::RestrictionPolicy,
        (sheet, fidelity): (crate::Sheet, crate::Fidelity),
        events: &mut Vec<Event>,
    ) {
        use pdf_model::restriction::Operation;

        let operation = Operation::OverridePreference;
        match Self::verdict_of(
            id,
            policy.level(operation).level(),
            &open.document,
            operation,
            None,
            None,
        ) {
            Standing::Proceed => Self::grant_print(id, open, (sheet, fidelity), false, events),
            Standing::Warn(notes) => {
                Self::grant_print(id, open, (sheet, fidelity), false, events);
                events.push(Event::Warned {
                    document: id,
                    operation,
                    notes,
                });
            }
            Standing::Refuse(refused) => {
                events.push(refused);
                Self::grant_print(id, open, (sheet, fidelity), true, events);
            }
            Standing::Ask(notes) => {
                ask(
                    id,
                    open,
                    crate::open::Held::PrintScaling { sheet, fidelity },
                    operation,
                    notes,
                    events,
                );
            }
        }
    }

    /// The grant itself: the document in print intent, and [`Event::Printing`] carrying what the
    /// questions before it decided — Table 22 bit 12's `fidelity` and whether §12.2's `/Enforce`
    /// holds the print scaling to the document's (`scaling_held`).
    pub(super) fn grant_print(
        id: DocumentId,
        open: &mut Open,
        (sheet, fidelity): (crate::Sheet, crate::Fidelity),
        scaling_held: bool,
        events: &mut Vec<Event>,
    ) {
        open.printing = Some(sheet);
        open.view
            .set_purpose(pdf_model::optional_content::Purpose::Print);
        open.view.set_paper(paper_of(sheet));
        open.stale();
        // What the print will not do with the document, said before it prints and once per job:
        // before the grant, so that a host showing events in order shows it ahead of its dialogue.
        let notes = crate::notes::what_a_print_does_not_do(&open.document);
        if !notes.is_empty() {
            events.push(Event::Reported {
                document: id,
                page: None,
                notes,
            });
        }
        events.push(Event::Printing {
            document: id,
            pages: open.page_count,
            fidelity,
            scaling_held,
        });
    }

    /// Whether a print job is running: a document is in the print intent [`Printing::Start`]
    /// granted and [`Printing::Finish`] has not taken back.
    pub(super) fn printing(&self) -> bool {
        self.documents.values().any(|open| open.printing.is_some())
    }

    /// A command that arrives while a print job runs and was not sent by the person printing,
    /// answered `None` where the job holds it and `Some` where it runs now (ADR 4363).
    ///
    /// One printed job is one state of the document. §8.11.4.5's `Print` event is applied at the
    /// grant and its changes "persist only for the duration of the print operation", so the job
    /// is drawn from the state the grant left — and three things reach this crate on their own,
    /// from a host's pump rather than from a person, that would change a page between two printed
    /// sheets:
    ///
    /// - [`Command::Tick`]: a script's timer that runs (§12.6.4.17's `JavaScript`), a form
    ///   `XObject` clip's frame, §12.4.4.1's `/Dur` turning a page. The tick is **dropped**, not
    ///   kept: [`crate::Query::TimerDue`] answers that none is owed while the job runs, so a host
    ///   arms nothing, and the job's time is not told to a timer, as a hidden window's is not
    ///   (ADR 2300) — a timer resumes at the end where it stood.
    /// - [`Command::Respond`]: §12.7.8's form data a server answered with, imported into the
    ///   fields being printed.
    /// - [`Command::Unanswered`]: XFA 3.3's `postSubmit`, whose scripts may change a field.
    ///
    /// The last two are **kept** and carried out in arrival order once the job ends, because a
    /// server's answer that was dropped would be lost; the wait is said. Everything a person does
    /// is the window's to hold (ADR 4351), because only a host knows what is an input.
    pub(super) fn held_by_the_print(
        &mut self,
        command: Command,
        events: &mut Vec<Event>,
    ) -> Option<Command> {
        if !self.printing() {
            return Some(command);
        }
        match command {
            Command::Tick { .. } => None,
            Command::Respond { document, .. } | Command::Unanswered { document } => {
                events.push(Event::Reported {
                    document,
                    page: None,
                    notes: vec![HELD_BY_THE_PRINT.to_owned()],
                });
                self.print_held.push(command);
                None
            }
            command => Some(command),
        }
    }

    /// Carries out what [`Self::held_by_the_print`] kept, in the order it arrived, once no print
    /// job runs.
    pub(super) fn release_what_the_print_held(&mut self, events: &mut Vec<Event>) {
        if self.print_held.is_empty() || self.printing() {
            return;
        }
        for command in std::mem::take(&mut self.print_held) {
            // Each is a step of its own and none of the command's that ended the job (ADR 10106).
            self.end_the_act();
            let doing = super::doing(&command);
            self.act(command, events);
            self.keep_what_the_documents_did(doing);
        }
    }

    /// Takes it back out — §8.11.4.5's "then all groups shall revert to their prior states".
    ///
    /// Idempotent, because a host that sends [`Printing::Finish`] twice, or once with no job
    /// running, has said nothing wrong.
    fn end_printing(open: &mut Open) {
        if open.printing.take().is_none() {
            return;
        }
        open.view
            .set_purpose(pdf_model::optional_content::Purpose::View);
        open.view.set_paper(None);
        open.view
            .set_output_device(pdf_model::view::OutputDevice::ThreeComponents);
        // Table 200's `/DP`, "after printing a document": the operation is over once the intent
        // is taken back out (ADR 1614).
        open.view.run_document_scripts(
            &open.document,
            pdf_model::view::DocumentTrigger::DidPrint,
            open.page_index,
        );
        // XFA 3.3 page 388's `postPrint`, "just after the rendered form has been sent to the
        // printer", beside it (ADR 2777).
        open.view.activate_form_after_print(&open.document);
        open.stale();
    }
}

/// One page of a print operation, interpreted for the sheet and targeted at the printer.
///
/// `None` for a page index the document has not got, and for a page whose marks will not fit the
/// target at the job's resolution — [`pdf_render::TargetSpec::for_page`]'s own refusal, which is
/// the same bound every frame is drawn under. A refusal here is silent in this crate and loud in
/// the host: a print job that got no page for page seven says so where the job is, and a report
/// invented here would fire on a condition no clause states (trap 11).
///
/// The view state is the document's own, which [`Viewer::begin_printing`] has already put into
/// print intent — so this function states nothing about §12.5.3 or §8.11.4.5 and could not: the
/// whole of the print reading is in `pdf_model`, asked of a state that says what the output is
/// for.
/// A sheet as §12.5.6.22 reads it: the media, and what B does to the page on it.
///
/// `None` is Table 193's dimensions that "are not known at the time of drawing", under which the
/// page's own media box stands in and there is no B to cancel — so the scale is dropped with the
/// rectangle rather than carried alone. ADR 1204.
fn paper_of(sheet: crate::Sheet) -> Option<pdf_model::view::TargetMedia> {
    sheet.media.map(|media| pdf_model::view::TargetMedia {
        media,
        page_scale: sheet.page_scale,
    })
}
