//! Which signatures each state of a document holds, so that applying one, taking one away and
//! drawing an empty field are told apart (ISO 32000-2 §12.8.2.2.2, Table 257's "signing").

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Object};

use super::{Bucket, MAX_FIELD_ANCESTRY, field_type, steps};
use crate::signature::{self, Signature};

/// The signatures of the signed revision, and the objects each state keeps them in.
#[derive(Debug, Default)]
pub(super) struct Signatures {
    /// Every signature the signed revision holds, in a field or in §12.8.6's permissions
    /// dictionary.
    held: Vec<Signature>,
    /// The dictionaries of those that are objects of their own.
    then: BTreeSet<u32>,
    /// The dictionaries that are a signature field's value in the current state.
    now: BTreeSet<u32>,
    /// The signature fields the update touched that have a new signature somewhere below them.
    above_a_new_one: BTreeSet<u32>,
}

impl Signatures {
    /// Reads both states, `touched` being what the update changed.
    pub(super) fn of(signed: &Document, current: &Document, touched: &[(u32, Bucket)]) -> Self {
        let mut found = Self::default();
        for (number, signature) in signature::held(signed) {
            found.then.extend(number);
            found.held.push(signature);
        }
        for (number, _) in signature::held(current) {
            found.now.extend(number);
        }
        let mut fields = Vec::new();
        for &(number, bucket) in touched {
            if bucket != Bucket::Removed
                && let Object::Dictionary(dict) = current.get(current.defined_id(number))
                && field_type(current, &dict).as_deref() == Some("Sig")
            {
                fields.push(number);
                // A field an update placed on a page and not in the form holds its value all the
                // same.
                if let Some(Object::Reference(id)) = dict.get("V") {
                    found.now.insert(id.number);
                }
            }
        }
        found.above_a_new_one = found.above_new_ones(current, fields);
        found
    }

    /// Those of `fields`, and of what their `/Kids` lead to, that have a new signature below them.
    ///
    /// Each object, a field or a `/Kids` array of its own, is entered once and its members are read
    /// once, however many fields name it. So the walk costs the kids the file states and needs no
    /// bound: §12.7.4.1 has none, and a walk that stopped short would have to call a field unsigned
    /// without having looked (ADR 9829). What holds a new signature is then followed back up to
    /// every field it hangs under.
    fn above_new_ones(&self, current: &Document, fields: Vec<u32>) -> BTreeSet<u32> {
        let mut entered: BTreeSet<u32> = fields.iter().copied().collect();
        let mut waiting = fields;
        let mut hangs_under: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut read_as_new: BTreeMap<u32, bool> = BTreeMap::new();
        let mut above: BTreeSet<u32> = BTreeSet::new();
        while let Some(number) = waiting.pop() {
            // What is written inside the object is part of it: its kids, theirs, and no reference.
            let mut written_here = vec![current.get(current.defined_id(number))];
            while let Some(object) = written_here.pop() {
                let members: Vec<Object> = match &object {
                    Object::Array(kids) => kids.to_vec(),
                    Object::Dictionary(dict) => dict.get("Kids").cloned().into_iter().collect(),
                    _ => continue,
                };
                for member in members {
                    steps::step();
                    if let Object::Dictionary(kid) = current.resolve(&member)
                        && self.value_is_new(current, &kid, &mut read_as_new)
                    {
                        above.insert(number);
                    }
                    if let Object::Reference(id) = member {
                        hangs_under.entry(id.number).or_default().push(number);
                        if entered.insert(id.number) {
                            waiting.push(id.number);
                        }
                    } else {
                        written_here.push(member);
                    }
                }
            }
        }
        let mut waiting: Vec<u32> = above.iter().copied().collect();
        while let Some(number) = waiting.pop() {
            for &parent in hangs_under.get(&number).into_iter().flatten() {
                steps::step();
                if above.insert(parent) {
                    waiting.push(parent);
                }
            }
        }
        above
    }

    /// Whether the `/V` that `dict` states itself is a new signature, each object asked once.
    fn value_is_new(
        &self,
        current: &Document,
        dict: &Dictionary,
        asked: &mut BTreeMap<u32, bool>,
    ) -> bool {
        let is_new = || {
            current
                .get_key(dict, "V")
                .as_dict()
                .and_then(|value| read(current, value))
                .is_some_and(|signature| self.is_new(&signature))
        };
        match dict.get("V") {
            Some(Object::Reference(id)) => *asked.entry(id.number).or_insert_with(is_new),
            Some(_) => is_new(),
            None => false,
        }
    }

    /// Whether `signature` is one the signed revision did not hold.
    pub(super) fn is_new(&self, signature: &Signature) -> bool {
        !self
            .held
            .iter()
            .any(|held| held.is_the_same_signature_as(signature))
    }

    /// Whether object `number` was a signature's dictionary in the signed revision.
    pub(super) fn was_one(&self, number: u32) -> bool {
        self.then.contains(&number)
    }

    /// Whether the dictionary `dict`, object `number` of the current state, is a signature field's
    /// value and a signature the signed revision did not hold.
    pub(super) fn is_a_new_value(
        &self,
        current: &Document,
        number: u32,
        dict: &Dictionary,
    ) -> bool {
        self.now.contains(&number)
            && read(current, dict).is_some_and(|signature| self.is_new(&signature))
    }

    /// Whether the added field `dict`, object `number`, or a field below it, holds a signature the
    /// signed revision did not.
    pub(super) fn gains_one(&self, current: &Document, number: u32, dict: &Dictionary) -> bool {
        match value_of(current, dict) {
            Some(signature) => self.is_new(&signature),
            None => self.above_a_new_one.contains(&number),
        }
    }
}

/// The signature a dictionary holds; one with no octets of a value is a field prepared for one.
pub(super) fn read(document: &Document, dict: &Dictionary) -> Option<Signature> {
    signature::read(document, dict).filter(|signature| !signature.contents.is_empty())
}

/// The signature that is the value of the field or widget `dict`, its own or, `/V` being
/// inheritable (Table 226), the one above it.
pub(super) fn value_of(document: &Document, dict: &Dictionary) -> Option<Signature> {
    let mut here = dict.clone();
    for _ in 0..MAX_FIELD_ANCESTRY {
        let value = document.get_key(&here, "V");
        if !matches!(value, Object::Null) {
            return read(document, value.as_dict()?);
        }
        let parent = document.get_key(&here, "Parent");
        here = parent.as_dict()?.clone();
    }
    None
}
