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
//! - **the form**: its outlines are in no table a row of Table 124 carries, or no route writes it
//!   so that every shown code reaches the glyph the window drew at the file's width, and the
//!   proof's own refusal says why. A face out of a font collection is no bar: it is read out as one
//!   program before anything draws from it (ADR 3066).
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
/// `without` is why the machine's face was taken out again after an earlier pass gave it: the
/// `cmap` it was owed could not be written (ADR 10221).
///
/// # Errors
///
/// The route's own refusal: of the machine's face where the profile withholds `machine-face`, and
/// otherwise of the route the font takes without it.
pub(super) fn machine_face_first(
    document: &Document,
    used: &SelectedFont,
    (shipped_admitted, without): (bool, Option<&Because>),
    substitutes: &mut Substitutes,
    mut route: impl FnMut(bool, &mut Substitutes) -> Result<(), Because>,
) -> Result<(), Because> {
    let before = substitutes.done.len();
    let first = match without {
        Some(why) => Err(why.clone()),
        None => route(true, substitutes),
    };
    let refused = match first {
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
        why: licence_or_outlines(&program)
            .or_else(|| refused.map(Because::sentence))
            .unwrap_or(NO_ROUTE_WRITES_IT),
    };
    for entry in added {
        entry.machine_face_left = Some(left.clone());
    }
}

/// What the face itself says against embedding it, before any route is tried; `None` where it says
/// nothing.
///
/// The licence is asked first and by itself: ISO 32000-2 §9.9.1 has an embedding obey the
/// permissions the face states ([`pdf_font::embed::outlines_permitted`]). What
/// [`pdf_font::embed::may_be_embedded`] refuses beyond that is a face without `glyf` or `CFF `
/// outlines, which is a fact about its form.
fn licence_or_outlines(program: &[u8]) -> Option<&'static str> {
    if !pdf_font::embed::outlines_permitted(program) {
        Some(LICENCE)
    } else if !pdf_font::embed::may_be_embedded(program) {
        Some(NO_OUTLINES)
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

/// Why a face without outlines Table 124 carries is not embedded.
const NO_OUTLINES: &str = "the face's outlines are in neither a glyf table nor a CFF one - a \
     variable font's CFF2 table is the usual case, bitmaps alone another - and ISO 32000-2 Table \
     124 admits no other as a font program; another copy of the font, named with --font, goes in";

/// Why a face was left where no route gave a reason of its own.
const NO_ROUTE_WRITES_IT: &str = "no route of this conversion writes a font of this kind around \
     that face";

#[cfg(test)]
mod tests {
    use super::licence_or_outlines;

    /// The synthetic `glyf` face: `fsType` 0x0004, preview-and-print embedding.
    const GLYF: &[u8] =
        include_bytes!("../../../pdf-model/tests/fixtures/opentype-selection/glyf.ttf");

    /// [`GLYF`] with the table record tagged `from` tagged `to`.
    fn retagged(from: [u8; 4], to: [u8; 4]) -> Vec<u8> {
        let mut face = GLYF.to_vec();
        // The table directory is records of sixteen bytes after a header of twelve.
        let record = face[12..]
            .as_chunks_mut::<16>()
            .0
            .iter_mut()
            .find(|record| record.starts_with(&from))
            .expect("the fixture's table");
        record[..4].copy_from_slice(&to);
        face
    }

    /// ISO 32000-2 Table 124 carries `glyf` and `CFF ` outlines. A face holding neither is kept out
    /// by its form, and its licence, which permits embedding here, is not what is named.
    #[test]
    fn a_face_whose_outlines_no_row_carries_is_not_said_to_be_barred_by_its_licence() {
        assert_eq!(licence_or_outlines(GLYF), None);
        let why = licence_or_outlines(&retagged(*b"glyf", *b"CFF2")).expect("no outlines");
        assert!(
            why.contains("outlines are in neither") && !why.contains("permits no embedding"),
            "{why}"
        );
    }

    /// `fsType`'s two refusals, restricted-licence embedding (bit 1) and bitmaps only (bit 9), are
    /// the licence's own.
    #[test]
    fn a_licence_that_permits_no_outlines_is_said_as_the_licence() {
        let record = GLYF[12..]
            .as_chunks::<16>()
            .0
            .iter()
            .find(|record| record.starts_with(b"OS/2"))
            .expect("the fixture's OS/2 table");
        let table = u32::from_be_bytes([record[8], record[9], record[10], record[11]]);
        let table = usize::try_from(table).expect("an offset");
        for fs_type in [0x0002_u16, 0x0204] {
            let mut face = GLYF.to_vec();
            face[table..][8..10].copy_from_slice(&fs_type.to_be_bytes());
            let why = licence_or_outlines(&face).expect("the licence bars it");
            assert!(
                why.contains("permits no embedding"),
                "{fs_type:#06x}: {why}"
            );
        }
    }
}
