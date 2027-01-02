//! A document edited and written: a field typed into, an annotation changed, the result saved or
//! extracted, and the keyboard focus that decides where a character lands.

use pdf_model::action::Trigger;
use pdf_syntax::ObjectId;

use super::authorizing::deliver;
use super::layout::damage;
use super::pointer::is_widget;
use super::{Allowed, DocumentId, Standing, Viewer};
#[cfg(doc)]
use crate::Command;
#[cfg(doc)]
use crate::Query;
use crate::event::{Event, Extraction};
use crate::open::HeldCopy;
use crate::open::Open;
pub(super) use crate::open::Store;

impl Viewer {
    /// [`Command::SaveRevocation`]: what a host fetched for the focused document's signatures
    /// marked for §12.8.4.3's store, and the save that writes it (ADR 4215).
    ///
    /// **Refused before anything is marked** where the document is read-only or nothing has been
    /// fetched, so a reader who pressed the key is told why no file came. The mark itself is set
    /// by [`Self::write`] once the file is written, never here: a save refused at the reader's
    /// level, held and answered `no`, or failing, leaves it as it was, so a later save is not
    /// changed by a press that wrote nothing (review 2470's V06, ADR 9198).
    pub(super) fn save_revocation(&mut self, events: &mut Vec<Event>) {
        use pdf_model::restriction::Operation;
        let Some(id) = self.focused else { return };
        if let Some(refused) = self.read_only(id, Operation::Save) {
            events.push(refused);
            return;
        }
        let Some(open) = self.focused_mut() else {
            return;
        };
        if open.revocation_fetched.is_empty() {
            events.push(Event::Reported {
                document: id,
                page: None,
                notes: vec![
                    "nothing has been fetched for this document's signatures, so there is nothing \
                     to write into its document security store (ISO 32000-2 §12.8.4.3); fetching \
                     their revocation status comes first"
                        .to_owned(),
                ],
            });
            return;
        }
        self.save(id, events, None, Store::Fetched);
    }

    /// Writes §7.5.6's incremental update, or says why it could not be written.
    ///
    /// **An XFA form's `preSave` script may decline it**, by setting `$event.cancelAction`, which
    /// XFA 3.3 page 402 says "causes the action to abort and a cleanup process to take place". A
    /// save is the reader's own, so that is a document's restriction on its reader and is asked
    /// at the reader's level for `pdf_model::restriction::Operation::Save`, once, here: `off`
    /// writes, `warn` writes and says so, `ask` holds the save for [`Command::Answer`], and `on`
    /// writes nothing and says why. A save not written still fires `postSave`, page 400's cleanup
    /// of the pre-event that fired (ADR 2763).
    ///
    /// `fresh_copy` writes the log as a whole copy encrypted afresh rather than as §7.5.6's update
    /// ([`Command::SaveFreshCopy`], ADRs 4219 and 4331); the level asked is the same, since both
    /// are a save. `store` says whether this save is the one [`Command::SaveRevocation`] asked
    /// for, which travels with it into the question and to [`Self::write`].
    pub(super) fn save(
        &mut self,
        id: DocumentId,
        events: &mut Vec<Event>,
        fresh_copy: Option<HeldCopy>,
        store: Store,
    ) {
        use crate::notes::{Standing as Worded, restricted};
        use pdf_model::restriction::{Operation, Restriction, Verdict};
        if let Some(refused) = self.read_only(id, Operation::Save) {
            events.push(refused);
            return;
        }
        if let Some(open) = self.documents.get_mut(&id) {
            commit_every_typing(id, open, events);
        }
        let Some(policy) = self
            .documents
            .get(&id)
            .map(|open| self.restrictions.under(open.restrictions))
        else {
            return;
        };
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        let operation = Operation::Save;
        let asserted = if before_save(open) {
            vec![Restriction::SaveCancelled]
        } else {
            Vec::new()
        };
        match policy.level(operation).level().verdict(asserted) {
            Verdict::Proceed => Self::write(id, open, events, fresh_copy.as_ref(), store),
            Verdict::Warn(restrictions) => {
                Self::write(id, open, events, fresh_copy.as_ref(), store);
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
                not_written(open);
            }
            Verdict::Ask(restrictions) => {
                if !ask(
                    id,
                    open,
                    crate::open::Held::Save { fresh_copy, store },
                    operation,
                    restricted(operation, &restrictions, Worded::Asked),
                    events,
                ) {
                    not_written(open);
                }
            }
        }
    }

    /// [`crate::Command::SaveFreshCopy`]: the whole copy for the document the offer named, which
    /// need not be the one focused when the reader answers (review 2470's V05, ADR 8417).
    pub(super) fn save_fresh_copy(
        &mut self,
        document: DocumentId,
        protection: crate::CopyProtection,
        events: &mut Vec<Event>,
    ) {
        if !self.documents.contains_key(&document) {
            events.push(Event::Reported {
                document,
                page: None,
                notes: vec![
                    "the document the whole copy was offered for is no longer open, so no copy \
                     was written"
                        .to_owned(),
                ],
            });
            return;
        }
        self.save(
            document,
            events,
            Some(HeldCopy::new(protection)),
            Store::AsMarked,
        );
    }

    /// [`crate::Command::Written`]: the host's word that the bytes of `save` are on disk, so the
    /// unsaved mark comes off now and not at the handing (review 2470's V01, ADR 8415), where
    /// nothing has changed since those bytes were made. A document not open, or a number no save of
    /// it waits under, does nothing (ADR 10548).
    pub(super) fn written(
        &mut self,
        document: DocumentId,
        save: crate::SaveNumber,
        events: &mut Vec<Event>,
    ) {
        let Some(open) = self.documents.get_mut(&document) else {
            return;
        };
        open.written(save);
        say_the_mark(document, open, events);
    }

    /// The update written, with Table 200's `/DS` and XFA's `postSave` after it, and what it
    /// carried said — the save's whole second half, which a `yes` to [`Self::save`]'s question
    /// begins as well.
    ///
    /// [`Store::Fetched`] marks the document for §12.8.4.3's store here, once the save's bytes
    /// exist, and from then on every save writes it (ADR 4215); a save that fails marks nothing
    /// (ADR 9198).
    pub(super) fn write(
        id: DocumentId,
        open: &mut Open,
        events: &mut Vec<Event>,
        fresh_copy: Option<&HeldCopy>,
        store: Store,
    ) {
        // A file on disk is the host's to copy, so it is handed the section alone (ADR 10158).
        // §12.8.4.3's store is a second update, written over the file the first one makes, so a
        // save that writes one builds that file and hands over what follows the document in it.
        let stores = open.revocation_stored || store == Store::Fetched;
        let section = open.document.bytes().is_on_disk() && !stores;
        let saved = written_with_scripts(open, fresh_copy.map(HeldCopy::protection), section);
        match saved {
            Ok((mut written, save)) => {
                if store == Store::Fetched {
                    open.revocation_stored = true;
                }
                store_after_the_save(id, open, &mut written, events);
                // Table 231 bit 14's NOTE, said out loud. `pdf_model::view::ViewState::save`
                // declines to store a password field's value and this is the only channel that
                // can tell a person their typing did not reach the file — a save that quietly
                // dropped it would be exactly the silence trap 5 exists against. Not `Refused`:
                // that one is for what a *document* asserts over its reader, and this is a rule
                // this program keeps on the person's own behalf.
                for field in written.withheld {
                    events.push(Event::Reported {
                        document: id,
                        page: None,
                        notes: vec![format!(
                            "{field} is a password field, so what was typed into it was not \
                             written to the file (ISO 32000-2 Table 231, bit 14)"
                        )],
                    });
                }
                // The same rule one clause over, and the same channel. §12.5.2 has a writer
                // include an appearance dictionary, and an annotation written without one is one
                // whose appearance this program could not construct — for §12.5.6.6's, whose
                // appearance is its text, text no face it may write covers; Table 177 makes `/DA`
                // Required, so the next reader has what it needs and this one says which
                // annotations it left to them.
                for annotation in written.unappeared {
                    events.push(Event::Reported {
                        document: id,
                        page: None,
                        notes: vec![format!(
                            "the annotation {} {} was written with no appearance stream, because \
                             this program could not construct one — for a free text annotation, \
                             no face it may embed covers the text (ISO 32000-2 §12.5.2, \
                             §12.5.6.6)",
                            annotation.number, annotation.generation
                        )],
                    });
                }
                // Table 224's `/NeedAppearances` is in the written file, and a flag names
                // nobody. The entry's own row binds a writer "if it has not provided appearance
                // streams for all visible widget annotations present in the document", so a file
                // written with it set has something outstanding in it and this says which field
                // — trap 5's rule on the one path where a *save* falls short of the clause.
                for field in written.unconstructed {
                    events.push(Event::Reported {
                        document: id,
                        page: None,
                        notes: vec![format!(
                            "{field} was written with its value and without the whole of the \
                             appearance stream this program lays out for it, so the file asks \
                             the next reader to construct it (ISO 32000-2 §12.7.4.3, Table 224's \
                             /NeedAppearances)"
                        )],
                    });
                }
                // §7.11.4.1 gives an embedded file more than one home, so a detach that left
                // the tree is not a deletion where another home still names the stream; the
                // objects stay in use, and the person who asked is told which home keeps them.
                // §12.7.8.3.3's template pages: what the file lacks that the window shows.
                events.extend(appended_pages(
                    id,
                    written.unwritten_pages,
                    written.appended_without,
                ));
                events.extend(page_tree_written(
                    id,
                    written.page_tree.as_ref(),
                    &written.pages_in_part,
                ));
                events.extend(xfa_unkept(id, written.xfa_unkept));
                events.extend(xfa_invalid(id, written.xfa_invalid));
                for (name, homes) in written.still_reached {
                    events.push(Event::Reported {
                        document: id,
                        page: None,
                        notes: vec![format!(
                            "{name:?} was taken out of the list of attached files, but the file \
                             is still in the document, because it is still named by {homes} (ISO \
                             32000-2 §7.11.4.1)"
                        )],
                    });
                }
                events.extend(structure_unsearched(id, written.structure_unsearched));
                // ISO 14289's claim, settled once in `pdf_model::pdfua` (ADR 4346): a save that
                // took it out says which part went and why.
                events.extend(accessibility_loss(id, &written.accessibility));
                events.extend(nothing_to_save(id, written.unchanged));
                // Before the bytes, because the host may answer them with `Command::Written`,
                // whose word about the mark is the later one.
                say_the_mark(id, open, events);
                say_what_is_unsigned(id, written.unsigned_copy.as_ref(), events);
                let whole = fresh_copy.is_some();
                events.push(handed_to_the_host(
                    (id, save),
                    open,
                    written.bytes,
                    written.onto,
                    whole,
                ));
            }
            // These refusals have a save that can be made, and the host is the one that can ask the
            // person for it and for a file to hold it (ADRs 4219 and 10241).
            Err(error) if error.offers_fresh_copy() => events.push(Event::FreshCopyOffered {
                document: id,
                refusal: error.refusal_beside_the_offer(&open.document),
                carried: open.document.handler_cipher(),
            }),
            // Trap 5 on the one path where a *file* can refuse to be written: a save that
            // quietly did nothing is a person's work lost without a word.
            Err(error) => events.push(Event::Reported {
                document: id,
                page: None,
                notes: vec![format!("this document cannot be saved: {error}")],
            }),
        }
    }

    /// §7.11.4: hands an embedded file's decoded bytes to the host.
    ///
    /// The list is re-read rather than cached, for the reason [`Query::Attachments`] is answered
    /// the same way: it is a walk of one name tree over a document that cannot change, and
    /// holding a copy of every attachment's stream would hold a copy of every attachment.
    pub(super) fn extract(
        &mut self,
        name: &str,
        asked: Extraction,
        fragment: Option<String>,
        events: &mut Vec<Event>,
    ) {
        let Some(id) = self.focused else { return };
        let Some(open) = self.focused() else { return };
        // The panel's list, which starts from the log's, so that a file attached this sitting
        // comes out again before it is saved — its stream is the one the save would write,
        // unfiltered — and a file the page in view carries comes out by the name it is listed
        // under (ADR 2399).
        let Some(file) = super::answers::attachments_in_view(open)
            .into_iter()
            .find(|file| file.name == name)
        else {
            events.push(Event::Reported {
                document: id,
                page: None,
                notes: vec![format!("this document embeds no file called {name:?}")],
            });
            return;
        };
        // A person's save is §7.6.4.2's "copy or otherwise extract", asked at the reader's level
        // for it like a copy and like the batch tool's `attachments save` (ADR 0803, 2316-R07).
        // A URI's `ef` is not asked here: what it opens is a document in a tab of its own, and
        // the reader's level for that is the host's `embedded_documents` (ADR 1331).
        if asked == Extraction::Asked {
            use pdf_model::restriction::Operation;
            match self.standing(id, Operation::Extract, None, None) {
                Standing::Proceed => {}
                Standing::Refuse(refused) => {
                    events.push(refused);
                    return;
                }
                Standing::Warn(notes) => events.push(Event::Warned {
                    document: id,
                    operation: Operation::Extract,
                    notes,
                }),
                Standing::Ask(notes) => {
                    let Some(open) = self.documents.get_mut(&id) else {
                        return;
                    };
                    ask(
                        id,
                        open,
                        crate::open::Held::Extract {
                            name: name.to_owned(),
                        },
                        Operation::Extract,
                        notes,
                        events,
                    );
                    return;
                }
            }
        }
        let Some(open) = self.focused_mut() else {
            return;
        };
        // The file's stream is the container's where the panel lists a collection around the
        // document shown, and it decodes under the container's own security handler (ADR 3040).
        deliver(
            id,
            open,
            std::slice::from_ref(&file),
            &(asked, fragment),
            None,
            events,
        );
    }

    /// Resolves one edit, asks the policy once, and does what the verdict says.
    ///
    /// Four verdicts, four arms, and none of them quiet: *proceed* commits the edit; *refuse*
    /// says why and commits nothing; *warn* commits and then says why; *ask* holds the resolved
    /// edit and says why, for [`Command::Answer`] to settle. A new edit after an undo discards
    /// what was undone: the log is one sequence with a cursor, which is what makes a replay of
    /// its prefix the whole of the state.
    #[expect(
        clippy::too_many_lines,
        reason = "the questions an edit is asked, in the order they are asked in"
    )]
    pub(super) fn edit(&mut self, edit: crate::command::Edit, events: &mut Vec<Event>) {
        let Some(id) = self.focused else { return };
        let turned = match &edit {
            crate::command::Edit::Turn {
                widget, field, at, ..
            } => {
                let theirs = |open: &&Open| is_widget_of(&open.document, *widget, field);
                let Some(open) = self.focused().filter(theirs) else {
                    return;
                };
                let clicked = at.and_then(|at| self.user_space(open, at));
                Some((*widget, clicked.map(|(_, at)| at)))
            }
            _ => None,
        };
        let operation = operation_of(&edit);
        self.refused_turn(None);
        if let Some(refused) = self.read_only(id, operation) {
            self.refused_turn(Some(&edit));
            events.push(refused);
            return;
        }
        let standing = match rearranged(&edit) {
            Some(annotation) => self.rearranging_standing(id, &[annotation]),
            None => match changed_together(&edit) {
                Some(annotations) => self.rearranging_standing(id, annotations),
                None => self.standing(id, operation, field_of(&edit), annotation_of(&edit)),
            },
        };
        // Table 227's and Table 167's `ReadOnly`, asked at their own level beside the edit's own
        // operation: both are restrictions, and the stricter verdict is the one carried out
        // (ADR 4007).
        let past = self.read_only_standing(id, field_of(&edit), annotation_of(&edit));
        let past_read_only = past.is_some();
        let (operation, standing) = match past {
            Some(past) => stricter((operation, standing), past),
            None => (operation, standing),
        };
        let broken = self.certified_standing(id, operation);
        let over_a_certification = matches!(broken, Some((_, Standing::Ask(_))));
        let (operation, standing) = match broken {
            Some(broken) => stricter((operation, standing), broken),
            None => (operation, standing),
        };
        if let Standing::Refuse(refused) = standing {
            self.refused_turn(Some(&edit));
            events.push(refused);
            return;
        }
        // Asked after the level, which says a read-only field's refusal and may lift it.
        if let Some((widget, _)) = turned
            && self.out_of_reach(id, widget, events)
        {
            return;
        }
        let (drag, dropped) = match self.mapped(&edit) {
            Ok(mapped) => mapped,
            Err(Unplaced::OffThePages) => return,
            Err(Unplaced::OnTwoPages(note)) => {
                events.push(Event::Reported {
                    document: id,
                    page: None,
                    notes: vec![note.to_owned()],
                });
                return;
            }
        };
        let Some(open) = self.focused_mut() else {
            return;
        };
        // §7.9.6's keys "shall not overlap", a detach needs something to detach, a retyping needs
        // a note, and a mark a page a save can write: each is answered before the log is touched,
        // and said.
        if let Some(note) =
            changes_nothing(open, &edit).or_else(|| open.unwritable(&edit, drag, dropped))
        {
            events.push(Event::Reported {
                document: id,
                page: None,
                notes: vec![note],
            });
            return;
        }
        // What was *done*, rather than what was asked for: `Edit::Markup` names its target as
        // "what is selected", and a replay after the selection moved would mark up something
        // else. See `open::Done`.
        let marks = matches!(edit, crate::command::Edit::Redact { .. });
        let Some(mut done) = open.resolve(edit, drag, dropped) else {
            if marks {
                events.push(Event::Reported {
                    document: id,
                    page: None,
                    notes: vec![NOTHING_TO_MARK.to_owned()],
                });
            }
            return;
        };
        // A refusal returned above, so a read-only restriction asserted here is one the reader's
        // level let through.
        done.lets_past(past_read_only);
        // Characters the field's script refuses change nothing, so they are said rather than
        // logged, for the reason a duplicate attachment is (ADR 1592).
        if !matches!(standing, Standing::Refuse(_)) && said_instead(id, open, &done, events) {
            return;
        }
        match standing {
            Standing::Refuse(_) => {}
            Standing::Ask(notes) => {
                let field = done.typed_into().cloned();
                let held = crate::open::Held::edit(done, turned);
                if ask(id, open, held, operation, notes, events) {
                    if over_a_certification {
                        open.certification = crate::open::Certification::Asked;
                    }
                } else {
                    open.refused_turn = field;
                }
            }
            Standing::Proceed | Standing::Warn(_) => {
                if let Some((widget, at)) = turned {
                    self.operate(id, widget, Some(done), at, events);
                } else if matches!(done, crate::open::Done::Pages { .. }) {
                    self.commit_pages(id, done, events);
                } else if commit(id, open, done, events) {
                    open.value_given = Some(open.act());
                }
                if let Standing::Warn(notes) = standing {
                    events.push(Event::Warned {
                        document: id,
                        operation,
                        notes,
                    });
                }
            }
        }
    }

    /// Remembers the field whose value `edit` was refused, for the click that value came with: what
    /// turning the button does is not done either (ADR 10147). `None` begins another edit.
    fn refused_turn(&mut self, edit: Option<&crate::command::Edit>) {
        if let Some(open) = self.focused_mut() {
            open.refused_turn = match edit {
                Some(crate::command::Edit::SetField { field, .. }) => Some(field.clone()),
                _ => None,
            };
        }
    }

    /// The viewport points an edit names, mapped into the default user space of the page they are
    /// on: a drag's two ends and a dropped point, each `None` for an edit that names neither.
    ///
    /// A drag is one page's or it is refused: two ends on two pages are in two spaces, and a
    /// rectangle or a displacement between them is on neither page.
    ///
    /// # Errors
    ///
    /// [`Unplaced`] where a point the edit needs is on no page, or a drag's two ends are on two.
    fn mapped(&self, edit: &crate::command::Edit) -> Result<Mapped, Unplaced> {
        // §12.5.6.6's rectangle and §12.5.6.15's point are measured in the viewport, and the map
        // out of it needs the viewport's size and the display's scale — this type's rather than
        // an open document's. Taken before the mutable borrow, because the two cannot be held at
        // once.
        let (from, to, two_pages) = match edit {
            crate::command::Edit::FreeText { from, to, .. } => (*from, *to, BOX_ON_TWO_PAGES),
            crate::command::Edit::Move { from, to, .. } => (*from, *to, MOVE_ACROSS_PAGES),
            crate::command::Edit::Resize { from, to, .. } => (*from, *to, SIZE_ACROSS_PAGES),
            crate::command::Edit::Redact {
                at: crate::Marking::Area { from, to },
                ..
            } => (*from, *to, AREA_ON_TWO_PAGES),
            crate::command::Edit::Attach {
                home: crate::command::AttachHome::Page { at },
                ..
            }
            | crate::command::Edit::Note { at, .. } => {
                let dropped = self
                    .focused()
                    .and_then(|open| self.user_space(open, *at))
                    .ok_or(Unplaced::OffThePages)?;
                return Ok((None, Some(dropped)));
            }
            _ => return Ok((None, None)),
        };
        let open = self.focused().ok_or(Unplaced::OffThePages)?;
        let (Some((page, from)), Some((other, to))) =
            (self.user_space(open, from), self.user_space(open, to))
        else {
            return Err(Unplaced::OffThePages);
        };
        if page != other {
            return Err(Unplaced::OnTwoPages(two_pages));
        }
        Ok((Some((page, [from, to])), None))
    }

    /// [`Command::Answer`]: settles the edit [`Event::Asking`] held.
    ///
    /// Addressed by document rather than to the focused one, because the question named a
    /// document and a person may have turned to another window before answering.
    pub(super) fn answer(&mut self, document: DocumentId, proceed: bool, events: &mut Vec<Event>) {
        if let Some(arriving) = self.arriving.remove(&document) {
            self.answer_arriving(document, arriving, proceed, events);
            return;
        }
        self.answer_about_the_open_file(document, proceed, events);
    }

    /// Makes the edit a person was asked about and said yes to.
    fn edit_granted(
        &mut self,
        document: DocumentId,
        done: crate::open::Done,
        events: &mut Vec<Event>,
    ) {
        if matches!(done, crate::open::Done::Pages { .. }) {
            self.commit_pages(document, done, events);
        } else if let Some(open) = self.documents.get_mut(&document) {
            commit(document, open, done, events);
        }
    }

    /// [`Self::answer`] for a question about the file that is open, whatever other file waits under
    /// its name to be processed (ADR 9837).
    pub(super) fn answer_about_the_open_file(
        &mut self,
        document: DocumentId,
        proceed: bool,
        events: &mut Vec<Event>,
    ) {
        use crate::open::Held;
        let Some(open) = self.documents.get_mut(&document) else {
            return;
        };
        let Some(held) = open.asking.take() else {
            return;
        };
        open.certification.answered(proceed);
        // §7.6.4.2's bit 12 is the one question whose `no` is an answer and not a cancellation:
        // Table 22 makes bit 3 the permission to print and bit 12 only the permission to print
        // faithfully, so declining there asks for the degraded job the cell describes rather than
        // for no job at all (ADR 1203). Every other `no` forgets what was held.
        let answered_either_way =
            matches!(held, Held::PrintFaithfully(_) | Held::PrintScaling { .. });
        if !proceed && matches!(held, Held::Save { .. }) {
            // A save declined fires the `postSave` its `preSave` pushed (XFA 3.3 page 400).
            not_written(open);
            return;
        }
        if !proceed && matches!(held, Held::PrintCancelled { .. }) {
            // And a print the `postPrint` its `prePrint` pushed (ADR 2777).
            Self::not_printed(open);
            return;
        }
        if let (false, Held::OpeningCancelled { field }) = (proceed, &held) {
            // And a list the `postOpen` its `preOpen` pushed (ADR 2791).
            if opened_list(open, field) {
                events.push(damage(self.viewport));
            }
            return;
        }
        if let (false, Held::NamedPages(arrived)) = (proceed, &held) {
            // The references into the file, which wait for it still (ADR 10046).
            self.named_pages_answered(document, arrived, false, events);
            return;
        }
        if !proceed && !answered_either_way {
            return;
        }
        match held {
            Held::Edit(done) => self.edit_granted(document, done, events),
            Held::Turn { done, widget, rest } => {
                self.turn_granted(document, (done, widget, rest), events);
            }
            // The locked layer the person was asked about: the `yes` releases the switch.
            Held::Layer { group, on } => {
                if open.view.set_group_past_lock(group, on) {
                    open.stale();
                }
            }
            // The save the person was asked about, whose `preSave` already ran: what the `yes`
            // releases is the writing and what follows it (ADR 2763).
            Held::Save { fresh_copy, store } => {
                Self::write(document, open, events, fresh_copy.as_ref(), store);
            }
            // Nothing to commit: a copy changes no document. What the `yes` releases is the text
            // itself, taken at the moment the question was asked.
            Held::Copy {
                logical,
                page_order,
            } => events.push(Event::Copied {
                document,
                logical,
                page_order,
            }),
            // Nothing to commit here either: a print operation changes no document. What the
            // `yes` releases is the intent, applied to the sheet the question named.
            // A `yes` to bit 3 releases the printing; bit 12 is a second question and is asked
            // here for the first time, because a person answering one had not been asked the
            // other (ADR 1203).
            Held::PrintFaithfully(sheet) => {
                let fidelity = if proceed {
                    crate::Fidelity::Faithful
                } else {
                    crate::Fidelity::Degraded
                };
                let policy = self.restrictions.under(open.restrictions);
                Self::begin_printing(document, open, policy, (sheet, fidelity), events);
            }
            // The print whose `prePrint` script declined it, the scripts before it having run:
            // what the `yes` releases is the intent (ADR 2777).
            Held::PrintCancelled { sheet, fidelity } => {
                let policy = self.restrictions.under(open.restrictions);
                Self::print_intent(document, open, policy, (sheet, fidelity), events);
            }
            // §12.2's `/Enforce`, asked: a `yes` lets the reader choose the scaling, a `no` holds
            // it to the document's, and the print goes ahead either way (ADR 2840).
            Held::PrintScaling { sheet, fidelity } => {
                Self::grant_print(document, open, (sheet, fidelity), !proceed, events);
            }
            // The list whose `preOpen` script declined it, the scripts before it having run: what
            // the `yes` releases is the display (ADR 2791).
            Held::OpeningCancelled { field } => {
                events.push(Event::ListOpens { document, field });
            }
            // A conversion changes no document either: the `yes` releases the file to the host
            // for the target and profile the question was asked about (ADR 1954).
            Held::Archive(asked) => {
                events.push(Self::archiving(document, open, asked));
            }
            // Nothing to commit: a save changes no document. The `yes` releases the file the
            // question named, found again by the key the person chose (2316-R07).
            Held::Extract { name } => extract_granted(document, open, &name, events),
            // Nothing to commit: handing a clip over changes no document (ADR 1961).
            Held::Media {
                content_type,
                media,
                sound,
            } => events.push(Event::Media {
                document,
                content_type,
                media,
                sound,
            }),
            Held::Print(sheet) => {
                let policy = self.restrictions.under(open.restrictions);
                let granted = Self::faithfulness(document, open, policy, sheet, events);
                if let Some(fidelity) = granted {
                    Self::begin_printing(document, open, policy, (sheet, fidelity), events);
                }
            }
            // The click on a read-only annotation the person was asked about (ADR 4177).
            held @ Held::Press { .. } => self.press_granted(document, &held, events),
            Held::Import(held) => self.import_answered(document, &held, events),
            Held::NamedPages(arrived) => {
                self.named_pages_answered(document, &arrived, true, events);
            }
        }
    }

    /// [`Command::Copy`]: §7.6.4.2's bit 5 asked as an operation, and the text if it is granted.
    ///
    /// The selection is taken **before** the policy is asked and in both of §14.8.2.5's orders,
    /// for `crate::open::Done`'s reason: under [`crate::RestrictionLevel::Ask`] the answer may
    /// come after the person has dragged somewhere else, and what goes ahead on a `yes` has to be
    /// what they were asked about. Nothing selected is nothing copied and nothing said — a
    /// question about an empty copy would be a question about nothing.
    /// §8.11.4.3's switch from a layer panel, asked of the reader's level where Table 99's
    /// `/Locked` names the group (ADR 4008).
    ///
    /// The four verdicts are [`Self::edit`]'s: a refusal is said rather than dropped, which is
    /// the switch a panel offered doing nothing visible otherwise.
    pub(super) fn set_group(&mut self, group: ObjectId, on: bool, events: &mut Vec<Event>) {
        use pdf_model::restriction::Operation;

        let Some(id) = self.focused else { return };
        let Some(open) = self.focused() else { return };
        let level = self
            .restrictions
            .under(open.restrictions)
            .level(Operation::SwitchLockedLayer)
            .level();
        let verdict = level.verdict(pdf_model::restriction::locked(&open.view, group));
        let standing = Self::worded(id, Operation::SwitchLockedLayer, verdict);
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        let switch = |open: &mut Open| {
            // §8.11 decides what is *drawn*, so a switch invalidates the display list and not
            // merely the pixels.
            if open.view.set_group_past_lock(group, on) {
                open.stale();
            }
        };
        match standing {
            Standing::Refuse(refused) => events.push(refused),
            Standing::Proceed => switch(open),
            Standing::Warn(notes) => {
                switch(open);
                events.push(Event::Warned {
                    document: id,
                    operation: Operation::SwitchLockedLayer,
                    notes,
                });
            }
            Standing::Ask(notes) => {
                ask(
                    id,
                    open,
                    crate::open::Held::Layer { group, on },
                    Operation::SwitchLockedLayer,
                    notes,
                    events,
                );
            }
        }
    }

    pub(super) fn copy(&mut self, events: &mut Vec<Event>) {
        use pdf_model::restriction::Operation;

        let Some(id) = self.focused else { return };
        let Some(open) = self.focused() else { return };
        let Some(selected) = Self::copied_text(open) else {
            return;
        };
        // §14.8.2.3's divisions undone as the logical copy undoes them (ADR 1971), and a Latin
        // ligature spelled as the search reads it (ADR 9485).
        let page_order =
            crate::select::ligatures_spelled(&crate::select::rejoined(&selected)).into_owned();
        if page_order.is_empty() {
            return;
        }
        let logical = Self::logical_selection(open)
            .map(|text| crate::select::ligatures_spelled(&text).into_owned());
        match self.standing(id, Operation::Extract, None, None) {
            Standing::Refuse(refused) => events.push(refused),
            Standing::Proceed => events.push(Event::Copied {
                document: id,
                logical,
                page_order,
            }),
            Standing::Warn(notes) => {
                events.push(Event::Copied {
                    document: id,
                    logical,
                    page_order,
                });
                events.push(Event::Warned {
                    document: id,
                    operation: Operation::Extract,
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
                    crate::open::Held::Copy {
                        logical,
                        page_order,
                    },
                    Operation::Extract,
                    notes,
                    events,
                );
            }
        }
    }

    /// The one place a document's restrictions are consulted, and it is asked per **operation**.
    ///
    /// Once per thing a person did, rather than once per widget the value lands on: §12.7.4.1
    /// makes one field's value shared by all of its widgets, and a question asked per widget
    /// would ask a person the same question three times about one keystroke. That is the shape
    /// *ask* and *warn* need, and it is why the check moved out of `ViewState::set_field` — where
    /// it could only ever say "nothing happened" — into the crate that holds the policy.
    ///
    /// [`Standing::Proceed`] means go ahead: either the document asserts nothing against the
    /// operation, or this reader has turned its restrictions off, which `CLAUDE.md` says shall
    /// always be possible. The two are one answer here and two answers to a person, which is
    /// what [`crate::Event::Refused`] carries the operation for.
    ///
    /// **The policy is `pdf_model::restriction::decide`'s, asked here once and matched
    /// exhaustively**, and all four of its verdicts have an arm of their own — two of them are
    /// [`Event::Asking`] and [`Event::Warned`] rather than a refusal, and the notes are worded
    /// for each (ADR 0803, ADR 0814).
    pub(super) fn standing(
        &self,
        id: DocumentId,
        operation: pdf_model::restriction::Operation,
        field: Option<&pdf_model::view::QualifiedName>,
        annotation: Option<ObjectId>,
    ) -> Standing {
        let Some(open) = self.focused() else {
            return Standing::Proceed;
        };
        Self::verdict_of(
            id,
            // The window's levels as this document sees them: `under` is the whole of the
            // layering and is asked here rather than composed by a caller (ADR 1145).
            self.restrictions
                .under(open.restrictions)
                .level(operation)
                .level(),
            &open.document,
            operation,
            field,
            annotation,
        )
    }

    /// What the document in front says against `operation` and what this reader's level makes of it, for
    /// an operation a window carries out itself: `Self::standing` asked before it begins, where every
    /// other one asks when a command arrives.
    #[must_use]
    pub fn allowed(&self, operation: pdf_model::restriction::Operation) -> Allowed {
        let Some(document) = self.focused else {
            return Allowed::Freely;
        };
        match self.standing(document, operation, None, None) {
            Standing::Proceed => Allowed::Freely,
            Standing::Warn(_) => Allowed::Warned,
            Standing::Ask(_) => Allowed::Asked,
            Standing::Refuse(Event::Refused { notes, .. }) => Allowed::Refused(notes),
            Standing::Refuse(_) => Allowed::Refused(Vec::new()),
        }
    }

    /// `pdf_model::restriction::decide` at a stated level, worded.
    ///
    /// Separate from [`Self::standing`] because §12.11.6 is asked of a document that is not in
    /// this viewer yet: the level is the window's, there is nothing focused to read it from, and
    /// the wording of all four verdicts must still be the one wording (ADR 1167).
    /// What the reader's level for [`pdf_model::restriction::Operation::ChangeReadOnly`] says of
    /// an edit to a field or an annotation, where the document marks either read-only; `None`
    /// where it marks neither (ADR 4007).
    pub(super) fn read_only_standing(
        &self,
        id: DocumentId,
        field: Option<&pdf_model::view::QualifiedName>,
        annotation: Option<ObjectId>,
    ) -> Option<(pdf_model::restriction::Operation, Standing)> {
        use pdf_model::restriction::Operation;
        let open = self.focused()?;
        let restrictions =
            pdf_model::restriction::read_only(&open.document, &open.view, field, annotation);
        if restrictions.is_empty() {
            return None;
        }
        let level = self
            .restrictions
            .under(open.restrictions)
            .level(Operation::ChangeReadOnly)
            .level();
        Some((
            Operation::ChangeReadOnly,
            Self::worded(id, Operation::ChangeReadOnly, level.verdict(restrictions)),
        ))
    }

    /// Whether the person was asked before a change that ends a certification in `document`, and went
    /// on (ADR 11520).
    #[must_use]
    pub fn went_on_over_a_certification(&self, document: DocumentId) -> bool {
        self.documents
            .get(&document)
            .is_some_and(|open| open.certification == crate::open::Certification::GivenUp)
    }

    /// What the reader's level for [`pdf_model::restriction::Operation::BreakCertification`] says of an
    /// edit by `operation`; `None` where no certifying signature forbids it, and where the person has
    /// gone on over one in this document already, which is asked once (ADR 11520).
    fn certified_standing(
        &self,
        id: DocumentId,
        operation: pdf_model::restriction::Operation,
    ) -> Option<(pdf_model::restriction::Operation, Standing)> {
        use pdf_model::restriction::Operation;
        let open = self.focused()?;
        if open.certification == crate::open::Certification::GivenUp {
            return None;
        }
        let restrictions = pdf_model::restriction::breaking(&open.document, operation);
        if restrictions.is_empty() {
            return None;
        }
        let asked = Operation::BreakCertification;
        let level = self.restrictions.under(open.restrictions).level(asked);
        let verdict = level.level().verdict(restrictions);
        Some((asked, Self::worded(id, asked, verdict)))
    }

    /// What the reader's level for annotating says of a deletion or a move of `annotation`: what
    /// the document asserts against [`pdf_model::restriction::Operation::Annotate`], and Table
    /// 167's bit 8 on every annotation the edit would take away or move, under the one level
    /// (ADR 8125). Bit 10 is not asked, its row saying it "does not restrict deletion of the
    /// annotation or changes to other annotation properties, such as position and size".
    pub(super) fn rearranging_standing(
        &self,
        id: DocumentId,
        annotations: &[ObjectId],
    ) -> Standing {
        use pdf_model::restriction::{Operation, asserted, locked_in_place};
        let Some(open) = self.focused() else {
            return Standing::Proceed;
        };
        let touched: Vec<ObjectId> = annotations
            .iter()
            .flat_map(|&annotation| {
                open.view
                    .removal(&open.document, annotation)
                    .map_or_else(|_| vec![annotation], |(_, gone)| gone)
            })
            .collect();
        let mut restrictions = asserted(&open.document, Operation::Annotate, None, None);
        restrictions.extend(locked_in_place(&open.document, &open.view, &touched));
        let level = self
            .restrictions
            .under(open.restrictions)
            .level(Operation::Annotate)
            .level();
        Self::worded(id, Operation::Annotate, level.verdict(restrictions))
    }

    /// One verdict, worded for a person: [`Self::verdict_of`]'s second half, for a caller that
    /// gathered the restrictions itself.
    pub(super) fn worded(
        id: DocumentId,
        operation: pdf_model::restriction::Operation,
        verdict: pdf_model::restriction::Verdict,
    ) -> Standing {
        use crate::notes::{Standing as Worded, restricted};
        use pdf_model::restriction::Verdict;
        match verdict {
            Verdict::Proceed => Standing::Proceed,
            Verdict::Refuse(restrictions) => Standing::Refuse(Event::Refused {
                document: id,
                operation,
                notes: restricted(operation, &restrictions, Worded::Refused),
            }),
            Verdict::Warn(restrictions) => {
                Standing::Warn(restricted(operation, &restrictions, Worded::Warned))
            }
            Verdict::Ask(restrictions) => {
                Standing::Ask(restricted(operation, &restrictions, Worded::Asked))
            }
        }
    }

    pub(super) fn verdict_of(
        id: DocumentId,
        level: pdf_model::restriction::Level,
        document: &pdf_syntax::Document,
        operation: pdf_model::restriction::Operation,
        field: Option<&pdf_model::view::QualifiedName>,
        annotation: Option<ObjectId>,
    ) -> Standing {
        Self::worded(
            id,
            operation,
            pdf_model::restriction::decide(level, document, operation, field, annotation),
        )
    }

    /// The shapes covering a range of the value of the field at a viewport point.
    ///
    /// The model answers in default user space, one quadrilateral per line, and this is the same
    /// mapping onto the screen every other shape here goes through — [`Self::device_point`] per
    /// corner rather than [`Self::device_quad`], because the corners have already been turned by
    /// whatever Table 192's `/R` and §12.5.5's placement do and a rectangle could not carry that.
    pub(super) fn field_selection(
        &self,
        open: &Open,
        at: (f32, f32),
        range: (usize, usize),
    ) -> Option<Vec<[f32; 8]>> {
        let (page, (x, y)) = self.user_space(open, at)?;
        let object = open.placed_page(page)?;
        let quads = open
            .view
            .field_selection(&open.document, object, (x, y), range)?;
        quads
            .into_iter()
            .map(|quad| {
                let mut out = [0.0_f32; 8];
                for (corner, place) in quad
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .zip(out.as_chunks_mut::<2>().0)
                {
                    let (x, y) = self.device_point(open, page, (corner[0], corner[1]))?;
                    place[0] = x;
                    place[1] = y;
                }
                Some(out)
            })
            .collect()
    }

    /// §12.5.1's tab order, applied: the focus moves to the next or previous annotation.
    ///
    /// The order is `pdf_model::tab_order::order`, which is Table 31's `/Tabs` and all five of
    /// its values, over the annotations `pdf_model::tab_order::takes_focus` admits; what is decided
    /// *here* is the two things the clause leaves to an interface — what follows a page's last
    /// stop, and that §12.6.3's `/Bl` and `/Fo` are raised in Table 197's own order, one thing
    /// losing the focus before the next receives it, exactly as a press does.
    ///
    /// **Past a page's last stop the walk goes on to the next page that has one**, turning the page,
    /// and before its first stop to the previous one's last. §12.5.1 states the order "on a page"
    /// and nothing about a document, so this is a choice (ADR 9440): a form that spans pages is
    /// then filled by Tab alone, and the turn raises what a turn raises — the field left loses the
    /// focus (`/Bl`), the page closes (`/PC`), the next opens (`/PO`), and its first stop gains the
    /// focus (`/Fo`), in that order. The walk wraps from the last page to the first, and wraps
    /// within the page only where no other page has a stop.
    ///
    /// **`/Fo` and `/Bl` still fire for widgets only**, because Table 197 says so of both, while
    /// the *focus itself* moves through every annotation of the page a person may interact with,
    /// because §12.5.1 says "the annotations on a page" without qualification and Table 31's `W`
    /// exists to name the narrower order.
    pub(super) fn move_focus(
        &mut self,
        move_to: crate::command::FocusMove,
        events: &mut Vec<Event>,
    ) {
        let (Some(id), Some(open)) = (self.focused, self.focused()) else {
            return;
        };
        // Tabbing to a new field is how a tab commits what the field it leaves holds (XFA 3.3
        // page 402's `commitKey`); a move to nothing is a host's gesture this crate is not told.
        let by = match move_to {
            crate::command::FocusMove::None => None,
            _ => Some(pdf_model::view::CommitKey::Tab.into()),
        };
        let forward = match move_to {
            crate::command::FocusMove::None => {
                self.focus_on(id, None, by, events);
                return;
            }
            crate::command::FocusMove::Previous => false,
            crate::command::FocusMove::Next => true,
        };
        let pages = open.pages();
        let here = open.page_index;
        let order = stops(open, &pages, here);
        let edge = if forward { order.last() } else { order.first() };
        let leaving = open.focus.is_some() && open.focus.as_ref() == edge;
        let elsewhere = leaving
            .then(|| next_page_with_a_stop(open, &pages, here, forward))
            .flatten();
        let Some(index) = elsewhere else {
            let wants = if forward {
                pdf_model::tab_order::next(&order, open.focus)
            } else {
                pdf_model::tab_order::previous(&order, open.focus)
            };
            self.focus_on(id, wants, by, events);
            return;
        };
        // The field left commits and loses the focus first, so the turn's own `/Bl` finds nothing
        // focused; the page's events may then change what the new page shows, so its stops are
        // read again once it is shown.
        self.focus_on(id, None, by, events);
        self.go_to(
            crate::command::PageTarget::Index(index),
            super::Turn::Requested,
            events,
        );
        let Some(open) = self.documents.get(&id) else {
            return;
        };
        if open.page_index != index {
            return;
        }
        let there = stops(open, &open.pages(), index);
        let wants = if forward {
            there.first().copied()
        } else {
            there.last().copied()
        };
        self.focus_on(id, wants, None, events);
    }

    /// Moves the keyboard focus of document `id` to `wants`, raising Table 197's `/Bl` on the
    /// widget it leaves and `/Fo` on the one it reaches — a tab's half of [`Self::move_focus`], and
    /// what a script's `setFocus` comes to. `by` is how the move commits the value the focus
    /// leaves, where the caller knows ([`Self::raise`]).
    pub(super) fn focus_on(
        &mut self,
        id: DocumentId,
        wants: Option<ObjectId>,
        by: Option<pdf_model::xfa::Exited>,
        events: &mut Vec<Event>,
    ) {
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        if open.focus == wants {
            return;
        }
        let mut raised = Vec::new();
        raised.extend(
            open.focus
                .filter(|left| is_widget(&open.document, *left))
                .map(|left| (left, Trigger::Blur)),
        );
        raised.extend(
            wants
                .filter(|got| is_widget(&open.document, *got))
                .map(|got| (got, Trigger::Focus)),
        );
        open.focus = wants;
        open.aim();
        let viewport = self.viewport;
        self.raise(id, raised, None, by, events);
        // A focus ring is chrome the host draws, so what changed is the viewport rather than the
        // page — the same statement a selection makes, and for the same reason.
        events.push(damage(viewport));
    }

    /// [`crate::Command::CancelField`]: what was typed into `field` is abandoned, and a focus this
    /// crate holds on one of its widgets leaves it.
    ///
    /// XFA 3.3 page 402 describes `$event.commitKey` as "what happened to the value in the field
    /// when the form field lost focus" and gives its 0 as "\[t]he value was not committed (for
    /// example, the escape key was pressed)": the escape key is a way of losing the focus with the
    /// value not committed, so the focus leaves and the field's `exit` events read 0. The typing
    /// is put back first, so the commit a `/Bl` makes finds nothing to commit (ADR 2756).
    pub(super) fn cancel_field(
        &mut self,
        field: &pdf_model::view::QualifiedName,
        events: &mut Vec<Event>,
    ) {
        let (Some(id), Some(open)) = (self.focused, self.focused_mut()) else {
            return;
        };
        if open.abandon_field(field) {
            say_the_mark(id, open, events);
            events.push(damage(self.viewport));
        }
        let Some(open) = self.focused_mut() else {
            return;
        };
        let held = open
            .focus
            .is_some_and(|widget| is_widget_of(&open.document, widget, field));
        if held {
            self.focus_on(id, None, Some(pdf_model::xfa::Exited::NotCommitted), events);
        }
    }

    /// [`Command::OpeningList`]: the `preOpen` events of a hybrid form's drop-down choice list
    /// (XFA 3.3 page 392), and then the grant, [`Event::ListOpens`], unless a script's
    /// `$event.cancelAction` declined the opening and the reader's level for `fill` keeps it
    /// declined.
    ///
    /// Page 399 has the flag cancel "whatever action fired the event", and the action is the
    /// reader's own filling-in of the field, so the flag is the document's restriction on its
    /// reader, asked at the level as [`pdf_model::restriction::Restriction::OpeningCancelled`]
    /// against [`pdf_model::restriction::Operation::FillInForm`], as a `prePrint`'s is against a
    /// print (ADR 2777): `off` displays the list and says nothing, `warn` displays it and says
    /// why, `on` does not and says why, and `ask` holds it for [`Command::Answer`]. An opening not
    /// granted fires the `postOpen` page 400's cleanup owes (ADR 2791).
    pub(super) fn opening_list(
        &mut self,
        field: pdf_model::view::QualifiedName,
        events: &mut Vec<Event>,
    ) {
        use crate::notes::{Standing as Worded, restricted};
        use pdf_model::restriction::{Operation, Restriction, Verdict};

        let policy = self.restrictions;
        let (Some(id), Some(open)) = (self.focused, self.focused_mut()) else {
            return;
        };
        let before = open
            .view
            .activate_form_before_opening(&open.document, &field);
        if before.changed {
            open.stale();
            events.push(damage(self.viewport));
        }
        let Some(open) = self.focused_mut() else {
            return;
        };
        let operation = Operation::FillInForm;
        let asserted = if before.cancelled {
            vec![Restriction::OpeningCancelled]
        } else {
            Vec::new()
        };
        let level = policy.under(open.restrictions).level(operation).level();
        match level.verdict(asserted) {
            Verdict::Proceed => events.push(Event::ListOpens {
                document: id,
                field,
            }),
            Verdict::Warn(restrictions) => {
                events.push(Event::ListOpens {
                    document: id,
                    field,
                });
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
                if opened_list(open, &field) {
                    events.push(damage(self.viewport));
                }
            }
            Verdict::Ask(restrictions) => {
                ask(
                    id,
                    open,
                    crate::open::Held::OpeningCancelled { field },
                    operation,
                    restricted(operation, &restrictions, Worded::Asked),
                    events,
                );
            }
        }
    }

    /// The selection in §14.8.2.5's logical content order, where the page states one: the
    /// structure's pieces of each page's range, joined by [`crate::select::logical_copy`] with the
    /// paragraph and cell breaks the structure states and the artifacts it declares left out
    /// (ADR 1948).
    ///
    /// Walks the structure tree, so it is deliberately not on the path a drag takes — see
    /// [`Query::LogicalSelection`]. The page's object is needed because §14.7's tree is the
    /// document's and its content items name the page they are on.
    pub(super) fn logical_selection(open: &Open) -> Option<String> {
        let spans = open.spans();
        if spans.is_empty() {
            return None;
        }
        let tree = pdf_model::structure::Tree::of(&open.document)?;
        let mut ordered: Vec<String> = Vec::with_capacity(spans.len());
        for (index, range) in spans {
            let readback = open.readback(index)?;
            // Table 355's `/Pg` names a page *object*. The page that was read back is held, so it
            // says which it is, and none is looked for from the root of the page tree (ADR 10603).
            let page = open.on(index)?.object.id?;
            // **A page whose tree does not reach the range takes the whole answer with it**, the
            // same way a range the tree half-reaches always has: a copy that silently dropped one
            // page of a selection crossing a boundary would be worse than one handing back
            // content order for all of it.
            let pieces = tree.logical_range(
                &open.document,
                page,
                pdf_model::structure::ContentSpans {
                    marked: &readback.marked,
                    artifacts: &readback.artifacts,
                    objects: &readback.objects,
                },
                range.0..range.1,
            )?;
            // What §8.11 hid leaves the copy as it leaves the page-order one: each piece less its
            // hidden bytes, the first part keeping the boundary the structure put before it
            // (ADR 7125).
            let hidden = crate::select::Hidden::of(&readback.text, &readback.placed);
            let pieces: Vec<pdf_model::structure::LogicalPiece> =
                pieces
                    .into_iter()
                    .flat_map(|piece| {
                        let after = piece.after;
                        hidden.shown(piece.range).into_iter().enumerate().map(
                            move |(index, range)| pdf_model::structure::LogicalPiece {
                                range,
                                after: if index == 0 {
                                    after
                                } else {
                                    pdf_model::structure::Boundary::Flow
                                },
                            },
                        )
                    })
                    .collect();
            ordered.push(crate::select::logical_copy(&readback.text, &pieces));
        }
        Some(ordered.join("\n"))
    }
}

/// The report of a save that took ISO 14289's claim out of the file, naming the part and why.
fn accessibility_loss(id: DocumentId, settlement: &pdf_model::pdfua::Settlement) -> Option<Event> {
    settlement.loss().map(|loss| Event::Reported {
        document: id,
        page: None,
        notes: vec![loss],
    })
}

/// What a save says of §12.7.8.3.3's template pages: a page the tree gave no place to, and what a
/// written one was written without — what the file lacks that the window shows, so the person who
/// saves is told (ADR 6110).
fn appended_pages(id: DocumentId, unwritten: usize, without: Vec<String>) -> Vec<Event> {
    let mut events = Vec::new();
    if unwritten > 0 {
        events.push(Event::Reported {
            document: id,
            page: None,
            notes: vec![format!(
                "{unwritten} page(s) that came with the form's values are shown here and were not \
                 written to the file, because the file does not say where its last page belongs \
                 (ISO 32000-2 §12.7.8.3.3)"
            )],
        });
    }
    if !without.is_empty() {
        events.push(Event::Reported {
            document: id,
            page: None,
            notes: without,
        });
    }
    events
}

/// `nothing_to_save`'s sentence, which a host keeps to itself where the save is the first step of
/// something else.
pub const NOTHING_TO_SAVE: &str = "there was nothing to save, so the file is written as it was \
                                   opened, with no update appended (ISO 32000-2 §7.5.4)";

/// What a save with nothing to write says. §7.5.4 gives a section "one or more cross-reference
/// subsections", so it appends nothing, and the host is handed the file as it was opened; a save-as
/// still has a file to write, and the person is told why it is the same one (ADR 4021).
fn nothing_to_save(id: DocumentId, unchanged: bool) -> Option<Event> {
    unchanged.then(|| Event::Reported {
        document: id,
        page: None,
        notes: vec![NOTHING_TO_SAVE.to_owned()],
    })
}

/// What a save wrote of the document's structure in place of its producer's: the page tree over
/// pages found by searching (ADR 10326), and each page the file states only in part, written as
/// the entries that could be read (ADR 10328).
fn page_tree_written(
    id: DocumentId,
    tree: Option<&pdf_model::view::PageTreeWritten>,
    in_part: &[usize],
) -> Option<Event> {
    let mut notes = Vec::new();
    if let Some(tree) = tree {
        notes.push(format!(
            "this file does not say where its pages are, so the copy has a new list of the {} \
             page(s) that were found, in the order they are shown here (ISO 32000-2 §7.7.3)",
            tree.pages
        ));
        if tree.catalog {
            notes.push(
                "this file's list of what it holds could not be found, so the copy has a new one \
                 with the pages alone (ISO 32000-2 §7.7.2: its /Root names no document catalog)"
                    .to_owned(),
            );
        }
    }
    let of_the_tree = tree.map_or(&[][..], |tree| &tree.in_part);
    let numbers: std::collections::BTreeSet<usize> = of_the_tree
        .iter()
        .chain(in_part)
        .map(|index| index.saturating_add(1))
        .collect();
    notes.extend(numbers.into_iter().map(|number| {
        format!(
            "page {number} of this file is damaged, and it was written with what could be read of \
             it (ISO 32000-2 §7.3.7)"
        )
    }));
    (!notes.is_empty()).then_some(Event::Reported {
        document: id,
        page: None,
        notes,
    })
}

/// One report per field a save wrote to `/V` and not to the XFA form's `datasets` packet.
///
/// §K.2's writer rule — "The XFA field values shall be consistent with the corresponding V
/// entries of the PDF field objects." — is kept by the save wherever it could find the data
/// value; where it could not, the file states two values for the field, and the person who saved
/// is told which and why (ADR 2396).
fn xfa_unkept(id: DocumentId, unkept: Vec<(String, String)>) -> impl Iterator<Item = Event> {
    unkept
        .into_iter()
        .map(move |(field, reason)| Event::Reported {
            document: id,
            page: None,
            notes: vec![format!(
                "{field}'s value was written to the PDF field and not to the XFA form's data, \
             because {reason}, so the file states two values for it (ISO 32000-2 §K.2)"
            )],
        })
}

/// One report per deleted annotation the structure tree may still name.
///
/// Table 358 makes an object reference's `/Obj` required, so the save takes a deleted annotation's
/// reference out of the element holding it; the search for an element no `/StructParent` leads to
/// is bounded, and where it stopped short the person who saved is told which annotation the tree
/// may still name (ADR 8245).
fn structure_unsearched(id: DocumentId, annotations: Vec<ObjectId>) -> impl Iterator<Item = Event> {
    annotations
        .into_iter()
        .map(move |annotation| Event::Reported {
            document: id,
            page: None,
            notes: vec![format!(
                "annotation {} {} R was deleted, and the structure tree may still hold an object \
                 reference to it: the bounded search for the element naming it did not reach \
                 every element (ISO 32000-2 §14.7.5.3, Table 358)",
                annotation.number, annotation.generation
            )],
        })
}

/// One report per message of the XFA form's null tests a save ran.
///
/// XFA 3.3 page 383 has the person shown each validation's message, and page 386's
/// `validationMessaging` decides how they are grouped, which `pdf_model` has already done: each
/// group is one report, on the channel ADR 1592 reports a `/K` refusal on (ADR 2450).
fn xfa_invalid(id: DocumentId, invalid: Vec<Vec<String>>) -> impl Iterator<Item = Event> {
    invalid.into_iter().map(move |notes| Event::Reported {
        document: id,
        page: None,
        notes,
    })
}

/// The file a `yes` to [`crate::open::Held::Extract`] releases, found again by the key the person
/// chose (2316-R07).
fn extract_granted(document: DocumentId, open: &mut Open, name: &str, events: &mut Vec<Event>) {
    let found = super::answers::attachments_in_view(open)
        .into_iter()
        .find(|file| file.name == name);
    let Some(file) = found else {
        // The list moved while the question stood — a page turned past a page's `/AF`, a
        // collection's folder changed — and a `yes` that hands nothing over says so (review
        // 2470's V12, ADR 9199).
        events.push(Event::Reported {
            document,
            page: None,
            notes: vec![format!(
                "{name:?} is no longer listed where the question about it was asked, so the yes \
                 saved no file; ask to save it again from where it is listed now"
            )],
        });
        return;
    };
    deliver(
        document,
        open,
        std::slice::from_ref(&file),
        &(Extraction::Asked, None),
        None,
        events,
    );
}

/// The stricter of two verdicts on one edit, with the operation it is about: a refusal over a
/// question, a question over a warning, a warning over going ahead (ADR 4007).
///
/// Where both are of one kind the edit's own operation names it and the sentences of both are
/// carried, so that a person asked once is told every restriction the answer releases.
pub(super) fn stricter(
    (first, mine): (pdf_model::restriction::Operation, Standing),
    (second, theirs): (pdf_model::restriction::Operation, Standing),
) -> (pdf_model::restriction::Operation, Standing) {
    match (mine, theirs) {
        (refused @ Standing::Refuse(_), _) => (first, refused),
        (_, refused @ Standing::Refuse(_)) => (second, refused),
        (Standing::Ask(mut notes), Standing::Ask(more)) => {
            notes.extend(more);
            (first, Standing::Ask(notes))
        }
        (Standing::Warn(mut notes), Standing::Warn(more)) => {
            notes.extend(more);
            (first, Standing::Warn(notes))
        }
        (asked @ Standing::Ask(_), _) => (first, asked),
        (_, asked @ Standing::Ask(_)) => (second, asked),
        (warned @ Standing::Warn(_), Standing::Proceed) => (first, warned),
        (Standing::Proceed, theirs) => (second, theirs),
    }
}

/// An edit's drag and its dropped point, already in default user space, each with the index of the
/// page it is on — what `Open::resolve` takes beside the edit.
type Mapped = (
    Option<(usize, [(f32, f32); 2])>,
    Option<(usize, (f32, f32))>,
);

/// Why an edit's points place nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unplaced {
    /// A point the edit needs is on no page. A host that offers the gesture sees the pointer leave
    /// the page, so nothing is said here.
    OffThePages,
    /// The drag's two ends are on two pages, and the sentence that says what was not done.
    OnTwoPages(&'static str),
}

/// What is said of an area marked across two pages.
const AREA_ON_TWO_PAGES: &str =
    "the box reaches over two pages, and a mark is on one — nothing was marked";

/// What is said where marking came to nothing.
const NOTHING_TO_MARK: &str =
    "nothing new was marked: these places are marked already, or there is nothing there";

/// What is said of a free text box drawn over two pages.
const BOX_ON_TWO_PAGES: &str = "the two corners of the text box are on two pages, and an \
     annotation belongs to one page (ISO 32000-2 §12.5.2) — nothing was added";
/// What is said of an annotation dragged from one page onto another.
const MOVE_ACROSS_PAGES: &str = "the annotation was dragged onto another page, and a move keeps \
     it on its own — nothing was moved";
/// What is said of an annotation's corner dragged onto another page.
const SIZE_ACROSS_PAGES: &str = "the annotation's corner was dragged onto another page, and its \
     rectangle is on one — nothing was resized";

/// Which of §7.6.4.1's operations an [`crate::Edit`] is.
///
/// The one place a host's vocabulary is mapped onto the standard's, so that the two enums stay
/// separate: `Edit` says what a person did in a viewer's terms and
/// [`pdf_model::restriction::Operation`] says what a clause restricts, and folding them into one
/// type would make every future edit a claim about which permission covers it.
fn operation_of(edit: &crate::command::Edit) -> pdf_model::restriction::Operation {
    match edit {
        // §12.7.5.3's file-select control is a form field being filled in, whatever the value
        // happens to be: Table 22 bit 9 permits "[f]ill in existing interactive form fields
        // (including signature fields)", and the pathname is the field's own text.
        crate::command::Edit::SetField { .. }
        | crate::command::Edit::Turn { .. }
        | crate::command::Edit::ChooseFile { .. } => pdf_model::restriction::Operation::FillInForm,
        // §12.5.6.6's annotation and the text inside it are both annotating, which Table 22's own
        // wording separates from filling in a form: bit 6 is "[a]dd or modify text annotations,
        // fill in interactive form fields", and bit 9 permits filling alone. So an edit to a free
        // text annotation's `/Contents` is Annotate and not FillInForm, whatever it resembles at a
        // keyboard.
        //
        // §12.5.6.15's annotation carries its file, so a file put on a page is an annotation
        // added — bit 6 too — while a file put in §7.7.4's tree is bit 4's residual, as is
        // taking one out. `AttachHome` carries the argument. ADR 0814.
        //
        // A note, a reply and a state are text annotations added (§12.5.6.4), bit 6's again, and
        // Table 257 level 3's "annotation creation" (ADR 8069). Deleting, moving and resizing one
        // are its "deletion, and modification", and bit 6's "modify" (ADRs 8125, 8126, 8166).
        crate::command::Edit::Markup { .. }
        | crate::command::Edit::Redact { .. }
        | crate::command::Edit::DiscardRedactions
        | crate::command::Edit::Comments { .. }
        | crate::command::Edit::Delete { .. }
        | crate::command::Edit::Move { .. }
        | crate::command::Edit::Resize { .. }
        | crate::command::Edit::FreeText { .. }
        | crate::command::Edit::SetFreeText { .. }
        | crate::command::Edit::SetNoteText { .. }
        | crate::command::Edit::Note { .. }
        | crate::command::Edit::Reply { .. }
        | crate::command::Edit::State { .. }
        | crate::command::Edit::Attach {
            home: crate::command::AttachHome::Page { .. },
            ..
        } => pdf_model::restriction::Operation::Annotate,
        crate::command::Edit::Attach {
            home: crate::command::AttachHome::Document,
            ..
        }
        | crate::command::Edit::SetInformation { .. }
        | crate::command::Edit::TakeOutMetadata { .. }
        | crate::command::Edit::Detach { .. } => pdf_model::restriction::Operation::Modify,
        // Table 22's bit 11: "[a]ssemble the document (insert, rotate, or delete pages …)".
        crate::command::Edit::Pages { .. } => pdf_model::restriction::Operation::Assemble,
    }
}

/// The sentence for an edit that would change nothing, said before the log is touched: an entry
/// that did nothing would be an undo step over nothing.
#[expect(
    clippy::too_many_lines,
    reason = "one arm for each kind of edit, and one place that says a kind has none"
)]
fn changes_nothing(open: &Open, edit: &crate::command::Edit) -> Option<String> {
    let note = match edit {
        crate::command::Edit::Attach { name, .. }
            if open.view.attachment_named(&open.document, name) =>
        {
            format!(
                "a file is already embedded under the name {name:?}, and a name tree's \
                     keys shall not overlap (ISO 32000-2 §7.9.6) — nothing was attached"
            )
        }
        crate::command::Edit::Attach {
            home: crate::command::AttachHome::Document,
            ..
        } => {
            let short =
                pdf_model::view::ViewState::embedded_files_read_whole(&open.document).err()?;
            format!("{short} — nothing was attached")
        }
        // Table 231 bit 21 is what makes a pathname a *value*; without it a file-select
        // control is an ordinary text field and the bytes behind the path belong to nothing.
        // Said rather than applied as text, which would be the wrong value under the right
        // name (trap 5).
        crate::command::Edit::ChooseFile { field, .. }
            if !pdf_model::view::is_file_select(&open.document, field) =>
        {
            format!(
                "field {field:?} is not one that takes a file, so no file was chosen for it (ISO \
                 32000-2 §12.7.5.3, Table 231 bit 21 FileSelect)"
            )
        }
        // §12.5.6.4's note is the one annotation whose text a window retypes; any other is
        // said rather than logged as an entry that changed nothing (ADR 1726).
        crate::command::Edit::SetNoteText { annotation, .. }
            if !pdf_model::popup::retypable(&open.document, &open.view, *annotation) =>
        {
            format!(
                "annotation {} {} is not a text note whose own text a popup window shows \
                     (ISO 32000-2 §12.5.6.4) — nothing was retyped",
                annotation.number, annotation.generation
            )
        }
        crate::command::Edit::Pages { which, work } => open.page_work_refused(which, *work)?,
        // Table 172's reply needs a markup annotation on a page, and §12.5.6.3's state a user to
        // set it for (ADR 8069).
        crate::command::Edit::Comments { annotations, deed } => none_of(open, annotations, *deed)?,
        crate::command::Edit::DiscardRedactions if open.view.redactions().next().is_none() => {
            "no place was marked here, so there is nothing to discard".to_owned()
        }
        crate::command::Edit::Redact {
            at: crate::Marking::Places { places, .. },
            ..
        } if places.len() > crate::MOST_PLACES_AT_ONCE => {
            format!(
                "{} places are more than the {} that are marked at once — nothing was marked",
                places.len(),
                crate::MOST_PLACES_AT_ONCE
            )
        }
        crate::command::Edit::Reply { to, .. } | crate::command::Edit::State { to, .. } => {
            let refused = open.view.reply_refused(
                &open.document,
                *to,
                matches!(edit, crate::command::Edit::State { .. }),
            )?;
            format!(
                "annotation {} {}: {refused} — nothing was added",
                to.number, to.generation
            )
        }
        // A deletion or a move the model would decline, said before the log (ADRs 8125, 8126).
        crate::command::Edit::Delete { annotation } => {
            let refused = open.view.removal(&open.document, *annotation).err()?;
            format!(
                "annotation {} {}: {refused} — nothing was deleted",
                annotation.number, annotation.generation
            )
        }
        crate::command::Edit::Move { annotation, .. } => {
            let refused = open
                .view
                .move_refused(&open.document, *annotation, [0.0, 0.0])?;
            format!(
                "annotation {} {}: {refused} — nothing was moved",
                annotation.number, annotation.generation
            )
        }
        // A resize declined for the annotation itself; one declined for the rectangle a drag
        // spans is not logged (ADR 8166).
        crate::command::Edit::Resize { annotation, .. } => {
            let refused = open
                .view
                .move_refused(&open.document, *annotation, [0.0, 0.0])?;
            format!(
                "annotation {} {}: {refused} — nothing was resized",
                annotation.number, annotation.generation
            )
        }
        // A file this session put on a page is let go of without the tree being written.
        crate::command::Edit::Detach { name }
            if !open
                .view
                .attached()
                .iter()
                .any(|filed| filed.filing.name == *name)
                && let Err(short) =
                    pdf_model::view::ViewState::embedded_files_read_whole(&open.document) =>
        {
            format!("{short} — nothing was detached")
        }
        crate::command::Edit::Detach { name }
            if !open.view.attachment_named(&open.document, name) =>
        {
            format!("no file called {name:?} is attached to this document — nothing was detached")
        }
        crate::command::Edit::SetInformation { key, value } => {
            return says_nothing_new(open, |view| {
                view.state_information(pdf_model::metadata::stating::InfoEntry {
                    key: key.clone(),
                    value: value.clone(),
                });
            });
        }
        crate::command::Edit::TakeOutMetadata { name } => {
            return says_nothing_new(open, |view| view.take_out_metadata(name.clone()));
        }
        _ => return None,
    };
    Some(note)
}

/// The sentence for `say`, something said of the document, where the writer would not write it or the
/// file would say what it says now.
fn says_nothing_new(
    open: &Open,
    say: impl FnOnce(&mut pdf_model::view::ViewState),
) -> Option<String> {
    use pdf_model::metadata::stating::StatingError;
    let mut view = open.view.clone();
    say(&mut view);
    if let Some(refused) = view.information_refused(&open.document) {
        return Some(match refused {
            StatingError::DateRequired => {
                "This date stays: the document holds another program's private data, which is \
                 compared with it."
                    .to_owned()
            }
            _ => "The document cannot say that of itself, so nothing was changed.".to_owned(),
        });
    }
    let (before, after) = (
        open.view.about_the_document(&open.document),
        view.about_the_document(&open.document),
    );
    let same = before.information == after.information
        && match (&before.metadata, &after.metadata) {
            (Some(Ok(before)), Some(Ok(after))) => before == after,
            (before, after) => before.is_some() == after.is_some(),
        };
    same.then(|| "The document says that already, or cannot be made to say it.".to_owned())
}

/// Which field an [`crate::Edit`] names, where it names one.
///
/// §12.7.5.5's signature field lock is the one restriction that is about a *field* rather than
/// about the document, so the question `operation_of` answers — which permission covers this
/// verb — is not enough on its own to ask it. `None` for every edit whose subject is an
/// annotation, which §12.7.4.2 gives no name to.
fn field_of(edit: &crate::command::Edit) -> Option<&pdf_model::view::QualifiedName> {
    match edit {
        crate::command::Edit::SetField { field, .. }
        | crate::command::Edit::Turn { field, .. }
        | crate::command::Edit::ChooseFile { field, .. } => Some(field),
        crate::command::Edit::Markup { .. }
        | crate::command::Edit::Redact { .. }
        | crate::command::Edit::DiscardRedactions
        | crate::command::Edit::FreeText { .. }
        | crate::command::Edit::SetFreeText { .. }
        | crate::command::Edit::SetNoteText { .. }
        | crate::command::Edit::Note { .. }
        | crate::command::Edit::Reply { .. }
        | crate::command::Edit::State { .. }
        | crate::command::Edit::Comments { .. }
        | crate::command::Edit::Delete { .. }
        | crate::command::Edit::Move { .. }
        | crate::command::Edit::Resize { .. }
        | crate::command::Edit::Attach { .. }
        | crate::command::Edit::SetInformation { .. }
        | crate::command::Edit::TakeOutMetadata { .. }
        | crate::command::Edit::Pages { .. }
        | crate::command::Edit::Detach { .. } => None,
    }
}

/// The annotation a deletion or a move names, which [`Viewer::rearranging_standing`] asks Table
/// 167's bit 8 of in place of [`annotation_of`]'s bit 10.
fn rearranged(edit: &crate::command::Edit) -> Option<ObjectId> {
    match edit {
        crate::command::Edit::Delete { annotation }
        | crate::command::Edit::Move { annotation, .. }
        | crate::command::Edit::Resize { annotation, .. } => Some(*annotation),
        _ => None,
    }
}

/// The annotations an [`crate::Edit::Comments`] changes or takes away. A state adds an annotation
/// beside each and changes none.
fn changed_together(edit: &crate::command::Edit) -> Option<&[ObjectId]> {
    use crate::command::{CommentDeed, Edit};
    match edit {
        Edit::Comments {
            annotations,
            deed: CommentDeed::Colour(_) | CommentDeed::Delete,
        } => Some(annotations),
        _ => None,
    }
}

/// Why nothing comes of a deed for several comments: there are too many, or it is done to none of them.
fn none_of(
    open: &Open,
    annotations: &[ObjectId],
    deed: crate::command::CommentDeed,
) -> Option<String> {
    use crate::command::CommentDeed;
    if annotations.len() > crate::command::MOST_COMMENTS_AT_ONCE {
        return Some(format!(
            "{} comments are more than the {} that are changed at once — nothing was changed",
            annotations.len(),
            crate::command::MOST_COMMENTS_AT_ONCE
        ));
    }
    let (view, document) = (&open.view, &open.document);
    let refused = |annotation: ObjectId| match deed {
        CommentDeed::Colour(_) => view
            .recolour_refused(document, annotation)
            .map(|refused| refused.to_string()),
        CommentDeed::State(_) => view
            .reply_refused(document, annotation, true)
            .map(|refused| refused.to_string()),
        CommentDeed::Delete => view
            .removal(document, annotation)
            .err()
            .map(|refused| refused.to_string()),
    };
    let mut why = "none was chosen".to_owned();
    for &annotation in annotations {
        why = refused(annotation)?;
    }
    Some(format!("{why} — nothing was changed"))
}

/// Which annotation an [`crate::Edit`] names, where it names one.
///
/// [`field_of`]'s counterpart, and it exists for the same shape one clause over: §12.5.3's Table
/// 167 bit 10 restricts **this annotation** rather than the document, so the verb cannot answer it
/// either. `None` for every edit whose subject is a field or an annotation that does not exist yet
/// — a restriction on changing an annotation's contents has nothing to say about creating one, and
/// the flag is read off an object the file already holds.
fn annotation_of(edit: &crate::command::Edit) -> Option<ObjectId> {
    match edit {
        crate::command::Edit::SetFreeText { annotation, .. }
        | crate::command::Edit::SetNoteText { annotation, .. } => Some(*annotation),
        //
        // A reply or a state answers an annotation without changing it: what it adds is an
        // annotation of its own, so Table 167's bit 10 on the one answered is not asked (ADR 8069).
        // A deletion or a move changes no contents, and is asked bit 8 by `rearranged` instead.
        crate::command::Edit::SetField { .. }
        | crate::command::Edit::Turn { .. }
        | crate::command::Edit::Comments { .. }
        | crate::command::Edit::Delete { .. }
        | crate::command::Edit::Move { .. }
        | crate::command::Edit::Resize { .. }
        | crate::command::Edit::ChooseFile { .. }
        | crate::command::Edit::Markup { .. }
        | crate::command::Edit::Redact { .. }
        | crate::command::Edit::DiscardRedactions
        | crate::command::Edit::FreeText { .. }
        | crate::command::Edit::Note { .. }
        | crate::command::Edit::Reply { .. }
        | crate::command::Edit::State { .. }
        | crate::command::Edit::Attach { .. }
        | crate::command::Edit::SetInformation { .. }
        | crate::command::Edit::TakeOutMetadata { .. }
        | crate::command::Edit::Pages { .. }
        | crate::command::Edit::Detach { .. } => None,
    }
}

/// Commits what was typed into one field of a document, and says what changed.
///
/// The unsaved mark first, for [`commit`]'s reason, then the refusal's sentence, which is the
/// alert Adobe's library raises at this moment: a value a script refused goes back to what the
/// field showed, and a person who saw it go back is told why.
///
/// Answers whether the field took the value: a commit of nothing typed, and one a script refused,
/// answer `false`.
pub(super) fn commit_typed(
    id: DocumentId,
    open: &mut Open,
    field: &pdf_model::view::QualifiedName,
    events: &mut Vec<Event>,
) -> bool {
    let Some(committed) = open.commit_field(field) else {
        return false;
    };
    say_the_mark(id, open, events);
    if let pdf_model::view::Committed::Refused(sentence) = committed {
        events.push(Event::Reported {
            document: id,
            page: None,
            notes: vec![sentence],
        });
        return false;
    }
    true
}

/// Commits every field a person has typed into and not yet committed, the focus staying where it
/// is: what a save's `/WS` reads and writes, and what a print draws, is the committed value
/// (ADR 7935).
///
/// Table 200's `/WS` is performed "before saving the document", and Table 199's `/K` in its commit
/// form, `/V`, `/C` and `/F` are what make typed characters the field's value (ADR 1592). A save
/// with the typing uncommitted would write the raw keystrokes, with no validation run on them and
/// every total that depends on them stale. No `/Bl` is raised: the focus does not leave the widget,
/// and the person goes on typing into it after the save. Every field the log has filled is asked,
/// because a host's own control can hold typing where this crate's focus is not (ADR 1592 section
/// 1); a field with nothing typed commits nothing and logs nothing.
pub(super) fn commit_every_typing(id: DocumentId, open: &mut Open, events: &mut Vec<Event>) {
    let mut typed: Vec<pdf_model::view::QualifiedName> = Vec::new();
    for entry in open.log.iter().take(open.cursor) {
        if let crate::open::Done::SetField { field, .. }
        | crate::open::Done::ChooseFile { field, .. } = entry
            && !typed.contains(field)
        {
            typed.push(field.clone());
        }
    }
    for field in &typed {
        commit_typed(id, open, field, events);
    }
}

/// Commits what was typed or chosen in `field`, with the events XFA 3.3 page 392 fires on a
/// choice list whose selection a person commits while it keeps the keyboard focus (ADR 2707).
///
/// [`crate::Command::CommitField`] is what a host sends for a click on an item or Enter, and where
/// the focus this crate holds is on one of the field's widgets the focus stays: XFA 2.4 then fires
/// the field's own `exit` after the commit, and at the next commit while the focus stays, its
/// `enter` again before it, with `$event.reenter` true. The view state decides whether the field
/// is a choice list and whether a template asks for the versions before 2.4, where no `enter`
/// fires between two commits. A focus held elsewhere is a commit at a loss of focus, and fires
/// what the focus move does.
///
/// `by` is how the host saw the commit: the `exit` reads Enter as page 402's `$event.commitKey`
/// 2, and a click on an item, which page 402's four values do not describe, leaves it unoffered
/// (ADR 2755).
pub(super) fn form_selection(
    id: DocumentId,
    open: &mut Open,
    field: &pdf_model::view::QualifiedName,
    by: crate::command::Committing,
    events: &mut Vec<Event>,
) {
    let held = open
        .focus
        .is_some_and(|widget| is_widget_of(&open.document, widget, field));
    if held
        && open
            .view
            .activate_form_before_selection(&open.document, field)
    {
        open.stale();
    }
    let committed = commit_typed(id, open, field, events);
    let key = match by {
        crate::command::Committing::Enter => Some(pdf_model::view::CommitKey::Enter),
        crate::command::Committing::Unstated => None,
    };
    if held
        && committed
        && open
            .view
            .activate_form_on_selection(&open.document, field, key)
    {
        open.stale();
    }
}

/// The `postOpen` events of a hybrid form's drop-down choice list (XFA 3.3 page 392): after the
/// list [`Event::ListOpens`] granted is displayed or fails to be ([`crate::Command::OpenedList`]),
/// and as page 400's cleanup of a `preOpen` whose opening was not granted (ADR 2791). Answers
/// whether a value changed, which is ink to draw again.
pub(super) fn opened_list(open: &mut Open, field: &pdf_model::view::QualifiedName) -> bool {
    let changed = open.view.activate_form_after_opening(&open.document, field);
    if changed {
        open.stale();
    }
    changed
}

/// Whether `widget` is a widget of the field whose fully qualified name is `field`.
///
/// §12.7.4.1 lets one field own several widgets, and the commit is the field's.
pub(super) fn is_widget_of(
    document: &pdf_syntax::Document,
    widget: ObjectId,
    field: &pdf_model::view::QualifiedName,
) -> bool {
    pdf_model::view::field_of_widget(document, widget).is_some_and(|(name, _)| name == *field)
}

/// Says a refused keystroke in place of logging it, and answers whether it did.
fn said_instead(
    id: DocumentId,
    open: &Open,
    done: &crate::open::Done,
    events: &mut Vec<Event>,
) -> bool {
    let Some(sentence) = refused_keystroke(open, done) else {
        return false;
    };
    events.push(Event::Reported {
        document: id,
        page: None,
        notes: vec![sentence],
    });
    true
}

/// The sentence for characters Table 199's `/K` refused, or `None` where it took them.
///
/// The table's entry "may check the added text for validity and reject" it, and a rejected
/// character leaves the field as it was — which a person whose key did nothing visible has been
/// told nothing about. Adobe answers with a beep; this program says it (ADR 1592). Asked of a
/// copy of the view, so that the judgement is the model's own: a field no widget would take the
/// characters into, whose one-call keystroke script refuses them in its typing form, is the case.
/// A read-only field takes nothing either, and its script is asked so that only the script's
/// refusal is said.
fn refused_keystroke(open: &Open, done: &crate::open::Done) -> Option<String> {
    let crate::open::Done::SetField {
        field,
        value: value @ pdf_model::view::Entered::Text(typed),
        past_read_only,
    } = done
    else {
        return None;
    };
    let widget = *pdf_model::view::widgets_by_field_name(&open.document)
        .widgets_of(field)?
        .first()?;
    let object = open.document.get(widget);
    let dictionary = object.as_dict()?;
    let pdf_model::aform::site::Site::Library(call) = pdf_model::aform::site::of_widget(
        &open.document,
        dictionary,
        pdf_model::aform::Trigger::Keystroke,
    ) else {
        return None;
    };
    // Tried only for a one-call script, which runs in this tree without the runner: a script the
    // runner runs would run twice for one keystroke, once here on the copy (ADR 1787).
    let mut trial = open.view.clone();
    trial.reach_read_only(*past_read_only);
    if trial.set_field(&open.document, field, value) > 0 {
        return None;
    }
    let kept = open
        .view
        .field_value(&open.document, field)
        .map_or_default(|shown| shown.text);
    let event = pdf_model::aform::Keystroke {
        value: &kept,
        change: typed,
        selection: (0, kept.len()),
        will_commit: false,
    };
    matches!(
        call.keystroke(&event),
        Ok(pdf_model::aform::Keyed::Rejected { .. })
    )
    .then(|| {
        format!(
            "{field}: the field's keystroke script {} refused {typed:?}, and the field still \
             reads {kept:?}",
            call.function.name()
        )
    })
}

/// Tells the host the unsaved mark where it has moved since the host was last told it.
///
/// Said where an edit is made, so that the mark comes before the edit's consequences, and again
/// at the end of every command ([`Viewer::say_unsaved_marks`]) for what changed at no such place.
pub(super) fn say_the_mark(id: DocumentId, open: &mut Open, events: &mut Vec<Event>) {
    if let Some(dirty) = open.mark_moved() {
        events.push(Event::Dirty {
            document: id,
            dirty,
        });
    }
}

/// Adds one resolved edit to a document's log and says what changed.
///
/// The two events an edit can cause, in the order a host wants them: the unsaved mark first,
/// because it is the state, and the attachment list second, because it is a consequence of it.
///
/// **A value given to one field ends the typing in another** and is a step after it: a host sends a
/// click's value ahead of the press that moves the focus, and a typing committed behind that value
/// would be undone from the middle (ADR 10146).
///
/// Answers whether anything took the edit ([`Open::commit`]).
pub(super) fn commit(
    id: DocumentId,
    open: &mut Open,
    done: crate::open::Done,
    events: &mut Vec<Event>,
) -> bool {
    if let Some(left) = done
        .typed_into()
        .and_then(|field| open.typing_elsewhere(field))
    {
        commit_typed(id, open, &left, events);
        super::scripts::another_act(open);
    }
    let files = moves_the_files(open, &done);
    let taken_out = match &done {
        crate::open::Done::Detach { name } => Some(name.clone()),
        _ => None,
    };
    let took = open.commit(done);
    say_the_mark(id, open, events);
    if let Some(name) = taken_out.filter(|_| took) {
        say_what_is_left_of(id, open, &name, events);
    }
    if files {
        say_the_files_moved(id, open, events);
    }
    took
}

/// Says that a file of the name one was just taken out by is still listed: a damaged file files two
/// under one name, and an `/AF` names a file whether or not the tree does. One row went and one that
/// reads the same is still there, which would otherwise look like nothing happened (ADR 10397).
fn say_what_is_left_of(id: DocumentId, open: &Open, name: &str, events: &mut Vec<Event>) {
    let listed = open.view.attachments(&open.document);
    if listed.iter().any(|left| left.name == name) {
        events.push(Event::Reported {
            document: id,
            page: None,
            notes: vec![format!(
                "one file called {name:?} was taken out; the document still holds one of that name"
            )],
        });
    }
}

/// Says that an edit, made or taken back, moved the files `Query::Attachments` answers.
///
/// What is remembered of the page in view is forgotten with it: whether that page carries files
/// was read before the edit, and the turn away from it asks again.
pub(super) fn say_the_files_moved(id: DocumentId, open: &mut Open, events: &mut Vec<Event>) {
    if let Some((_, known)) = &mut open.files_of {
        *known = None;
    }
    events.push(Event::AttachmentsChanged { document: id });
}

/// Whether `done`, applied or taken back, moves the files `Query::Attachments` answers: a file
/// attached or detached, or an annotation deleted that carries one, whose file the page then no
/// longer offers (ADR 9766).
pub(super) fn moves_the_files(open: &Open, done: &crate::open::Done) -> bool {
    match done {
        crate::open::Done::Delete { annotation } => {
            !super::pointer::carried_files(open, *annotation).is_empty()
        }
        other => other.moves_attachments(),
    }
}

/// The scripts that run before a save: Table 200's `/WS`, "before saving a document", and then XFA
/// 3.3 page 388's `preSave`, "just before the form data is written out", so that what a script
/// writes into a field is in the update (ADRs 1614, 2702). Answers whether a `preSave` script set
/// `$event.cancelAction` (page 402), which [`Viewer::save`] asks the reader's level about.
fn before_save(open: &mut Open) -> bool {
    let page = open.page_index;
    let ran = open.view.run_document_scripts(
        &open.document,
        pdf_model::view::DocumentTrigger::WillSave,
        page,
    );
    let done = open.view.activate_form_before_save(&open.document);
    if ran.changed || done.changed {
        open.stale();
    }
    done.cancelled
}

/// The §7.5.6 update `open`'s view writes, with the scripts after it: Table 200's `/DS` after a
/// save that was written (ADR 1614), and XFA 3.3 page 388's `postSave`, "just after", beside it
/// (ADR 2702).
///
/// `fresh_copy` writes the whole copy ADR 4219 describes under the protection it names (ADR
/// 4331), its identifier, key and vectors drawn from the platform's source. Otherwise `section`
/// asks for the bytes the update appends without the file they follow (ADR 10158).
fn written_with_scripts(
    open: &mut Open,
    fresh_copy: Option<&crate::CopyProtection>,
    section: bool,
) -> Result<(pdf_model::view::Written, crate::SaveNumber), pdf_model::view::SaveError> {
    use pdf_syntax::write::CopyEncryption;
    let page = open.page_index;
    let mut entropy = pdf_syntax::SystemEntropy;
    let saving = match fresh_copy {
        None if section => pdf_model::view::Saving::Section,
        None => pdf_model::view::Saving::Incremental,
        Some(crate::CopyProtection::Carried) => pdf_model::view::Saving::FreshCopy {
            encryption: CopyEncryption::Carried,
            entropy: &mut entropy,
        },
        Some(crate::CopyProtection::Revision6 {
            user_password,
            owner_password,
        }) => pdf_model::view::Saving::FreshCopy {
            // ADR 1161's default: a program encrypting a file on somebody's behalf withholds
            // nothing the person asking did not withhold.
            encryption: CopyEncryption::Revision6(pdf_syntax::Protection {
                user_password: user_password.reveal(),
                owner_password: owner_password.reveal(),
                access: pdf_syntax::Access::ALL,
                encrypt_metadata: true,
            }),
            entropy: &mut entropy,
        },
    };
    let written = match open.view.save_with(&open.document, saving) {
        Ok(written) => written,
        Err(error) => {
            // A copy may be offered in its place, and a save of that copy is another, with a
            // `preSave` and a `postSave` of its own.
            not_written(open);
            return Err(error);
        }
    };
    // Handed over, not yet written: the host owns the filesystem and its write can still fail, so
    // the mark comes off at `Command::Written`, the host's word that the bytes are on disk, and
    // not here (review 2470's V01, ADR 8415). Kept before the scripts below, whose changes are not
    // in the bytes.
    let save = open.handing();
    let ran = open.view.run_document_scripts(
        &open.document,
        pdf_model::view::DocumentTrigger::DidSave,
        page,
    );
    if open.view.activate_form_after_save(&open.document) || ran.changed {
        open.stale();
    }
    Ok((written, save))
}

/// Says which signatures a whole copy left out: §12.8.1's byte range covers the bytes a signature
/// was computed over, and a copy holds none of the source's bytes where they were, so it states no
/// signature (ADR 4236), and the person is told before anyone else finds out.
fn say_what_is_unsigned(
    id: DocumentId,
    unsigned: Option<&pdf_syntax::serialize::Unsigning>,
    events: &mut Vec<Event>,
) {
    let notes = unsigned.map_or_else(Vec::new, unsigned_notes);
    if !notes.is_empty() {
        events.push(Event::Reported {
            document: id,
            page: None,
            notes,
        });
    }
}

/// The written bytes handed to the host: a `whole` copy as [`Event::FreshCopy`] (ADR 4220), and
/// §7.5.6's update of `open` as [`Event::Appended`] where the document is a file on disk, whether
/// the writer answered the section alone, `onto` that file, or the file it had to build; as
/// [`Event::Saved`] where the document is held in memory.
fn handed_to_the_host(
    (id, save): (DocumentId, crate::SaveNumber),
    open: &Open,
    bytes: Vec<u8>,
    onto: Option<crate::Prefix>,
    whole: bool,
) -> Event {
    if whole {
        return Event::FreshCopy {
            document: id,
            save,
            bytes,
        };
    }
    let file = open.document.bytes();
    let update = match onto {
        Some(prefix) => crate::Appended {
            prefix,
            section: bytes,
        },
        None if file.is_on_disk() => crate::Appended::of(bytes, file.len()),
        None => {
            return Event::Saved {
                document: id,
                save,
                bytes,
            };
        }
    };
    Event::Appended {
        document: id,
        save,
        update,
    }
}

/// One sentence per signature a whole copy left out, and one where it could not leave one out.
fn unsigned_notes(unsigning: &pdf_syntax::serialize::Unsigning) -> Vec<String> {
    let mut notes: Vec<String> = unsigning
        .signed()
        .iter()
        .filter(|field| field.removed)
        .map(|field| {
            format!(
                "the copy states no signature on the field \"{}\": it was computed over this \
                 document's bytes, which the copy does not hold where they were (ISO 32000-2 \
                 §12.8.1)",
                field.name
            )
        })
        .collect();
    if unsigning.removes_permissions() {
        notes.push(
            "the copy no longer carries its author's word on what may be changed, nor any rights \
             given to readers: both were signed for this document and not for a copy (ISO 32000-2 \
             §12.8.2.2, §12.8.2.3's /Perms)"
                .to_owned(),
        );
    }
    if unsigning.leaves_signatures() {
        notes.push(
            "the copy carries a signature it could not remove — a field stated directly, or \
             one deeper than the form is walked — and it will read as altered (ISO 32000-2 \
             §12.8.1)"
                .to_owned(),
        );
    }
    notes
}

/// `held` put to the reader as [`Event::Asking`] for `operation`, or — where a question is
/// already waiting on this document — refused out loud, answering `false` so the site that asked
/// can undo what it began (review 2470's V04, ADR 8416).
///
/// **One question at a time, and never one in another's place.** [`crate::Command::Answer`]
/// carries one bit for the document, so a second question that replaced the first would turn the
/// reader's `yes` to it into a `yes` to the first — releasing an extraction they were asked about
/// as a save, or dropping a held save whose `postSave` (XFA 3.3 page 400) then never fires. The
/// host-side asks keep the same rule (`viewer_host`'s `requests`).
pub(super) fn ask(
    id: DocumentId,
    open: &mut Open,
    held: crate::open::Held,
    operation: pdf_model::restriction::Operation,
    notes: Vec<String>,
    events: &mut Vec<Event>,
) -> bool {
    if let Some(waiting) = &open.asking {
        events.push(Event::Reported {
            document: id,
            page: None,
            notes: vec![format!(
                "{} was not done: a question about {} is waiting for an answer, and \
                 {}",
                capitalised(held.about()),
                waiting.about(),
                crate::questions::ONE_QUESTION_AT_A_TIME
            )],
        });
        return false;
    }
    open.asking = Some(held);
    events.push(Event::Asking {
        document: id,
        operation,
        notes,
        number: crate::QuestionNumber::UNNUMBERED,
    });
    true
}

/// `words` with its first letter a capital, for a sentence that begins with them.
fn capitalised(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// A save that wrote nothing, because the reader's level kept it or the writer refused it: XFA 3.3
/// page 400's cleanup fires the `postSave` its `preSave` pushed — "pre-events push their matching post-events onto a last-in first-out stack.
/// The cleanup process pops stacked post-events and fires them" — while Table 200's `/DS`, "after
/// saving a document", does not run, since nothing was saved (ADR 2763).
pub(super) fn not_written(open: &mut Open) {
    if open.view.activate_form_after_save(&open.document) {
        open.stale();
    }
}

/// §12.8.4.3's store after the save's own update, where the reader asked for what a host fetched
/// to be in the file (ADR 4215), and what came of it said.
fn store_after_the_save(
    id: DocumentId,
    open: &Open,
    written: &mut pdf_model::view::Written,
    events: &mut Vec<Event>,
) {
    if !open.revocation_stored {
        return;
    }
    let (bytes, said) = with_fetched_store(open, std::mem::take(&mut written.bytes));
    written.unchanged &= said.as_ref().is_none_or(|said| !said.extended);
    written.bytes = bytes;
    if let Some(said) = said {
        events.push(Event::Reported {
            document: id,
            page: None,
            notes: vec![said.sentence],
        });
    }
}

/// What [`with_fetched_store`] came to, said.
struct StoreSaid {
    /// Whether the store gained anything.
    extended: bool,
    /// The sentence.
    sentence: String,
}

/// The file a save wrote, with one more §7.5.6 update extending §12.8.4.3's store by what a host
/// fetched (`pdf_signature::store_update`, ADR 4215), and what came of it.
///
/// **The save stands whatever the store does**: a store that cannot be extended leaves the file
/// the save wrote and says why, since the reader's own work is in it.
fn with_fetched_store(open: &Open, saved: Vec<u8>) -> (Vec<u8>, Option<StoreSaid>) {
    use crate::notes::RevocationKind;
    use pdf_signature::store_update::{Refusal, Supplied, extended};
    let of = |kind| -> Vec<&[u8]> {
        open.revocation_fetched
            .iter()
            .filter(|fetched| fetched.kind == kind)
            .map(|fetched| fetched.octets.as_slice())
            .collect()
    };
    let revocation_lists = of(RevocationKind::CertificateRevocationList);
    let ocsp_responses = of(RevocationKind::OcspResponse);
    // Table 261's `/Certs`: "An array of indirect reference to streams, each containing one
    // DER-encoded X.509 certificate", so a certs-only message is written as its certificates.
    let certificates = crate::notes::fetched_certificates(&open.revocation_fetched);
    let supplied = Supplied {
        certificates: &certificates,
        revocation_lists: &revocation_lists,
        ocsp_responses: &ocsp_responses,
    };
    let unextended = |why: String| StoreSaid {
        extended: false,
        sentence: format!(
            "the revocation material fetched for this document's signatures was not written into \
             its document security store (ISO 32000-2 §12.8.4.3): {why}"
        ),
    };
    // By the document's own key: a file locked by a password is as locked once it is saved.
    let reread = match open.document.open_revision(saved.clone()) {
        Ok(reread) => reread,
        Err(error) => {
            return (
                saved,
                Some(unextended(format!(
                    "the saved file did not read again: {error}"
                ))),
            );
        }
    };
    match extended(&reread, &supplied) {
        Ok(written) => {
            let added = written.added;
            let urls: Vec<&str> = open
                .revocation_fetched
                .iter()
                .map(|fetched| fetched.url.as_str())
                .collect();
            (
                written.bytes,
                Some(StoreSaid {
                    extended: true,
                    sentence: format!(
                        "{} certificate(s), {} CRL(s) and {} OCSP response(s) fetched from {} were \
                         written into this document's document security store by an incremental update after the \
                         save's own, leaving the producer's bytes as they were (ISO 32000-2 \
                         §12.8.4.3, §7.5.6)",
                        added.certificates,
                        added.revocation_lists,
                        added.ocsp_responses,
                        urls.join(", ")
                    ),
                }),
            )
        }
        Err(Refusal::NothingNew) => (
            saved,
            Some(StoreSaid {
                extended: false,
                sentence: "the document security store already holds everything fetched for \
                           this document's signatures, so no update was added for it (ISO \
                           32000-2 §12.8.4.3)"
                    .to_owned(),
            }),
        ),
        Err(refusal) => (saved, Some(unextended(refusal.to_string()))),
    }
}

/// The next page after `here`, or before it, the keyboard's focus stops on, going round past the
/// document's end.
///
/// The neighbour is asked for alone, since a form's next page is where most walks end; past it
/// every page is read by one walk of the page tree, because a page asked for by its index walks
/// the tree from its root and a key press over a long document would do that once a page
/// (ADR 9606).
fn next_page_with_a_stop(
    open: &Open,
    pages: &pdf_model::Pages,
    here: usize,
    forward: bool,
) -> Option<usize> {
    let count = open.page_count;
    let at = |step: usize| {
        if forward {
            here.checked_add(step)?.checked_rem(count)
        } else {
            here.checked_add(count)?
                .checked_sub(step)?
                .checked_rem(count)
        }
    };
    let stops_on =
        |page: &pdf_model::Page| pdf_model::tab_order::has_stop(&open.document, &open.view, page);
    if count < 2 {
        return None;
    }
    let neighbour = at(1)?;
    if pages.get(neighbour).as_ref().is_some_and(stops_on) {
        return Some(neighbour);
    }
    if count == 2 {
        return None;
    }
    let every = pages.every();
    (2..count).filter_map(at).find(|index| {
        every
            .get(*index)
            .and_then(Option::as_ref)
            .is_some_and(stops_on)
    })
}

/// Whether `annotation` is on a page of what is open: the file's, an added page's, or one a person
/// put on either. The page being read is asked first, where the focus nearly always is.
pub(super) fn on_an_open_page(open: &Open, annotation: ObjectId) -> bool {
    let pages = open.pages();
    let holds = |page: &pdf_model::Page| {
        pdf_model::tab_order::order(&open.document, &open.view, page, page.id).contains(&annotation)
    };
    pages.get(open.page_index).as_ref().is_some_and(holds)
        || pages.every().iter().flatten().any(holds)
}

/// The annotations on page `index` the keyboard's focus stops at, in §12.5.1's order: Table 31's
/// `/Tabs` over what `pdf_model::tab_order::takes_focus` admits. A read-only field's widget keeps
/// the focus, since Table 227 withholds only the pointer's response from it (ADR 3413).
fn stops(open: &Open, pages: &pdf_model::Pages, index: usize) -> Vec<ObjectId> {
    let Some(page) = pages.get(index) else {
        return Vec::new();
    };
    let mut order = pdf_model::tab_order::order(&open.document, &open.view, &page, page.id);
    order.retain(|annotation| {
        pdf_model::tab_order::takes_focus(&open.document, &open.view, *annotation)
    });
    order
}

#[cfg(test)]
mod tests {
    use super::unsigned_notes;
    use pdf_syntax::serialize::Unsigning;

    /// A certified document: one signature field, `Approval`, and the catalog's `/Perms`.
    fn certified() -> pdf_syntax::Document {
        let objects: [&[u8]; 5] = [
            b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /SigFlags 3 >> \
              /Perms << /DocMDP 5 0 R >> >>",
            b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            b"<< /FT /Sig /T (Approval) /V 5 0 R >>",
            b"<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 1 2 3] /Contents <00> >>",
        ];
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
        );
        pdf_syntax::Document::open(out).expect("the fixture opens")
    }

    /// ADR 4236: the person is told which signature the copy left out, and that `/Perms` went.
    #[test]
    fn a_copy_of_a_certified_document_names_what_it_left_out() {
        let notes = unsigned_notes(&Unsigning::of(&certified()));
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes[0].contains("\"Approval\""), "{notes:?}");
        assert!(notes[1].contains("/Perms"), "{notes:?}");
    }

    /// A copy that removed nothing says nothing.
    #[test]
    fn a_copy_of_an_unsigned_document_says_nothing() {
        assert_eq!(unsigned_notes(&Unsigning::default()), Vec::<String>::new());
    }

    /// The signed fixture `tests/fetched_revocation.rs` fetches for, open in a viewer with its
    /// CRL handed in, and a save held as [`Command::SaveRevocation`]'s would be under `ask`.
    fn holding_a_store_save() -> (super::Viewer, super::DocumentId) {
        use crate::notes::{FetchedRevocation, RevocationKind};
        const SIGNED: &[u8] = include_bytes!("../../tests/fixtures/fetched_revocation/signed.pdf");
        const CRL: &[u8] = include_bytes!("../../tests/fixtures/fetched_revocation/crl.der");
        let id = super::DocumentId(1);
        let mut viewer = super::Viewer::new(800, 1000, 1.0);
        viewer
            .handle(crate::Command::Open {
                id,
                bytes: SIGNED.to_vec().into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        let open = viewer.documents.get_mut(&id).expect("the fixture opens");
        open.revocation_fetched.push(FetchedRevocation {
            url: "http://crl.example.test/root.crl".to_owned(),
            kind: RevocationKind::CertificateRevocationList,
            in_force: pdf_signature::revocation::in_force(CRL),
            octets: CRL.to_vec(),
        });
        // The question an XFA form's declined `preSave` raises under `ask`; set here rather than
        // reached, since the only signed fixture carries no form whose script declines a save.
        open.asking = Some(crate::open::Held::Save {
            fresh_copy: None,
            store: super::Store::Fetched,
        });
        (viewer, id)
    }

    /// How many CRLs §12.8.4.3's store holds in the file the events handed over.
    fn stored_lists(events: &[crate::Event]) -> usize {
        let bytes = events
            .iter()
            .find_map(|event| match event {
                crate::Event::Saved { bytes, .. } => Some(bytes.clone()),
                _ => None,
            })
            .expect("a save was written");
        let document = pdf_syntax::Document::open(bytes).expect("the saved file reads");
        pdf_signature::signature::security_store(&document)
            .revocation_lists
            .len()
    }

    /// Review 2470's V06, ADR 9198: a store save the reader answered `no` wrote nothing, so the
    /// next plain save writes no §12.8.4.3 store; one answered `yes` marks the document, and the
    /// plain save after it writes the store too (ADR 4215).
    #[test]
    fn a_store_save_answered_no_leaves_the_next_save_without_the_store() {
        let (mut viewer, id) = holding_a_store_save();
        let mut events = Vec::new();
        viewer.answer(id, false, &mut events);
        assert!(!viewer.documents[&id].revocation_stored);
        events.clear();
        viewer.save(id, &mut events, None, super::Store::AsMarked);
        assert_eq!(stored_lists(&events), 0, "{events:?}");

        let (mut viewer, id) = holding_a_store_save();
        let mut events = Vec::new();
        viewer.answer(id, true, &mut events);
        assert_eq!(stored_lists(&events), 1, "{events:?}");
        assert!(viewer.documents[&id].revocation_stored);
        events.clear();
        viewer.save(id, &mut events, None, super::Store::AsMarked);
        assert_eq!(stored_lists(&events), 1, "{events:?}");
    }
}
