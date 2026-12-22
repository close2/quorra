//! Part 1's section 7.21 and part 2's section 8.4.5, as far as a font's own dictionaries decide
//! them (ADR 4650), read through the reading `pdf-archive` asks of the same sentences in ISO 19005
//! ([`pdf_font::stated`], ADR 4649).
//!
//! **Which fonts.** Every font a resource dictionary beneath a page names — the page's own, its
//! forms', patterns', Type 3 glyphs' and its annotations' normal appearances'
//! ([`crate::resource_walk`]) — and each `Type0` font's descendant and embedded `CMap`. The rules
//! read here bind fonts by what they are, not by whether they are drawn: section 7.21.3's "any
//! given composite (Type 0) font within a conforming file", section 7.21.6's "All non-symbolic
//! TrueType fonts" and "Symbolic TrueType fonts", and section 7.21.7's "The font dictionary of all
//! fonts, regardless of their rendering mode usage"; part 2's sections 8.4.5.3, 8.4.5.7 and
//! 8.4.5.8 say the same. A font a resource dictionary names and no content stream selects is in
//! the file, so the stated population is the clauses' own.
//!
//! **What is read**, each as both parts print it:
//!
//! - 7.21.3.1 / 8.4.5.3.1: the `CMap`'s and the `CIDFont`'s `Registry` and `Ordering`, unless the
//!   `CMap` is `Identity-H` or `Identity-V`. Their `Supplement` comparison is not read: both parts
//!   print "greater than or equal to", the sentence ISO 19005's working group corrected to "less
//!   than or equal to" for PDF/A (pdf-issues #77, ADR 3582), and whether that correction reaches
//!   the same sentence in ISO 14289 waits on the PDF/UA working group (`doc/questions/A2010`);
//! - 7.21.3.2 / 8.4.5.3.2: an embedded Type 2 `CIDFont`'s `CIDToGIDMap`, a stream or `Identity`;
//! - 7.21.3.3 / 8.4.5.4: a `CMap` named but not predefined, an embedded `CMap` whose dictionary and
//!   program state different write modes, and one that builds on a `CMap` not predefined;
//! - 7.21.6 / 8.4.5.7: a non-symbolic `TrueType` font's `MacRomanEncoding` or `WinAnsiEncoding`,
//!   the Adobe Glyph List names of its `Differences`, and a symbolic one's absent `Encoding`;
//! - 7.21.7 / 8.4.5.8: a `ToUnicode` `CMap` where no exemption the dictionary can show applies,
//!   and the values one maps to.
//!
//! **What is read elsewhere**: the rules that turn on what a content stream shows — embedding
//! (7.21.4.1, 8.4.5.5.1, which bind fonts "used for rendering"), the widths' agreement with the
//! program (7.21.5, 8.4.5.6), the `cmap` subtables of a rendered `TrueType` program (7.21.6,
//! 8.4.5.7), the glyph-name exemption of a Type 1 or Type 3 font's `ToUnicode` (7.21.7, 8.4.5.8)
//! and `.notdef` (7.21.8, 8.4.5.9) — are `content`'s, over the content survey, through
//! [`pdf_font::shown`]'s readings (ADRs 4687 and 4887).

use std::collections::BTreeSet;

use pdf_font::stated::{
    self, CidToGidMap, ToUnicodeOwed, TrueTypeEncoding, UseCMap, cid_to_gid_map,
    collection_disagreements, collection_omissions, descendant, owes_a_cid_to_gid_map,
    to_unicode_owed, undefined_cmap, unlisted_differences, use_cmap, write_modes,
};
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use super::Unmet;
use crate::resource_walk::{Annotations, ResourceWalk};

/// The character collections part 1 section 7.21.7 exempts from a `ToUnicode` `CMap`: Adobe-GB1,
/// Adobe-CNS1, Adobe-Japan1 and Adobe-Korea1, by their orderings.
const PART_1_EXEMPT_ORDERINGS: [&str; 4] = ["GB1", "CNS1", "Japan1", "Korea1"];

/// Part 2 section 8.4.5.8's: Adobe-GB1, Adobe-CNS1, Adobe-Japan1 and Adobe-KR.
const PART_2_EXEMPT_ORDERINGS: [&str; 4] = ["GB1", "CNS1", "Japan1", "KR"];

/// One font rule of part 1 section 7.21 or part 2 section 8.4.5 a font or `CMap` breaches.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum FontRule {
    /// The `CMap` and the `CIDFont` state different `Registry` or `Ordering` strings.
    #[error("states a CMap and a CIDFont of different {0} strings")]
    CollectionDisagrees(&'static str),
    /// The embedded `CMap` or the `CIDFont` states no `CIDSystemInfo`, or one without its
    /// `Registry` or `Ordering`, so the two are not the same.
    #[error("states a CMap and a CIDFont of which one states no {0}")]
    CollectionUnstated(&'static str),
    /// An embedded Type 2 `CIDFont` states no `CIDToGIDMap`, or one that is neither a stream nor
    /// `Identity`.
    #[error("is an embedded Type 2 CIDFont whose CIDToGIDMap is not a stream or Identity")]
    CidToGidMap,
    /// A `Type0` font names a `CMap` the base standard does not predefine.
    #[error("names the CMap {0}, which is neither predefined nor embedded")]
    CMapNotEmbedded(String),
    /// An embedded `CMap`'s dictionary and program state different write modes.
    #[error("embeds a CMap whose dictionary states WMode {0} and whose program states {1}")]
    WriteMode(i64, i64),
    /// An embedded `CMap` builds on a `CMap` that is not predefined.
    #[error("embeds a CMap that builds on a CMap that is not predefined")]
    UseCMap,
    /// A non-symbolic `TrueType` font names neither `MacRomanEncoding` nor `WinAnsiEncoding`.
    #[error("is a non-symbolic TrueType font naming neither MacRomanEncoding nor WinAnsiEncoding")]
    TrueTypeEncoding,
    /// A non-symbolic `TrueType` font's `Differences` names a glyph the Adobe Glyph List does not.
    #[error(
        "is a non-symbolic TrueType font whose Differences names /{0}, outside the Adobe Glyph List"
    )]
    Differences(String),
    /// A symbolic `TrueType` font states an `Encoding`.
    #[error("is a symbolic TrueType font stating an Encoding")]
    SymbolicEncoding,
    /// A rendered `TrueType` font's embedded program carries a `cmap` inventory its part's
    /// first or fourth paragraph does not admit; the inventory as words (ADR 4887).
    #[error("is a rendered TrueType font whose embedded program's cmap carries {0}")]
    CmapSubtables(String),
    /// A rendered non-symbolic `TrueType` font states a `Differences` array while its program's
    /// `cmap` lacks the Microsoft Unicode (3, 1) subtable (ADR 4887).
    #[error(
        "is a non-symbolic TrueType font stating Differences whose embedded program's cmap lacks \
         the Microsoft Unicode (3, 1) subtable"
    )]
    DifferencesWithoutUnicodeCmap,
    /// A Type 1 or Type 3 font states no `ToUnicode` `CMap` and references a glyph whose name is
    /// in neither the Adobe Glyph List nor the Symbol font's set (ADR 4887).
    #[error("states no ToUnicode CMap and references the glyph /{0}, which neither list holds")]
    ToUnicodeGlyphName(String),
    /// A font outside every exemption its dictionary can show states no `ToUnicode` `CMap`.
    #[error("states no ToUnicode CMap and meets no exemption")]
    ToUnicodeAbsent,
    /// A `ToUnicode` `CMap` maps a code to U+0000, U+FEFF or U+FFFE.
    #[error("maps a code to U+{:04X} in its ToUnicode CMap", u32::from(*.0))]
    ToUnicodeValue(char),
    /// The font is used for rendering and embeds no program (part 1 section 7.21.4.1, part 2
    /// section 8.4.5.5.1).
    #[error("is used for rendering and embeds no font program")]
    NotEmbedded,
    /// The embedded program defines no glyph for a code rendered with it (the same sections'
    /// "Embedded fonts shall define all glyphs referenced for rendering").
    #[error("is rendered with code {0}, and its embedded program defines no glyph for it")]
    GlyphUndefined(u32),
    /// A Type 1 font's `/CharSet` omits a glyph its program holds, or names one its program
    /// does not define (part 1 section 7.21.4.2, with ISO 32000-1:2008 Table 122; ADR 5949).
    #[error("states a CharSet that disagrees with its program at /{0}")]
    CharSet(String),
    /// A `CIDFont`'s `/CIDSet` disagrees with the CIDs its program holds (part 1 section
    /// 7.21.4.2).
    #[error("states a CIDSet that disagrees with its program at CID {0}")]
    CidSet(u16),
    /// The dictionary and the program state a rendered code's width differently (part 1 section
    /// 7.21.5, part 2 section 8.4.5.6).
    #[error(
        "is rendered with code {0}, whose width its dictionary and its program state differently"
    )]
    Widths(u32),
    /// A composite font shown in vertical writing mode states, for a rendered code, a vertical
    /// displacement in `/DW2` or `/W2` that its program's `vmtx` states differently (part 2 section
    /// 8.4.5.6's second paragraph; part 1 has no such sentence).
    #[error(
        "is rendered downwards with code {0}, whose vertical displacement its DW2 or W2 and its \
         program's vmtx state differently"
    )]
    VerticalMetrics(u32),
    /// A text-showing operator references `.notdef` (part 1 section 7.21.8, part 2 section
    /// 8.4.5.9).
    #[error("is shown with code {0}, which references the .notdef glyph")]
    Notdef(u32),
}

impl FontRule {
    /// The section of `part` the rule is printed in.
    #[must_use]
    pub fn clause(&self, part: u32) -> &'static str {
        let (one, two) = match self {
            Self::CollectionDisagrees(_) | Self::CollectionUnstated(_) => ("7.21.3.1", "8.4.5.3.1"),
            Self::CidToGidMap => ("7.21.3.2", "8.4.5.3.2"),
            Self::CMapNotEmbedded(_) | Self::WriteMode(..) | Self::UseCMap => {
                ("7.21.3.3", "8.4.5.4")
            }
            Self::TrueTypeEncoding
            | Self::Differences(_)
            | Self::SymbolicEncoding
            | Self::CmapSubtables(_)
            | Self::DifferencesWithoutUnicodeCmap => ("7.21.6", "8.4.5.7"),
            Self::ToUnicodeAbsent | Self::ToUnicodeValue(_) | Self::ToUnicodeGlyphName(_) => {
                ("7.21.7", "8.4.5.8")
            }
            Self::NotEmbedded | Self::GlyphUndefined(_) => ("7.21.4.1", "8.4.5.5.1"),
            Self::CharSet(_) | Self::CidSet(_) => ("7.21.4.2", "8.4.5.5.2"),
            // Part 1 section 7.21.5 is its font metrics section; `VerticalMetrics` is read only
            // under part 2.
            Self::Widths(_) | Self::VerticalMetrics(_) => ("7.21.5", "8.4.5.6"),
            Self::Notdef(_) => ("7.21.8", "8.4.5.9"),
        };
        if part == 2 { two } else { one }
    }
}

/// Every font rule this module reads, each breach once per font.
pub(super) fn fonts(document: &Document, part: u32, unmet: &mut Vec<Unmet>) {
    let exempt: &[&str] = if part == 2 {
        &PART_2_EXEMPT_ORDERINGS
    } else {
        &PART_1_EXEMPT_ORDERINGS
    };
    for (font, dict) in population(document) {
        let mut found = |rule: FontRule| {
            let breach = Unmet::Font {
                part,
                font: font.clone(),
                rule,
            };
            if !unmet.contains(&breach) {
                unmet.push(breach);
            }
        };
        for key in collection_disagreements(document, &dict) {
            found(FontRule::CollectionDisagrees(key));
        }
        for (_, key) in collection_omissions(document, &dict) {
            // The supplements are not compared here; see the module documentation.
            if key != "Supplement" {
                found(FontRule::CollectionUnstated(key));
            }
        }
        if let Some(name) = undefined_cmap(document, &dict) {
            found(FontRule::CMapNotEmbedded(name));
        }
        if stated::subtype(document, &dict).as_deref() == Some("Type0") {
            if let Some((_, cid_font)) = descendant(document, &dict)
                && owes_a_cid_to_gid_map(document, &cid_font)
                && cid_to_gid_map(document, &cid_font) != CidToGidMap::Stated
            {
                found(FontRule::CidToGidMap);
            }
            if let Object::Stream(cmap) = document.get_key(&dict, "Encoding") {
                if let Some((stated, program)) = write_modes(document, &cmap)
                    && stated != program
                {
                    found(FontRule::WriteMode(stated, program));
                }
                if use_cmap(document, &cmap) != UseCMap::Permitted {
                    found(FontRule::UseCMap);
                }
            }
        }
        if matches!(
            stated::non_symbolic_truetype_encoding(document, &dict),
            Some(TrueTypeEncoding::Other(_) | TrueTypeEncoding::Unstated)
        ) {
            found(FontRule::TrueTypeEncoding);
        }
        for name in unlisted_differences(document, &dict) {
            found(FontRule::Differences(name));
        }
        if stated::symbolic_truetype_states_encoding(document, &dict) {
            found(FontRule::SymbolicEncoding);
        }
        // `ByReferencedGlyphNames` is the content walk's question; see the module documentation.
        if to_unicode_owed(document, &dict, exempt) == ToUnicodeOwed::Owed {
            found(FontRule::ToUnicodeAbsent);
        }
        for (_, character) in stated::unusable_to_unicode_values(document, &dict) {
            found(FontRule::ToUnicodeValue(character));
        }
        // Part 2 section 8.4.5.5.2 permits subsets and states nothing of `/CharSet` or `/CIDSet`;
        // part 1 section 7.21.4.2 makes ISO 32000-1's descriptions of both normative.
        if part == 1 {
            if let Some(disagreement) = pdf_font::shown::charset_disagreement(document, &dict)
                && let Some(first) = disagreement
                    .omitted
                    .into_iter()
                    .next()
                    .or(disagreement.undefined.into_iter().next())
            {
                found(FontRule::CharSet(first));
            }
            if let Some(disagreement) = pdf_font::shown::cidset_disagreement(document, &dict)
                && let Some(&cid) = disagreement
                    .unmarked
                    .first()
                    .or(disagreement.absent.first())
            {
                found(FontRule::CidSet(cid));
            }
        }
    }
}

/// Every font a resource dictionary beneath a page names, each indirect one once, with what a
/// report calls it: its object, or the resource name a direct one is filed under.
fn population(document: &Document) -> Vec<(String, Dictionary)> {
    let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
    let mut fonts = Vec::new();
    for page in crate::Pages::new(document).every().into_iter().flatten() {
        for resources in ResourceWalk::of_page(document, &page, Annotations::Appearances) {
            let Some(named) = document.get_key(&resources, "Font").as_dict().cloned() else {
                continue;
            };
            for (name, value) in named.iter() {
                let label = match value.as_reference() {
                    Some(id) if !seen.insert(id) => continue,
                    Some(id) => format!("{} {} R", id.number, id.generation),
                    None => format!("/{}", String::from_utf8_lossy(name.as_bytes())),
                };
                if let Object::Dictionary(dict) = document.resolve(value) {
                    fonts.push((label, dict));
                }
            }
        }
    }
    fonts
}
