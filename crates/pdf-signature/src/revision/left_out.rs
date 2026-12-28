//! What the last trailer of a file no longer says, though the trailer a signature covers said it.
//!
//! ISO 32000-2 §7.5.6 asks each save to say again what the trailer before it said:
//!
//! > The added trailer shall contain all the entries except the Prev entry (if present) from the
//! > previous trailer, whether modified or not.
//!
//! This reader takes an entry that is missing from the older trailer (ADR 9466), so nothing it shows
//! is different and no object of the document changed. A program that goes by the last trailer alone
//! finds the entry nowhere. So the omission is said beside the levels, and none of them ranks it (the
//! owner's `doc/questions/A2855`, ADR 10709).

use pdf_syntax::xref::{self, SectionRecord};
use pdf_syntax::{Dictionary, Document};

/// The entries of Table 15 whose loss another program shows a person, in the order they are said:
/// without `/Root` it finds no document, without `/Encrypt` it takes ciphertext for text, without
/// `/ID` it has no key for an encrypted file, and without `/Info` it has no title and no author.
const SEEN: [&str; 4] = ["Root", "Encrypt", "ID", "Info"];

/// The entries of [`SEEN`] that the newest trailer of `signed` states and the newest of `current` does
/// not, `sections` being those of `current`, newest first.
///
/// **Only the two newest are asked.** An entry that one save left out and a later one put back is
/// missing for no program that opens the file now, and one that the signed trailer itself lacked was
/// lost by no save after the signature. A cross-reference stream's dictionary is its section's trailer
/// (§7.5.8.2); the stream a hybrid file's trailer names is not (§7.5.8.4).
///
/// An entry the current state has from no trailer at all is a change and not an omission, and
/// [`super::Changes`] has it.
pub(super) fn of(
    signed: &Document,
    current: &Document,
    sections: &[SectionRecord],
) -> Vec<&'static str> {
    let Some(newest) = sections.first() else {
        return Vec::new();
    };
    let is_encrypted = states(current.trailer(), "Encrypt");
    let missing: Vec<&'static str> = SEEN
        .into_iter()
        .filter(|&key| states(current.trailer(), key) && !states(&newest.trailer, key))
        // §14.4's identifier says which file this is, and nobody is shown it; but Table 15 has it be
        // "Required if an Encrypt entry is present", since the key is computed with it (§7.6.4.3.2).
        .filter(|&key| key != "ID" || is_encrypted)
        .collect();
    // The chain is walked a second time only for a file that leaves one out.
    if missing.is_empty() {
        return missing;
    }
    let stated = xref::sections(signed.bytes(), signed.limits());
    let Some(stated) = stated.first() else {
        return Vec::new();
    };
    missing
        .into_iter()
        .filter(|key| states(&stated.trailer, key))
        .collect()
}

/// Whether `trailer` states `key`: §7.3.9 makes an entry whose value is null the same as none.
fn states(trailer: &Dictionary, key: &str) -> bool {
    trailer.get(key).is_some_and(|value| !value.is_null())
}
