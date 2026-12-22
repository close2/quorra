//! Which form field each changed object belongs to, for ISO 32000-2 §12.8.2.4's transform.
//!
//! The transform names fields and an update changes objects. A field's value and its appearance
//! are the field wherever the file keeps them: `/V`, `/AP` and what an appearance draws with may
//! each be an indirect object, changed without the field dictionary being touched. So the fields
//! are walked first, and the objects each leads to are then followed back to it.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use super::same_value;

/// How many fields and widgets of one revision's interactive form are walked.
///
/// §12.7.3 states no bound — "\[a] PDF document may contain any number of fields appearing on any
/// combination of pages" — so the population comes out of the file (trap 38). A larger form is
/// read as far as this and [`Form::cut`] says so, after which no change is said to be outside
/// what the transform locks.
const MAX_FORM_FIELDS: usize = 8192;

/// How deep §12.7.4.1's `/Kids` hierarchy is walked building the fields' names.
///
/// A guard on the call stack rather than a reading of the clause, which says "\[a]n interactive
/// PDF processor shall not limit the range of inheritance for field dictionaries". A deeper field
/// is a cut, said as [`MAX_FORM_FIELDS`]'s is.
const MAX_FORM_DEPTH: usize = 32;

/// Table 226's inheritable entries, and Table 228's and Table 232's: what a field takes from the
/// field above it where it states none of its own.
pub(super) const INHERITED: [&str; 8] = ["FT", "Ff", "V", "DV", "DA", "Q", "MaxLen", "Opt"];

/// One field, or a widget of one, as one revision states it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Field {
    /// §12.7.4.2's fully qualified name, "formed by appending the child field's partial name to
    /// the parent's fully qualified name, separated by a PERIOD (2Eh)"; `None` where no chain of
    /// `/T` entries names it.
    pub(super) name: Option<String>,
    /// The field objects it sits under, itself first and then each ancestor.
    ///
    /// Table 256's `/Data` may name a field rather than the whole form, and this is what says
    /// whether a given object is inside what it named.
    pub(super) under: Vec<u32>,
    /// The dictionary, where the file wrote it inside its parent's array rather than as the
    /// indirect object §12.7.4.1 asks for.
    direct: Option<Dictionary>,
}

/// The fields of both states of a document, and the changed objects that belong to them.
#[derive(Debug, Default)]
pub(super) struct Form {
    /// Every field walked, the current state's first and the signed one's after it.
    fields: Vec<Field>,
    /// Which of [`Self::fields`] an object is, or belongs to.
    of: BTreeMap<u32, BTreeSet<usize>>,
    /// Fields of the signed revision the current one no longer holds, or no longer shows, by
    /// object number; 0 stands for one that was no object.
    pub(super) lost: BTreeMap<u32, BTreeSet<usize>>,
    /// Whether either state's form holds more than was walked.
    pub(super) cut: bool,
}

impl Form {
    /// The form of `signed` and of `current`, `changed` being the objects to be placed in it and
    /// `unplaced` the annotations a page of the signed revision named and no longer does.
    pub(super) fn of(
        signed: &Document,
        current: &Document,
        changed: &BTreeSet<u32>,
        unplaced: &BTreeSet<u32>,
    ) -> Self {
        let mut form = Self::default();
        let now = form.walk(current);
        let then = form.walk(signed);
        let first_signed = form.fields.len().saturating_sub(then.fields);
        for index in first_signed..form.fields.len() {
            let Some(field) = form.fields.get(index) else {
                continue;
            };
            let number = field
                .under
                .first()
                .copied()
                .filter(|_| field.direct.is_none());
            let (number, lost) = match number {
                Some(number) => (
                    number,
                    !now.numbers.contains(&number) || unplaced.contains(&number),
                ),
                None => (
                    0,
                    !form.fields.iter().take(first_signed).any(|other| {
                        other.name == field.name
                            && same_dictionary(other.direct.as_ref(), field.direct.as_ref())
                    }),
                ),
            };
            if lost {
                form.lost.entry(number).or_default().insert(index);
            }
        }
        let loose: BTreeSet<u32> = changed
            .iter()
            .copied()
            .filter(|number| !form.of.contains_key(number))
            .collect();
        if !loose.is_empty() {
            form.attribute(current, &now.numbers, &loose);
            form.attribute(signed, &then.numbers, &loose);
        }
        form
    }

    /// The fields `number` is, or belongs to.
    pub(super) fn owners(&self, number: u32) -> impl Iterator<Item = &Field> {
        self.of
            .get(&number)
            .into_iter()
            .chain(self.lost.get(&number))
            .flatten()
            .filter_map(|&index| self.fields.get(index))
    }

    /// The fields `number` is an ancestor of, or is.
    pub(super) fn beneath(&self, number: u32) -> impl Iterator<Item = &Field> {
        self.fields
            .iter()
            .filter(move |field| field.under.contains(&number))
    }

    /// Whether `number` is a field in either state of the form.
    pub(super) fn names_a_field(&self, number: u32) -> bool {
        self.of.get(&number).is_some_and(|fields| {
            fields
                .iter()
                .filter_map(|&index| self.fields.get(index))
                .any(|field| field.direct.is_none() && field.under.first() == Some(&number))
        })
    }

    /// Walks `document`'s `/Fields`, adding what it finds.
    fn walk(&mut self, document: &Document) -> Walked {
        let mut walked = Walked::default();
        let Ok(catalog) = document.catalog() else {
            return walked;
        };
        let form = document.get_key(&catalog, "AcroForm");
        let Some(form) = form.as_dict() else {
            return walked;
        };
        let fields = document.get_key(form, "Fields");
        for field in fields.as_array().unwrap_or_default() {
            self.field(document, field, None, &[], &mut walked, 0);
        }
        walked
    }

    /// One level of [`Self::walk`].
    ///
    /// §12.7.4.2 decides the two cases that are not a simple append. A field with no parent takes
    /// its own partial name — "\[f]or a field with no parent, the partial and fully qualified
    /// names are the same" — and one with no `/T` at all is not a field but its parent's widget:
    ///
    /// > A field dictionary that does not have a partial field name ( T entry) of its own shall
    /// > not be considered a field but simply a Widget annotation.
    ///
    /// so such an object carries the parent's name rather than none, which is what makes a
    /// widget's change a change to the field a `/Fields` array can have named.
    fn field(
        &mut self,
        document: &Document,
        field: &Object,
        inherited: Option<&str>,
        ancestry: &[u32],
        walked: &mut Walked,
        depth: usize,
    ) {
        let id = field.as_reference();
        if id.is_some_and(|id| walked.seen.contains(&id)) {
            return;
        }
        if depth > MAX_FORM_DEPTH || walked.fields >= MAX_FORM_FIELDS {
            self.cut = true;
            return;
        }
        let resolved = document.resolve(field);
        let Some(dict) = resolved.as_dict() else {
            return;
        };
        let partial = match document.get_key(dict, "T") {
            Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
            _ => None,
        };
        let name = match (inherited, partial) {
            (Some(prefix), Some(partial)) => Some(format!("{prefix}.{partial}")),
            (None, Some(partial)) => Some(partial),
            (Some(prefix), None) => Some(prefix.to_owned()),
            (None, None) => None,
        };
        let mut under = Vec::with_capacity(ancestry.len().saturating_add(1));
        under.extend(id.map(|id| id.number));
        under.extend_from_slice(ancestry);
        let index = self.fields.len();
        if let Some(id) = id {
            walked.seen.insert(id);
            walked.numbers.insert(id.number);
            self.of.entry(id.number).or_default().insert(index);
        }
        walked.fields = walked.fields.saturating_add(1);
        self.fields.push(Field {
            name: name.clone(),
            under: under.clone(),
            direct: id.is_none().then(|| dict.clone()),
        });
        let below = document.get_key(dict, "Kids");
        for kid in below.as_array().unwrap_or_default() {
            self.field(
                document,
                kid,
                name.as_deref(),
                &under,
                walked,
                depth.saturating_add(1),
            );
        }
    }

    /// Places each object of `loose` under the fields of `document` that lead to it.
    ///
    /// Each object is read once however many fields share it, and the references are then followed
    /// backwards from the changed ones, so a form whose fields all draw with one font costs that
    /// font once.
    fn attribute(&mut self, document: &Document, fields: &BTreeSet<u32>, loose: &BTreeSet<u32>) {
        let mut named_by: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut entered: BTreeSet<Led> = BTreeSet::new();
        let mut waiting: Vec<Led> = fields
            .iter()
            .map(|&number| Led {
                to: number,
                drawn: false,
            })
            .collect();
        while let Some(at) = waiting.pop() {
            let mut names = Vec::new();
            leads_to(
                &document.get(document.defined_id(at.to)),
                at.drawn,
                &mut names,
            );
            for next in names {
                if fields.contains(&next.to) {
                    continue;
                }
                named_by.entry(next.to).or_default().push(at.to);
                if entered.insert(next) {
                    waiting.push(next);
                }
            }
        }
        for &number in loose {
            let mut back = vec![number];
            let mut passed = BTreeSet::from([number]);
            while let Some(at) = back.pop() {
                for &from in named_by.get(&at).into_iter().flatten() {
                    if !passed.insert(from) {
                        continue;
                    }
                    if fields.contains(&from) {
                        let owners = self.of.get(&from).cloned().unwrap_or_default();
                        self.of.entry(number).or_default().extend(owners);
                    } else {
                        back.push(from);
                    }
                }
            }
        }
    }
}

/// What one state's walk entered.
#[derive(Debug, Default)]
struct Walked {
    /// The field objects entered, so that a tree naming one twice enters it once.
    seen: BTreeSet<ObjectId>,
    /// Their numbers.
    numbers: BTreeSet<u32>,
    /// How many fields and widgets, direct ones included.
    fields: usize,
}

/// Whether two directly written fields say the same.
fn same_dictionary(one: Option<&Dictionary>, other: Option<&Dictionary>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => same_value(
            Some(&Object::Dictionary(one.clone())),
            Some(&Object::Dictionary(other.clone())),
        ),
        _ => false,
    }
}

/// One reference a field's parts hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Led {
    /// The object it names.
    to: u32,
    /// Whether it is part of an appearance, whose keys are names the file chose.
    drawn: bool,
}

/// What a field, or a part of one, refers to.
///
/// Not followed outside an appearance are the entries that name another part of the document
/// rather than a part of the field: the field and page above it, its kids, which are walked as
/// fields, what its actions act on, and Table 256's `/Data`, which from a signature field's value
/// leads to the whole document. In an appearance the same letters are resource and state names,
/// and all of them are followed.
fn leads_to(object: &Object, drawn: bool, out: &mut Vec<Led>) {
    match object {
        Object::Reference(id) => out.push(Led {
            to: id.number,
            drawn,
        }),
        Object::Array(items) => items.iter().for_each(|item| leads_to(item, drawn, out)),
        Object::Dictionary(dict) => {
            for (key, value) in dict.iter() {
                match key.as_bytes() {
                    b"Parent" | b"P" | b"Kids" | b"A" | b"AA" | b"Dest" | b"Popup" | b"IRT"
                    | b"Data" | b"Pg"
                        if !drawn => {}
                    b"AP" => leads_to(value, true, out),
                    _ => leads_to(value, drawn, out),
                }
            }
        }
        Object::Stream(stream) => stream
            .dict
            .iter()
            .for_each(|(_, value)| leads_to(value, true, out)),
        _ => {}
    }
}
