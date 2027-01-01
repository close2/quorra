//! The named resource entries ISO 19005 section 6.2.2's exemption takes out of the requirements,
//! removed where the exemption withdrew a finding (ADR 3410).
//!
//! Both parts' section 6.2.2 close with the same sentence: a named resource present in a resources
//! dictionary whose name the associated content stream never references is not used for rendering
//! and is exempt from the part's requirements (part 4 keeps its object-syntax subclauses, part 2
//! under `TechNote` 0010 A010 likewise). `pdf_archive` applies it, so a finding at an object reached
//! only through such an entry is withdrawn, and ADR 3394 holds that withdrawal to be the clause's
//! reading. A validator that does not apply the exemption still fails the file, and the entry draws
//! nothing: so where the exemption withdrew a finding, the output does not carry the entry at all,
//! and the objects only it reached go with it, because the writer copies what the converted
//! document reaches. No mark moves and nothing a reader is shown is lost: a content stream that
//! never names a resource cannot draw it.
//!
//! **Only entries no content stream in the file names at all are removed**
//! ([`pdf_archive::Exempt::removable_entries`]), which is narrower than the exemption: a resources
//! dictionary one stream states and a page inherits besides is associated with the stream alone,
//! and an entry the page uses is not one to take away.
//!
//! **They are removed where something in the file fails on their account**, and that is one of three
//! things. Either the exemption withdrew a finding at what they reach, or ISO 19005-2 section 6.1.8
//! (ISO 19005-4 section 6.1.7) failed at an object only they reach: the exemption does not cover
//! that subclause, because `TechNote` 0010's A010 reads section 6.2.2's sentence as exempting such
//! a resource "from all requirements of this part of ISO 19005 except for clauses 6.1.2 to 6.1.13",
//! so a font no content stream names still has its name held to UTF-8 (ADR 8437). Or section 5.1
//! refuses a stream only they reach, whose data no filter decodes (ADR 11609). The entry draws
//! nothing either way, so its removal is the same construction, and the objects only it reached
//! leave the output with it. Where neither holds nothing is removed, and the producer's dictionary
//! stays as written.

use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::{Entry, Examination, Target};
use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};

/// The entries to remove, by the object each is written in, in the source's numbering.
#[derive(Debug, Default, Clone)]
pub(super) struct Removal {
    /// Each object's entries: the run of entries within it that leads to the category
    /// dictionary, and the resource name keyed there.
    pub(super) at: BTreeMap<ObjectId, Vec<(Vec<Entry>, Name)>>,
    /// Whether every place section 6.1.8's bound names row failed at is an object the output no
    /// longer reaches once the entries are removed: the row is then answered by the removal alone.
    pub(super) answers_bound_names: bool,
    /// The rows the removal alone answers, because every page that holds what fails them only names
    /// it (`super::fenced::Fenced::entries_left_out`, ADR 11609).
    pub(super) answers: BTreeSet<&'static str>,
}

impl Removal {
    /// Adds `more`'s entries to these, each once, and the rows they answer. Whether the bound names
    /// row is answered stays this one's.
    pub(super) fn take_in(&mut self, more: Self) {
        self.answers.extend(more.answers);
        for (object, entries) in more.at {
            let here = self.at.entry(object).or_default();
            for entry in entries {
                if !here.contains(&entry) {
                    here.push(entry);
                }
            }
        }
    }

    /// The entries, worded for the report: the resource name, and the object it was written in.
    pub(super) fn described(&self) -> Vec<String> {
        self.at
            .iter()
            .flat_map(|(object, entries)| {
                entries.iter().map(move |(through, name)| {
                    let category = through
                        .iter()
                        .rev()
                        .find_map(|entry| match entry {
                            Entry::Key(key) => Some(key.escaped()),
                            _ => None,
                        })
                        .unwrap_or_default();
                    format!(
                        "/{} in object {} {}{}",
                        name.escaped(),
                        object.number,
                        object.generation,
                        if category.is_empty() {
                            String::new()
                        } else {
                            format!(", its /{category} dictionary")
                        }
                    )
                })
            })
            .collect()
    }
}

/// The entries to remove, or `None` where nothing in `input` fails on their account (the module
/// comment's three conditions) or there is no entry it is safe to remove. `refused` are the
/// streams section 5.1 refuses.
pub(super) fn removal(
    document: &Document,
    input: &pdf_archive::Report,
    target: Target,
    refused: &BTreeSet<ObjectId>,
) -> Option<Removal> {
    let withdrew = input
        .judgements
        .iter()
        .any(|judgement| judgement.withdrawn > 0);
    let names = super::fonts::bound_name_objects(input);
    if !withdrew && names.is_none() && refused.is_empty() {
        return None;
    }
    let examination = Examination::new(document, target);
    let mut removal = Removal::default();
    for entry in examination.exempt().removable_entries(&examination) {
        removal
            .at
            .entry(entry.object)
            .or_default()
            .push((entry.through, entry.name));
    }
    if removal.at.is_empty() {
        return None;
    }
    if names.is_some() || !refused.is_empty() {
        let before = super::fonts::reached_by_the_output(document, None);
        let after = super::fonts::reached_by_the_output(document, Some(&removal));
        removal.answers_bound_names = names
            .as_ref()
            .is_some_and(|objects| objects.iter().all(|id| !after.contains(id)));
        let taken_away = names
            .iter()
            .flatten()
            .chain(refused)
            .any(|id| before.contains(id) && !after.contains(id));
        if !withdrew && !taken_away {
            return None;
        }
    } else if !withdrew {
        return None;
    }
    Some(removal)
}

/// `dict` as the output writes it at `id`: without every entry `removal` takes out of it.
pub(super) fn with_removed(removal: &Removal, id: ObjectId, dict: Dictionary) -> Dictionary {
    removal
        .at
        .get(&id)
        .into_iter()
        .flatten()
        .fold(dict, |kept, (through, name)| {
            without(&kept, through, name).unwrap_or(kept)
        })
}

/// `dict` with the entry `name` removed from the dictionary `through` leads to inside it, or
/// `None` where `through` leads nowhere or the entry is not there.
pub(super) fn without(dict: &Dictionary, through: &[Entry], name: &Name) -> Option<Dictionary> {
    let Some((first, rest)) = through.split_first() else {
        dict.get_by_name(name)?;
        let mut kept = Dictionary::new();
        for (key, value) in dict.iter().filter(|(key, _)| *key != name) {
            kept.insert(key.clone(), value.clone());
        }
        return Some(kept);
    };
    let Entry::Key(key) = first else {
        return None;
    };
    let inner = within(dict.get_by_name(key)?, rest, name)?;
    let mut out = dict.clone();
    out.insert(key.clone(), inner);
    Some(out)
}

/// The same for a value inside a dictionary: a dictionary or an array the run passes through.
fn within(value: &Object, through: &[Entry], name: &Name) -> Option<Object> {
    match value {
        Object::Dictionary(dict) => without(dict, through, name).map(Object::Dictionary),
        Object::Array(items) => {
            let (Entry::Index(at), rest) = through.split_first()? else {
                return None;
            };
            let inner = within(items.get(*at)?, rest, name)?;
            let mut out = items.to_vec();
            *out.get_mut(*at)? = inner;
            Some(Object::Array(out.into()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use pdf_archive::Entry;
    use pdf_syntax::{Dictionary, Name, Object};

    use super::without;

    fn named(bytes: &[u8]) -> Name {
        Name::new(bytes)
    }

    /// A page's direct `/Resources /Properties` dictionary loses the one entry and keeps the rest.
    #[test]
    fn the_entry_is_removed_where_the_run_leads_and_nothing_else_moves() {
        let mut properties = Dictionary::new();
        properties.insert(named(b"MC0"), Object::Integer(1));
        properties.insert(named(b"MC1"), Object::Integer(2));
        let mut resources = Dictionary::new();
        resources.insert(named(b"Properties"), Object::Dictionary(properties));
        let mut page = Dictionary::new();
        page.insert(named(b"Resources"), Object::Dictionary(resources));
        let through = [
            Entry::Key(named(b"Resources")),
            Entry::Key(named(b"Properties")),
        ];
        let out = without(&page, &through, &named(b"MC0")).expect("the entry is there");
        let Some(Object::Dictionary(resources)) = out.get("Resources") else {
            panic!("resources kept");
        };
        let Some(Object::Dictionary(properties)) = resources.get("Properties") else {
            panic!("properties kept");
        };
        assert!(properties.get("MC0").is_none());
        assert_eq!(properties.get("MC1"), Some(&Object::Integer(2)));
        assert!(
            without(&page, &through, &named(b"MC9")).is_none(),
            "nothing to remove"
        );
    }
}
