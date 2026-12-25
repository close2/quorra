//! What an action, an import or a script did to the fields, as a value an edit log can keep.
//!
//! A host's edit log holds what a person entered, and an undo is the replay of what is left of it.
//! Three writers of values are no edit: ISO 32000-2 §12.7.6.3's reset, §12.7.6.4's import, and a
//! script run by anything but a commit. A replay that knew nothing of them would take a script's
//! value away and bring back what a reset had cleared, so the state says which widgets they moved
//! ([`ViewState::take_moved_fields`]) and puts them there again ([`ViewState::move_fields`]). The
//! pages an import added go with them, because their fields do.
//!
//! **The widgets moved are written down by the container that holds the values**, [`Watched`],
//! which has no way to change an entry without doing it. So no writer can be missed, and what is
//! kept is the size of what moved and not of the form (ADR 10051).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;

use pdf_syntax::ObjectId;

use super::added_pages::Pages;
use super::{Entry, QualifiedName, ViewState};
use crate::forms_data::Import;

/// A collection by widget that remembers which widgets' entries have changed.
///
/// Read as the collection it holds; changed only through the methods here.
#[derive(Debug, Clone, Default)]
pub(super) struct Watched<C> {
    held: C,
    moved: BTreeSet<ObjectId>,
}

impl<C> Deref for Watched<C> {
    type Target = C;

    fn deref(&self) -> &C {
        &self.held
    }
}

/// Two are equal that hold the same: what moved to get there draws nothing and writes nothing.
impl<C: PartialEq> PartialEq for Watched<C> {
    fn eq(&self, other: &Self) -> bool {
        self.held == other.held
    }
}

impl<V: PartialEq> Watched<BTreeMap<ObjectId, V>> {
    /// `BTreeMap::insert`.
    pub(super) fn insert(&mut self, widget: ObjectId, value: V) -> Option<V> {
        let was = self.held.insert(widget, value);
        if was.as_ref() != self.held.get(&widget) {
            self.moved.insert(widget);
        }
        was
    }

    /// `BTreeMap::remove`.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "the collection's own signature, so that a writer reads as one to a plain map"
    )]
    pub(super) fn remove(&mut self, widget: &ObjectId) -> Option<V> {
        let was = self.held.remove(widget);
        if was.is_some() {
            self.moved.insert(*widget);
        }
        was
    }

    /// `BTreeMap::get_mut`, whose caller changes what it asks for.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "the collection's own signature, so that a writer reads as one to a plain map"
    )]
    pub(super) fn get_mut(&mut self, widget: &ObjectId) -> Option<&mut V> {
        let found = self.held.get_mut(widget);
        if found.is_some() {
            self.moved.insert(*widget);
        }
        found
    }

    /// `BTreeMap::clear`.
    pub(super) fn clear(&mut self) {
        self.moved
            .extend(std::mem::take(&mut self.held).into_keys());
    }
}

impl Watched<BTreeSet<ObjectId>> {
    /// `BTreeSet::insert`.
    pub(super) fn insert(&mut self, widget: ObjectId) -> bool {
        let new = self.held.insert(widget);
        if new {
            self.moved.insert(widget);
        }
        new
    }

    /// `BTreeSet::remove`.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "the collection's own signature, so that a writer reads as one to a plain map"
    )]
    pub(super) fn remove(&mut self, widget: &ObjectId) -> bool {
        let held = self.held.remove(widget);
        if held {
            self.moved.insert(*widget);
        }
        held
    }

    /// `BTreeSet::clear`.
    pub(super) fn clear(&mut self) {
        self.moved.append(&mut self.held);
    }
}

/// One widget's three statements about its value.
#[derive(Debug, Clone, PartialEq)]
struct Statements {
    edited: Option<Entry>,
    imported: Option<Import>,
    reset: bool,
}

/// What the fields came to where something other than an edit moved them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MovedFields {
    /// Each widget moved, with what it says since.
    widgets: BTreeMap<ObjectId, Statements>,
    /// The fields still being typed into: a reset or an import ends the typing of what it reaches.
    typing: BTreeSet<QualifiedName>,
    /// The file-select controls that still hold a chosen file, for the same reason.
    chosen: BTreeSet<QualifiedName>,
    /// The pages an import had added, where it added one: they are the document's own doing as
    /// the values are, and an undo of the import takes the whole page back (ADR 10082).
    pages: Option<Pages>,
}

impl MovedFields {
    /// Whether the pages an import added are among what moved.
    #[must_use]
    pub const fn adds_pages(&self) -> bool {
        self.pages.is_some()
    }

    /// Adds what `later` moved after this.
    pub fn then(&mut self, later: Self) {
        self.widgets.extend(later.widgets);
        self.typing = later.typing;
        self.chosen = later.chosen;
        self.pages = later.pages.or(self.pages.take());
    }

    /// Whether what a person was entering into `field` was still theirs once these had moved: a
    /// reset or an import of the field ends its typing.
    #[must_use]
    pub fn still_entered(&self, field: &QualifiedName) -> bool {
        self.typing.contains(field) || self.chosen.contains(field)
    }
}

impl ViewState {
    /// The fields that have moved since this was last asked, as they now stand, and the pages an
    /// import added since; `None` where nothing has moved.
    ///
    /// A caller that keeps an edit log asks after applying an entry and drops the answer, which the
    /// entry itself says, and asks again before the next: that answer is what something else did.
    pub fn take_moved_fields(&mut self) -> Option<MovedFields> {
        let mut moved = std::mem::take(&mut self.edited.moved);
        moved.append(&mut self.imported.moved);
        moved.append(&mut self.reset.moved);
        let pages = self.pages.take_moved();
        if moved.is_empty() && pages.is_none() {
            return None;
        }
        let widgets = moved.into_iter().map(|widget| {
            let statements = Statements {
                edited: self.edited.get(&widget).cloned(),
                imported: self.imported.get(&widget).cloned(),
                reset: self.reset.contains(&widget),
            };
            (widget, statements)
        });
        Some(MovedFields {
            widgets: widgets.collect(),
            typing: self.uncommitted.keys().cloned().collect(),
            chosen: self.chosen.keys().cloned().collect(),
            pages,
        })
    }

    /// Puts the fields `moved` names where it says, over what they say now.
    pub fn move_fields(&mut self, moved: &MovedFields) {
        for (widget, statements) in &moved.widgets {
            match &statements.edited {
                Some(entry) => self.edited.insert(*widget, entry.clone()),
                None => self.edited.remove(widget),
            };
            match &statements.imported {
                Some(import) => self.imported.insert(*widget, import.clone()),
                None => self.imported.remove(widget),
            };
            if statements.reset {
                self.reset.insert(*widget);
            } else {
                self.reset.remove(widget);
            }
        }
        self.uncommitted
            .retain(|name, _| moved.typing.contains(name));
        self.chosen.retain(|name, _| moved.chosen.contains(name));
        if let Some(pages) = &moved.pages {
            self.put_pages(pages);
        }
    }
}
