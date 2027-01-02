//! What a page's interpretation reads of a [`ViewState`], and which pages a change of it reaches.
//!
//! An interpretation has two halves. The page's content stream is read first, and §12.5.5's
//! appearances are run over it ("composited with a backdrop consisting of the page content along
//! with any previously painted annotations"). The first half asks this state for the layers and
//! for what the output is; the second asks it, for each annotation the page shows, what
//! [`ViewState::annotation`] answers for that annotation and no other. So a field's value reaches
//! the pages that list one of its widgets, in their second half, and nothing else.
//!
//! [`ViewState::drawn`] sorts every field of the state into those halves, and names no `..`: a
//! field added to the state does not compile here until somebody has said which half reads it.
//! ADR 11264.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_syntax::{Document, Object, ObjectId};

use super::{
    Added, Entry, Placement, Pointer, Property, ReadOnlyReach, ViewState, WidgetAppearances,
};
use crate::forms_data::Import;
use crate::page::Page;

/// What an interpretation reads of a view state, as it stood when this was taken.
#[derive(Debug, Clone)]
pub struct Drawn {
    /// What a page's content stream is read under.
    content: Content,
    /// What every annotation is drawn under.
    output: Output,
    /// What each annotation is drawn under, by its object.
    own: Own,
}

/// What a page's content stream is read under.
#[derive(Debug, Clone, PartialEq)]
struct Content {
    /// The pages an import added, which decide what page an index is.
    pages: super::added_pages::AddedPages,
    /// §8.11's layers.
    layers: Option<super::OptionalContent>,
    /// §8.11.4.4's answers about this processor.
    audience: super::Audience,
    /// What the output is for.
    purpose: super::Purpose,
    /// §10.8.3's simulation.
    separation_simulation: bool,
    /// The device the page is drawn for.
    output_device: super::OutputDevice,
    /// §14.11.2.2's guidelines.
    guidelines: bool,
    /// The face for a null `/Font` entry.
    null_font_substitute: bool,
    /// How many nested streams a page may enter.
    form_entry_allowance: Option<u64>,
    /// Whether a soft mask's codes stay in the text layer.
    mask_text: super::MaskText,
    /// Whether a hidden form is entered.
    hidden_forms: super::HiddenForms,
    /// Whether §14.9's structure is left unread.
    structure: super::StructureReading,
    /// The first look a page is read for.
    first_look: Option<crate::content::first_look::Looking>,
}

/// What every annotation of every page is drawn under.
#[derive(Debug, Clone, PartialEq)]
struct Output {
    /// Whether §12.7's widgets are the host's to draw.
    widget_appearances: WidgetAppearances,
    /// §12.5.6.22's target media.
    paper: Option<super::TargetMedia>,
    /// Whether the document's read-only flags are lifted.
    past_read_only: ReadOnlyReach,
    /// Whether a mark for removal without an appearance is framed.
    marks_framed: bool,
}

/// What [`ViewState::annotation`] and [`ViewState::as_shown`] answer of one annotation, taken
/// apart by where the state holds it.
#[derive(Debug, Clone)]
struct Own {
    /// Hidden by §12.6.4.11.
    hidden: BTreeSet<ObjectId>,
    /// Shown by it.
    shown: BTreeSet<ObjectId>,
    /// Reset by §12.7.6.3.
    reset: BTreeSet<ObjectId>,
    /// Given a value by §12.7.8.
    imported: BTreeMap<ObjectId, Import>,
    /// Given a value by a person or a script.
    edited: BTreeMap<ObjectId, Entry>,
    /// Being typed into, so drawn as typed and not as formatted.
    typing: BTreeSet<ObjectId>,
    /// What a format script displays.
    formatted: BTreeMap<ObjectId, super::Displayed>,
    /// The properties a script set.
    scripted: BTreeMap<ObjectId, Vec<Property>>,
    /// The one under the pointer (§12.5.5).
    pointer: BTreeMap<ObjectId, Pointer>,
    /// The one a sound plays in.
    playing_in: BTreeMap<ObjectId, crate::media::Background>,
    /// Those whose view's snapshot is displayed.
    snapshots: BTreeSet<ObjectId>,
    /// Those a form clip plays in.
    forms_in: BTreeMap<ObjectId, crate::media::FormInRect>,
    /// Those whose text a person changed.
    retyped: BTreeMap<ObjectId, String>,
    /// Those a person deleted.
    removed: BTreeMap<ObjectId, ObjectId>,
    /// Those a person moved.
    moved: BTreeMap<ObjectId, Placement>,
    /// Those a person gave another colour.
    recoloured: BTreeMap<ObjectId, [f32; 3]>,
    /// Those drawn pale.
    pale: BTreeSet<ObjectId>,
    /// The one the keyboard is on, where it is a mark for removal.
    aimed: BTreeSet<ObjectId>,
    /// Those whose group's primary an import replaced.
    regrouped: BTreeMap<ObjectId, ObjectId>,
    /// Those a person added, in the order they are drawn.
    added: Vec<Added>,
}

/// What changed from one [`Drawn`] to another.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reach {
    /// Whether a page's content stream may read differently.
    content: bool,
    /// Whether any annotation may draw differently.
    annotations: bool,
    /// The annotations that may.
    named: BTreeSet<ObjectId>,
    /// The pages on which a person's own annotations may.
    pages: BTreeSet<ObjectId>,
}

/// The annotations one page's `/Annots` lists, for [`Reach::reaches`]. The default is a page that
/// is no object and lists none.
#[derive(Debug, Clone, Default)]
pub struct Listed {
    /// The page's object.
    page: Option<ObjectId>,
    /// The annotations with an object of their own. One written inside the array has no identity
    /// a state could name it by.
    annotations: Arc<[ObjectId]>,
}

impl Listed {
    /// The annotations `page` lists.
    #[must_use]
    pub fn on(document: &Document, page: &Page) -> Self {
        let annotations = crate::annotation::page_annots(document, &page.dict);
        Self {
            page: page.id,
            annotations: annotations
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Object::as_reference)
                .collect(),
        }
    }

    /// Those annotations, by their objects.
    #[must_use]
    pub fn annotations(&self) -> &[ObjectId] {
        &self.annotations
    }
}

impl Reach {
    /// Whether nothing an interpretation reads has changed.
    #[must_use]
    pub fn is_nothing(&self) -> bool {
        *self == Self::default()
    }

    /// Whether a page's content stream may read differently: a page read before is then no part of
    /// what it is now, its [`crate::content::Replacement`] included.
    #[must_use]
    pub const fn reaches_content(&self) -> bool {
        self.content
    }

    /// Whether the page `listed` was taken from may be interpreted differently at all.
    #[must_use]
    pub fn reaches(&self, listed: &Listed) -> bool {
        self.content || self.reaches_annotations(listed)
    }

    /// Whether an annotation of the page `listed` was taken from may be another, whatever became of the
    /// page's content.
    #[must_use]
    pub fn reaches_annotations(&self, listed: &Listed) -> bool {
        self.annotations
            || listed.page.is_some_and(|page| self.pages.contains(&page))
            || listed
                .annotations
                .iter()
                .any(|annotation| self.named.contains(annotation))
    }
}

impl ViewState {
    /// What an interpretation reads of this state, but for the magnification.
    ///
    /// The magnification is left out because it is answered apart and by the page
    /// ([`Self::set_magnification`], [`crate::Interpretation::view_dependent`]).
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "one line for each field, so that a new one cannot be left out"
    )]
    pub fn drawn(&self) -> Drawn {
        let Self {
            pages,
            optional_content,
            audience,
            purpose,
            separation_simulation,
            output_device,
            guidelines,
            null_font_substitute,
            form_entry_allowance,
            mask_text,
            hidden_forms,
            structure,
            first_look,
            widget_appearances,
            paper,
            past_read_only,
            hidden,
            shown,
            reset,
            imported,
            edited,
            uncommitted,
            scripting,
            pointer,
            playing_in,
            snapshots,
            forms_in,
            retyped,
            removed,
            moved,
            recoloured,
            pale,
            marks,
            regrouped,
            added,
            magnification: _,
            // What an operation is answered or a save writes, and no mark: an import's pages and a
            // chosen file's contents still to come, the levels an operation is asked under, the
            // players a clip is judged for, the files attached and detached (their annotations are
            // among `added`), what is said of the document itself, who and when a save says, the numbers taken, what was said, the
            // work in the file on disk, and what scripts said of how things look since that was last
            // asked, which stands in the fields above already (ADR 11284).
            looks: _,
            awaiting: _,
            supplied: _,
            chosen: _,
            locked_layer_level: _,
            players: _,
            screens: _,
            filed: _,
            unfiled: _,
            said: _,
            modified: _,
            author: _,
            typing_language: _,
            allocated: _,
            script_reports: _,
            left_out: _,
            sequence_budget: _,
            sequences_stopped: _,
            runner: _,
            in_file: _,
        } = self;
        Drawn {
            content: Content {
                pages: pages.clone(),
                layers: optional_content.clone(),
                audience: audience.clone(),
                purpose: *purpose,
                separation_simulation: *separation_simulation,
                output_device: *output_device,
                guidelines: *guidelines,
                null_font_substitute: *null_font_substitute,
                form_entry_allowance: *form_entry_allowance,
                mask_text: *mask_text,
                hidden_forms: *hidden_forms,
                structure: *structure,
                first_look: first_look.clone(),
            },
            output: Output {
                widget_appearances: *widget_appearances,
                paper: *paper,
                past_read_only: *past_read_only,
                marks_framed: marks.framed,
            },
            own: Own {
                hidden: hidden.clone(),
                shown: shown.clone(),
                reset: BTreeSet::clone(reset),
                imported: BTreeMap::clone(imported),
                edited: BTreeMap::clone(edited),
                typing: uncommitted
                    .values()
                    .flatten()
                    .map(|(widget, _)| *widget)
                    .collect(),
                formatted: scripting.formatted.clone(),
                scripted: scripting.drawn.clone(),
                pointer: pointer.iter().copied().collect(),
                playing_in: playing_in.iter().copied().collect(),
                snapshots: snapshots.clone(),
                forms_in: forms_in.clone(),
                retyped: retyped.clone(),
                removed: removed.clone(),
                moved: moved.clone(),
                recoloured: recoloured.clone(),
                pale: pale.clone(),
                aimed: marks.aimed.into_iter().collect(),
                regrouped: regrouped.clone(),
                added: added.clone(),
            },
        }
    }
}

impl Drawn {
    /// What an interpretation under `now` may read differently from one under this.
    #[must_use]
    pub fn moved_to(&self, now: &Self) -> Reach {
        let mut reach = Reach {
            content: self.content != now.content,
            // Where pages changed places, the annotations at an index are another page's.
            annotations: self.output != now.output || self.content.pages != now.content.pages,
            ..Reach::default()
        };
        self.own.moved_to(&now.own, &mut reach);
        reach
    }
}

impl Own {
    /// Adds to `reach` each annotation of which this and `now` say different things.
    fn moved_to(&self, now: &Self, reach: &mut Reach) {
        let Self {
            hidden,
            shown,
            reset,
            imported,
            edited,
            typing,
            formatted,
            scripted,
            pointer,
            playing_in,
            snapshots,
            forms_in,
            retyped,
            removed,
            moved,
            recoloured,
            pale,
            aimed,
            regrouped,
            added,
        } = self;
        let named = &mut reach.named;
        for (before, after) in [
            (hidden, &now.hidden),
            (shown, &now.shown),
            (reset, &now.reset),
            (typing, &now.typing),
            (snapshots, &now.snapshots),
            (pale, &now.pale),
            (aimed, &now.aimed),
        ] {
            named.extend(before.symmetric_difference(after));
        }
        differing(imported, &now.imported, named);
        differing(edited, &now.edited, named);
        differing(formatted, &now.formatted, named);
        differing(scripted, &now.scripted, named);
        differing(pointer, &now.pointer, named);
        differing(playing_in, &now.playing_in, named);
        differing(forms_in, &now.forms_in, named);
        differing(retyped, &now.retyped, named);
        differing(removed, &now.removed, named);
        differing(moved, &now.moved, named);
        differing(recoloured, &now.recoloured, named);
        differing(regrouped, &now.regrouped, named);
        // Where an annotation is in the order decides what is under it, so from the first that is
        // not the same every page with one is drawn again.
        let same = added
            .iter()
            .zip(&now.added)
            .take_while(|(before, after)| before == after)
            .count();
        let others = [added, &now.added]
            .into_iter()
            .flat_map(|added| added.iter().skip(same));
        reach.pages.extend(others.map(|added| added.page));
        // And one of them a state says something else of is on no page's `/Annots`.
        let named = &reach.named;
        let spoken_of = now
            .added
            .iter()
            .take(same)
            .filter(|added| named.contains(&added.id));
        reach.pages.extend(spoken_of.map(|added| added.page));
    }
}

/// Adds to `named` each key at which the two do not hold the same.
fn differing<V: PartialEq>(
    before: &BTreeMap<ObjectId, V>,
    after: &BTreeMap<ObjectId, V>,
    named: &mut BTreeSet<ObjectId>,
) {
    let gone = before.keys().filter(|key| !after.contains_key(key));
    named.extend(gone);
    let new = after
        .iter()
        .filter(|(key, value)| before.get(key) != Some(*value));
    named.extend(new.map(|(key, _)| *key));
}
