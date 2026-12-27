//! What the worker says: a command sent, the events it answers with, and what each one does to this window.
//!
//! Methods of [`crate::Host`], which this file continues (ADR 2352).

use std::time::Instant;

use viewer_core::{Command, Event};
use viewer_host::Ask;
use viewer_host::trace::Topic;
use viewer_ui::chrome::Chrome;

use crate::arguments::brief;
use crate::exchange::Held;
use crate::{DOCUMENT, Host};

/// What a worker chose the words of, as the reader is shown it: escaped and bounded, because an
/// event's strings are the worker's whole and may be the document's (ADR 4040).
pub(crate) fn said_of_the_worker(line: &str) -> String {
    viewer_host::untrusted::said(line, viewer_host::untrusted::SENTENCE_BYTES)
}

impl Host {
    /// Sends one command, hands its events on, and pulls the frame the view now shows — or, while
    /// the worker is busy, holds it to be sent once the worker answers (ADR 1827).
    pub(crate) fn dispatch(&mut self, command: Command) {
        if self.stopped.is_some() {
            return;
        }
        let Some(command) = self.kept.goes_first(command) else {
            return;
        };
        if self.must_hold() {
            self.hold(Held::Command {
                command,
                at: Instant::now(),
            });
            return;
        }
        self.send(command);
    }

    /// Puts the unsaved mark on or takes it off, and says it where it goes on.
    pub(crate) fn marked(&mut self, dirty: bool) {
        if let Some(said) = self.edits.told(dirty) {
            viewer_host::say!("note: {said}");
        }
        self.retitle();
    }

    /// What this window does about each event the confined viewer sent back.
    ///
    /// Exhaustive on purpose: a message added to the boundary must fail to compile here rather
    /// than fall into a catch-all arm (`doc/ui-boundary.md`'s rule).
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per variant of `viewer_core::Event`, and the count is that enum's. \
                  Splitting it would lose the property the match rests on: a message added to \
                  the core is named here rather than swallowed by a catch-all"
    )]
    pub(crate) fn event(&mut self, event: Event) {
        if self.trace.on(Topic::Events) {
            self.trace
                .say(Topic::Events, format_args!("<- {}", brief(&event)));
        }
        self.follow_the_file(&event);
        match event {
            Event::Opened { pages, .. } => {
                // A file a document named and this window supplied is the window's document now, or
                // one the worker had embedded in the document it showed.
                let replaces = self.file.is_open();
                let supplied = self.file.opened();
                if replaces || supplied {
                    // Another document's signatures, of which nothing has been asked.
                    self.checking = false;
                }
                self.another_opened |= self
                    .kept
                    .opened(viewer_host::kept_edits::Shown::of(replaces, supplied));
                if supplied {
                    // Another document, of which nothing is unsaved.
                    self.edits = viewer_host::unsaved::Edits::default();
                }
                // The next document's attempts start from nothing (`Asking::opened`'s rule).
                self.asking.opened();
                // A document opens at the window's levels, so the card's document scope goes back
                // to them too: the core's `Open` forgets the departures (ADR 1145). The one
                // exception is the document a restart reopened, whose departures the reader set
                // before its worker died: they are told to the new worker again (ADR 7254).
                self.departures = self
                    .carried_departures
                    .take()
                    .unwrap_or(viewer_core::RestrictionOverride::NONE);
                if self.departures.departs() {
                    self.dispatch(Command::Restrict(viewer_core::RestrictionScope::Document(
                        self.departures,
                    )));
                }
                self.report_due.opened();
                // A document opens where its own view says, which the viewer states as a
                // `PageChanged` when it is not the first page. Until it does, this is page one.
                self.page = 0;
                self.heading = format!("{} — {pages} page(s)", self.name());
                self.retitle();
            }
            // The grant. The window shows it — §12.5.3's bit 3, §8.11.4.5's `Print` event and
            // §12.5.6.22's sheet are already in force on every page the worker draws, which is
            // RFC 0004 §6's preview — and opens its print panel over it (ADRs 8998, 9110).
            Event::Printing {
                pages, fidelity, ..
            } => {
                let grant = viewer_host::print_submission::PrintGrant::of(&event);
                // §7.6.4.2's Table 22 bit 12, said for the reason every window says it (ADR 1203).
                if let Some(note) = viewer_host::printing::destination_refused(fidelity) {
                    viewer_host::tell!("note: {note}");
                }
                viewer_host::tell!(
                    "note: showing what would print, over {pages} page(s); press the key again to \
                     stop"
                );
                self.print_granted(grant, pages);
            }
            // And for a drop-down list's: this window draws no list, a non-editable combo box
            // being a choice of rows it does not offer and an editable one a text box, so it
            // sends no `Command::OpeningList` and the grant never arrives (ADR 2791).
            Event::ListOpens { field, .. } => {
                viewer_host::say!(
                    "note: the confined viewer granted the drop-down list of field {field:?}, \
                     which this window never asked for and does not draw"
                );
            }
            // A conversion's grant: the conversion runs in `quorra-transform-worker` over the file
            // this window holds; the grant's bytes stayed on the worker's side (ADR 4444).
            Event::Archiving {
                document, asked, ..
            } => self.start_archiving(document, asked),
            Event::OpenFailed { reason, .. } => {
                self.open_failed(&reason);
            }
            // §7.6.5.1's failed match, said with the words that supply a key (ADR 2822).
            Event::RecipientRequired { .. } => {
                self.open_failed(&viewer_host::policy::recipient_required());
            }
            Event::PasswordRequired { .. } => {
                // The file a document named, where it is the one that asks (ADR 1332).
                if self.password.shown {
                    // The card stays about the file it names, with what is typed into it.
                    viewer_host::say!("note: {}", viewer_host::password::ALREADY_ASKED);
                    if let Some(purpose) = self.file.locked_behind_the_prompt() {
                        self.dispatch(Command::Supply {
                            purpose,
                            bytes: None,
                        });
                    }
                    return;
                }
                self.file.locked();
                self.password_required();
            }
            // The unsaved mark: on the title, and said once as it goes on, as `quorra` says it;
            // the close says it again if it is still on (review 2394, U09).
            Event::Dirty { dirty, .. } => {
                if let Some(dirty) = self.kept.told(dirty) {
                    self.marked(dirty);
                }
            }
            // Seven arms with nothing to do, and each for its own reason, kept in one place so
            // that a message added to the boundary still breaks this build: a `Closed` follows
            // this window's own `Close` and nothing else; a `Transition` never fires because this
            // window sends no `Command::Tick` and starts no presentation; a `Searched` answers a
            // `Find` this window never sends; an `AttachmentsChanged` and a `LayersChanged` name
            // lists this window shows no panel for (ADR 0713); and a `Poster` is raised only for a
            // window that says it shows video, which this one does not (ADR 3609); and a
            // `PassedNoEdit` is the kept edits', which have read it by now (ADR 10167).
            Event::Closed(_)
            | Event::Poster { .. }
            | Event::Transition { .. }
            | Event::Searched { .. }
            | Event::AttachmentsChanged { .. }
            | Event::LayersChanged { .. }
            | Event::PassedNoEdit { .. } => {}
            Event::PageChanged {
                index,
                label,
                of,
                section,
                ..
            } => {
                self.page = index;
                let name = self.name();
                let page = match label.as_deref().map(viewer_host::documents::one_line) {
                    Some(label) => format!("page {label} ({} of {of})", index.saturating_add(1)),
                    None => format!("page {} of {of}", index.saturating_add(1)),
                };
                // §12.3.3's section, which the worker reads beside page one and says again once
                // it has (ADR 1553): the caption the other three windows show, on one line as
                // theirs is (ADR 1973).
                self.heading = match section.as_deref().map(viewer_host::documents::one_line) {
                    Some(section) if !section.is_empty() => format!("{name} — {page} — {section}"),
                    _ => format!("{name} — {page}"),
                };
                self.retitle();
            }
            // The render round trip is the worker's own; this event never crosses the boundary
            // (`viewer_confined`'s module documentation). Arriving here would mean the protocol
            // changed under this window, which is worth a sentence and not a crash.
            Event::NeedsRender(_) => {
                viewer_host::say!("note: a render request crossed the confined boundary; ignored");
            }
            Event::Damage(_) => {
                self.ask_frame();
                self.redraw();
            }
            // §12.6.4.8: the same policy the other three windows ask, at the level this window was
            // started at, and the *ask* level's question on the card (ADRs 1079, 1155, 2040).
            Event::OpenUri { uri, .. } => self.open_uri(&uri),
            // §12.7.6.2: composed by the confined process and sent from this one, at the level
            // `--submissions=` set and on the card at `ask` (ADRs 1291, 2040, 2076).
            Event::Submit {
                document,
                submission,
            } => self.submit(document, *submission),
            // A file the document asks for is a question about *this* machine's filesystem
            // (rule 2), and this window supplies none: said, not swallowed — and **answered**,
            // which is the half that was missing. `Command::Supply` with no bytes is what tells
            // the confined viewer that nobody will supply it, so the action it is holding is
            // dropped and the person is told the link declined; without it the worker waits for
            // an answer that never comes and the click reports nothing (trap 5).
            //
            // §12.6.4.3's file and the three purposes beside it are asked at the level
            // `--remote-documents=` set, as in the other three windows (ADRs 1227, 1239, 2040);
            // §12.7.6.4's own file is the rest of this arm.
            //
            // An import named by an absolute URI is fetched from this side, under the level a
            // submission is sent at, as in the other three windows (ADRs 1527, 2076).
            Event::NeedsFile {
                document,
                purpose,
                name,
                number,
                ..
            } => {
                let wanted = viewer_core::Wanted {
                    document,
                    purpose,
                    number,
                };
                if viewer_host::under_remote_documents(purpose) {
                    self.needs_remote(wanted, &name);
                    return;
                }
                if purpose == viewer_core::Purpose::ImportData
                    && viewer_host::import_is_fetched(&name)
                {
                    self.fetch_import(wanted, name);
                    return;
                }
                let why = format!(
                    "this window supplies no file a document names, and has no dialogue to ask \
                     you about one. The document asked for {name}"
                );
                viewer_host::say!("{}", viewer_host::policy::supply_note(purpose, &why));
                self.dispatch(wanted.supplied(None));
            }
            // §12.8.3.4.4's policy, whose published copy is a server's: declined at every level
            // here, because what a fetched copy is for is a document opened beside the one that
            // named it, and this window holds one (ADRs 1738, 2076).
            Event::SignaturePoliciesPublished { policies, .. } => {
                for policy in &policies {
                    viewer_host::say!(
                        "{}",
                        viewer_host::policy::signature_policy_declined(
                            policy,
                            "this window holds one document and opens no copy beside it, so it \
                             fetches none, at any level"
                        )
                    );
                }
            }
            // §O.2.1's `ef` at `EmbeddedDocuments::Refuse`, because this window holds one document
            // and opens none beside it (ADR 1331). It passes no fragment, so the arm is the policy's answer said
            // out loud should one ever arrive, rather than a window that opens it unasked.
            Event::Extracted {
                asked, name, bytes, ..
            } if viewer_host::opens_as_document(asked, &bytes) => {
                let why = match viewer_host::may_open_extracted(
                    asked,
                    &name,
                    viewer_host::EmbeddedDocuments::Refuse,
                ) {
                    viewer_host::Unpacking::Refuse(why) => why,
                    // Unreachable at this level and said rather than ignored (trap 5).
                    viewer_host::Unpacking::Ask(words) => {
                        viewer_host::unanswerable(&[words.reasons])
                    }
                    viewer_host::Unpacking::Open | viewer_host::Unpacking::Warn(_) => {
                        viewer_host::embedded_note(
                            &name,
                            Some("this window holds one document and opens none beside it"),
                        )
                    }
                };
                viewer_host::say!("note: {why}");
            }
            Event::Saved {
                document,
                save,
                bytes,
            } => {
                viewer_host::say!("{}", self.write_saved((document, save), &bytes));
            }
            Event::Appended {
                document,
                save,
                update,
            } => {
                viewer_host::say!("{}", self.write_appended((document, save), &update));
            }
            // ADR 4219's offer answers the save this window asked for, and is put on the card with
            // the one answer the card can give: the copy under the document's own handler, since
            // it has no field for new passwords (ADR 10331).
            Event::FreshCopyOffered {
                document,
                refusal,
                carried,
            } => {
                let refusal = said_of_the_worker(&refusal);
                let words = viewer_host::saving::fresh_copy_question(&refusal, carried).on_a_card();
                self.put_the_question(crate::asking::Asked::FreshCopy { document }, &words);
            }
            Event::FreshCopy {
                document,
                save,
                bytes,
            } => {
                viewer_host::say!("{}", self.write_fresh_copy((document, save), &bytes));
            }
            Event::Extracted { .. } => {
                viewer_host::say!(
                    "note: the confined viewer sent bytes this window never asked for"
                );
            }
            Event::Refused { notes, .. } => {
                for note in notes {
                    viewer_host::say!("refused by the document's restrictions: {note}");
                }
            }
            // The other two of `CLAUDE.md`'s four levels (ADR 0814), at the levels
            // `--restrictions=` set (ADR 3042): a refusal is said, and a warning is said after the
            // operation it was about.
            Event::Warned { notes, .. } => {
                viewer_host::say!("note: {}", viewer_host::warned(&notes));
            }
            // This window has no copy gesture, so nothing here sends `Command::Copy` and this
            // cannot arrive; the arm exists because `doc/ui-boundary.md`'s rule is that a message
            // added to the core is named here rather than swallowed by a catch-all.
            Event::Copied {
                logical,
                page_order,
                ..
            } => {
                if let Some(copied) = viewer_host::copied(logical, &page_order) {
                    viewer_host::say!(
                        "note: copied {} characters in {}",
                        copied.text.chars().count(),
                        copied.order
                    );
                }
            }
            // The third: an operation `--restrictions=` set to ask about, put on the window's
            // card as the other windows put it on a dialogue of their own (ADRs 1145, 3042).
            Event::Asking {
                document,
                operation,
                notes,
                number,
            } => {
                let words = viewer_host::asked(operation, &notes);
                self.put_the_question(
                    crate::asking::Asked::Restricted {
                        document,
                        operation,
                        number,
                    },
                    &words,
                );
            }
            // RFC 0008 section 6.3's question cannot arrive: this window is pinned to `off` and
            // hands its worker no runner. Answered `no` where it does, for the arm above's reason
            // (ADR 1616).
            Event::AskingToRunScripts {
                document, number, ..
            } => {
                viewer_host::say!(
                    "note: {SCRIPTS_PINNED}",
                    SCRIPTS_PINNED = viewer_host::SCRIPTS_PINNED
                );
                let answer = Command::AnswerScripts {
                    document,
                    proceed: false,
                };
                self.dispatch(answer.in_answer_to(number));
            }
            // RFC 0008 section 4.2's `app.alert` and `app.response` cannot arrive either, for the
            // arm above's reason; this window has no dialogue for a script, so it refuses by name
            // and answers as a closed dialogue does, rather than hold the script until its wait
            // runs out (ADR 1628).
            Event::ScriptAsking {
                document, number, ..
            } => {
                viewer_host::say!("note: {}", viewer_host::script_asks::UNANSWERABLE);
                let answer = Command::AnswerScript {
                    document,
                    answer: viewer_core::ScriptAnswer::Unanswerable,
                };
                self.dispatch(answer.in_answer_to(number));
            }
            // A question is answered the moment it arrives, so none stands for a withdrawal to
            // take down; the arm says so rather than receiving a newer worker's event in silence
            // (ADR 1643).
            // Pinned to `off`, this window's worker runs no script that could ask for a sound; the
            // arm says so rather than receiving a newer worker's event in silence (ADR 1702).
            Event::Beep { document, sound } => {
                viewer_host::say!(
                    "note: {}",
                    viewer_host::script_timers::unplayed(
                        &format!("document {}", document.0),
                        sound,
                        "this window has no sound for a document's script"
                    )
                );
            }
            // §13.2.4.2's clip, which the worker judged and this window was handed, under
            // `--media-files=` (ADR 3201).
            // A sound's own samples are for a window that plays it here; this one hands it off
            // (ADR 3301).
            Event::Media {
                document,
                content_type,
                media,
                ..
            } => self.media(document, content_type.as_deref(), media),
            // This window plays nothing itself: every clip went to this machine's player, which a
            // rendition's stop, pause or resume cannot reach from here (ADR 3433).
            Event::OperateMedia {
                document,
                annotation,
                operation,
            } => viewer_host::say!(
                "note: document {}: {}",
                document.0,
                viewer_host::sound::unassociated(annotation, operation)
            ),
            // Pinned to `off` as for a sound; the arm says so rather than receiving a newer
            // worker's event in silence (ADR 1771).
            Event::Console { document, request } => {
                viewer_host::say!(
                    "note: {}",
                    viewer_host::script_timers::console(
                        &format!("document {}", document.0),
                        request
                    )
                );
            }
            Event::ScriptQuestionWithdrawn { .. } => {
                viewer_host::say!(
                    "note: a script's question was withdrawn, and this window had answered it \
                     already: it has no dialogue for a document's script"
                );
            }
            Event::Reported { page, notes, .. } => {
                self.checking = viewer_host::status::still_checking(self.checking, page, &notes);
                self.retitle();
                for note in notes {
                    match page {
                        Some(page) => {
                            viewer_host::say!("page {}: {note}", page.saturating_add(1));
                        }
                        None => viewer_host::say!("document: {note}"),
                    }
                }
            }
        }
    }

    /// What a draw here of a page whose marks crossed declined, told to the confined viewer —
    /// which says each condition once, as an event — and named in the title (ADR 2290).
    pub(crate) fn declined_in(&mut self, page: usize, declined: Vec<viewer_core::Declined>) {
        if declined.is_empty() {
            return;
        }
        self.dispatch(Command::Declined {
            document: DOCUMENT,
            page,
            declined,
        });
        if self.declined.insert(page) {
            self.retitle();
        }
    }

    /// A document did not open: this window's reading ends where it was the window's own, and
    /// where it was a file a document named, the one it was named in is still open in the worker,
    /// with whatever was typed into it (ADR 9567).
    fn open_failed(&mut self, reason: &str) {
        let named = self.file.answered_about();
        if self.file.is_open() {
            let named = viewer_host::documents::label(named);
            viewer_host::say!("note: {}", viewer_host::cannot_open(&named, reason));
        } else {
            self.stop(format!("cannot open {}: {reason}", named.display()));
        }
    }

    /// §7.6.4.1's prompt, which is the one arm of [`Self::event`] long enough to be its own.
    ///
    /// "an interactive PDF processor *should* prompt", and this window is one (ADR 0718; the
    /// refusal it replaces was ADR 0713's scope decision). The policy — how many attempts, what
    /// exhaustion means — is `viewer_host::password`'s, shared with the three established
    /// windows.
    fn password_required(&mut self) {
        if self.chrome.is_none() {
            match Chrome::new() {
                Ok(chrome) => self.chrome = Some(chrome),
                Err(said) => {
                    // A build whose compiled-in faces will not parse cannot draw the card;
                    // refusing by name is what is left (trap 5).
                    let said = format!(
                        "{} is encrypted and this build cannot draw the prompt ({said}); open \
                         it in quorra, quorra-gtk or quorra-qt",
                        self.file.prompted_for()
                    );
                    if self.decline_the_prompted() {
                        viewer_host::say!("note: {said}");
                    } else {
                        self.stop(said);
                    }
                    return;
                }
            }
        }
        match self.asking.required() {
            Ask::Prompt { attempt, of } => {
                self.cards.put_up();
                self.password.ask(viewer_host::password::prompt(
                    self.file.prompted_for(),
                    attempt,
                    of,
                ));
                self.card_changed();
            }
            Ask::Exhausted => {
                // Stop asking and leave the window open — `viewer_host::password`'s rule: no
                // host may make `Exhausted` mean the window closes. A file a document named is
                // declined to the worker that holds it, and the window's own stays.
                viewer_host::say!("note: {}", viewer_host::password::EXHAUSTED);
                if self.decline_the_prompted() {
                    return;
                }
                self.heading = format!("{} — {}", self.name(), viewer_host::password::EXHAUSTED);
                self.retitle();
            }
        }
    }
}
