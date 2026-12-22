//! Which signatures each state of a document holds, so that applying one, taking one away and
//! drawing an empty field are told apart (ISO 32000-2 §12.8.2.2.2, Table 257's "signing").

use std::collections::BTreeSet;

use pdf_syntax::{Dictionary, Document, Object};

use super::{Bucket, MAX_FIELD_ANCESTRY, dictionary_of, field_type};
use crate::signature::{self, Signature};

/// How many levels of kids an added signature field is searched for the signature it holds.
///
/// §12.7.4.1 states no bound; a signature deeper than this is not found, and the field is then
/// refused as one with no signature in it.
const MAX_KIDS_BELOW: usize = 8;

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
        // A field an update placed on a page and not in the form holds its value all the same.
        for &(number, bucket) in touched {
            if bucket != Bucket::Removed
                && let Object::Dictionary(dict) = current.get(current.defined_id(number))
                && field_type(current, &dict).as_deref() == Some("Sig")
                && let Some(Object::Reference(id)) = dict.get("V")
            {
                found.now.insert(id.number);
            }
        }
        found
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

    /// Whether the added field `dict`, or a field below it, holds a signature the signed revision
    /// did not.
    pub(super) fn gains_one(&self, current: &Document, dict: &Dictionary) -> bool {
        if let Some(signature) = value_of(current, dict) {
            return self.is_new(&signature);
        }
        self.gained_below(current, dict, MAX_KIDS_BELOW)
    }

    /// [`Self::gains_one`] over the kids alone.
    fn gained_below(&self, current: &Document, dict: &Dictionary, levels: usize) -> bool {
        let Some(levels) = levels.checked_sub(1) else {
            return false;
        };
        current
            .get_key(dict, "Kids")
            .as_array()
            .unwrap_or_default()
            .iter()
            .filter_map(|kid| dictionary_of(&current.resolve(kid)))
            .any(|kid| {
                current
                    .get_key(&kid, "V")
                    .as_dict()
                    .and_then(|value| read(current, value))
                    .is_some_and(|signature| self.is_new(&signature))
                    || self.gained_below(current, &kid, levels)
            })
    }
}

/// The signature a dictionary holds; one with no octets of a value is a field prepared for one.
fn read(document: &Document, dict: &Dictionary) -> Option<Signature> {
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
