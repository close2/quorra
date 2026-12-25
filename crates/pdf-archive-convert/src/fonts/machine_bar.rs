//! The machine's face the window drew a font from goes in first, and where it does not go in the
//! report says which face it was and what stood in the way (`doc/questions/A2746`, ADR 10018).
//!
//! ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1 ask for the program of every
//! font shown. Where the file holds none the window draws a face of the machine's or one this
//! program ships, and the archive shows what the window showed only where it holds that same face.
//! Two things can stand in the way, and they are told apart because a person can do something about
//! each:
//!
//! - **the licence**: the face's `OS/2` table permits no embedding of its outlines (ISO 32000-2
//!   §9.9.1). Another copy of the font under another licence, named with `--font`, goes in;
//! - **the form**: the face is a font collection, or no route writes it so that every shown code
//!   reaches the glyph the window drew at the file's width. The proof's own refusal says which.
//!
//! In both the route that would have been taken anyway follows, the shipped face at the loss
//! `machine-face` or a page kept as its picture, and only where the profile accepts that loss.

use pdf_archive::survey::SelectedFont;
use pdf_font::LoadedFont;
use pdf_syntax::Document;

use super::super::decision::{Because, Loss};
use super::{SubstitutedFont, Substitutes, drawn_by_the_window, machine_face_named};

/// The machine's face the window drew a font from, where the archive holds another in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineFaceLeft {
    /// The face's `PostScript` name and the embedding its `OS/2` table permits.
    pub face: String,
    /// What stood in the way: the licence, or the form of the face or of the font.
    pub why: &'static str,
}

impl MachineFaceLeft {
    /// The sentence the report and the file's `xmpMM:History` say it with.
    #[must_use]
    pub fn describe(&self) -> String {
        format!(
            "the window drew it from {}, which is not in this file: {}",
            self.face, self.why
        )
    }
}

/// Runs `route` for one font with the machine's face first, and once more without it where that
/// face did not go in and the profile accepts the loss of another (`shipped_admitted`).
///
/// # Errors
///
/// The route's own refusal: of the machine's face where the profile withholds `machine-face`, and
/// otherwise of the route the font takes without it.
pub(super) fn machine_face_first(
    document: &Document,
    used: &SelectedFont,
    shipped_admitted: bool,
    substitutes: &mut Substitutes,
    mut route: impl FnMut(bool, &mut Substitutes) -> Result<(), Because>,
) -> Result<(), Because> {
    let before = substitutes.done.len();
    let refused = match route(true, substitutes) {
        Ok(()) => None,
        Err(refusal) if shipped_admitted && drawn_from_the_machine(document, used).is_some() => {
            route(false, substitutes)?;
            Some(refusal)
        }
        Err(refusal) => return Err(refusal),
    };
    name_what_was_left(document, used, refused.as_ref(), substitutes, before);
    Ok(())
}

/// Names the machine's face on each entry from `before` on whose embedding lost it.
pub(super) fn name_what_was_left(
    document: &Document,
    used: &SelectedFont,
    refused: Option<&Because>,
    substitutes: &mut Substitutes,
    before: usize,
) {
    let lost = |entry: &SubstitutedFont| {
        entry.machine_face_left.is_none()
            && entry.losses.iter().any(|loss| loss == Loss::MachineFace)
    };
    let added = substitutes.done.iter_mut().skip(before);
    let mut added = added.filter(|entry| lost(entry)).peekable();
    if added.peek().is_none() {
        return;
    }
    let Some(program) = drawn_from_the_machine(document, used) else {
        return;
    };
    let left = MachineFaceLeft {
        face: machine_face_named(&program),
        why: licence_or_collection(&program)
            .or_else(|| refused.map(Because::sentence))
            .unwrap_or(NO_ROUTE_WRITES_IT),
    };
    for entry in added {
        entry.machine_face_left = Some(left.clone());
    }
}

/// What the face itself says against embedding it, before any route is tried; `None` where it says
/// nothing.
pub(super) fn licence_or_collection(program: &[u8]) -> Option<&'static str> {
    if !pdf_font::embed::may_be_embedded(program) {
        Some(LICENCE)
    } else if program.starts_with(b"ttcf") {
        Some(COLLECTION)
    } else {
        None
    }
}

/// The program of the machine's face the window drew `used` from, or `None` where it drew the
/// file's own program or one this program ships.
fn drawn_from_the_machine(document: &Document, used: &SelectedFont) -> Option<Vec<u8>> {
    let font: LoadedFont = drawn_by_the_window(document, used)?;
    let program = font.substitute_program()?;
    (!super::machine_cid::is_shipped_program(program)).then(|| program.to_vec())
}

/// Why a face whose licence forbids it is not embedded.
const LICENCE: &str = "the face's own OS/2 table permits no embedding of its outlines, and ISO \
     19005-2 section 6.2.11.4.1 admits only a program that may lawfully be embedded; a face named \
     with --font goes in on the operator's authority";

/// Why a collection is not embedded.
const COLLECTION: &str = "the face is held in a font collection, which no row of ISO 32000-2 Table \
     124 admits as a font program";

/// Why a face was left where no route gave a reason of its own.
const NO_ROUTE_WRITES_IT: &str = "no route of this conversion writes a font of this kind around \
     that face";
