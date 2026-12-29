//! Table 354's root entries and Table 353's mark information, reconciled across the sources
//! (the module comment of [`super`] gives the three namespaces' rules).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object};

use super::{Carry, Host, LIST_VALUED};
use crate::{Refusal, Warning};

impl Carry {
    /// Table 354's map- and list-valued entries for one source, reconciled into the merged root.
    ///
    /// Nothing here refuses: the two maps' collisions are renamed by the module comment's first
    /// two rules, and only `/IDTree`'s is a refusal — which [`Carry::check_ids`] raises once the
    /// whole hierarchy is decided, so that it names both sources rather than whichever was second.
    pub(super) fn read_root(
        &mut self,
        host: &mut dyn Host,
        at: usize,
        root: &Dictionary,
        warnings: &mut Vec<Warning>,
        source_of: &dyn Fn(usize) -> usize,
    ) {
        self.read_role_map(host, at, root, warnings, source_of);
        self.read_class_map(host, at, root, warnings, source_of);

        for entry in LIST_VALUED {
            let items = {
                let Some(document) = host.source(at) else {
                    return;
                };
                let Some(Object::Array(items)) = root.get(entry).map(|v| document.resolve(v))
                else {
                    continue;
                };
                items
            };
            let carried: Vec<Object> = items
                .iter()
                .map(|item| host.carry_value(at, item))
                .collect();
            self.lists.entry(entry).or_default().extend(carried);
        }

        // §14.7.5.4 makes `/ParentTreeNextKey` "an integer value greater than any that is
        // currently in use as a key in the structural parent tree" — a statement about the file
        // that holds the tree, so the output states its own rather than any source's.
        if root.get("ParentTreeNextKey").is_some() {
            warnings.push(Warning {
                source: source_of(at),
                page: None,
                detail: "§14.7.5.4: this source's /ParentTreeNextKey is not carried; the entry \
                         names a key in the parent tree of the file that states it, and the \
                         output states its own"
                    .to_owned(),
            });
        }
    }

    /// Table 354's `/IDTree`, and the collision Table 355 forbids.
    ///
    /// # Errors
    ///
    /// [`Refusal::StructureConflict`] where two kept elements state one `/ID`.
    pub(super) fn check_ids(
        &mut self,
        host: &mut dyn Host,
        source_of: &dyn Fn(usize) -> usize,
    ) -> Result<(), Refusal> {
        let mut collisions: Vec<String> = Vec::new();
        // One `/ID` may be stated by two elements of one source — the clause binds the document
        // that already held both, and carrying what the producer wrote is RFC 0002 section 11.1's
        // premise, which is ADR 0821 section 2's distinction. What cannot be written is one `/ID`
        // stated by two *different* sources, because the derived hierarchy holds both elements.
        for element in &self.elements {
            let Some(document) = host.source(element.at) else {
                continue;
            };
            let Some(Object::String(bytes)) = document.get_key_of(element.source, "ID") else {
                continue;
            };
            let Some((first, _)) = self.ids.get(bytes.as_ref()) else {
                continue;
            };
            if *first != element.at {
                collisions.push(format!(
                    "/ID {} (sources {} and {})",
                    String::from_utf8_lossy(&bytes).escape_debug(),
                    source_of(*first),
                    source_of(element.at)
                ));
            }
        }
        collisions.sort();
        collisions.dedup();
        if collisions.is_empty() {
            return Ok(());
        }
        Err(Refusal::StructureConflict {
            clause: "Table 355 makes a structure element's /ID \"unique among all elements in \
                     the document's structure hierarchy\", and the derived document is one \
                     hierarchy",
            keys: collisions.join("; "),
        })
    }

    /// Table 353's flags, read off every contributing document.
    ///
    /// §14.7.1's mark information dictionary, whose `/Marked` row reads:
    ///
    /// > A flag indicating whether the document conforms to tagged PDF conventions
    ///
    /// A document some of whose pages came out of a source that stated no structure does not
    /// conform to them, whatever its other sources said, so `/Marked` is a conjunction. The other
    /// two flags state that something is *present*, so they are unions.
    pub(super) fn read_mark_info(&mut self, host: &mut dyn Host, contributing: &[usize]) {
        for at in contributing {
            // Each flag is resolved as the dictionary is: §7.3.10 makes an indirect reference
            // equivalent to the object it names, and `/Marked 42 0 R` naming `true` is a document
            // that conforms to tagged PDF conventions all the same.
            let flags: Option<(bool, bool, bool)> = host.source(*at).and_then(|document| {
                let catalog = document.catalog().ok()?;
                let Some(Object::Dictionary(dict)) =
                    catalog.get("MarkInfo").map(|v| document.resolve(v))
                else {
                    return None;
                };
                let flag = |key: &str| {
                    matches!(
                        dict.get(key).map(|value| document.resolve(value)),
                        Some(Object::Boolean(true))
                    )
                };
                Some((flag("Marked"), flag("UserProperties"), flag("Suspects")))
            });
            let (marked, user_properties, suspects) = flags.unwrap_or_default();
            if !marked {
                self.marked = false;
            }
            self.user_properties |= user_properties;
            self.suspects |= suspects;
        }
    }
}

impl Carry {
    /// Table 354's `/RoleMap` for one source, merged into the output's: a key the output already
    /// maps to something else is renamed for this source, and every name this source states for
    /// it follows (ADR 7864).
    ///
    /// §14.7.3: "\[a] structure type shall always be mapped to its corresponding name in the role
    /// map, if there is one". Keeping the first source's mapping for both would map this source's
    /// type to a name its producer never gave it. The rename is safe for the reason the class
    /// map's is: in the default namespace the only things that name a structure type are an
    /// element's `/S` and the role map's own keys and values, so the set of names to rewrite is
    /// closed. A key is renamed where its mapping, read through the renames already made, differs
    /// from the output's, and each rename asks the keys whose value names the renamed type again:
    /// they map to something else now too.
    fn read_role_map(
        &mut self,
        host: &mut dyn Host,
        at: usize,
        root: &Dictionary,
        warnings: &mut Vec<Warning>,
        source_of: &dyn Fn(usize) -> usize,
    ) {
        let pairs = {
            let Some(document) = host.source(at) else {
                return;
            };
            let Some(Object::Dictionary(dict)) = root.get("RoleMap").map(|v| document.resolve(v))
            else {
                return;
            };
            let named = self
                .pruned
                .contains(&at)
                .then(|| self.classes_named(document, at));
            dict.iter()
                .filter(|(key, _)| {
                    named
                        .as_ref()
                        .is_none_or(|named| named.contains(key.as_bytes()))
                })
                .map(|(key, value)| (key.as_bytes().to_vec(), document.resolve(value)))
                .collect::<Vec<(Vec<u8>, Object)>>()
        };
        let renames = types_to_rename(&self.role_map, &pairs);
        for (key, value) in pairs {
            let value = renamed_value(&value, &renames);
            let key = renames.get(&key).cloned().unwrap_or(key);
            if self.role_map.contains_key(&key) {
                // The same name mapped the same way: the entry is carried once.
                continue;
            }
            let carried = host.carry_value(at, &value);
            self.role_map.insert(key, carried);
        }
        for (from, to) in &renames {
            warnings.push(Warning {
                source: source_of(at),
                page: None,
                detail: format!(
                    "§14.7.3: /RoleMap already maps /{} to another type, so this source's \
                     became /{}; every carried element of this source whose /S named it was \
                     rewritten to match",
                    String::from_utf8_lossy(from).escape_debug(),
                    String::from_utf8_lossy(to).escape_debug()
                ),
            });
        }
        if !renames.is_empty() {
            self.role_renames.insert(at, renames);
        }
    }
}

/// The types of `pairs`, one source's role map, that `held`, the output's, maps to something else,
/// each with the free name it takes; and every type mapped to one of those, since the output's
/// type of that name keeps the old one.
///
/// A key is asked again only when the type its value names was renamed, so a map costs its length
/// however long a chain of types it states.
fn types_to_rename(
    held: &BTreeMap<Vec<u8>, Object>,
    pairs: &[(Vec<u8>, Object)],
) -> BTreeMap<Vec<u8>, Vec<u8>> {
    let mut renames: BTreeMap<Vec<u8>, Vec<u8>> = BTreeMap::new();
    let mut taken: BTreeSet<Vec<u8>> = held.keys().cloned().collect();
    taken.extend(pairs.iter().map(|(key, _)| key.clone()));
    let mut mapped_to: BTreeMap<&[u8], Vec<usize>> = BTreeMap::new();
    for (index, (_, value)) in pairs.iter().enumerate() {
        if let Some(name) = value.as_name() {
            mapped_to.entry(name.as_bytes()).or_default().push(index);
        }
    }
    let mut asked: VecDeque<usize> = (0..pairs.len()).collect();
    while let Some((key, value)) = asked.pop_front().and_then(|index| pairs.get(index)) {
        #[cfg(test)]
        tests::ASKED.with(|count| count.set(count.get().saturating_add(1)));
        let differs = !renames.contains_key(key)
            && held
                .get(key)
                .is_some_and(|held| *held != renamed_value(value, &renames));
        if differs {
            let fresh = crate::merge::free_key(key, &taken);
            taken.insert(fresh.clone());
            renames.insert(key.clone(), fresh);
            asked.extend(mapped_to.get(key.as_slice()).into_iter().flatten());
        }
    }
    renames
}

/// A role map value with the renamed types it names rewritten: §14.7.3 makes each value a single
/// name, the type the key's type is mapped to.
fn renamed_value(value: &Object, renames: &BTreeMap<Vec<u8>, Vec<u8>>) -> Object {
    value
        .as_name()
        .and_then(|name| renames.get(name.as_bytes()))
        .map_or_else(|| value.clone(), |to| Object::Name(Name::new(&to[..])))
}

impl Carry {
    /// The classes the elements kept of one source name in Table 355's `/C`: a name, or an array
    /// of names and revision numbers.
    fn classes_named(&self, document: &Document, at: usize) -> BTreeSet<Vec<u8>> {
        let mut named = BTreeSet::new();
        for element in self.elements.iter().filter(|element| element.at == at) {
            let Object::Dictionary(dict) = document.value_of(element.source) else {
                continue;
            };
            let stated = document.get_key(&dict, "C");
            let items = stated.as_array().unwrap_or(std::slice::from_ref(&stated));
            for item in items {
                if let Object::Name(name) = document.resolve(item) {
                    named.insert(name.as_bytes().to_vec());
                }
            }
        }
        named
    }

    /// Table 354's `/ClassMap` for one source, merged into the output's: the module comment's
    /// second rule.
    ///
    /// Where some of the source's elements were dropped, the classes that cross are the ones a
    /// kept element names. §14.7.6.2 has a class do nothing until an element's `/C` names it, and
    /// it may hold anything: a class of ISO 32000-2's own tree names a font with its program, so
    /// every one-page piece of it carried ten fonts no page of it draws with (ADR 11059).
    fn read_class_map(
        &mut self,
        host: &mut dyn Host,
        at: usize,
        root: &Dictionary,
        warnings: &mut Vec<Warning>,
        source_of: &dyn Fn(usize) -> usize,
    ) {
        let pairs = {
            let Some(document) = host.source(at) else {
                return;
            };
            let Some(Object::Dictionary(dict)) = root.get("ClassMap").map(|v| document.resolve(v))
            else {
                return;
            };
            let named = self
                .pruned
                .contains(&at)
                .then(|| self.classes_named(document, at));
            dict.iter()
                .filter(|(key, _)| {
                    named
                        .as_ref()
                        .is_none_or(|named| named.contains(key.as_bytes()))
                })
                .map(|(key, value)| (key.as_bytes().to_vec(), document.resolve(value)))
                .collect::<Vec<(Vec<u8>, Object)>>()
        };
        let mut taken: BTreeSet<Vec<u8>> = self.class_map.keys().cloned().collect();
        taken.extend(pairs.iter().map(|(key, _)| key.clone()));
        for (key, value) in pairs {
            // §14.7.6.2 attaches a class's attributes to the element that names it, so a
            // class two sources define differently is renamed rather than merged, and every
            // carried element's `/C` follows the rename. The two are compared as the output has
            // them: an attribute may be a reference, and one number names another object in each
            // source.
            let carried = host.carry_value(at, &value);
            if self
                .class_map
                .get(&key)
                .is_some_and(|held| *held == carried)
            {
                continue;
            }
            if self.class_map.contains_key(&key) {
                let renamed = crate::merge::free_key(&key, &taken);
                taken.insert(renamed.clone());
                warnings.push(Warning {
                    source: source_of(at),
                    page: None,
                    detail: format!(
                        "§14.7.6.2: the attribute class /{} is already this document's with \
                         other attributes, so this source's became /{}; every carried \
                         element's /C was rewritten to match",
                        String::from_utf8_lossy(&key).escape_debug(),
                        String::from_utf8_lossy(&renamed).escape_debug()
                    ),
                });
                self.class_renames
                    .entry(at)
                    .or_default()
                    .insert(key, renamed.clone());
                self.class_map.insert(renamed, carried);
            } else {
                self.class_map.insert(key, carried);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pdf_syntax::object::{Name, Object};

    use super::types_to_rename;

    thread_local! {
        /// How many keys this thread has compared with the output's.
        pub(super) static ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    /// §14.7.3 maps each type to the next, and only the last of a chain differs between the two
    /// maps: every type of the chain is renamed, since each is mapped to one that was, and each is
    /// asked about twice at most.
    #[test]
    fn a_chain_of_types_is_renamed_at_the_cost_of_its_length() {
        const TYPES: usize = 2_000;
        let chain = |last: &str| -> Vec<(Vec<u8>, Object)> {
            (0..TYPES)
                .map(|at| {
                    let next = if at + 1 == TYPES {
                        last.to_owned()
                    } else {
                        format!("T{:05}", at + 1)
                    };
                    (
                        format!("T{at:05}").into_bytes(),
                        Object::Name(Name::new(next.as_bytes())),
                    )
                })
                .collect()
        };
        let held: BTreeMap<Vec<u8>, Object> = chain("P").into_iter().collect();
        assert!(types_to_rename(&held, &chain("P")).is_empty());
        ASKED.with(|count| count.set(0));
        let renames = types_to_rename(&held, &chain("H1"));
        assert_eq!(renames.len(), TYPES);
        assert_eq!(
            renames.get(&b"T00000"[..]),
            Some(&b"T00000 (2)".to_vec()),
            "the first of the chain is mapped to a renamed type too"
        );
        assert!(ASKED.with(std::cell::Cell::get) <= 2 * TYPES);
    }
}
