//! The warnings a whole-file verb gives for the signatures it removes (ISO 32000-2 §12.8, ADR
//! 3969).
//!
//! Which signatures go, and what the field, the catalog's `/Perms` and Table 225's flags cross
//! as, is [`pdf_syntax::serialize::Unsigning`]'s, shared with `pdf_syntax::write::fresh_copy`
//! (ADR 4236): every verb that writes a whole file — `split`, `merge`, `pages`, `optimize` and
//! `redact` alike (ADR 4036) — removes every signature field's `/V`, and names each field in a
//! warning here.
//!
//! `optimize` takes the same answer rather than a refusal, and ADR 3969 says why: the source is
//! not touched, the output is a new file beside it, and the warning names every signature the
//! output no longer states — the reader who wanted them still has them, in the file they came
//! from, and a refusal would only make them ask twice for the same thing. `split` and `merge`
//! name the catalog's `/Perms` among the catalog entries they leave behind, and `optimize`
//! removes it with the fields.

use pdf_syntax::serialize::{MAX_FIELD_DEPTH, Unsigning};

use crate::Warning;
use crate::merge::printable;

/// One warning per removed signature, and one per subtree the walk did not reach, worded for
/// `output` — "the merged file", "the rewritten file", a piece's name.
pub(crate) fn warnings(unsigning: &Unsigning, source: usize, output: &str) -> Vec<Warning> {
    let cut = unsigning.cut().iter().map(|name| Warning {
        source,
        page: None,
        detail: format!(
            "§12.7.4.1: the field hierarchy under {} runs past {MAX_FIELD_DEPTH} links, so the \
             fields below it were not tested for a §12.7.4.2 name collision and a signature \
             among them crosses with its /V",
            printable(name.as_bytes())
        ),
    });
    let signed = unsigning.signed().iter().map(|field| Warning {
        source,
        page: None,
        detail: if field.removed {
            signature_removed(&field.name, output)
        } else {
            format!(
                "§12.7.4.1: the signature field {} is a direct object where the clause makes a \
                 field \"an indirect object\", so no object number names it and it crosses with \
                 a /V that {output} invalidates",
                printable(field.name.as_bytes())
            )
        },
    });
    cut.chain(signed).collect()
}

/// The one sentence a removed signature gets, whichever verb removed it.
pub(crate) fn signature_removed(name: &str, output: &str) -> String {
    format!(
        "§12.8.1: the signature on field {} was computed over this source's bytes, which {output} \
         is not, so the field crosses without its /V and the output states no signature",
        printable(name.as_bytes())
    )
}
