//! Whether a catalog declares more developer extensions than it did and is otherwise as it was.
//!
//! ISO 32000-2 §7.12 has the catalog's `/Extensions` name the extensions a document uses. Programs
//! that write a document security store into a file of an earlier version declare the store there, in
//! the same update. The declaration shows nothing and does nothing, and the owner admits it in such
//! an update where it gains entries and loses none (`doc/questions/A2772`, ADR 10343).

use pdf_syntax::xref;
use pdf_syntax::{Dictionary, Document, Object};

use super::{
    Claims, Evidence, Kind, named_in, open_prefix, restated, same_value, steps, update_of,
    validation_material,
};
use crate::signature::revision_end;

/// How many states between the signed revision and the current one are opened to find the update that
/// declared an extension. Only an update that wrote the catalog is one. A file with more of them is
/// not followed, and its declaration is a change.
const STATES: usize = 64;

/// How many cross-reference sections those states may have between them.
///
/// Opening a state reads the section of every update before it, and each signature of a file is
/// compared by itself, so a bound on the states alone lets a file of a thousand updates ask for
/// sixty-four times what its comparisons read already. A file of sixty updates stays inside this
/// with every state opened (ADR 10382).
const SECTIONS: usize = 4096;

/// Whether `now` holds every entry of `was` as it stood, and each it gained is one Tables 48 and 49
/// describe.
///
/// §7.12.1 has all of it written in the catalog itself, so a dictionary that is an object of its own
/// is not what the clause describes, and that object may be anything else as well.
pub(super) fn only_gains(was: Option<&Object>, now: Option<&Object>) -> bool {
    let nothing = Dictionary::default();
    let was = match was {
        None | Some(Object::Null) => &nothing,
        Some(Object::Dictionary(was)) => was,
        Some(_) => return false,
    };
    let Some(Object::Dictionary(now)) = now else {
        return false;
    };
    let stands = was
        .iter()
        .all(|(prefix, value)| same_value(now.get_by_name(prefix), Some(value)));
    stands
        && now
            .iter()
            .filter(|(prefix, _)| was.get_by_name(prefix).is_none())
            .all(|(prefix, value)| match value {
                Object::Name(kind) if prefix.as_bytes() == b"Type" => {
                    kind.as_bytes() == b"Extensions"
                }
                // §7.12.2: "A developer extensions dictionary, or an array of developer extension
                // dictionaries".
                Object::Array(several) => {
                    !several.is_empty() && several.iter().all(is_a_developers)
                }
                one => is_a_developers(one),
            })
}

/// Whether `object` is Table 49's dictionary: its two required entries, those it may have, each of
/// the type the table gives it, and no other.
fn is_a_developers(object: &Object) -> bool {
    let Object::Dictionary(dict) = object else {
        return false;
    };
    dict.get("BaseVersion").is_some()
        && dict.get("ExtensionLevel").is_some()
        && dict.iter().all(|(key, value)| match value {
            Object::Name(kind) if key.as_bytes() == b"Type" => {
                kind.as_bytes() == b"DeveloperExtensions"
            }
            Object::Name(_) => named_in(&["BaseVersion"], key.as_bytes()),
            Object::Integer(_) => named_in(&["ExtensionLevel"], key.as_bytes()),
            Object::String(_) => named_in(&["URL", "ExtensionRevision"], key.as_bytes()),
            _ => false,
        })
}

/// What the catalog of `document` declares.
fn stated(document: &Document) -> Option<Object> {
    document.catalog().ok()?.get("Extensions").cloned()
}

/// The validation material the update whose section stands at `update` wrote and no later one did, by
/// the objects `claims` has placed so far: the store's and a timestamp's are named before any
/// container is.
fn material_of<'k>(
    evidence: &'k Evidence<'_>,
    update: usize,
    claims: &'k Claims,
) -> impl Iterator<Item = u32> + 'k {
    claims
        .objects()
        .filter(|(_, claim)| claim.kind == Kind::ValidationMaterial)
        .map(|(number, _)| number)
        .filter(move |&number| update_of(evidence.current, number, evidence.tables) == Some(update))
}

/// Whether the update whose section stands at `update` wrote validation material.
pub(super) fn validates(evidence: &Evidence<'_>, update: usize, claims: &Claims) -> bool {
    material_of(evidence, update, claims).next().is_some()
}

/// What the search for the updates that declared an extension came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sought {
    /// Each came with validation material.
    Found,
    /// One did not, or was not what it is called.
    Nowhere,
    /// The search met [`STATES`] or [`SECTIONS`], or a state that does not open as the file states it,
    /// before it had an answer.
    NotFollowed,
}

/// Whether every extension the current catalog declares and the signed one did not came in an update
/// that adds validation material of its own, and stood from then on (ADR 10357).
///
/// The object says what the last update that wrote it left there, and the declaration may be an
/// earlier one's: a store is added, and then somebody signs. So the states are gone back through,
/// from one update that wrote the catalog to the one before it, until the catalog declares what
/// the signed one did. `alone` is whether the last of them registers nothing in the catalog but such
/// material, which is asked where that one is the declaration's.
///
/// What an earlier update's store was made of may since have been replaced by a later one's, so it
/// is asked of the state that update left. A store the update wrote again as it stood is nothing it
/// added.
pub(super) fn with_material(evidence: &Evidence<'_>, claims: &Claims, alone: bool) -> Sought {
    let at_first = stated(evidence.signed);
    if same_value(at_first.as_ref(), stated(evidence.current).as_ref()) {
        return Sought::Found;
    }
    let signed = evidence.signed;
    let before_signing = xref::sections(signed.bytes(), signed.limits()).len();
    let mut read = 0_usize;
    let mut earlier: Option<Document> = None;
    for _ in 0..STATES {
        steps::step();
        let state = earlier.as_ref().unwrap_or(evidence.current);
        let now = stated(state);
        if same_value(at_first.as_ref(), now.as_ref()) {
            return Sought::Found;
        }
        let root = state.trailer().get("Root").and_then(Object::as_reference);
        let Some(own) = root.and_then(|root| update_of(state, root.number, evidence.tables)) else {
            return Sought::Nowhere;
        };
        let before = match evidence.tables.range(..own).next_back() {
            None => None,
            Some(&section) => {
                let sections = evidence.tables.range(..=section).count();
                read = read.saturating_add(before_signing.saturating_add(sections));
                if read > SECTIONS {
                    return Sought::NotFollowed;
                }
                steps::open();
                let opened = revision_end(evidence.current.bytes(), section)
                    .and_then(|end| open_prefix(evidence.current, end).ok())
                    .filter(|state| {
                        !state.was_recovered() && !state.cross_reference_chain_was_cut()
                    });
                if opened.is_none() {
                    return Sought::NotFollowed;
                }
                opened
            }
        };
        let then = before.as_ref().map_or_else(|| at_first.clone(), stated);
        if !same_value(then.as_ref(), now.as_ref()) {
            let is_the_last = earlier.is_none();
            let left = before.as_ref().unwrap_or(evidence.signed);
            let is_added = |&number: &u32| {
                update_of(state, number, evidence.tables) == Some(own)
                    && !restated(
                        &left.get(left.defined_id(number)),
                        &state.get(state.defined_id(number)),
                    )
            };
            let adds_material = material_of(evidence, own, claims).any(|number| is_added(&number))
                || validation_material(state).iter().any(is_added);
            if !only_gains(then.as_ref(), now.as_ref()) || !adds_material || is_the_last && !alone {
                return Sought::Nowhere;
            }
        }
        if before.is_none() {
            return Sought::Found;
        }
        earlier = before;
    }
    Sought::NotFollowed
}
