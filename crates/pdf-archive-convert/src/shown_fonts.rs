//! What the pages show, read by font once: by object, and by value for a font no object holds.
//!
//! `pdf_archive::survey` keys a font that is an object by the object and a font written directly
//! inside a resource dictionary by the page and the name it was selected by. A preparation asks
//! two other questions of it, and each is answered here from one walk of the survey:
//!
//! - **what a named object shows** ([`ShownByObject`]), asked for every font a requirement's
//!   findings name, so that the work is the fonts plus the findings and not their product
//!   (`doc/adr/9642`);
//! - **what a font shows wherever it stands** ([`each_font_once`]), because equal direct
//!   dictionaries are one font to the rewriter, which writes one object for all of them
//!   (`doc/adr/2162`), and a program proved over the text of one page alone is not proved for the
//!   others (`doc/adr/9640`).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::survey::{Replacement, SelectedFont, Survey};
use pdf_font::{Code, LoadedFont};
use pdf_syntax::object::ObjectId;

use super::fonts::FontsByValue;

/// The survey's fonts that are objects, by object.
///
/// The survey keeps one entry for each font object, whatever pages select it, so an object has at
/// most one.
#[derive(Debug)]
pub(super) struct ShownByObject<'a> {
    fonts: BTreeMap<ObjectId, &'a SelectedFont>,
    /// Whether the survey left content unread, which may show a font it never met.
    content_unread: bool,
}

impl<'a> ShownByObject<'a> {
    /// The fonts of `survey`, indexed.
    pub(super) fn of(survey: &'a Survey) -> Self {
        Self {
            fonts: survey
                .fonts()
                .filter_map(|used| {
                    #[cfg(test)]
                    crate::counted::one(crate::counted::Work::SurveyRead);
                    Some((used.id?, used))
                })
                .collect(),
            content_unread: survey.content_unread(),
        }
    }

    /// What the content streams did with the font object `id`; `None` where none that was read
    /// selected it, which [`Self::holds_every_string`] tells from none at all.
    pub(super) fn font(&self, id: ObjectId) -> Option<&'a SelectedFont> {
        self.fonts.get(&id).copied()
    }

    /// Whether [`Self::font`] answers for everything the document shows in the font object `id`:
    /// a font no content stream selected shows nothing, but only where every one was read
    /// (ADR 10002).
    pub(super) fn holds_every_string(&self, id: ObjectId) -> bool {
        self.font(id)
            .map_or(!self.content_unread, |used| used.shown_complete)
    }

    /// The font object `id` where a content stream selected it and the survey kept every string it
    /// showed; `None` where it kept a prefix or saw nothing.
    pub(super) fn complete(&self, id: ObjectId) -> Option<&'a SelectedFont> {
        self.font(id).filter(|used| used.shown_complete)
    }
}

/// Every code `font` reads in the strings `used` shows, once each, in the order first shown.
///
/// The survey keeps a font's distinct strings, and one code stands in many of them: what a face
/// has for a code, and what the dictionary states for it, is one answer however often the code is
/// shown (`doc/adr/9642`). Two codes are one where their value, their length and whether they
/// matched a codespace range are: ISO 32000-2 §9.7.6.3 draws a code that matched none otherwise
/// than one of the same value that did.
pub(super) fn distinct_codes(font: &LoadedFont, used: &SelectedFont) -> Vec<Code> {
    let mut met: BTreeSet<(u32, u8, bool)> = BTreeSet::new();
    let mut codes = Vec::new();
    for text in used.shown.keys() {
        for code in font.decode(text) {
            if met.insert((code.value(), code.length(), code.in_codespace())) {
                codes.push(code);
            }
        }
    }
    codes
}

/// Every font of the survey, in its order, with equal direct dictionaries made one entry that
/// shows what all of them show.
///
/// ISO 32000-2 §7.7.3.4 lets one `/Resources` dictionary be inherited by every page under a node,
/// so a font written directly in it is one value selected on many pages. Whatever is written for
/// it is what each of those pages then shows its text in, so the codes to ask a face about are
/// the codes of all of them. The entry stands where the first of the equal fonts that renders text
/// stands, or the first of them where none does, and carries that one's page and name.
pub(super) fn each_font_once(survey: &Survey) -> Vec<Cow<'_, SelectedFont>> {
    let mut groups: FontsByValue<usize> = FontsByValue::new();
    let mut members: Vec<Vec<(usize, &SelectedFont)>> = Vec::new();
    for (position, used) in survey.fonts().enumerate() {
        if used.id.is_some() {
            continue;
        }
        if let Some(group) = groups
            .find(&used.dict)
            .and_then(|group| members.get_mut(*group))
        {
            group.push((position, used));
        } else {
            groups.push(used.dict.clone(), members.len());
            members.push(vec![(position, used)]);
        }
    }
    let mut standing: BTreeMap<usize, Cow<'_, SelectedFont>> = members
        .iter()
        .filter_map(|group| {
            let (position, stands) = group
                .iter()
                .find(|(_, used)| used.rendered)
                .or(group.first())?;
            Some((*position, union(stands, group)))
        })
        .collect();
    survey
        .fonts()
        .enumerate()
        .filter_map(|(position, used)| {
            if used.id.is_some() {
                Some(Cow::Borrowed(used))
            } else {
                standing.remove(&position)
            }
        })
        .collect()
}

/// `stands` showing what every one of `members` shows.
fn union<'a>(
    stands: &'a SelectedFont,
    members: &[(usize, &SelectedFont)],
) -> Cow<'a, SelectedFont> {
    if members.len() < 2 {
        return Cow::Borrowed(stands);
    }
    let mut united = SelectedFont {
        shown: BTreeMap::new(),
        ..stands.clone()
    };
    for (_, member) in members {
        united.rendered |= member.rendered;
        united.shown_complete &= member.shown_complete;
        for (text, replacement) in &member.shown {
            widen(united.shown.entry(text.clone()).or_default(), replacement);
        }
    }
    Cow::Owned(united)
}

/// `into` standing for the showings `other` stands for as well.
fn widen(into: &mut Replacement, other: &Replacement) {
    into.painted |= other.painted;
    into.bare |= other.bare;
    into.elided |= other.elided;
    into.identifiers.extend(other.identifiers.iter().copied());
}
