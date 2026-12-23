//! An image whose `/Alternates` this viewer draws one of, written as that alternate
//! (`doc/adr/4143`, review 2390 Q04).
//!
//! # Why removing the entry is not always mechanical
//!
//! ISO 19005-2 section 6.2.8.1 and ISO 19005-4 section 6.2.7.1 forbid an image dictionary's
//! `/Alternates`, and removing the entry loses nothing a reader drew where the base image is what
//! was drawn. ISO 32000-2 §8.9.5.4, as Errata Collection 3's Issue #79 amends it, has a reader
//! draw an alternate instead in two cases, and this viewer does (`pdf_model`'s
//! `Interpreter::alternate_image`): in print, the alternate whose `DefaultForPrinting` is true
//! (step c), and otherwise the first alternate whose own `/OC` is visible (step d) — both only
//! where the base image states no `/OC`, since steps a) and b) answer that case from the base
//! alone. Removing the entry from such an image draws the base where the source drew the
//! alternate.
//!
//! # The remedy: the drawn alternate in the base's place
//!
//! The image a page names is written as the alternate it drew: its dictionary and its data, at
//! the base image's object, so every `Do` the producer wrote draws what it drew. The alternate's
//! own `/OC` goes with the move, because step d) has "that OC in the image dictionary shall not
//! be examined" and at the base's object it would be. That writes no mark of this converter's:
//! the image is the producer's own rendition, selected by the clause.
//!
//! The question is asked twice, once as the window draws the page at rest (`Purpose::View`) and
//! once as it prints (`Purpose::Print`), each under the file's default configuration, because a
//! PDF/A file carries one image at that object and every reader, on screen or on paper, draws it.
//! Where the two agree the substitution is exact.
//!
//! # Where screen and paper differ: the screen's, at the loss `printed-rendition`
//!
//! One object holds one image, so one rendition goes whichever is kept (`doc/adr/4187`). The
//! target decides which: ISO 19005-2 section 6.9 has a conforming reader render the file "in the
//! default state set by the value of the D key", absent instructions to the contrary, and forbids
//! the `AS` entry through which a configuration changes for printing; ISO 19005-4 section 6.9 has
//! a conforming processor ignore that entry. A PDF/A file is therefore drawn alike on screen and
//! on paper, in the default configuration's state as a window shows it at rest, so the window's
//! rendition is the one written — the alternate step d) drew, or the base where it drew none —
//! and the image paper drew instead, step c)'s `DefaultForPrinting` alternate or a group a print
//! event turned on, is the loss [`super::decision::Loss::PrintedRendition`].

use std::collections::BTreeMap;

use super::decision::{Loss, Losses};
use pdf_model::optional_content::{Audience, OptionalContent, Purpose, Visibility};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};

/// What the decision says where the drawn alternate takes the base's place.
pub(super) const ALTERNATE_IN_ITS_PLACE: &str = "an image in this file states Alternates, and \
     under the file's default optional content configuration this viewer draws one of them, on \
     screen and in print alike, instead of the base image (ISO 32000-2 8.9.5.4 as Errata \
     Collection 3's Issue #79 amends it). That alternate is written at the base image's object, \
     its own OC removed as the clause has it not examined, so every page draws what it drew. What \
     goes is the base image and the other alternates, which a reader switching the groups could \
     have brought back";

/// The images to write as their drawn alternate: the base image's object, and the alternate
/// image's.
#[derive(Debug, Default)]
pub(super) struct Shown {
    /// Base image → the alternate image drawn in its place.
    pub(super) at: BTreeMap<ObjectId, ObjectId>,
    /// Whether some image printed differently from what the window showed, so that the printed
    /// rendition is gone from the archive.
    pub(super) printed_differs: bool,
    /// Whether some image states `/OPI`, the picture a prepress server would have put in its place.
    pub(super) states_opi: bool,
}

impl Shown {
    /// What removing the two entries costs this document.
    pub(super) fn losses(&self) -> Losses {
        let mut losses = Losses::default();
        if self.printed_differs {
            losses = losses.with(Loss::PrintedRendition);
        }
        if self.states_opi {
            losses = losses.with(Loss::PostscriptForPrint);
        }
        losses
    }
}

/// Every image `XObject` whose image the window draws is one of its alternates, and whether paper
/// draws any image otherwise.
pub(super) fn prepare(document: &Document) -> Shown {
    let configuration = |purpose| {
        OptionalContent::read(document).map(|mut content| {
            content.reapply(None, &Audience::default(), purpose);
            content
        })
    };
    let (view, print) = (configuration(Purpose::View), configuration(Purpose::Print));
    let mut shown = Shown::default();
    for number in document.xref().object_numbers() {
        let base = document.defined_id(number);
        let Object::Stream(stream) = document.get(base) else {
            continue;
        };
        let subtype = document.get_key(&stream.dict, "Subtype");
        let image = subtype
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"Image");
        shown.states_opi |= image && stream.dict.get("OPI").is_some();
        // Steps a) and b) answer a base image stating `/OC` from the base alone.
        if !image || stream.dict.get("OC").is_some() {
            continue;
        }
        let stated = document.get_key(&stream.dict, "Alternates");
        let Some(alternates) = stated.as_array() else {
            continue;
        };
        let on_screen = drawn(document, alternates, view.as_ref(), Purpose::View);
        let on_paper = drawn(document, alternates, print.as_ref(), Purpose::Print);
        shown.printed_differs |= on_screen != on_paper;
        if let Some(alternate) = on_screen {
            shown.at.insert(base, alternate);
        }
    }
    shown
}

/// The alternate image §8.9.5.4's steps c) and d) draw for a base image stating no `/OC`, as the
/// object it is at; `None` where step e) draws the base.
///
/// The steps as `pdf_model`'s interpreter takes them: c) only in print, the first alternate whose
/// `DefaultForPrinting` is true, and an entry there naming no `/Image` draws the base; d) the
/// first alternate whose own `/OC` is visible, skipping one with none, and the first such entry
/// naming no `/Image` draws the base. A visibility the configuration cannot answer — nested past
/// its bound, or malformed — is drawn, as the interpreter draws it.
fn drawn(
    document: &Document,
    alternates: &[Object],
    configuration: Option<&OptionalContent>,
    purpose: Purpose,
) -> Option<ObjectId> {
    let entries = || {
        alternates
            .iter()
            .filter_map(|entry| document.resolve(entry).as_dict().cloned())
    };
    if purpose == Purpose::Print
        && let Some(printed) = entries().find(|alternate| {
            document.get_key(alternate, "DefaultForPrinting") == Object::Boolean(true)
        })
    {
        return image_at(document, &printed);
    }
    let visible = |group: &Object| {
        configuration.is_none_or(|content| {
            !matches!(content.visibility(document, group), Visibility::Hidden)
        })
    };
    let shown = entries().find(|alternate| alternate.get("OC").is_some_and(visible))?;
    image_at(document, &shown)
}

/// The object an alternate image dictionary's `/Image` names, where it names a stream there;
/// Table 89 makes the entry required, so one that does not identifies no alternate (step e).
fn image_at(document: &Document, alternate: &Dictionary) -> Option<ObjectId> {
    match alternate.get("Image") {
        Some(Object::Reference(id)) if matches!(document.get(*id), Object::Stream(_)) => Some(*id),
        _ => None,
    }
}
