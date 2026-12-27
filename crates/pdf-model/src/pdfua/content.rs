//! The requirements a page's content decides, read from [`crate::content::survey()`]: that every mark
//! is tagged or an artifact and never both (part 1 section 7.1, part 2 sections 8.2.2 and 8.3.1),
//! and the font rules whose population is what the content showed (part 1 sections 7.21.4.1,
//! 7.21.5, 7.21.6's `cmap` paragraphs, 7.21.7's glyph-name exemption and 7.21.8, part 2 sections
//! 8.4.5.5.1, 8.4.5.6, 8.4.5.7, 8.4.5.8 and 8.4.5.9). ADRs 4687 and 4887. The form
//! `XObject`s the survey saw painted are handed to `xobjects` (ADR 4863).
//!
//! # Tagged, an artifact, or neither
//!
//! Part 1 section 7.1: "All real content shall be tagged as defined in ISO 32000-1:2008, 14.8.
//! Artifacts (ISO 32000-1:2008, 14.8.2.2.2) shall not be tagged in the structure tree." ISO
//! 32000-1:2008 14.8.2.2.2 makes the artifact a mark of its own — "An artifact shall be explicitly
//! distinguished from real content by enclosing it in a marked-content sequence with the tag
//! Artifact" — so a mark in neither kind of sequence is real content left untagged or an artifact
//! left unmarked, a breach either way, and a mark in both is an artifact tagged.
//!
//! Part 2 reaches the same three answers by its own route. Section 8.3.1 strengthens ISO 32000-2's
//! "should" to a requirement — any content, annotations aside, "that is not real content as
//! specified in ISO 32000-2:2020, 14.8.2.2 shall be explicitly identified using one of the two
//! methods" — and ISO 32000-2 §14.8.2.2.1 says that "\[w]here artifacts are to be included in the
//! structure tree, they shall be included through the Artifact structure element type", which an
//! `Artifact` sequence inside a tagged one is not. A mark whose sequence names an `Artifact`
//! *element* stands tagged, which is that element's whole purpose (part 2 section 8.3.2).
//!
//! Only a page's own content and the forms it draws are judged; the survey says why the rest is
//! not.
//!
//! # The font rules the content decides
//!
//! Each reads the fonts the content showed, merged over every page, through
//! [`pdf_font::shown`], the reading `pdf-archive`'s ISO 19005 rules share (ADR 4686). A survey
//! that reached [`crate::content::survey::MAX_SHOWN_BYTES`] judges no font, because a rule read
//! over part of what was shown would pass what it never saw.

use std::collections::{BTreeMap, BTreeSet};

use pdf_font::shown::{
    CmapWording, Embedding, cmap_admits, consistent, defines, differences_without_unicode_cmap,
    embedding, notdef_reference, program_glyph_count, subtables_as_words, type3_notdef_codes,
    unlisted_glyph_name, width_disagreement, with_its_own_program,
};
use pdf_font::stated::{ToUnicodeOwed, is_symbolic, subtype, to_unicode_owed};
use pdf_syntax::{Document, Object, ObjectId};

use super::{FontRule, Unmet};
use crate::content::survey::{Mark, Painted, ShownFont, Standing};
use crate::structure::{Child, StandardType, Tree};

/// What a report calls a mark.
const fn mark_name(mark: Mark) -> &'static str {
    match mark {
        Mark::Path => "a painted path",
        Mark::Text => "shown text",
        Mark::Image => "an image",
        Mark::InlineImage => "an inline image",
        Mark::Shading => "a shading",
    }
}

/// Every breach the content's survey shows, each kind once per page and each font rule once per
/// font.
pub(super) fn content(document: &Document, part: u32, unmet: &mut Vec<Unmet>) {
    let mut fonts: BTreeMap<(Option<ObjectId>, String), ShownFont> = BTreeMap::new();
    let mut forms: BTreeMap<ObjectId, Painted> = BTreeMap::new();
    let mut truncated = false;
    for (index, page) in crate::Pages::new(document).every().into_iter().enumerate() {
        let Some(page) = page else {
            continue;
        };
        let survey = crate::content::survey(document, &page);
        for (standing, mark, _) in survey.marks() {
            let breach = match standing {
                Standing::Tagged | Standing::Artifact => continue,
                Standing::Both => Unmet::ArtifactTagged {
                    part,
                    page: index.saturating_add(1),
                    what: mark_name(mark),
                },
                Standing::Neither => Unmet::ContentUnmarked {
                    part,
                    page: index.saturating_add(1),
                    what: mark_name(mark),
                },
            };
            if !unmet.contains(&breach) {
                unmet.push(breach);
            }
        }
        if survey.truncated() {
            truncated = true;
            unmet.push(Unmet::ContentUnread {
                part,
                page: index.saturating_add(1),
            });
        }
        for (form, painted) in survey.forms() {
            let merged: &mut Painted = forms.entry(form).or_default();
            merged.times = merged.times.saturating_add(painted.times);
            merged.within_content_item |= painted.within_content_item;
        }
        for shown in survey.fonts() {
            let key = (
                shown.font.id,
                if shown.font.id.is_some() {
                    String::new()
                } else {
                    shown.font.name.clone()
                },
            );
            let merged = fonts.entry(key).or_insert_with(|| ShownFont {
                font: shown.font.clone(),
                strings: BTreeMap::new(),
            });
            for (string, rendered) in &shown.strings {
                *merged.strings.entry(string.clone()).or_default() |= *rendered;
            }
        }
    }
    super::xobjects::forms(document, part, &forms, unmet);
    if truncated {
        return;
    }
    for shown in fonts.values() {
        font(document, part, shown, unmet);
    }
}

/// The content-decided font rules over one font.
fn font(document: &Document, part: u32, shown: &ShownFont, unmet: &mut Vec<Unmet>) {
    let label = shown.font.id.map_or_else(
        || format!("/{}", shown.font.name),
        |id| format!("{} {} R", id.number, id.generation),
    );
    let mut found = |rule: FontRule| {
        let breach = Unmet::Font {
            part,
            font: label.clone(),
            rule,
        };
        if !unmet.contains(&breach) {
            unmet.push(breach);
        }
    };
    let dict = &shown.font.dict;
    // Part 1 section 7.21.7 and part 2 section 8.4.5.8 bind "all fonts, regardless of their
    // rendering mode usage", so every string shown is a reference; no ordering matters to a Type 1
    // or Type 3 font, so none is passed.
    if to_unicode_owed(document, dict, &[]) == ToUnicodeOwed::ByReferencedGlyphNames
        && let Some(name) = unlisted_glyph_name(
            document,
            dict,
            &shown.font.name,
            shown.strings.keys().map(Vec::as_slice),
        )
    {
        found(FontRule::ToUnicodeGlyphName(name));
    }
    let embedded = embedding(document, dict);
    if shown.rendered() && matches!(embedded, Embedding::NoDescriptor | Embedding::NoProgram) {
        found(FontRule::NotEmbedded);
    }
    if embedded == Embedding::Type3 {
        // §9.6.4: a Type 3 font is asked by name — the codes its `/Differences` sends to
        // `.notdef` — because it has no program and no glyph 0.
        let notdef = type3_notdef_codes(document, dict);
        let first = shown
            .strings
            .keys()
            .flatten()
            .map(|byte| i64::from(*byte))
            .find(|code| notdef.contains(code));
        // not a repair: the code is one byte of a shown string, which every `u32` holds.
        if let Some(code) = first.and_then(|code| u32::try_from(code).ok()) {
            found(FontRule::Notdef(code));
        }
        return;
    }
    let Some(loaded) = with_its_own_program(document, dict, &shown.font.name) else {
        return;
    };
    truetype_cmap(document, part, shown, dict, &loaded, &mut found);
    let glyphs = program_glyph_count(document, dict);
    let mut asked = BTreeSet::new();
    let (mut notdef, mut undefined, mut width) = (None, None, None);
    // Part 2 section 8.4.5.6's second paragraph; part 1 section 7.21.5 states only widths.
    let downwards = part == 2 && loaded.is_vertical();
    let mut vertical = None;
    for (string, rendered) in &shown.strings {
        for code in loaded.decode(string) {
            // A code is asked once in each mode that matters: every rule asks a rendered showing,
            // and `.notdef` asks every showing "regardless of text rendering mode".
            if !asked.insert((code.value(), *rendered)) {
                continue;
            }
            if notdef.is_none() && notdef_reference(&loaded, code).is_some() {
                notdef = Some(code.value());
            }
            if !rendered {
                continue;
            }
            if undefined.is_none() && !defines(&loaded, glyphs, code) {
                undefined = Some(code.value());
            }
            if width.is_none() && width_disagreement(&loaded, code).is_some() {
                width = Some(code.value());
            }
            if downwards && vertical.is_none() && vertical_disagreement(&loaded, code) {
                vertical = Some(code.value());
            }
        }
    }
    if let Some(code) = notdef {
        found(FontRule::Notdef(code));
    }
    // A `.notdef` reference is also a glyph the program does not define; it is said once, as
    // the rule that names it.
    if let Some(code) = undefined.filter(|code| Some(*code) != notdef) {
        found(FontRule::GlyphUndefined(code));
    }
    if let Some(code) = width {
        found(FontRule::Widths(code));
    }
    if let Some(code) = vertical {
        found(FontRule::VerticalMetrics(code));
    }
}

/// Whether the vertical displacement `font`'s `CIDFont` dictionary states for `code` disagrees with
/// its embedded program's (ISO 14289-2 section 8.4.5.6; ADR 4823): where a composite font is
/// rendered in vertical writing mode and its embedded program "contains information about vertical
/// metrics of the glyphs, this information shall be consistent with the values of the DW2 and W2
/// keys in the font descriptor dictionary".
///
/// `/DW2` and `/W2` are §9.7.4.3's entries of the `CIDFont` dictionary, which is where the clause's
/// "font descriptor dictionary" can only mean. The program's information is `vmtx`'s advance
/// height, compared with `w1`'s vertical component; the position vector is not compared, because
/// the program does not state one — its vertical origin is derived from `VORG` or from a bearing
/// and a glyph's bounds — and ISO 19005-4 section 6.2.10.5's same sentence is read the same way in
/// `pdf-archive`. A program without `vmtx` states nothing and disagrees with nothing.
/// Part 1 section 7.21.6's and part 2 section 8.4.5.7's `cmap` paragraphs, over a rendered
/// `TrueType` font whose own program this tree reads as an sfnt: the inventory its part's wording
/// admits ([`CmapWording`]: part 1 prints ISO 19005-2's words, part 2 ISO 19005-4's), and the
/// Microsoft Unicode subtable a `Differences` array asks for. A program whose `cmap` this tree
/// cannot read is not one whose subtables are missing, so it is not judged.
fn truetype_cmap(
    document: &Document,
    part: u32,
    shown: &ShownFont,
    dict: &pdf_syntax::Dictionary,
    loaded: &pdf_font::LoadedFont,
    found: &mut impl FnMut(FontRule),
) {
    if !shown.rendered() || subtype(document, dict).as_deref() != Some("TrueType") {
        return;
    }
    let (Some(symbolic), Some(subtables)) =
        (is_symbolic(document, dict), loaded.program_cmap_subtables())
    else {
        return;
    };
    let wording = if part == 2 {
        CmapWording::NamedSubtables
    } else {
        CmapWording::NonSymbolicEntries
    };
    if !cmap_admits(&subtables, symbolic, wording) {
        found(FontRule::CmapSubtables(subtables_as_words(&subtables)));
    }
    if !symbolic && differences_without_unicode_cmap(document, dict, &subtables) {
        found(FontRule::DifferencesWithoutUnicodeCmap);
    }
}

fn vertical_disagreement(font: &pdf_font::LoadedFont, code: pdf_font::Code) -> bool {
    let Some(program) = font.program_vertical_advance(code) else {
        return false;
    };
    let ([_, stated], _) = font.vertical_metrics(code);
    !consistent(stated, program)
}

/// Part 1 section 7.3's and part 2 section 8.2.5.28.2's `Figure`, which shall have an `/Alt` or an
/// `/ActualText` — under part 1 an `/Alt` that is not empty —, and part 1 section 7.7's `Formula`,
/// which "shall have an Alt attribute" — each read after the role map, as Annex L reads a type.
/// ADRs 4688 and 4865.
pub(super) fn descriptions(document: &Document, part: u32, unmet: &mut Vec<Unmet>) {
    let Some(tree) = Tree::of(document) else {
        return;
    };
    for (_, child) in tree.walk(document).items {
        let Child::Element(element) = child else {
            continue;
        };
        // The clauses ask that the property be present; an empty `/ActualText` is §14.9.4's
        // replacement by nothing, which is replacement text all the same. Part 1 section 7.3 asks
        // more of an `/Alt` than its presence — an alternative representation "that represents
        // the contents marked with the Figure tag" — and an empty one represents nothing (ADR
        // 4865); part 2 section 8.2.5.28.2 asks for the property.
        let states = |key: &str| matches!(document.get_key(&element, key), Object::String(_));
        let figure_alt = || match document.get_key(&element, "Alt") {
            Object::String(alt) => part == 2 || !pdf_syntax::text_string(&alt).is_empty(),
            _ => false,
        };
        let breach = match tree.standard_role(document, &element) {
            Some(StandardType::Figure) if !figure_alt() && !states("ActualText") => {
                Unmet::Undescribed {
                    part,
                    element: "Figure",
                }
            }
            Some(StandardType::Formula) if part == 1 && !states("Alt") => Unmet::Undescribed {
                part,
                element: "Formula",
            },
            _ => continue,
        };
        if !unmet.contains(&breach) {
            unmet.push(breach);
        }
    }
}
