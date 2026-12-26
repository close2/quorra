//! Whether a catalog declares more developer extensions than it did and is otherwise as it was.
//!
//! ISO 32000-2 §7.12 has the catalog's `/Extensions` name the extensions a document uses. Programs
//! that write a document security store into a file of an earlier version declare the store there, in
//! the same update. The declaration shows nothing and does nothing, and the owner admits it in such
//! an update where it gains entries and loses none (`doc/questions/A2772`, ADR 10343).

use pdf_syntax::{Dictionary, Object};

use super::{named_in, same_value};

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
