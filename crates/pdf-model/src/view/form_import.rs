//! One import's dealings with the document's form (ISO 32000-2 §12.7.8.3.2): the fields matched to
//! widgets under one allowance, and what the file states of a field above others held back from a
//! field that states its own.
//!
//! An FDF file states fields in two places, its catalog's `/Fields` and a template's. Both are
//! matched through one [`FormImport`], so what the two may hold together is one figure
//! (`crate::forms_data::Matching`, ADR 9863) and each sees what the other already stated.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Document, ObjectId};

use crate::forms_data::{Import, Matched, Matching};

use super::fields::{field_name_of, has_no_value, named_field};
use super::{FieldTable, Imported};

/// Where one inheritable entry a widget shows was stated, in partial names above the widget's own
/// field, 0 being the field itself.
///
/// The question it answers is §12.7.4.1's: "if they are not explicitly specified for a given field,
/// their values are taken from those of its parent in the field hierarchy". A value typed, set by
/// a script or imported is a specification as much as the document's dictionary is (ADR 9861).
#[derive(Debug, Clone, Copy, Default)]
pub(super) enum Stated {
    /// Here, before this import.
    Before(usize),
    /// By this import.
    Now(usize),
    /// Nowhere: a reset removed the value and left the field to inherit.
    Nowhere,
    /// Where the document's dictionaries say; the view has stated nothing over them.
    #[default]
    InTheDocument,
}

impl Stated {
    /// Whether a statement `above` partial names above the widget's own field reaches the widget,
    /// `inherited` answering for the document.
    fn yields_to(self, above: usize, inherited: impl FnOnce() -> bool) -> bool {
        // A field's own dictionary replaces the field's entry whoever stated it before.
        above == 0
            || match self {
                Self::Before(nearer) | Self::Now(nearer) => above <= nearer,
                Self::Nowhere => true,
                Self::InTheDocument => inherited(),
            }
    }
}

/// Where the two entries Table 226 lets a field inherit were stated for one widget.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Standing {
    /// `/V`, whatever a person or a script wrote over it.
    pub(super) value: Stated,
    /// Whether a person or a script wrote a value over it, which is the field's own.
    pub(super) written_over: bool,
    /// `/Ff`.
    pub(super) flags: Stated,
}

/// One statement of the file that reaches a widget.
pub(super) struct Taken {
    /// The widget.
    pub(super) widget: ObjectId,
    /// What it takes.
    pub(super) import: Import,
    /// Whether a value written over the field stands over the import's: the import's is kept under
    /// it, and is what the field shows if that writing is undone.
    pub(super) under: bool,
}

/// One import into one form.
pub(super) struct FormImport<'t> {
    /// The document's §12.7.4.2 name table.
    table: &'t FieldTable,
    /// The widgets of each widget's own field, read once for every list of the import.
    siblings: BTreeMap<ObjectId, &'t [ObjectId]>,
    /// What the import's pairs may still hold.
    held: &'t mut Matching,
    /// Where each widget's entries were stated, as this import has left them.
    standing: BTreeMap<ObjectId, Standing>,
    /// The widgets whose value, stated here before, a value of a field above did not reach.
    kept: BTreeSet<ObjectId>,
    /// How many of the pages an import added hold a copy of each widget, of this document's own
    /// templates.
    copied: BTreeMap<ObjectId, usize>,
}

impl<'t> FormImport<'t> {
    /// An import into the form `table` names, holding no more than what is left of `held`.
    pub(super) fn new(table: &'t FieldTable, held: &'t mut Matching) -> Self {
        let siblings = table
            .values()
            .flat_map(|widgets| {
                widgets
                    .iter()
                    .map(move |widget| (*widget, widgets.as_slice()))
            })
            .collect();
        Self {
            table,
            siblings,
            held,
            standing: BTreeMap::new(),
            kept: BTreeSet::new(),
            copied: BTreeMap::new(),
        }
    }

    /// Counts one more page a save makes copies of `annotations` for.
    pub(super) fn copy(&mut self, annotations: impl IntoIterator<Item = ObjectId>) {
        for annotation in annotations {
            let pages = self.copied.entry(annotation).or_default();
            *pages = pages.saturating_add(1);
        }
    }

    /// Whether a save may write `taken`, which is then charged: each import in the widget that
    /// takes it and in every copy of that widget (ADR 10226).
    ///
    /// All of the list or none of it, as [`crate::forms_data::match_to_document`] refuses one:
    /// half a form's values is no statement the file made. `outcome` says that it was refused.
    pub(super) fn may_write(
        &mut self,
        document: &Document,
        taken: &[Taken],
        outcome: &mut Imported,
    ) -> bool {
        for Taken { widget, import, .. } in taken {
            // not a repair: a widget no added page has a copy of is written where it is alone.
            let copies = self.copied.get(widget).copied().unwrap_or(0);
            let bytes = import
                .written_length()
                .saturating_mul(copies.saturating_add(1));
            if self.held.copies().write_bytes(document, bytes).is_none() {
                outcome.refused.push(
                    "the field values were not imported: written into each widget that shows \
                     them they would pass this reader's allowance for what one import adds to \
                     the saved file"
                        .to_owned(),
                );
                return false;
            }
        }
        true
    }

    /// The form's name table.
    pub(super) const fn table(&self) -> &'t FieldTable {
        self.table
    }

    /// The import's allowance, for a second form of it: the copies a renaming template brings.
    pub(super) const fn held(&mut self) -> &mut Matching {
        self.held
    }

    /// The widgets of `widget`'s own field, none for a widget the table does not hold.
    pub(super) fn siblings(&self, widget: ObjectId) -> &'t [ObjectId] {
        // not a repair: a widget of no field names no siblings to map an `/Opt` position onto.
        self.siblings.get(&widget).copied().unwrap_or_default()
    }

    /// The file's own `/Fields` and its embedded files' matched to the form; what matched nothing
    /// and what no field can take is said on `outcome`.
    pub(super) fn match_file(
        &mut self,
        data: &crate::forms_data::FormsData,
        outcome: &mut Imported,
    ) -> Vec<(ObjectId, Import)> {
        said(
            crate::forms_data::match_to_document(data, self.table, self.held),
            outcome,
        )
    }

    /// One template's Table 252 `/Fields`, likewise.
    pub(super) fn match_list(
        &mut self,
        fields: &[crate::forms_data::FdfField],
        outcome: &mut Imported,
    ) -> Vec<(ObjectId, Import)> {
        said(
            crate::forms_data::match_fields(fields, self.table, self.held),
            outcome,
        )
    }

    /// `matched` without what does not reach its widget: a `/V` or `/Ff` stated of a field above
    /// the widget's own, where the field or one between already states that entry. A value written
    /// over the field stands in the same way, and the file's is taken under it.
    ///
    /// `before` answers where the entries stood when the import began, and is asked once a widget.
    /// In the order of the file: a later statement as near as an earlier one, or nearer, replaces
    /// it, and one from further above does not.
    ///
    /// A value stated of a field that has none of its own to give is left out, whether it is a text
    /// or the null that would remove the entry, and `outcome` says which field kept what it holds
    /// ([`has_no_value`]).
    pub(super) fn taken(
        &mut self,
        document: &Document,
        matched: Vec<(ObjectId, Import)>,
        outcome: &mut Imported,
        before: impl Fn(ObjectId) -> Standing,
    ) -> Vec<Taken> {
        let inherits = crate::forms_data::inherits;
        let mut taken = Vec::with_capacity(matched.len());
        for (widget, mut import) in matched {
            if import.value.is_some()
                && let Some(why) = has_no_value(document, widget)
            {
                import.value = None;
                import.rich_value = None;
                let sentence = format!(
                    "{} keeps what it holds, and the value the file states for it is not \
                     imported: {why}",
                    field_name_of(document, widget)
                );
                if !outcome.refused.contains(&sentence) {
                    outcome.refused.push(sentence);
                }
                if Import::written_alike(Some(&import), None, false) {
                    continue;
                }
            }
            let above = import.above;
            let offered = above.value > 0 || above.flags > 0;
            let stands = self
                .standing
                .entry(widget)
                .or_insert_with(|| before(widget));
            let mut under = false;
            if import.value.is_some() {
                // A dictionary of the field itself replaces what was written over it too.
                stands.written_over &= above.value > 0;
                under = stands.written_over;
                if stands
                    .value
                    .yields_to(above.value, || inherits(document, widget, "V", above.value))
                {
                    stands.value = Stated::Now(above.value);
                    self.kept.remove(&widget);
                } else {
                    import.value = None;
                    if matches!(stands.value, Stated::Before(_)) {
                        self.kept.insert(widget);
                    }
                }
                if under {
                    self.kept.insert(widget);
                }
            }
            if !import.field_flags.is_unchanged() {
                let reaches = stands.flags.yields_to(above.flags, || {
                    inherits(document, widget, "Ff", above.flags)
                });
                if reaches {
                    stands.flags = Stated::Now(above.flags);
                } else {
                    import.field_flags = crate::forms_data::FlagChange::Unchanged;
                }
            }
            // An offer states these two entries alone, and one that lost both states nothing.
            if !offered || import.value.is_some() || !import.field_flags.is_unchanged() {
                taken.push(Taken {
                    widget,
                    import,
                    under,
                });
            }
        }
        taken
    }

    /// Names on `outcome` the fields that kept a value given here where the file states one of a
    /// field above them, which would otherwise be a value the file states and nobody sees.
    pub(super) fn say_what_stands(&self, document: &Document, outcome: &mut Imported) {
        let Some(first) = self.kept.first() else {
            return;
        };
        let fields: BTreeSet<ObjectId> = self
            .kept
            .iter()
            .map(|widget| named_field(document, *widget))
            .collect();
        outcome.refused.push(format!(
            "{} field(s), {} among them, keep the value given here: the file states a value of a \
             field above them and none of them",
            fields.len(),
            field_name_of(document, *first)
        ));
    }
}

/// The pairs of `matched`, everything else it answers put on `outcome`.
fn said(matched: Matched, outcome: &mut Imported) -> Vec<(ObjectId, Import)> {
    let Matched {
        pairs,
        unmatched,
        refused,
        cut,
    } = matched;
    outcome.unmatched.extend(unmatched);
    outcome.refused.extend(refused);
    if let Some(cut) = cut {
        outcome.refused.push(format!(
            "the field values were not imported: matched to this document's widgets they would \
             hold {} bytes, past the {} an import may ({})",
            cut.spent, cut.limit, cut.bound.name
        ));
    }
    pairs
}
