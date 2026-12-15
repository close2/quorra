//! Whether a generated page one is shown in place of the page its producer wrote: ADR 4294's
//! switch, as a decision on what [`Generated`] says of itself. Nothing calls it yet; the round that
//! wires it puts the read and the merge beside the device's bring-up (ADR 4294, `doc/todo/78`
//! section 6).
//!
//! A `/NeedsRendering` document (ISO 32000-2 Table 29) asks for its pages to be regenerated, and
//! §K.1 lets a processor that does not show the page its producer wrote for processors that
//! decline. The generated page is shown only where it is whole: nothing the layout declined,
//! no font whose face would not load, no character a face had no code for, no image or barcode
//! left unpainted. Anything else keeps the producer's page, and each construction that held it
//! back is said. Two things do not hold it back and are said alongside it:
//!
//! - a typeface `/AcroForm /DR` did not supply, set in a stand-in, which XFA 3.3 page 58 permits;
//! - a layout warning, which page 277 asks a layout processor to emit about a form it still lays
//!   out.
//!
//! A decline anywhere in the form holds back page one, not only on page one: a remark carries no
//! page, and the layout's declines are the form's (ADR 7782).

use xfa_form::layout::Remark;

use super::{Generated, Undrawn, Unpainted};
use crate::xfa::form_fonts::{Unset, Unsupplied};

/// What the window shows for a `/NeedsRendering` document's page one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shown<'page> {
    /// The generated page, which drew everything its form holds. `substituted` names each typeface
    /// set in a stand-in (page 58) and `warned` each layout warning (page 277), both said beside it.
    Generated {
        /// The typefaces `/DR` did not supply, with the faces that stood in.
        substituted: &'page [Unsupplied],
        /// What the layout warned of.
        warned: &'page [Remark],
    },
    /// The producer's page, because of each construction named.
    Producer(Held<'page>),
}

/// What held a generated page back: every construction it did not draw, by kind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held<'page> {
    /// What the layout declined, each by name.
    pub declined: &'page [Remark],
    /// The fonts no face loaded for.
    pub undrawn: &'page [Undrawn],
    /// The characters a face had no code for.
    pub unset: &'page [Unset],
    /// The images and barcodes not drawn.
    pub unpainted: &'page [Unpainted],
}

/// What the window shows for the page `generated` describes: the generated page where it drew
/// everything its form holds, and otherwise the producer's, with what held it back.
#[must_use]
pub fn shown(generated: &Generated) -> Shown<'_> {
    let held = Held {
        declined: &generated.declined,
        undrawn: &generated.undrawn,
        unset: &generated.unset,
        unpainted: &generated.unpainted,
    };
    if held.declined.is_empty()
        && held.undrawn.is_empty()
        && held.unset.is_empty()
        && held.unpainted.is_empty()
    {
        Shown::Generated {
            substituted: &generated.unsupplied,
            warned: &generated.warned,
        }
    } else {
        Shown::Producer(held)
    }
}

#[cfg(test)]
mod tests;
