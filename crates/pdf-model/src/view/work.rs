//! What a save would write, as a value that can be kept and compared: the whole answer to whether
//! a person's work is unsaved.
//!
//! ISO 32000-2 §7.5.6's update is a function of the document, which never changes, and of the
//! entries of [`ViewState`] that [`Work`] copies. So two moments whose `Work` is equal write the
//! same objects, and the work is unsaved exactly where it differs from the work the file holds. A
//! copy rather than a counter or a position in an edit log: a comparison cannot miss a site that
//! changes an entry, whatever changed it — a person, an import, an action or a script (ADR 9527).

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::ObjectId;

use super::added_pages::Pages;
use super::information::Said;
use super::script_model::Property;
use super::{Added, Entry, Filed, Placement, ViewState};
use crate::forms_data::Import;

/// The parts of a [`ViewState`] a save writes, copied at one moment ([`ViewState::work`]).
///
/// The default is a document as it opens, holding no change.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Work {
    /// The values a person entered.
    edited: BTreeMap<ObjectId, Entry>,
    /// The values, flags and appearances §12.7.8's form data stated.
    imported: BTreeMap<ObjectId, Import>,
    /// The widgets §12.7.6.3's reset reached.
    reset: BTreeSet<ObjectId>,
    /// The pages an import appended, the templates each is made of and the objects of a second
    /// file they rest on.
    pages: Pages,
    /// The annotations added.
    added: Vec<Added>,
    /// The file's own notes retyped.
    retyped: BTreeMap<ObjectId, String>,
    /// The file's own annotations deleted.
    removed: BTreeMap<ObjectId, ObjectId>,
    /// The file's own annotations moved or resized.
    moved: BTreeMap<ObjectId, Placement>,
    /// The file's own annotations given another colour.
    recoloured: BTreeMap<ObjectId, [f32; 3]>,
    /// The file's own subordinates whose group's primary an import replaced.
    regrouped: BTreeMap<ObjectId, ObjectId>,
    /// The files attached.
    filed: Vec<Filed>,
    /// The files taken out.
    unfiled: Vec<Vec<u8>>,
    /// What was said of the document itself.
    said: Said,
    /// The properties scripts set that a save writes.
    drawn: BTreeMap<ObjectId, Vec<Property>>,
    /// Which of them were set on one widget of its field alone.
    one_widget: BTreeSet<(ObjectId, &'static str)>,
    /// The `hidden` scripts set on annotations.
    annotations_hidden: BTreeMap<ObjectId, bool>,
    /// The popups scripts opened or closed.
    popups_opened: BTreeMap<ObjectId, bool>,
}

/// The work of a document as it opens: none.
static NONE: Work = Work {
    edited: BTreeMap::new(),
    imported: BTreeMap::new(),
    reset: BTreeSet::new(),
    pages: Pages {
        appended: Vec::new(),
        served: Vec::new(),
        ids: Vec::new(),
        numbered: 0,
        supplement: None,
        order: None,
        own: 0,
    },
    added: Vec::new(),
    retyped: BTreeMap::new(),
    removed: BTreeMap::new(),
    moved: BTreeMap::new(),
    recoloured: BTreeMap::new(),
    regrouped: BTreeMap::new(),
    filed: Vec::new(),
    unfiled: Vec::new(),
    said: Said::none(),
    drawn: BTreeMap::new(),
    one_widget: BTreeSet::new(),
    annotations_hidden: BTreeMap::new(),
    popups_opened: BTreeMap::new(),
};

impl ViewState {
    /// What a save would write now, copied: what a host keeps beside the bytes of a save until it
    /// knows they are on disk, and then hands to [`Self::mark_written`].
    #[must_use]
    pub fn work(&self) -> Work {
        // Every entry of the state is named, so that one added to it is decided here: work a save
        // writes, or one of the entries below, which no save writes or which are the host's own
        // answers (Table 166's `/M`, Table 172's `/T`, the typing language) and no one's work.
        let Self {
            edited,
            imported,
            reset,
            pages,
            added,
            retyped,
            removed,
            moved,
            recoloured,
            regrouped,
            filed,
            unfiled,
            said,
            scripting,
            optional_content: _,
            hidden_forms: _,
            hidden: _,
            shown: _,
            looks: _,
            awaiting: _,
            supplied: _,
            chosen: _,
            pointer: _,
            playing_in: _,
            snapshots: _,
            forms_in: _,
            magnification: _,
            widget_appearances: _,
            audience: _,
            purpose: _,
            paper: _,
            past_read_only: _,
            locked_layer_level: _,
            separation_simulation: _,
            output_device: _,
            guidelines: _,
            null_font_substitute: _,
            form_entry_allowance: _,
            mask_text: _,
            players: _,
            screens: _,
            structure: _,
            modified: _,
            author: _,
            typing_language: _,
            allocated: _,
            uncommitted: _,
            script_reports: _,
            left_out: _,
            sequence_budget: _,
            sequences_stopped: _,
            runner: _,
            in_file: _,
            first_look: _,
            pale: _,
            marks: _,
        } = self;
        Work {
            edited: (**edited).clone(),
            imported: (**imported).clone(),
            reset: (**reset).clone(),
            pages: (**pages).clone(),
            added: added.clone(),
            retyped: retyped.clone(),
            removed: removed.clone(),
            moved: moved.clone(),
            recoloured: recoloured.clone(),
            regrouped: regrouped.clone(),
            filed: filed.clone(),
            unfiled: unfiled.clone(),
            said: said.clone(),
            drawn: scripting.drawn.clone(),
            one_widget: scripting.one_widget.clone(),
            annotations_hidden: scripting.annotations.hidden.clone(),
            popups_opened: self.written_windows(),
        }
    }

    /// Records that `work`, kept from the moment its bytes were made, is what the file now holds.
    ///
    /// Not what this state holds: a person goes on editing while a host writes.
    pub fn mark_written(&mut self, work: Work) {
        self.in_file = Some(Box::new(work));
    }

    /// Records that the file holds everything this view state does ([`Self::mark_written`] for
    /// the work of this moment).
    pub fn mark_saved(&mut self) {
        self.mark_written(self.work());
    }

    /// Whether a save would write anything now that the file does not hold: a host's mark of
    /// unsaved work, and a script's `this.dirty` (ADR 1626), which no script moves by writing it.
    ///
    /// Compared in place rather than against [`Self::work`]'s copy, because it is asked after
    /// every command and before every script.
    #[must_use]
    pub fn unsaved(&self) -> bool {
        // not a repair: a document as it opens holds no work, and nothing of the file is read.
        let in_file = self.in_file.as_deref().unwrap_or(&NONE);
        let Work {
            edited,
            imported,
            reset,
            pages,
            added,
            retyped,
            removed,
            moved,
            recoloured,
            regrouped,
            filed,
            unfiled,
            said,
            drawn,
            one_widget,
            annotations_hidden,
            popups_opened,
        } = in_file;
        *edited != *self.edited
            || !self.imports_are_written_as(imported)
            || *reset != *self.reset
            || *pages != *self.pages
            || *added != self.added
            || *retyped != self.retyped
            || *removed != self.removed
            || *moved != self.moved
            || *recoloured != self.recoloured
            || *regrouped != self.regrouped
            || *filed != self.filed
            || *unfiled != self.unfiled
            || *said != self.said
            || *drawn != self.scripting.drawn
            || *one_widget != self.scripting.one_widget
            || *annotations_hidden != self.scripting.annotations.hidden
            || *popups_opened != self.written_windows()
    }

    /// Whether a save would write of the imports what it wrote of `in_file`, the values entered
    /// being the same: the value of a field somebody entered one into is written by that entry and
    /// not by the import kept under it (ADR 9861).
    fn imports_are_written_as(&self, in_file: &BTreeMap<ObjectId, Import>) -> bool {
        let in_both = self.imported.keys().chain(in_file.keys());
        in_both.into_iter().all(|widget| {
            Import::written_alike(
                self.imported.get(widget),
                in_file.get(widget),
                self.edited.contains_key(widget),
            )
        })
    }
}
