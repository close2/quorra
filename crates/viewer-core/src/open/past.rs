//! What each entry of the edit log was, told as [`crate::past`] tells it, and one entry taken out
//! with those after it left standing (ADRs 11256, 11257).
//!
//! **Told when it is done and not when it is asked for.** What a field said before a typing began,
//! and which words were marked, are gone once the next edit has been made; the page a thing is on
//! costs a walk that an undo's label may not. So [`Open::noted`] writes both down beside the entry,
//! and an open document in which nothing was done has asked nothing.

use std::ops::Range;

use pdf_model::page_order::{PageDeed, PageSource};
use pdf_model::view::QualifiedName;
use pdf_syntax::{Dictionary, Object, ObjectId};

use super::{Done, Open};
use crate::past::{
    Deed, HeldBy, MOST_CHARACTERS, ManyDone, Moment, PageName, PagesDone, PastEntry, Step, Thing,
};

/// What stands beside one entry of the log for the list of what was done.
#[derive(Debug, Clone)]
pub(super) struct Noted {
    /// What, and where.
    step: Step,
    /// The pages its step names, by what stays with them where their places change.
    on: Vec<Option<PageSource>>,
    /// The object numbers it gave out, from the first to before the last.
    numbers: Range<u32>,
    /// How many numbers had been given out once it was done.
    given: u32,
}

/// What is known of an edit only before it is made.
pub(super) struct Before {
    /// The first object number it may give out.
    number: u32,
    /// The step it goes on with or changes: a typing's own, or the thing about to go.
    step: Option<Step>,
    /// The pages that step names.
    on: Option<Vec<Option<PageSource>>>,
    /// The page of each mark for removal, where it takes them all back.
    marks: Vec<ObjectId>,
}

/// The document handed to the disk at one moment.
#[derive(Debug, Clone, Copy)]
pub(super) struct SavePoint {
    /// Which save.
    save: Option<crate::SaveNumber>,
    /// How many entries of the log it holds.
    at: usize,
    /// Whether the host said that it is on the disk.
    on_disk: bool,
}

/// What an entry of the log is done to, which decides what later entries rest on it.
#[derive(PartialEq, Eq)]
enum Target<'a> {
    /// A field's value.
    Field(&'a QualifiedName),
    /// An annotation.
    Annotation(ObjectId),
    /// Several.
    Annotations(&'a [ObjectId]),
    /// A file, by the name it is filed under.
    File(&'a str),
    /// An entry that says something of the document, by its key.
    Information(&'a str),
    /// Pages themselves.
    Pages,
    /// Nothing that was there before.
    Nothing,
    /// It may be any field and any page.
    Anything,
}

/// The log as the list has it.
struct Lines {
    /// The entries each line stands for, by their place in the log.
    ranges: Vec<Range<usize>>,
    /// The moment after each number of entries, from none to all of them.
    moments: Vec<Moment>,
    /// Whether each entry was taken out by itself; empty where none was.
    out: Vec<bool>,
}

impl Lines {
    /// The moment after the first `entries`.
    fn after(&self, entries: usize) -> Moment {
        self.moments.get(entries).copied().unwrap_or_default()
    }

    /// Whether any of `entries` was taken out.
    fn is_out(&self, entries: &Range<usize>) -> bool {
        self.out
            .get(entries.clone())
            .is_some_and(|out| out.contains(&true))
    }
}

/// `text` on one line and no longer than a [`Deed`] carries.
fn carried(text: &str) -> String {
    let mut words = String::new();
    for word in text.split_whitespace() {
        if !words.is_empty() {
            words.push(' ');
        }
        // One character past the bound, so that a window sees that there was more.
        let room = MOST_CHARACTERS
            .saturating_add(1)
            .saturating_sub(words.chars().count());
        words.extend(word.chars().take(room));
        if words.chars().count() > MOST_CHARACTERS {
            break;
        }
    }
    words
}

/// The last part of a path, whichever system wrote it.
fn file_of(pathname: &str) -> String {
    // not a repair: a name with no separator in it is a file's name already.
    carried(pathname.rsplit(['/', '\\']).next().unwrap_or(pathname))
}

/// What an annotation of this dictionary is to a person.
fn thing(dict: &Dictionary) -> Thing {
    dict.get("Subtype")
        .and_then(Object::as_name)
        .map_or(Thing::Other, |subtype| thing_of(subtype.as_bytes()))
}

/// What an annotation of this Table 166 `/Subtype` is to a person.
pub(crate) fn thing_of(subtype: &[u8]) -> Thing {
    use pdf_model::view::Markup;
    match subtype {
        b"Text" => Thing::Note,
        b"FreeText" => Thing::TextBox,
        b"Highlight" => Thing::Marked(Markup::Highlight),
        b"Underline" => Thing::Marked(Markup::Underline),
        b"StrikeOut" => Thing::Marked(Markup::StrikeOut),
        b"Squiggly" => Thing::Marked(Markup::Squiggly),
        b"Line" | b"Square" | b"Circle" | b"Polygon" | b"PolyLine" | b"Ink" => Thing::Drawing,
        b"Stamp" => Thing::Stamp,
        b"FileAttachment" => Thing::File,
        b"Link" => Thing::Link,
        b"Redact" => Thing::Redaction,
        _ => Thing::Other,
    }
}

/// The name of a field that is on no page, where nothing says what a person calls it.
fn name_alone(field: &QualifiedName) -> pdf_model::view::FieldName {
    pdf_model::view::FieldName {
        qualified: field.clone(),
        alternative: None,
    }
}

/// A field's name as a deed carries it. **Written within a bound and never whole**: a name joins
/// those of all fields above it, and a file can make that hundreds of megabytes.
fn shown(name: &pdf_model::view::FieldName) -> String {
    carried(&name.shown_within(MOST_CHARACTERS))
}

impl Done {
    /// What it is done to.
    fn target(&self) -> Target<'_> {
        match self {
            Self::SetField { field, .. }
            | Self::CommitField { field }
            | Self::AbandonField { field }
            | Self::ChooseFile { field, .. } => Target::Field(field),
            Self::SetFreeText { annotation, .. }
            | Self::SetNoteText { annotation, .. }
            | Self::Reply { to: annotation, .. }
            | Self::State { to: annotation, .. }
            | Self::Delete { annotation }
            | Self::Move { annotation, .. }
            | Self::Resize { annotation, .. } => Target::Annotation(*annotation),
            Self::Comments { annotations, .. } => Target::Annotations(annotations),
            Self::Attach { filing } => Target::File(&filing.name),
            Self::Detach { name } => Target::File(name),
            Self::SetInformation { key, .. } => Target::Information(key),
            Self::Pages { .. } => Target::Pages,
            Self::Markup { .. }
            | Self::Redact { .. }
            | Self::DiscardRedactions
            | Self::FreeText { .. }
            | Self::Note { .. }
            | Self::TakeOutMetadata { .. }
            | Self::TakeOut { .. } => Target::Nothing,
            Self::Import { .. } | Self::Acted => Target::Anything,
        }
    }

    /// Whether a person did it, which is what [`Moment::edits`] counts.
    pub(crate) const fn is_a_persons(&self) -> bool {
        !matches!(self, Self::Acted)
    }
}

impl Open {
    /// What has to be known of `done` before it is made.
    pub(super) fn before(&self, done: &Done) -> Before {
        let step = match done.target() {
            Target::Field(field) => Some(
                self.typing_so_far(field)
                    .cloned()
                    .unwrap_or_else(|| self.field_as_it_stands(field)),
            ),
            Target::Annotation(annotation) => Some(self.thing_as_it_stands(annotation)),
            Target::Annotations(annotations) => Some(Step {
                deed: Deed::Deleted(Thing::Other),
                pages: self.pages_with(annotations),
            }),
            Target::Pages => Some(self.pages_as_they_stand(done)),
            Target::File(_) | Target::Information(_) | Target::Nothing | Target::Anything => None,
        };
        let on = step.as_ref().map(|step| self.sources_of(&step.pages));
        Before {
            number: self.view.number_to_come(&self.document),
            step,
            on,
            marks: match done {
                Done::DiscardRedactions => self.view.redactions().map(|(_, page)| page).collect(),
                _ => Vec::new(),
            },
        }
    }

    /// The step of the typing into `field` that is going on: the last entry's, where that is typed
    /// into it and nothing has ended it.
    fn typing_so_far(&self, field: &QualifiedName) -> Option<&Step> {
        let last = self.cursor.checked_sub(1)?;
        (self.log.get(last)?.typed_into()? == field)
            .then(|| self.beside.noted.get(last).map(|noted| &noted.step))
            .flatten()
    }

    /// A field as it is before a person fills it: its name, its page, and what it says.
    fn field_as_it_stands(&self, field: &QualifiedName) -> Step {
        use pdf_model::form::Control;
        let table = pdf_model::view::widgets_by_field_name(&self.document);
        let widgets = table.widgets_of(field).cloned().unwrap_or_default();
        let place = self.page_showing(&widgets);
        let on_page = place.and_then(|index| self.page(index)).and_then(|page| {
            pdf_model::form::fields(&self.document, &page, &self.view)
                .into_iter()
                .find(|on_page| on_page.name.qualified == *field)
        });
        let name = on_page
            .as_ref()
            .map_or_else(|| name_alone(field), |on_page| on_page.name.clone());
        let shown = shown(&name);
        let control = on_page.map(|on_page| on_page.control);
        let deed = match control {
            Some(Control::CheckBox { on }) => Deed::Ticked { field: shown, on },
            Some(Control::RadioButton { .. }) => Deed::Picked { field: shown },
            Some(_) | None => match self.view.field_value(&self.document, field) {
                Some(value) if value.obscured => Deed::Secret { field: shown },
                Some(value) => Deed::Filled {
                    field: shown,
                    from: carried(&value.text),
                    to: String::new(),
                },
                None => Deed::Picked { field: shown },
            },
        };
        Step {
            deed,
            pages: place.map(|index| self.named(index)).into_iter().collect(),
        }
    }

    /// The first page with one of `annotations` on it, those on the screen asked first.
    fn page_showing(&self, annotations: &[ObjectId]) -> Option<usize> {
        let holds = |page: &pdf_model::Page| {
            let listed = pdf_model::page_annots(&self.document, &page.dict);
            listed.as_array().is_some_and(|listed| {
                listed
                    .iter()
                    .filter_map(Object::as_reference)
                    .any(|annotation| annotations.contains(&annotation))
            }) || self
                .view
                .added_on(page.id)
                .any(|added| annotations.contains(&added.id))
        };
        if annotations.is_empty() {
            return None;
        }
        let shown = self.on_screen.iter().find(|shown| holds(&shown.object));
        if let Some(shown) = shown {
            return Some(shown.page);
        }
        let stated = annotations.iter().find_map(|annotation| {
            let object = self.document.value_of(*annotation);
            let page = object.as_dict()?.get("P")?.as_reference()?;
            self.index_of(page)
        });
        stated.or_else(|| {
            let pages = self.pages();
            (0..pages.len()).find(|index| pages.get(*index).is_some_and(|page| holds(&page)))
        })
    }

    /// An annotation that is there, as the step that would take it away: what it is, and where.
    fn thing_as_it_stands(&self, annotation: ObjectId) -> Step {
        let place = self.page_showing(&[annotation]);
        let page = place
            .and_then(|index| self.page(index))
            .and_then(|page| page.id);
        let added = self
            .view
            .added_on(page)
            .find(|added| added.id == annotation)
            .map(|added| thing(&added.dict));
        let what = added.unwrap_or_else(|| {
            let object = self.document.value_of(annotation);
            object.as_dict().map_or(Thing::Other, thing)
        });
        Step {
            deed: Deed::Deleted(what),
            pages: place.map(|index| self.named(index)).into_iter().collect(),
        }
    }

    /// Page `index` as a person calls it.
    fn named(&self, index: usize) -> PageName {
        PageName {
            index,
            label: self.label(index).map(|label| carried(&label)),
        }
    }

    /// The pages `done` is done to, as they stand before it: the first and the last of them.
    fn pages_as_they_stand(&self, done: &Done) -> Step {
        let pages = self.pages();
        let places = match done {
            Done::Pages { pages: of, .. } => of
                .iter()
                .filter_map(|source| pages.place_of(*source))
                .collect(),
            _ => Vec::new(),
        };
        Step {
            // What was done is said once it is ([`Self::noted`]).
            deed: Deed::ByTheDocument,
            pages: self.first_and_last(places),
        }
    }

    /// What stays with each of these pages where their places change.
    fn sources_of(&self, named: &[PageName]) -> Vec<Option<PageSource>> {
        if named.is_empty() {
            return Vec::new();
        }
        let pages = self.pages();
        named.iter().map(|page| pages.source(page.index)).collect()
    }

    /// The names of the pages with these objects: the first and the last of them.
    fn names_of(&self, pages: &[ObjectId]) -> Vec<PageName> {
        self.first_and_last(pages.iter().filter_map(|id| self.index_of(*id)).collect())
    }

    /// The names of the first and the last of these places.
    fn first_and_last(&self, mut indices: Vec<usize>) -> Vec<PageName> {
        indices.sort_unstable();
        indices.dedup();
        let last = indices.last().copied().filter(|_| indices.len() > 1);
        indices
            .first()
            .copied()
            .into_iter()
            .chain(last)
            .map(|index| self.named(index))
            .collect()
    }

    /// The first and the last page these annotations are on.
    fn pages_with(&self, annotations: &[ObjectId]) -> Vec<PageName> {
        let on = |annotation: &ObjectId| self.page_showing(&[*annotation]);
        let first = annotations.iter().find_map(on);
        let last = annotations.iter().rev().find_map(on);
        let (from, to) = match (first, last) {
            (Some(one), Some(other)) => (one.min(other), one.max(other)),
            _ => return Vec::new(),
        };
        std::iter::once(from)
            .chain((to > from).then_some(to))
            .map(|index| self.named(index))
            .collect()
    }

    /// What `done` was, now that it is made.
    ///
    /// Every kind of entry has its own arm, so that one added to the log does not compile without
    /// saying what it is.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each kind of entry, which read as the table they are"
    )]
    pub(super) fn noted(&self, done: &Done, before: Before) -> Noted {
        let Before {
            number,
            step,
            on,
            marks: before_marks,
        } = before;
        let (was, pages) = step.map_or((None, Vec::new()), |step| (Some(step.deed), step.pages));
        let what = match &was {
            Some(Deed::Deleted(what)) => *what,
            _ => Thing::Other,
        };
        let (deed, pages) = match done {
            Done::SetField { field, .. } | Done::CommitField { field } => {
                (self.filled(field, was), pages)
            }
            Done::AbandonField { .. } => (
                Deed::GivenUp {
                    field: named_in(was),
                },
                pages,
            ),
            Done::ChooseFile { pathname, .. } => (
                Deed::FileChosen {
                    field: named_in(was),
                    file: file_of(pathname),
                },
                pages,
            ),
            Done::Markup {
                pages: marked,
                kind,
                ..
            } => {
                let marked: Vec<ObjectId> = marked.iter().map(|(page, _)| *page).collect();
                (self.marked(*kind), self.names_of(&marked))
            }
            Done::Redact { places, words, .. } => {
                let pages: Vec<ObjectId> = places.iter().map(|(page, _)| *page).collect();
                let deed = Deed::MarkedOut {
                    words: carried(words),
                    count: places.len(),
                };
                (deed, self.names_of(&pages))
            }
            Done::DiscardRedactions => (
                Deed::MarksDiscarded {
                    count: before_marks.len(),
                },
                self.names_of(&before_marks),
            ),
            Done::FreeText { page, .. } => (
                Deed::TextBox {
                    text: String::new(),
                },
                self.names_of(&[*page]),
            ),
            Done::SetFreeText { text, .. } => (
                Deed::TextBoxText {
                    text: carried(text),
                },
                pages,
            ),
            Done::SetNoteText { text, .. } => (
                Deed::NoteText {
                    text: carried(text),
                },
                pages,
            ),
            Done::Note { page, text, .. } => (
                Deed::Note {
                    text: carried(text),
                },
                self.names_of(&[*page]),
            ),
            Done::Reply { text, .. } => (
                Deed::Reply {
                    text: carried(text),
                },
                pages,
            ),
            Done::State { state, .. } => (Deed::State(*state), pages),
            Done::Delete { .. } => (Deed::Deleted(what), pages),
            Done::Comments { annotations, deed } => {
                use crate::command::CommentDeed;
                let done = match deed {
                    CommentDeed::Colour(_) => ManyDone::Coloured,
                    CommentDeed::State(state) => ManyDone::State(*state),
                    CommentDeed::Delete => ManyDone::Deleted,
                };
                let count = annotations.len();
                (Deed::Comments { count, done }, pages)
            }
            Done::Pages { pages: of, deed } => {
                let done = match deed {
                    PageDeed::Delete => PagesDone::Deleted,
                    PageDeed::Turn(_) => PagesDone::Turned,
                    PageDeed::Duplicate | PageDeed::CopyBefore(_) => PagesDone::Duplicated,
                    PageDeed::Before(_) => PagesDone::Moved,
                };
                let count = of.len();
                (Deed::Pages { count, done }, pages)
            }
            Done::Move { .. } => (Deed::Moved(what), pages),
            Done::Resize { .. } => (Deed::Resized(what), pages),
            Done::Attach { filing } => {
                let pages = match &filing.home {
                    pdf_model::view::FilingHome::Page { page, .. } => self.names_of(&[*page]),
                    pdf_model::view::FilingHome::Document => Vec::new(),
                };
                let file = carried(&filing.name);
                (Deed::Attached { file }, pages)
            }
            Done::Detach { name } => (
                Deed::Detached {
                    file: carried(name),
                },
                Vec::new(),
            ),
            Done::SetInformation { key, value } => (
                Deed::Information {
                    key: key.clone(),
                    value: value.as_deref().map(carried),
                    stated: pdf_model::metadata::stating::stated_information(&self.document)
                        .iter()
                        .any(|entry| entry.key == *key && entry.value.is_some()),
                },
                Vec::new(),
            ),
            Done::TakeOutMetadata { name } => (
                Deed::MetadataTakenOut {
                    name: carried(&name.local),
                },
                Vec::new(),
            ),
            Done::Import { .. } => (Deed::Imported, Vec::new()),
            Done::Acted => (Deed::ByTheDocument, Vec::new()),
            Done::TakeOut { at, .. } => self
                .grouped()
                .into_iter()
                .find(|entries| entries.end == self.place_of(*at))
                .and_then(|entries| self.told(&entries))
                .map_or((Deed::ByTheDocument, Vec::new()), |step| {
                    let deed = Box::new(step.deed);
                    (Deed::TakenOut { deed, at: *at }, step.pages)
                }),
        };
        let on = match on {
            Some(on) if on.len() == pages.len() => on,
            _ => self.sources_of(&pages),
        };
        Noted {
            step: Step { deed, pages },
            on,
            numbers: number..self.view.number_to_come(&self.document),
            given: self.view.numbers_given(),
        }
    }

    /// The words marked are the ones selected, as copying them says them.
    fn marked(&self, markup: pdf_model::view::Markup) -> Deed {
        let words = crate::Viewer::copied_text(self).unwrap_or_default();
        Deed::Marked {
            markup,
            words: carried(&words),
        }
    }

    /// What filling `field` came to, over what it was.
    fn filled(&self, field: &QualifiedName, was: Option<Deed>) -> Deed {
        let now = self.view.field_value(&self.document, field);
        match was {
            Some(Deed::Ticked { field: shown, .. }) => {
                let table = pdf_model::view::widgets_by_field_name(&self.document);
                let on = table
                    .widgets_of(field)
                    .and_then(|widgets| self.page_showing(widgets))
                    .and_then(|index| self.page(index))
                    .is_some_and(|page| {
                        pdf_model::form::fields(&self.document, &page, &self.view)
                            .iter()
                            .any(|on_page| {
                                on_page.name.qualified == *field
                                    && matches!(
                                        on_page.control,
                                        pdf_model::form::Control::CheckBox { on: true }
                                    )
                            })
                    });
                Deed::Ticked { field: shown, on }
            }
            Some(Deed::Filled {
                field: shown, from, ..
            }) => Deed::Filled {
                field: shown,
                from,
                to: now.map_or_default(|value| carried(&value.text)),
            },
            Some(was) => was,
            // not a repair: [`Self::before`] answers every field's entry.
            None => Deed::Picked {
                field: shown(&name_alone(field)),
            },
        }
    }

    /// The list's lines, with the names of their moments.
    fn lines(&self) -> Lines {
        let mut at = Moment::default();
        let mut moments = vec![at];
        moments.extend(self.log.iter().map(|entry| {
            at.pass(entry);
            at
        }));
        Lines {
            ranges: self.grouped(),
            moments,
            out: self.taken_out(&self.log),
        }
    }

    /// How many entries of the log `at` stands after: the latest place that is not past it, for a
    /// moment this log has not got.
    pub(crate) fn place_of(&self, at: Moment) -> usize {
        let mut passed = Moment::default();
        let mut place = 0;
        for (index, entry) in self.log.iter().enumerate() {
            passed.pass(entry);
            if passed > at {
                break;
            }
            place = index.saturating_add(1);
        }
        place
    }

    /// The entries taken out of the log's first `cursor` by a later one of them.
    pub(super) fn taken_out(&self, log: &[Done]) -> Vec<bool> {
        let mut out = Vec::new();
        for entry in log.iter().take(self.cursor) {
            if let Done::TakeOut { from, at } = entry {
                out.resize(self.cursor, false);
                let mut passed = Moment::default();
                for (index, entry) in log.iter().take(self.cursor).enumerate() {
                    passed.pass(entry);
                    if passed > *from && passed <= *at {
                        out[index] = true;
                    }
                }
            }
        }
        out
    }

    /// How many numbers had been given out after entry `at`.
    pub(super) fn numbers_after(&self, at: usize) -> u32 {
        self.beside.noted.get(at).map_or(0, |noted| noted.given)
    }

    /// The log in the lines a person has for it: a typing is one, whatever it was typed in, and so
    /// is a text box or a note with the text typed into it at once.
    ///
    /// Coarser than an undo's steps and never across one: while a field is being typed into an undo
    /// takes back a keystroke, and a list of keystrokes says nothing.
    fn grouped(&self) -> Vec<Range<usize>> {
        let mut lines: Vec<Range<usize>> = Vec::new();
        // What the last line may still go on with, and how many lines the document put behind it
        // meanwhile, which go with it where it does.
        let mut open: Option<Target<'_>> = None;
        let mut between = 0_usize;
        for (index, entry) in self.log.iter().enumerate() {
            let next = index.saturating_add(1);
            let typed = match entry {
                Done::SetField { .. }
                | Done::ChooseFile { .. }
                | Done::CommitField { .. }
                | Done::AbandonField { .. }
                | Done::SetFreeText { .. }
                | Done::SetNoteText { .. } => Some(entry.target()),
                _ => None,
            };
            if typed.is_some() && open == typed {
                lines.truncate(lines.len().saturating_sub(between));
                if let Some(last) = lines.last_mut() {
                    last.end = next;
                }
            } else {
                lines.push(index..next);
            }
            let the_documents = matches!(entry, Done::Acted | Done::Import { .. });
            if the_documents && matches!(open, Some(Target::Field(_))) {
                between = between.saturating_add(1);
            } else {
                between = 0;
                open = match entry {
                    Done::FreeText { .. } | Done::Note { .. } => self.first_made(index),
                    _ if entry.ends_typing().is_some() => None,
                    _ => typed,
                };
            }
            let ended_here = self.beside.moved.get(&next).is_some_and(
                |moved| matches!(&open, Some(Target::Field(field)) if !moved.still_entered(field)),
            );
            if ended_here {
                open = None;
            }
        }
        lines
    }

    /// The first thing entry `at` put into the document.
    fn first_made(&self, at: usize) -> Option<Target<'_>> {
        let numbers = &self.beside.noted.get(at)?.numbers;
        Some(Target::Annotation(ObjectId {
            number: numbers.start,
            generation: 0,
        }))
    }

    /// The entry that says what these came to: the last of a person's among them.
    fn tells(&self, entries: &Range<usize>) -> Option<usize> {
        entries
            .clone()
            .rev()
            .find(|at| {
                self.log
                    .get(*at)
                    .is_some_and(|entry| !matches!(entry, Done::Acted | Done::Import { .. }))
            })
            .or_else(|| entries.end.checked_sub(1))
    }

    /// What these entries came to, as one deed, and for a thing made and then typed into, the thing
    /// with its text.
    fn told(&self, entries: &Range<usize>) -> Option<Step> {
        let last = self.tells(entries)?;
        let first = self.beside.noted.get(entries.start)?;
        let mut step = self.beside.noted.get(last)?.step.clone();
        step.deed = match (&first.step.deed, step.deed) {
            (Deed::TextBox { .. }, Deed::TextBoxText { text }) => Deed::TextBox { text },
            (Deed::Note { .. }, Deed::NoteText { text }) => Deed::Note { text },
            (_, deed) => deed,
        };
        Some(step)
    }

    /// [`Self::told`], its pages called what they are called where they stand now. What was done to pages
    /// themselves says what they were called then, and so does what is on a page that is gone.
    fn told_now(&self, entries: &Range<usize>, rearranged: bool) -> Option<Step> {
        let mut step = self.told(entries)?;
        if rearranged && !matches!(step.deed, Deed::Pages { .. }) {
            let on = &self.beside.noted.get(self.tells(entries)?)?.on;
            let pages = self.pages();
            for (page, source) in step.pages.iter_mut().zip(on) {
                if let Some(place) = source.and_then(|source| pages.place_of(source))
                    && place != page.index
                {
                    *page = self.named(place);
                }
            }
        }
        Some(step)
    }

    /// Whether an entry of the log changes the order of the pages.
    pub(super) fn rearranges_pages(&self) -> bool {
        self.log
            .iter()
            .any(|entry| matches!(entry, Done::Pages { .. }))
    }

    /// Where the first page of a line stands now, or `None` where it is on none or its page is gone.
    fn stands_at(&self, line: &Range<usize>) -> Option<usize> {
        let source = self.beside.noted.get(self.tells(line)?)?.on.first()?;
        self.pages().place_of((*source)?)
    }

    /// Why the entries of `line` cannot be taken out by themselves.
    fn held_by(&self, line: &Range<usize>, lines: &Lines) -> Option<HeldBy> {
        let entries = self.log.get(line.clone())?;
        if line.end > self.cursor || lines.is_out(line) {
            return Some(HeldBy::Gone);
        }
        if entries
            .iter()
            .any(|entry| matches!(entry, Done::TakeOut { .. }))
        {
            return Some(HeldBy::NoChange);
        }
        let targets: Vec<Target<'_>> = entries.iter().map(Done::target).collect();
        if targets.contains(&Target::Anything) {
            return Some(HeldBy::ItsReach);
        }
        let made = |id: ObjectId| {
            self.beside
                .noted
                .get(line.clone())
                .is_some_and(|noted| noted.iter().any(|noted| noted.numbers.contains(&id.number)))
        };
        let changed = |id: ObjectId| {
            targets.iter().any(|target| match target {
                Target::Annotation(of) => *of == id,
                Target::Annotations(of) => of.contains(&id),
                _ => false,
            })
        };
        let duplicates = |entry: &Done| {
            matches!(
                entry,
                Done::Pages {
                    deed: PageDeed::Duplicate,
                    ..
                }
            )
        };
        let rests = |later: &Done| match later.target() {
            // A duplicate holds a copy of what was on its page, each under a number of its own, which
            // later entries may name.
            Target::Pages if duplicates(later) => !targets.iter().all(|target| {
                matches!(
                    target,
                    Target::Field(_) | Target::File(_) | Target::Information(_)
                )
            }),
            _ if entries.iter().any(duplicates) => true,
            Target::Nothing | Target::Anything => false,
            Target::Annotation(id) => made(id) || changed(id),
            Target::Annotations(ids) => ids.iter().any(|id| made(*id) || changed(*id)),
            target => targets.contains(&target),
        };
        let later = (line.end..self.cursor)
            .filter(|at| lines.out.get(*at) != Some(&true))
            .find(|at| self.log.get(*at).is_some_and(rests));
        if let Some(later) = later {
            // Named by the line it is in.
            let end = lines
                .ranges
                .get(lines.ranges.partition_point(|line| line.end <= later))
                .map_or(later.saturating_add(1), |line| line.end);
            return Some(HeldBy::Later(lines.after(end)));
        }
        let fills = targets
            .iter()
            .any(|target| matches!(target, Target::Field(_) | Target::Pages));
        let moved = self
            .beside
            .moved
            .range(line.start.saturating_add(1)..=self.cursor)
            .next()
            .is_some();
        (fills && moved).then_some(HeldBy::AScript)
    }

    /// The entry that takes the line named `at` out by itself, or why nothing can.
    /// With it, the entries it takes out.
    pub(crate) fn taking_out(&self, at: Moment) -> Result<(Done, Range<usize>), HeldBy> {
        let lines = self.lines();
        let line = lines
            .ranges
            .iter()
            .find(|line| lines.after(line.end) == at)
            .ok_or(HeldBy::Gone)?;
        if let Some(held) = self.held_by(line, &lines) {
            return Err(held);
        }
        let from = lines.after(line.start);
        Ok((Done::TakeOut { from, at }, line.clone()))
    }

    /// What an undo would take back now and what a redo would do again.
    pub(crate) fn steps(&self) -> (Option<Step>, Option<Step>) {
        let back = (0..self.cursor).rev().find(|at| self.steps_at(*at));
        let on = (self.cursor.saturating_add(1)..=self.log.len()).find(|at| self.steps_at(*at));
        let rearranged = self.rearranges_pages();
        (
            back.and_then(|from| self.told_now(&(from..self.cursor), rearranged)),
            on.and_then(|to| self.told_now(&(self.cursor..to), rearranged)),
        )
    }

    /// Everything done, the newest first, with the saves among it.
    pub(crate) fn past(&self) -> Vec<PastEntry> {
        let lines = self.lines();
        let saved = |after: usize| {
            self.beside
                .saves
                .iter()
                .any(|save| save.on_disk && save.at == after)
                .then(|| PastEntry {
                    at: lines.after(after),
                    made: self.made_by(after),
                    step: Step {
                        deed: Deed::Saved,
                        pages: Vec::new(),
                    },
                    page_gone: false,
                    taken_back: after > self.cursor,
                    taken_out: false,
                    held_by: Some(HeldBy::NoChange),
                })
        };
        let mut past: Vec<PastEntry> = saved(0).into_iter().collect();
        let rearranged = self.rearranges_pages();
        for line in &lines.ranges {
            let Some(step) = self.told_now(line, rearranged) else {
                continue;
            };
            past.push(PastEntry {
                at: lines.after(line.end),
                made: self.made_by(line.end),
                page_gone: !step.pages.is_empty() && self.stands_at(line).is_none(),
                step,
                taken_back: line.start >= self.cursor,
                taken_out: lines.is_out(line),
                held_by: self.held_by(line, &lines),
            });
            // A save commits what is being typed first, so it stands at a line's end.
            past.extend(saved(line.end));
        }
        past.reverse();
        past
    }

    /// The list is another one from here on.
    pub(super) const fn past_moved(&mut self) {
        self.beside.told = self.beside.told.saturating_add(1);
    }

    /// [`crate::Viewer::past_count`].
    pub(crate) const fn past_count(&self) -> u64 {
        self.beside.told
    }

    /// [`crate::Viewer::information_count`].
    pub(crate) fn information_count(&self) -> u64 {
        let says = |entry: &Done| {
            matches!(
                entry,
                Done::SetInformation { .. } | Done::TakeOutMetadata { .. }
            )
        };
        if self.log.iter().any(says) {
            self.beside.told
        } else {
            0
        }
    }

    /// Where the entry named `at` was made: its page, and what it takes of it in default user space
    /// where that is known, a rectangle that has no size for a point. Nothing for an entry on no page and for a moment that names none.
    ///
    /// Asked of the document as it stands, so a thing moved since is found where it is now, and one
    /// taken away where the file has it.
    pub(crate) fn where_was(&self, at: Moment) -> Option<(usize, Option<[f32; 4]>)> {
        let lines = self.lines();
        let line = lines
            .ranges
            .iter()
            .find(|line| lines.after(line.end) == at)?;
        let index = self.stands_at(line)?;
        let page = self.page(index)?;
        let shown =
            pdf_model::structure::shown_annotation_rectangles(&self.document, &self.view, &page);
        let filed = std::cell::OnceCell::new();
        let rect_of = |annotation: &ObjectId| {
            shown.get(annotation).copied().or_else(|| {
                filed
                    .get_or_init(|| {
                        pdf_model::structure::annotation_rectangles(&self.document, &page.dict)
                    })
                    .get(annotation)
                    .copied()
            })
        };
        let place = self.log.get(line.clone())?.iter().rev().find_map(|entry| {
            Some(match entry {
                Done::Markup { pages, .. } => {
                    let (_, quads) = pages.iter().find(|(on, _)| Some(*on) == page.id)?;
                    let [x0, y0, x1, y1, x2, y2, x3, y3] = *quads.first()?;
                    let (across, down) = ([x0, x1, x2, x3], [y0, y1, y2, y3]);
                    let least = |all: [f32; 4]| all.into_iter().fold(f32::INFINITY, f32::min);
                    let most = |all: [f32; 4]| all.into_iter().fold(f32::NEG_INFINITY, f32::max);
                    [least(across), least(down), most(across), most(down)]
                }
                Done::FreeText { rect, .. } => *rect,
                Done::Note { at: [x, y], .. } => [*x, *y, *x, *y],
                Done::Attach { filing } => match &filing.home {
                    pdf_model::view::FilingHome::Page { rect, .. } => *rect,
                    pdf_model::view::FilingHome::Document => return None,
                },
                _ => match entry.target() {
                    Target::Field(field) => pdf_model::view::widgets_by_field_name(&self.document)
                        .widgets_of(field)?
                        .iter()
                        .find_map(rect_of)?,
                    Target::Annotation(annotation) => rect_of(&annotation)?,
                    Target::Annotations(annotations) => annotations.iter().find_map(rect_of)?,
                    Target::File(_)
                    | Target::Information(_)
                    | Target::Pages
                    | Target::Nothing
                    | Target::Anything => return None,
                },
            })
        });
        Some((index, place))
    }

    /// Remembers that `save` holds the document as it is.
    pub(super) fn save_point(&mut self, save: Option<crate::SaveNumber>) {
        self.past_moved();
        if save.is_none() {
            // What is on the disk now is newer than any save not spoken of.
            self.beside.saves.retain(|point| point.on_disk);
        }
        self.beside.saves.push(SavePoint {
            save,
            at: self.cursor,
            on_disk: save.is_none(),
        });
        // A save whose bytes never reached a file is never spoken of; those stay no longer than
        // their work does ([`crate::saves`]).
        let waiting = self
            .beside
            .saves
            .iter()
            .filter(|point| !point.on_disk)
            .count();
        if waiting > crate::saves::MOST_WAITING
            && let Some(oldest) = self.beside.saves.iter().position(|point| !point.on_disk)
        {
            self.beside.saves.remove(oldest);
        }
    }

    /// The host's word that `save` is on the disk.
    pub(super) fn save_reached(&mut self, save: crate::SaveNumber) {
        self.past_moved();
        for point in &mut self.beside.saves {
            point.on_disk |= point.save == Some(save);
        }
    }

    /// Forgets the saves of what is forgotten: those past entry `at`.
    pub(super) fn forget_saves_past(&mut self, at: usize) {
        self.beside.saves.retain(|point| point.at <= at);
    }

    /// Moves the saves past entry `at` one on: an entry was put in there.
    pub(super) fn saves_past_go_on(&mut self, at: usize) {
        for point in &mut self.beside.saves {
            if point.at > at {
                point.at = point.at.saturating_add(1);
            }
        }
    }
}

impl Moment {
    /// Goes past one entry of a log.
    const fn pass(&mut self, entry: &Done) {
        if entry.is_a_persons() {
            self.edits = self.edits.saturating_add(1);
            self.acts = 0;
        } else {
            self.acts = self.acts.saturating_add(1);
        }
    }
}

/// The field's name out of what it was.
fn named_in(was: Option<Deed>) -> String {
    match was {
        Some(
            Deed::Filled { field, .. }
            | Deed::Secret { field }
            | Deed::Ticked { field, .. }
            | Deed::Picked { field }
            | Deed::FileChosen { field, .. }
            | Deed::GivenUp { field },
        ) => field,
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::{MOST_CHARACTERS, carried, file_of};

    #[test]
    fn what_is_carried_is_one_line_and_bounded() {
        assert_eq!(carried("a\n b\t c "), "a b c");
        assert_eq!(
            carried(&"x".repeat(1000)).chars().count(),
            MOST_CHARACTERS + 1,
            "one past the bound, so that a window sees there was more"
        );
        assert!(carried(&"ab ".repeat(1000)).chars().count() <= MOST_CHARACTERS + 1);
    }

    #[test]
    fn a_file_is_named_without_its_folders() {
        assert_eq!(file_of("/home/me/list.pdf"), "list.pdf");
        assert_eq!(file_of(r"C:\Users\me\list.pdf"), "list.pdf");
        assert_eq!(file_of("list.pdf"), "list.pdf");
    }
}
