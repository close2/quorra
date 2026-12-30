//! What a document says about the size of its glyphs.
//!
//! Advances first, in ISO 32000-2's own order of authority: a simple font's `/Widths`
//! (§9.6.2.1) or a composite font's `/W` (§9.7.4.3), then — for the standard 14, which Table
//! 109 lets state neither — §9.6.2.2's published metrics, and last the substitute program's
//! own charstrings. A substitute outside the fourteen that states no `/Widths` is missing what
//! Table 109 requires, and is laid out by the order ADR 2898 chose on that defect. Whatever shapes the page ends up drawn in, these are the numbers it is
//! laid out by, which is why they are resolved once at load time rather than taken from
//! whichever face happened to answer.
//!
//! Then the two quantities that are not advances: Table 120's `/Ascent` and `/Descent`, which
//! a selection highlight needs and which a descriptor is believed about only within a band
//! (ADR 0216), and §9.7.4.3's vertical displacement and position vector for a font shown in
//! writing mode 1.

use std::borrow::Cow;
use std::collections::BTreeMap;

use pdf_syntax::{Dictionary, Document, Object, Site};
use skrifa::prelude::{LocationRef, Size};
use skrifa::raw::TableProvider;
use skrifa::raw::ps::cff::CffFontRef;
use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::cff;
use crate::glyph_names::GlyphNames;
use crate::loading::{CodeMapping, CodeSet, NOTDEF_GLYPH, within_the_fourteen};
use crate::program::Program;
use crate::runs::{Runs, RunsBuilder};
use crate::standard_metrics;
use crate::substitute;

/// Width of a simple font's code that neither `/Widths` nor `/MissingWidth` covers.
///
/// ISO 32000-2 §9.8.1's Table 120 gives `/MissingWidth` the default value 0, and §9.6.2's
/// Table 109 sends every code outside the declared range to it:
///
/// > For character codes outside the range FirstChar to LastChar , the value of
/// > MissingWidth from the FontDescriptor entry for this font shall be used.
///
/// The default is the clause's and not a preference about how spacing degrades: a producer
/// wanting another width can write it. `issue7439.pdf` is the witness — its one line of text
/// shows code 2 six times against a `/FirstChar` of 3 and a descriptor with no `/MissingWidth`,
/// so any default but 0 opens space six times between `Issue` and `7439` (ADR 0039).
const DEFAULT_WIDTH: f32 = 0.0;

/// Narrows a PDF number to `f32`.
pub(crate) fn narrow(value: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a glyph advance outside f32's range is not an advance"
    )]
    {
        value as f32
    }
}

/// What [`simple_widths`] needs about the font beyond the document's own statements.
#[derive(Clone, Copy)]
pub(crate) struct SimpleMetrics<'a> {
    /// The substitution request, when the font is a stand-in.
    pub(crate) substituted: Option<substitute::Request>,
    /// Whose published metrics answer a font that states no `/Widths`: the substitution
    /// request, or for an embedded program the request its name and descriptor make — under one
    /// of the standard 14 names, that name's (`opening::published_metrics`, `doc/adr/2687`,
    /// `doc/adr/2906`).
    pub(crate) published: Option<substitute::Request>,
    /// Whether the font is one of §9.6.2.2's fourteen, which Table 109 lets omit `/Widths`.
    pub(crate) within_the_fourteen: bool,
    /// Whether the dictionary states a `/FontDescriptor`, the only place Table 120's
    /// `/MissingWidth` can be stated.
    pub(crate) states_descriptor: bool,
    /// The glyph name each code selects, when the font has names.
    pub(crate) names: Option<&'a GlyphNames>,
    /// The font program.
    pub(crate) data: &'a [u8],
    /// Which reader parses `data`, since the advance a program states is read differently
    /// from an sfnt's `hmtx` and from a CFF charstring's leading width operand.
    pub(crate) program: Program,
    /// The parse of a Type 1 `data`, whose `hsbw` widths bytes alone do not carry
    /// ([`crate::type1::Program::horizontal_advance`]).
    pub(crate) type1: Option<&'a crate::type1::Program>,
    /// The glyph §9.6.5.2's `.notdef` names in a name-keyed program, which states an advance
    /// about absence rather than about a character.
    pub(crate) notdef: Option<u16>,
    pub(crate) mapping: &'a CodeMapping,
    pub(crate) units_per_em: f32,
}

/// What the font dictionary's own `/Widths` array states, by character code.
///
/// Separated from [`simple_widths`] because two questions need exactly this and only this —
/// the advances a page is laid out by, and [`substitute_stretch`]'s comparison — and the two
/// fallbacks below it would answer the second one with the substitute's own numbers, which is
/// the comparison agreeing with itself.
///
/// ISO 32000-2 §9.6.2.1, Table 109's `/Widths` row:
///
/// > An array of ( LastChar - FirstChar + 1) numbers, each element being the glyph width for
/// > the character code that equals FirstChar plus the array index.
pub(crate) fn stated_widths(document: &Document, dict: &Dictionary) -> BTreeMap<u32, f32> {
    // `/Widths` is indexed from `/FirstChar`, which Table 109 requires beside it: widths stated
    // with no integer `/FirstChar` are read from code 0, and logged as `WIDTHS_MALFORMED`.
    let first = document.integer_key(dict, "FirstChar");
    if first.is_none() && document.get_key(dict, "Widths").as_array().is_some() {
        widths_malformed(document, dict);
    }
    let first = first.unwrap_or(0);
    let last = document.integer_key(dict, "LastChar");
    let mut widths = BTreeMap::new();
    let array = document.get_key(dict, "Widths");
    let Some(items) = array.as_array() else {
        // not a repair where the entry is absent: Table 109 makes `/Widths` optional for one of
        // the standard 14 fonts, and the widths come from the font's own metrics.
        if !matches!(array, Object::Null) {
            widths_malformed(document, dict);
        }
        return widths;
    };
    for (offset, item) in items.iter().enumerate() {
        let Ok(offset) = i64::try_from(offset) else {
            continue;
        };
        let code = first.saturating_add(offset);
        // Table 109 sends codes outside the declared range to MissingWidth, even when a
        // malformed array has trailing entries. An absent LastChar retains the recovery
        // for a dictionary that never stated a range endpoint.
        if last.is_some_and(|last| code > last) {
            break;
        }
        let Some(width) = document.resolve(item).as_number() else {
            widths_malformed(document, dict);
            continue;
        };
        let Ok(code) = u32::try_from(code) else {
            continue;
        };
        widths.insert(code, narrow(width));
    }
    widths
}

/// Records that the `/Widths` array of `dict` is not an array of numbers (ISO 32000-2 §9.6.2.1
/// Table 109), so that a code was given the missing width instead (ADR 3565).
fn widths_malformed(document: &Document, dict: &Dictionary) {
    crate::repair::noted(
        document,
        &crate::repair::WIDTHS_MALFORMED,
        crate::repair::site(dict, "Widths"),
    );
}

#[cfg(test)]
mod declared_range_tests {
    use super::stated_widths;
    use crate::fixture::font_dictionary;
    use crate::{Code, LoadedFont};

    #[test]
    fn trailing_array_entries_do_not_extend_last_char() {
        // Table 109 sends a code beyond LastChar to Table 120's MissingWidth, not to a
        // trailing entry a malformed Widths array happens to hold.
        let (document, dict) = font_dictionary(
            "/BaseFont /Times-Roman /FirstChar 65 /LastChar 65 /Widths [722 999] \
             /FontDescriptor << /MissingWidth 250 >>",
        );
        let widths = stated_widths(&document, &dict);
        assert_eq!(widths.len(), 1);
        assert_eq!(widths.get(&65), Some(&722.0));
        let font = LoadedFont::load(&document, &dict, "F1").expect("the fixture loads");
        assert!((font.advance(Code::single_byte(66)) - 0.250).abs() < 1e-6);
    }

    #[test]
    fn a_short_array_has_no_invented_widths_and_a_reversed_range_has_none() {
        let (document, dict) = font_dictionary("/FirstChar 65 /LastChar 66 /Widths [722]");
        assert_eq!(stated_widths(&document, &dict).len(), 1);
        let (document, dict) = font_dictionary("/FirstChar 66 /LastChar 65 /Widths [722]");
        assert!(stated_widths(&document, &dict).is_empty());
    }
}

/// Builds a simple font's advance table, in thousandths of an em, and says where it came from
/// when the document stated none outside §9.6.2.2's fourteen.
///
/// `/Widths` is the document's own statement and always wins — [`stated_widths`] is what the
/// caller hands in, and a font that states it has nothing to record.
///
/// **Inside §9.6.2.2's fourteen**, which Table 109 lets omit `/Widths` ("Required; optional in
/// PDF 1.0-1.7 for the standard 14 fonts"), the published metrics answer first and the program
/// this reader draws answers what they do not name (`.notdef` above all, `issue4304`): that is
/// the layout the table admits, so nothing is recorded (ADR 0007, ADR 2687). A code naming a
/// glyph neither the metrics nor that program hold, in a font stated by name alone, is advanced
/// by the program's `.notdef` ([`notdef_advanced`], ADR 2942), and the third answer names those
/// codes.
///
/// **Outside the fourteen** the font is missing an array the table requires, and the file states
/// no layout. The owner's order on that defect (`doc/questions/A859`, ADR 2898), the same on every
/// route: the embedded program's own advance for a code that reaches a glyph other than
/// `.notdef` — Table 109's "consistent with the actual widths given in the font program" — then
/// the resembling standard font's published metrics, then Table 120's `/MissingWidth`, which
/// [`crate::LoadedFont::advance`] supplies as the default width; a font stating no descriptor has
/// no `/MissingWidth` to read, so its last step, and a code outside a `/Widths` range it does
/// state, is the advance of the glyph its drawn face paints ([`painted_glyph_widths`], ADR 3046).
/// A substitute's face is no program
/// of the file's and is not the first step. The second answer records which steps answered, for
/// the report the caller owes and the archive's `layout-from-this-viewer`.
///
/// Resolved once here rather than at each lookup, so [`crate::LoadedFont::advance`] stays free of
/// work and of allocation on the per-character path.
pub(crate) fn simple_widths(
    stated: BTreeMap<u32, f32>,
    font: SimpleMetrics<'_>,
) -> (BTreeMap<u32, f32>, Option<SuppliedWidths>, CodeSet) {
    if !stated.is_empty() {
        // The file's own `/Widths` govern every code in its range; a code outside it is sent to a
        // `/MissingWidth` that a dictionary with no descriptor does not state (ADR 3046).
        let mut stated = stated;
        let by_notdef = painted_glyph_widths(font, &mut stated);
        return (stated, None, by_notdef);
    }
    let Some(request) = font.published else {
        return (stated, None, CodeSet::default());
    };
    let standard = standard_metrics::StandardFont::for_request(request);
    let resembling = resembling_widths(standard, font.names);
    if font.within_the_fourteen {
        let mut widths = resembling;
        // An embedded Type 1 program under one of the fourteen names is not asked: a code the
        // published metrics do not name keeps `/MissingWidth` there (ADR 2687), where a
        // substitute's face answers `.notdef` (`issue4304`).
        let asked = SimpleMetrics {
            type1: None,
            ..font
        };
        for (code, width) in program_widths(asked, |code, _| !widths.contains_key(&code)) {
            widths.entry(code).or_insert(width);
        }
        let by_notdef = notdef_advanced(font, &mut widths);
        return (widths, None, by_notdef);
    }
    let mut widths = if font.substituted.is_some() {
        BTreeMap::new()
    } else {
        program_widths(font, |_, glyph| {
            glyph != NOTDEF_GLYPH && Some(glyph) != font.notdef
        })
    };
    let from_program = widths.len();
    for (code, width) in resembling {
        widths.entry(code).or_insert(width);
    }
    let from_standard = widths.len().saturating_sub(from_program);
    let by_notdef = painted_glyph_widths(font, &mut widths);
    let supplied = SuppliedWidths {
        from_program,
        from_standard,
        from_drawn_face: widths
            .len()
            .saturating_sub(from_program)
            .saturating_sub(from_standard),
        standard,
    };
    (widths, Some(supplied), by_notdef)
}

/// The width of a code a font drawn from a substitute and stating no `/FontDescriptor` gives no
/// width to — every code outside its `/Widths` range, or, where it states no `/Widths` and is not
/// one of the fourteen, every code ADR 2898's first two steps left: the advance of the glyph the
/// drawn face paints for it, its own glyph of that name or its `.notdef` for a name it lacks or an
/// empty slot. The codes advanced by `.notdef` are returned (ADR 3046).
///
/// Table 109's `/Widths` row sends a code outside the range to the `/MissingWidth` of the font's
/// `/FontDescriptor`, and ADR 2898's third step is the same entry; Table
/// 120 is the font descriptor's table, so a dictionary with no descriptor states no such entry,
/// and the default of an entry the font never states is no statement either. What remains is
/// §9.2.4's: "the Tj operator shall position the consecutive glyphs of a string according to
/// their widths", a glyph's width being "the distance the current text position shall move (by
/// translating text space) when the glyph is painted", and §9.6.5.2's choice of the glyph painted
/// for a name the program lacks:
///
/// > If an encoding maps to a character name that does not exist in the Type 1 font program, the
/// > .notdef glyph shall be substituted.
///
/// That is ADR 2942's reading of a name-alone standard font, which has no descriptor either, and
/// it answers the same codes the same way here: a page no longer sets the next glyph on top of a
/// painted one. A font that states a descriptor keeps ADR 2898's `/MissingWidth`, stated or 0.
fn painted_glyph_widths(font: SimpleMetrics<'_>, widths: &mut BTreeMap<u32, f32>) -> CodeSet {
    if font.substituted.is_none() || font.states_descriptor {
        return CodeSet::default();
    }
    let drawn = SimpleMetrics {
        type1: None,
        ..font
    };
    for (code, width) in program_widths(drawn, |code, _| !widths.contains_key(&code)) {
        widths.entry(code).or_insert(width);
    }
    notdef_advanced(font, widths)
}

/// Advances each code of one of the fourteen stated by name alone that names a glyph the drawn
/// program does not hold, or names none, by that program's `.notdef`, and returns those codes
/// (ADR 2942, ADR 2948).
///
/// The text decides it, and nothing in it is a choice. §9.6.5.2 says which glyph such a code
/// shows:
///
/// > If an encoding maps to a character name that does not exist in the Type 1 font program, the
/// > .notdef glyph shall be substituted.
///
/// §9.2.4 says what moves the text position: "the Tj operator shall position the consecutive
/// glyphs of a string according to their widths", a glyph's width being "the distance the current
/// text position shall move (by translating text space) when the glyph is painted". The only other
/// statement Table 109 could make is `/Widths`' sentence sending a code outside `/FirstChar` to
/// `/LastChar` to the descriptor's `/MissingWidth`, and a dictionary stated by name alone has
/// neither the range nor the descriptor, so it binds nothing here. §9.8.1's Table 120 agrees with
/// the painted glyph's width where an entry is stated:
///
/// > This shall have a predictable effect only if all such codes map to glyphs whose actual
/// > widths are the same as the value of the MissingWidth entry.
///
/// Every such code paints the one `.notdef`, so it advances by that glyph's width, never by the 0
/// an absent entry defaults to. A dictionary that states a descriptor keeps its `/MissingWidth`,
/// stated or 0 (ADR 2687). Glyph 0 is the `.notdef` of every face a substitute is drawn from
/// ([`NOTDEF_GLYPH`]).
///
/// A code the encoding assigns no character to — an empty slot, such as `StandardEncoding`'s
/// codes below 32 — takes the same advance (ADR 2948). §9.6.5.1: "Except for Type 3 fonts, every
/// font program shall have a built-in encoding", which §9.6.5.2 makes "an 'encoding' array that is
/// part of the font program", and a dictionary's `/Encoding` "shall override a Type 1 font's
/// mapping from character codes to character names" without changing what that mapping is. The
/// Adobe Type 1 Font Format, a normative reference, indexes the array by every code to obtain a
/// name, and builds it by first putting `/.notdef` in each of its 256 slots. A code no character was assigned to therefore names `.notdef`, which §9.6.5.2
/// requires of every program ("All Type 1 font programs shall contain an actual glyph named
/// .notdef"), and §9.2.4 moves the text position by that glyph's width.
fn notdef_advanced(font: SimpleMetrics<'_>, widths: &mut BTreeMap<u32, f32>) -> CodeSet {
    let mut by_notdef = CodeSet::default();
    if font.substituted.is_none() || font.states_descriptor {
        return by_notdef;
    }
    let CodeMapping::Named(table) = font.mapping else {
        return by_notdef;
    };
    let absent: Vec<u32> = table
        .iter()
        .zip(font.names.into_iter().flat_map(|names| names.iter()))
        .enumerate()
        .filter(|(_, (glyph, _))| glyph.is_none())
        // not a repair: a position in this reader's code table, an index that fits a u32 — no
        //   value of the file's.
        .filter_map(|(code, _)| u32::try_from(code).ok())
        .filter(|code| !widths.contains_key(code))
        .collect();
    if absent.is_empty() {
        return by_notdef;
    }
    let Some(Some(width)) = glyph_advances(font, &[NOTDEF_GLYPH]).into_iter().next() else {
        return by_notdef;
    };
    for code in absent {
        widths.insert(code, width / font.units_per_em * 1000.0);
        by_notdef.insert(code);
    }
    by_notdef
}

/// [`simple_widths`]'s order for a font with no program to ask: the published metrics of the
/// standard font `request` resembles for each code's glyph name, and Table 120's `/MissingWidth`
/// for the rest, said as [`SuppliedWidths`].
///
/// The metrics-only route's (ADR 1094): a program refused with no substitute to draw from still
/// places its codes, and where the dictionary states no `/Widths` outside the fourteen the order
/// on that defect is the one every other route takes (`doc/questions/A868`, ADR 2898).
pub(crate) fn unprogrammed_widths(
    request: substitute::Request,
    names: Option<&GlyphNames>,
) -> (BTreeMap<u32, f32>, SuppliedWidths) {
    let standard = standard_metrics::StandardFont::for_request(request);
    let widths = resembling_widths(standard, names);
    let supplied = SuppliedWidths {
        from_program: 0,
        from_standard: widths.len(),
        from_drawn_face: 0,
        standard,
    };
    (widths, supplied)
}

/// The published advance of each code's glyph name in the standard face `standard`, for the codes
/// whose name that face's metrics carry (§9.6.2.2's fourteen, `standard_metrics`).
pub(crate) fn resembling_widths(
    standard: standard_metrics::StandardFont,
    names: Option<&GlyphNames>,
) -> BTreeMap<u32, f32> {
    let mut widths = BTreeMap::new();
    for (code, glyph_name) in names.into_iter().flat_map(|names| names.iter().enumerate()) {
        let Ok(code) = u32::try_from(code) else {
            continue;
        };
        if let Some(width) = standard.width(glyph_name.as_ref()) {
            widths.insert(code, width);
        }
    }
    widths
}

/// Where a simple font outside §9.6.2.2's fourteen that states no `/Widths` takes its advances.
///
/// ISO 32000-2 §9.6.2.1's Table 109 makes `/Widths` "Required; optional in PDF 1.0-1.7 for the
/// standard 14 fonts", so such a font is missing an entry the standard requires and states no
/// layout of its own. The advances it is drawn at are this reader's choice on the file's defect
/// (`doc/questions/A859`, ADR 2898), and this says which steps of that choice answered: a caller
/// reports it ([`Self::detail`]) and the archive writes it as the layout this viewer drew.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SuppliedWidths {
    /// Codes whose advance is the embedded program's own, for the glyph the code reaches.
    pub from_program: usize,
    /// Codes whose advance is the published metric of [`Self::standard`] for the code's name.
    pub from_standard: usize,
    /// Codes of a font stating no descriptor whose advance is the glyph the drawn face paints
    /// for them, its `.notdef` where it holds none, because no `/MissingWidth` is stated (ADR
    /// 3046).
    pub from_drawn_face: usize,
    /// The standard font whose metrics the font's name and descriptor resemble.
    pub standard: standard_metrics::StandardFont,
}

impl SuppliedWidths {
    /// The sentence a page owes for a font laid out this way, naming `font` as the page did.
    #[must_use]
    pub fn detail(&self, font: &str) -> String {
        let rest = if self.from_drawn_face == 0 {
            String::from("every other code by Table 120's /MissingWidth")
        } else {
            format!(
                "{} by the drawn face's own glyph or its .notdef, since no font descriptor \
                 states a /MissingWidth",
                self.from_drawn_face
            )
        };
        format!(
            "font {font} states no /Widths, which ISO 32000-2 Table 109 requires outside the \
             fourteen standard fonts, so its layout is this viewer's: {} codes by the font \
             program's own advances, {} by {:?}'s published metrics and {rest}",
            self.from_program, self.from_standard, self.standard
        )
    }
}

/// The horizontal scale a substituted face's *outlines* are drawn at.
///
/// # What the standard says, and what it leaves open
///
/// ISO 32000-2 §9.6.2.1's Table 109 binds a document's `/Widths` to the font program the
/// document meant:
///
/// > These widths shall be consistent with the actual widths given in the font program.
///
/// So a `/Widths` array is not only a layout instruction; it is the file's own statement of how
/// wide the *shapes* of the absent font were. §9.8.1 says the descriptor exists for exactly this
/// purpose —
///
/// > These font metrics provide information that enables a PDF processor to synthesise a
/// > substitute font or select a similar font when the font program is unavailable.
///
/// — and states no `shall` about what a processor does with it, while §9.5's NOTE 5 puts the
/// choice of substitute outside the standard altogether. So *this* is a documented choice in a
/// place the standard leaves open, and the choice is to believe the file's own numbers rather
/// than the face this machine happened to offer.
///
/// **The axis is the standard's.** Table 120's `/FontStretch` names nine values "ordered from
/// narrowest to widest" and then says "\[t]he specific interpretation of these values varies from
/// font to font": the standard names the axis a face's width lives on and declines to number it,
/// and `/Widths` numbers it without naming it. Scaling horizontally and leaving the vertical
/// alone is that axis and not a general distortion.
///
/// # The construction
///
/// The **median** over the declared codes of (the width the file states) ÷ (the advance the
/// chosen face states for the glyph that code reaches). One number per font, applied to every
/// outline it draws; the advances themselves are untouched, because they are already the file's.
///
/// - A median rather than a mean, because a handful of codes reaching a differently-shaped glyph
///   in the substitute must not move a font-wide number; over `bug1671312_ArialNarrow.pdf`'s 218
///   comparable codes the median is 0.8201 and the mean 0.8594, and the mean is pulled by the
///   codes whose glyph names the face answers with something unrelated.
/// - **And a median is wrong where more than half the array is filler, which is a real shape and
///   is written down rather than tuned around.** `issue20489.pdf`'s `/ArialUnicodeMS` declares
///   codes 30 to 255 and states honest widths for the Latin ones its title block shows — 71 of
///   them within a fiftieth of 0.93 — while a third of the array sits at 0.3 to 0.4, which no cut
///   of a typeface is. The median lands at 0.688, so that page's letters are drawn narrower than
///   its own letters ask for. A mode over the ratios answers 0.928 there and was measured; it was
///   not taken, because on `non-embedded-NuptialScript.pdf` — a script face standing in for a
///   serif, where the ratios are genuinely diffuse rather than a cluster plus junk — the mode
///   picks 0.666 against the median's 0.799 and draws the line visibly too thin. Two estimators,
///   each better on one page and worse on the other, is not a discovery about the standard, and
///   choosing between them on which page looks nicer is the curve-fitting `CLAUDE.md` forbids. So
///   the simpler statistic stands and the cost is recorded: ADR 0358 names the file that would
///   settle it, which is one whose own array says which of its codes it means.
/// - Codes stating a width of zero are skipped: a subset's `/Widths` is padded with zeros, which
///   is a silence rather than a zero-wide glyph (the same reading
///   `the_pdf_widths_agree_with_the_font_programs_own_advances` already takes).
/// - A code reaching [`crate::loading::NOTDEF_GLYPH`] is skipped, because §9.6.5.2 makes that
///   glyph what a *name the program does not have* resolves to — its advance is a statement about
///   absence rather than about this character.
/// - Below [`MIN_STRETCH`] nothing is applied. A file whose widths disagree with every glyph of
///   the face by more than a factor of two is not describing a narrower cut of the same design;
///   the likelier reading is that the codes are reaching the wrong glyphs, and halving a glyph
///   twice over would put a confident wrong mark on the page.
///
/// # The rule condenses and never expands, and the asymmetry is what an advance *is*
///
/// §9.2.4 makes a width the glyph's **displacement** — the distance to where the next one
/// starts — so it bounds the ink from above and not from below. A substitute whose ink is
/// *wider* than the width the file states contradicts the file, visibly: the letters collide
/// where the document says there is a gap. A substitute whose ink is *narrower* contradicts
/// nothing at all; the file has said the absent font set that glyph with more room around it,
/// and room is a spacing statement the advance already carries. Widening the shape to fill it
/// would invent ink out of white space, which is the same mistake in the other direction and is
/// the one trap 5 is about.
///
/// So a median at or above one is [`NO_STRETCH`]. Measured on the corpus before the asymmetry
/// was written down, the three pages whose fonts wanted expanding — `issue9291.pdf` at 1.0665,
/// `issue7835.pdf` at 1.1978 and `issue7454.pdf` — were the only ones of eleven that got
/// *worse* against the references, and the ones that wanted condensing improved.
///
/// Only a *substituted* font is scaled. An embedded program's outlines are the ones the producer
/// shipped, and a disagreement between them and `/Widths` is the producer's own — repairing it
/// here would hide the mapping defect that check exists to find.
fn substitute_stretch(stated: &BTreeMap<u32, f32>, font: SimpleMetrics<'_>) -> f32 {
    if font.substituted.is_none() {
        return NO_STRETCH;
    }
    let own = program_widths(font, |code, glyph| {
        glyph != NOTDEF_GLYPH && stated.get(&code).is_some_and(|w| *w > 0.0)
    });
    let mut ratios: Vec<f32> = own
        .iter()
        .filter(|(_, advance)| **advance > 0.0)
        .filter_map(|(code, advance)| Some(stated.get(code)? / advance))
        .collect();
    ratios.sort_by(f32::total_cmp);
    // The median takes the value at a position rather than an average of two: the statistic is
    // "a scale one of these glyphs actually states", and averaging two of them invents a third.
    let Some(median) = ratios.get(ratios.len().saturating_sub(1) / 2) else {
        return NO_STRETCH;
    };
    if (MIN_STRETCH..NO_STRETCH).contains(median) {
        *median
    } else {
        NO_STRETCH
    }
}

/// A simple font's advances and the scale its outlines are drawn at, from one reading.
///
/// The two answers travel together because they come from the same array read once: `/Widths`
/// is where the glyphs go *and* how wide the absent font drew them ([`substitute_stretch`]),
/// and the fallbacks [`simple_widths`] applies to the first must not reach the second.
pub(crate) fn simple_advances(
    document: &Document,
    dict: &Dictionary,
    font: SimpleMetrics<'_>,
) -> (BTreeMap<u32, f32>, f32, Option<SuppliedWidths>, CodeSet) {
    let stated = stated_widths(document, dict);
    let stretch = substitute_stretch(&stated, font);
    let (widths, supplied, by_notdef) = simple_widths(stated, font);
    (widths, stretch, supplied, by_notdef)
}

/// A face drawn as it is: the answer for every font that is not a substitute.
pub(crate) const NO_STRETCH: f32 = 1.0;

/// The narrowest a substituted face is condensed to.
///
/// Not a tuned constant but a refusal: see [`substitute_stretch`]. Half is where a horizontal
/// scale stops being a description of a typeface and starts being evidence that the two sides of
/// the comparison are not about the same glyphs. There is no constant at the other end, because
/// the other end is [`NO_STRETCH`] and the argument for it is the clause's rather than a bound's.
const MIN_STRETCH: f32 = 0.5;

/// Fills a width table from the font program's own advances, for the codes `wanted` accepts.
///
/// Two callers, asking opposite questions of the same table. [`simple_widths`] asks it for the
/// codes of a font stating no `/Widths` — inside the fourteen the codes the published metrics left,
/// outside them every code reaching a glyph other than `.notdef` — and [`substitute_stretch`] asks
/// it for exactly the codes the document *did* state a width for, because the comparison is
/// between the two statements. `wanted` is handed the glyph as well as the code so that the
/// second can decline `.notdef` without this function deciding what that means.
///
/// **Ten of the fourteen compiled-in standard faces are bare CFF programs, and this function
/// reads them**: `skrifa`'s `FontRef` parses an sfnt container and refuses a bare CFF, and an
/// unanswered code would fall to `/MissingWidth`'s default of 0 (Table 120). `issue4304.pdf`
/// is what that costs — `/Differences [32 /.notdef …]` over a non-embedded `/Times-Roman`, so
/// §9.2.4's horizontal displacement for the code the page uses as a space would come from
/// nowhere and the page would draw *Wordsthatshouldhavespacesbetweenthem.*
fn program_widths(
    font: SimpleMetrics<'_>,
    wanted: impl Fn(u32, u16) -> bool,
) -> BTreeMap<u32, f32> {
    let mut widths = BTreeMap::new();
    let CodeMapping::Named(table) = font.mapping else {
        return widths;
    };
    let asked: Vec<(u32, u16)> = table
        .iter()
        .enumerate()
        // not a repair: a position in this reader's code table, an index that fits a u32; a code
        //   with no glyph is skipped, and nothing is put in its place.
        .filter_map(|(code, glyph)| Some((u32::try_from(code).ok()?, (*glyph)?)))
        .filter(|(code, glyph)| wanted(*code, *glyph))
        .collect();

    let glyphs: Vec<u16> = asked.iter().map(|(_, glyph)| *glyph).collect();
    let advances = glyph_advances(font, &glyphs);

    for ((code, _), advance) in asked.iter().zip(advances) {
        let Some(advance) = advance else { continue };
        widths.insert(*code, advance / font.units_per_em * 1000.0);
    }
    widths
}

/// The advance each of `glyphs` states in `font`'s program, in the program's own units; `None`
/// where the program states none for that glyph, and nothing at all where it cannot be read.
fn glyph_advances(font: SimpleMetrics<'_>, glyphs: &[u16]) -> Vec<Option<f32>> {
    match font.program {
        Program::Sfnt => {
            let Ok(program) = FontRef::new(font.data) else {
                return Vec::new();
            };
            let metrics = program.glyph_metrics(Size::unscaled(), LocationRef::default());
            glyphs
                .iter()
                .map(|glyph| metrics.advance_width(GlyphId::from(*glyph)))
                .collect()
        }
        Program::BareCff => {
            let Ok(advances) = cff::advances(font.data, glyphs) else {
                return Vec::new();
            };
            advances
        }
        // A substitute is never a bare Type 1 program: `substitute::Format` offers an sfnt
        // or a bare CFF and nothing else, so this is an embedded one outside the fourteen, whose
        // `hsbw` widths are read from the parse the font keeps.
        Program::Type1 => {
            let Some(program) = font.type1 else {
                return Vec::new();
            };
            glyphs
                .iter()
                // not a repair: a glyph the program yields no advance for is left without one here;
                //   nothing is put in its place.
                .map(|glyph| program.horizontal_advance(*glyph).ok().flatten())
                .collect()
        }
    }
}

/// One glyph's advance as the *embedded font program* states it, in the program's own units.
///
/// The second of the two numbers ISO 32000-2 §9.6.2.1's Table 109 requires to agree:
///
/// > These widths shall be consistent with the actual widths given in the font program.
///
/// Everything else in this module resolves the *document's* statement, because that is what a
/// page is laid out by; this reads the program's, which is what makes the two comparable. It
/// is the same quantity [`program_widths`] collects and deliberately not the same function:
/// that one fills a whole table for a substituted font at load time and opens the program once
/// for the batch, while this answers about one glyph and is asked by a caller — a conformance
/// check — that has a handful of codes rather than 256.
///
/// `None` where this crate's reader for the format states no advance: a `TrueType` glyph
/// outside `hmtx`, a Type 2 charstring the evaluator cannot read (one that omits its width
/// states the Private DICT's `defaultWidthX`, 0 by default — [`cff::advances`]), or a bare Type 1
/// program, whose `hsbw` width
/// [`crate::type1::Program::advance`] reads from the parse a loaded font keeps, which bytes alone
/// do not carry. An absence here is a fact about this reader, never about the file.
pub(crate) fn program_advance(program: Program, data: &[u8], glyph: u16) -> Option<f32> {
    match program {
        Program::Sfnt => {
            // not a repair: a program this reader cannot open states no advance: the answer is
            //   None, and no width is invented.
            let font = FontRef::new(data).ok()?;
            // `hmtx` states one record per glyph only up to `numberOfHMetrics` and then bare
            // side bearings, so a reader asked about a glyph past the end is handed the last
            // record — the monospaced tail the format is defined with. That is the right answer
            // for a glyph the font *has* and a wrong one for a glyph index past `maxp`, which is
            // where a code resolved by something other than the font's own tables lands.
            // not a repair: an unreadable maxp leaves the glyph's place unknown: the answer is
            //   None, not a width.
            if u32::from(glyph) >= font.maxp().ok()?.num_glyphs().into() {
                return None;
            }
            font.glyph_metrics(Size::unscaled(), LocationRef::default())
                .advance_width(GlyphId::from(glyph))
        }
        Program::BareCff => cff::advances(data, &[glyph])
            // not a repair: a charstring this reader cannot evaluate states no advance: the
            //   answer is None, and nothing is put in its place.
            .ok()?
            .first()
            .copied()
            .flatten(),
        Program::Type1 => None,
    }
}

/// One glyph's advance as an `OpenType` program's `CFF ` table states it, in ems.
///
/// An sfnt with PostScript outlines states each advance twice — in `hmtx`, which
/// [`program_advance`] reads, and as the leading width of the glyph's Type 2 charstring in the
/// `CFF ` table (Adobe Technical Note #5177 section 3.1) — and the second is in the table's own
/// scale, its `FontMatrix`, which need not be the reciprocal of `head`'s `unitsPerEm`. So this
/// answers in ems rather than in units a caller would divide by the wrong em.
///
/// `None` for every other program — a `glyf` sfnt, a bare CFF whose charstrings
/// [`program_advance`] already reads, a Type 1 program — and for a glyph the table's charstrings
/// cannot be evaluated for, which is a fact about this reader.
pub(crate) fn program_charstring_advance(program: Program, data: &[u8], glyph: u16) -> Option<f32> {
    if program != Program::Sfnt {
        return None;
    }
    let table = crate::sfnt::table(data, *b"CFF ")?;
    // not a repair: a FontMatrix that gives no usable em states no advance in ems: the answer
    //   is None, and no unit is assumed.
    let units = cff::units_per_em(table).ok().filter(|units| *units > 0.0)?;
    let width = cff::advances(table, &[glyph])
        // not a repair: a charstring this reader cannot evaluate states no advance: the
        //   answer is None, and nothing is put in its place.
        .ok()?
        .first()
        .copied()
        .flatten()?;
    Some(width / units)
}

/// One glyph's advance *height* as the embedded program states it, in the program's own units.
///
/// OpenType's `vmtx` is the program-side counterpart of §9.7.4.3's `w1` for a font shown in
/// writing mode 1, and it is stated as a positive distance downward where `w1`'s vertical
/// component is negative — the caller negates, because the sign is PDF's convention rather
/// than the table's.
///
/// `None` for a program that carries no `vmtx`, which is most of them: a face that was never
/// meant to be set vertically states nothing here, and that is an absence of a *statement*
/// rather than a disagreement with one. `None` too for a bare CFF or Type 1 program, neither
/// of which has anywhere to put the table.
pub(crate) fn program_advance_height(program: Program, data: &[u8], glyph: u16) -> Option<f32> {
    if program != Program::Sfnt {
        return None;
    }
    let advance = FontRef::new(data)
        // not a repair: a program this reader cannot open states no vertical advance: the answer
        //   is None, and nothing is invented.
        .ok()?
        .vmtx()
        // not a repair: a program without a readable vmtx states no vertical advance: the answer
        //   is None, and nothing is put in its place.
        .ok()?
        .advance(GlyphId::from(glyph))?;
    Some(f32::from(advance))
}

/// Collects `/W` widths for a composite font.
///
/// The array mixes two forms: `c [w1 w2 ...]` gives consecutive codes, and `c1 c2 w` gives
/// one width for a whole range. Each is kept as the run it is written as rather than expanded
/// CID by CID ([`Runs`], ADR 1596), so a range costs the same whatever it spans.
///
/// ISO 32000-2 §9.7.4.3 on a CID that appears twice: "specifying a given CID value more than
/// once should not be done. In the case where it is done, the first specification is the one
/// that shall be used." [`RunsBuilder`] keeps the first.
pub(crate) fn composite_widths(document: &Document, descendant: &Dictionary) -> Runs<f32> {
    let mut widths = RunsBuilder::default();
    let array = document.get_key(descendant, "W");
    let Some(items) = array.as_array() else {
        return widths.finish();
    };
    let at = |index: usize| items.get(index).map(|item| resolved(document, item));

    let mut index = 0usize;
    let mut malformed = false;
    while let Some(first) = at(index) {
        let Some(first) = document
            .integer(&first, Site::WholeFile)
            // A first element that is no CID ends the read, and the array is logged as
            // CID_WIDTHS_MALFORMED below.
            .and_then(|value| u32::try_from(value).ok())
        else {
            malformed = true;
            break;
        };
        match at(index.saturating_add(1)).as_deref() {
            Some(Object::Array(list)) => {
                widths.list(
                    first,
                    list.iter().map(|item| {
                        let width = resolved(document, item).as_number().map(narrow);
                        malformed |= width.is_none();
                        width
                    }),
                );
                index = index.saturating_add(2);
            }
            Some(second) => {
                let Some(last) = document
                    .integer(second, Site::WholeFile)
                    // A range end that is no CID ends the read, and the array is logged as
                    // CID_WIDTHS_MALFORMED below.
                    .and_then(|value| u32::try_from(value).ok())
                else {
                    malformed = true;
                    break;
                };
                let Some(width) = at(index.saturating_add(2)).and_then(|item| item.as_number())
                else {
                    malformed = true;
                    break;
                };
                widths.range(first, last, narrow(width));
                index = index.saturating_add(3);
            }
            None => {
                malformed = true;
                break;
            }
        }
    }

    if malformed {
        crate::repair::noted(
            document,
            &crate::repair::CID_WIDTHS_MALFORMED,
            crate::repair::site(descendant, "W"),
        );
    }
    widths.finish()
}

/// An element of a `/W` or `/W2` array, followed if it is a reference and borrowed if it is not —
/// a nested `c [w1 w2 …]` array is read where it lies rather than copied whole.
fn resolved<'a>(document: &Document, item: &'a Object) -> Cow<'a, Object> {
    match item {
        Object::Reference(_) => Cow::Owned(document.resolve(item)),
        direct => Cow::Borrowed(direct),
    }
}

/// The width of every code the font dictionary's `/Widths` does not cover.
///
/// §9.8.3's Table 120 names `/MissingWidth` for exactly that, on the *font descriptor* this
/// function is handed, and gives it a default; see [`DEFAULT_WIDTH`], which is the whole
/// subject. It is not §9.6.2's Table 109, the Type 1 font dictionary — `/Widths`,
/// `/FirstChar`, `/LastChar` and no `/MissingWidth` anywhere in it.
/// Whether the descriptor's `/Flags` sets the bit `mask` names.
///
/// ISO 32000-2 §9.8.2:
///
/// > The value of the Flags entry in a font descriptor shall be an unsigned 32-bit integer
/// > containing flags specifying various characteristics of the font. Bit positions within the
/// > flag word are numbered from 1 (low-order) to 32 (high-order).
///
/// One reader for every consumer, so that a value the sentence excludes — negative, or wider
/// than 32 bits — gets one answer everywhere rather than one per module: it is not a flags
/// word, and it is read as no entry at all, every flag clear. That is the reading that adds
/// nothing. A malformed word might be a signed serialisation of the writer's bits or might be
/// anything, and guessing would make the Symbolic bit — the one §9.6.5.4 hangs a whole
/// encoding on — depend on the guess. `pdf-model/examples/font_flags_census` counts how often
/// a corpus writes one.
///
/// `mask` is the bit's value, `1 << (position − 1)`; the callers name theirs by Table 121's
/// position.
pub(crate) fn flag(document: &Document, descriptor: &Dictionary, mask: u32) -> bool {
    descriptor_flags(document, descriptor) & mask != 0
}

/// The descriptor's `/Flags` word, every bit clear where the entry is absent or is not the
/// unsigned 32-bit integer ISO 32000-2 §9.8.2 requires — `flag`'s reading, for a reader outside
/// this crate that tests the bits itself.
///
/// Table 120 requires the entry of every font descriptor, so both readings are the file's
/// departure, logged as `FLAGS_UNUSABLE`. The log places it at the entry where the file writes
/// that as an indirect object and otherwise at the whole file: this reader is handed the
/// descriptor's dictionary, not the reference that named it.
#[must_use]
pub fn descriptor_flags(document: &Document, descriptor: &Dictionary) -> u32 {
    let word = document
        .integer_key(descriptor, "Flags")
        .and_then(|flags| u32::try_from(flags).ok());
    word.unwrap_or_else(|| {
        crate::repair::noted(
            document,
            &crate::repair::FLAGS_UNUSABLE,
            crate::repair::site(descriptor, "Flags"),
        );
        0
    })
}

pub(crate) fn missing_width(document: &Document, descriptor: Option<&Dictionary>) -> f32 {
    descriptor
        .map(|descriptor| document.get_key(descriptor, "MissingWidth"))
        .and_then(|value| value.as_number())
        .map_or(DEFAULT_WIDTH, narrow)
}

/// The em, in the glyph-space units a font descriptor's dimensions are stated in.
///
/// ISO 32000-2 §9.8.1 puts every entry of Table 120 in that space —
///
/// > All dimensional values shall be units in glyph space.
///
/// — and §9.2.4 says how big one of them is:
///
/// > For all font types except Type 3, the units of glyph space are one-thousandth of a unit of
/// > text space
///
/// A text space unit is the font size (§9.4.4), so a thousand glyph-space units is one em at
/// whatever size the text is set. That is what makes a *band* on these entries derivable rather
/// than invented: they are not free numbers, they are multiples of a fixed quantity.
const EM: f32 = 1000.0;

/// The height of one line of text, as the standard's own multiple of the font size.
///
/// §14.8.5.4.4's Table 380 defines a `/LineHeight` of `Normal` by leaving the value to the
/// processor and then saying what a processor should choose:
///
/// > The meaning of the term "reasonable value" is left to the PDF processor to determine. It
/// > should be approximately 1.2 times the font size, but this value may vary depending on the
/// > export format.
///
/// The same entry's NOTE 1 says where that height comes from when nothing states it, and it is
/// this crate's two entries:
///
/// > In the absence of a numeric value for LineHeight or an explicit value for the font size, a
/// > reasonable method of calculating the line height from the information in a tagged PDF file
/// > is to find the difference between the associated font's Ascent and Descent values (see 9.8,
/// > "Font descriptors"), map it from glyph space to default user space (see 9.4.4, "Text space
/// > details"), and use the maximum resulting value for any character in the line.
///
/// So the standard both states the arithmetic `/Ascent` − `/Descent` and states what its answer
/// is worth in font sizes. This is the anchor [`measured_extent`] measures a stated pair against.
///
/// **The standard states the same quantity a second time and at a different number**, which is
/// why the band around this one is a band rather than a tolerance. §9.2.2, on the size a font
/// defines its glyphs at:
///
/// > A font defines the glyphs at one standard size. This standard is arranged so that the
/// > nominal height of tightly spaced lines of text is 1 unit.
///
/// One unit of text space is one em, so that is the same height *tightly* spaced where Table 380
/// is a line with room around it. Both readings are inside the band below, and neither was
/// chosen because a corpus wanted it.
const REASONABLE_LINE: f32 = 1.2 * EM;

/// How far from [`REASONABLE_LINE`] a stated pair may fall and still be believed.
///
/// **A choice, and the one number here that is not printed in the standard.** A factor of two
/// each way accepts every line from 0.6 em to 2.4 em, which is a wider spread of faces than
/// exists; what it rejects is a statement no measurement of a face could produce. The size of
/// the factor is decided by the asymmetry of the two mistakes rather than by any corpus:
/// disbelieving a true pair costs a highlight bounded by the font's other statements of its reach,
/// one the person can still see and still click, while believing a false one costs the highlight altogether or puts it on
/// a line the person did not select. So the band is set wide enough that only a statement well
/// outside every face falls out of it — and the cost of that width is that a pair which is wrong
/// by less than a factor of two is still believed.
const TOLERANCE: f32 = 2.0;

/// The line a descriptor's `/Ascent` and `/Descent` measure, in ems, where they measure one.
///
/// Both arguments in glyph space, which is the unit §9.8.1 states Table 120's dimensions in; see
/// `EM`. `None` means the pair cannot be a measurement of any face, and the caller asks what else
/// states the font's reach.
///
/// Table 120's own definitions are what make this answerable at all, because each entry is
/// defined as a *measurement of the font* rather than as a free parameter. `/Ascent`:
///
/// > The maximum height above the baseline reached by glyphs in this font. The height of glyphs
/// > for accented characters shall be excluded.
///
/// and `/Descent`:
///
/// > The maximum depth below the baseline reached by glyphs in this font.
///
/// Issue #190 (published on pdf-issues.pdfa.org, ISO approved) strikes *negative* from the
/// sentence that follows and appends *less than or equal to zero* after *number*, so the amended
/// sentence reads *The value shall be a number less than or equal to zero.*
///
/// Three conditions follow, in order:
///
/// - **the ascent is above the baseline.** A "maximum height above the baseline reached by
///   glyphs" that is zero or negative describes a font whose glyphs reach nothing above the
///   baseline, which is not a font anybody sets text in;
/// - **the descent is not above it.** Zero is the statement that no glyph goes below the
///   baseline, which is a thing a face can be — and since Issue #190 it is the entry's own
///   floor rather than this crate's reading of a depth against a sign convention;
/// - **the line the two describe is within `TOLERANCE` of `REASONABLE_LINE`**, which is the
///   height the standard itself calls reasonable for a line, computed the way the standard
///   itself computes it.
///
/// **What that rejects is mostly a number in the wrong unit.** `/Ascent 8 /Descent -2` and
/// `/Ascent 4000 /Descent -1140` are both in the corpus, and neither is a lie about a face so
/// much as a face measured in a glyph space that is not §9.2.4's; the font's other statements
/// answer for both.
///
/// # The one repair
///
/// A positive `/Descent` is read as the depth it states, with Table 120's sign convention put back.
/// That is a **choice**, and the argument for it is that the entry's definition and its sign are
/// two different sentences: "the maximum depth below the baseline reached by glyphs in this font"
/// defines a depth, which is a magnitude, and the sentence on the value's sign is the convention
/// for writing it down. A file that writes `905` and `211` for a face whose real metrics are 905
/// and −211 has broken the convention and stated the measurement, and this is by a distance the
/// commonest malformed shape the corpus holds — **42 font dictionaries of 1629**, against 40 the
/// band rejects outright. Refusing it would cost those fonts a highlight that stops at the baseline
/// and misses every descender's tail; the cost of accepting it is that a file which meant something
/// else by a positive descent gets a box the band already tolerates for anybody. Nothing here reads
/// the *rendering* of a page, so a mistaken repair cannot move a glyph.
///
/// Issue #190's inserted NOTE corroborates the diagnosis without changing the rule: *\[w]hile
/// different font programs may define descender metrics using either positive or negative
/// numbers (e.g. OpenType usWinDescent …), PDF always expects negative values* (Errata
/// Collection 3, an addition rather than published text). A positive `/Descent` is a producer
/// copying its font program's convention where PDF states the other one, which is exactly what
/// this repair reads it as — and the sign expectation survives the amendment, so the repair
/// stays a repair of a malformed file rather than becoming a second legal form.
///
/// Public because two other things ask the same question the interpreter does: the gate over
/// `pdf-model`'s selection geometry, and `font_metric_census`, which counts what the corpus
/// states — and a census measuring a *copy* of the rule would measure something that can drift
/// from it.
#[must_use]
pub fn measured_extent(ascent: f32, descent: f32) -> Option<(f32, f32)> {
    let descent = if descent > 0.0 { -descent } else { descent };
    let line = ascent - descent;
    let band = REASONABLE_LINE / TOLERANCE..=REASONABLE_LINE * TOLERANCE;
    let measured = ascent > 0.0 && band.contains(&line);
    measured.then(|| (ascent / EM, descent / EM))
}

/// How far a font's glyphs reach above and below the baseline, in ems.
///
/// ISO 32000-2 §9.8.1's Table 120 requires both `/Ascent` and `/Descent` of every font
/// descriptor, in glyph space, so both are divided by [`EM`].
///
/// **This is not used to place anything.** It answers a question the standard does not ask —
/// how tall is a line of this text — which a viewer needs to lay a selection highlight over a
/// run of glyphs.
///
/// **A stated pair is believed only where it could be a measurement**, which is
/// [`measured_extent`]. A guard of `ascent > descent` would be an ordering rather than a
/// plausibility, and would accept three shapes a scanned page's OCR layer routinely states, each
/// of which puts a selection highlight where the text is not (ADR 0216). Where the pair is
/// missing or is not believed, [`unstated_extent`] answers from what else states the font's
/// reach (ADR 11362).
///
/// A stated pair that is not believed is logged as `DESCRIPTOR_EXTENT_IMPLAUSIBLE`, which a
/// validator maps to no requirement: the band is this reader's, and the extent places no mark
/// (ADR 6445). The file's own departures from Table 120 are logged as well, and a validator maps
/// both to the base standard (ADR 6493): `DESCRIPTOR_EXTENT_UNSTATED` where
/// [`extent_required`] and either entry is absent or no number, and `DESCENT_POSITIVE` where
/// `/Descent` is above zero.
///
/// `font` is the simple font's dictionary or the `CIDFont`'s, and `program` the program the file
/// embeds for it, `None` where it embeds none this crate reads.
pub(crate) fn vertical_extent(
    document: &Document,
    font: &Dictionary,
    descriptor: Option<&Dictionary>,
    program: Option<(&[u8], Program)>,
) -> Extent {
    let unstated = || Extent {
        reach: unstated_extent(document, font, descriptor, program),
        stated: false,
    };
    let Some(descriptor) = descriptor else {
        return unstated();
    };
    let stated = |key: &str| document.get_key(descriptor, key).as_number();
    let (ascent, descent) = (stated("Ascent"), stated("Descent"));
    // Issue #190 has the value be a number less than or equal to zero, and `measured_extent`
    // reads one above zero with that sign put back: the depth stated, in the file's departure.
    if descent.is_some_and(|descent| descent > 0.0) {
        crate::repair::noted(
            document,
            &crate::repair::DESCENT_POSITIVE,
            crate::repair::site(descriptor, "Descent"),
        );
    }
    match (ascent, descent) {
        // A number past `f32`'s range is no line a face could measure, and the band says so.
        (Some(ascent), Some(descent)) => {
            if let Some(reach) = measured_extent(narrow(ascent), narrow(descent)) {
                return Extent {
                    reach,
                    stated: true,
                };
            }
            crate::repair::noted(
                document,
                &crate::repair::DESCRIPTOR_EXTENT_IMPLAUSIBLE,
                crate::repair::site(descriptor, "Ascent"),
            );
        }
        (ascent, _) if extent_required(document, font) => {
            let key = if ascent.is_none() {
                "Ascent"
            } else {
                "Descent"
            };
            crate::repair::noted(
                document,
                &crate::repair::DESCRIPTOR_EXTENT_UNSTATED,
                crate::repair::site(descriptor, key),
            );
        }
        _ => {}
    }
    unstated()
}

/// How far a font's glyphs reach above and below the baseline, and who says so.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Extent {
    /// `(ascent, descent)` in ems, the descent zero or below.
    pub(crate) reach: (f32, f32),
    /// Whether the pair is the descriptor's own `/Ascent` and `/Descent`.
    pub(crate) stated: bool,
}

/// The reach of a font whose descriptor gives no pair to believe, or that has no descriptor.
///
/// Five places state it, asked from the nearest to the pair's own definition to the furthest, and
/// each answer has to pass [`measured_extent`] as the pair would have had to (ADR 11362):
///
/// 1. an embedded sfnt program's `hhea` ascender and descender, the pair a converter writes into
///    the descriptor (ADR 6573);
/// 2. for a font of §9.6.2.2's fourteen, which owes no descriptor because its metrics are known,
///    those metrics: Table 120's two definitions measured over Adobe's published character boxes
///    ([`standard_metrics::StandardFont::reach`]);
/// 3. the descriptor's `/FontBBox`, which §9.8.1's Table 120 has enclose every glyph, so its lower
///    edge is the depth `/Descent` states and its upper edge the height, accents included;
/// 4. an embedded Compact Font Format program's own `FontBBox`;
/// 5. for another simple font, the metrics of the standard font it resembles, which is where the
///    advances of such a font come from as well (`doc/questions/A859`, ADR 2898); for a `CIDFont`,
///    the cell Table 115's default `/DW2` describes, 880 above the baseline and 120 below it.
///
/// A Type 3 font states its reach in Table 110's `/FontBBox`, which `pdf_model::type3` reads; one
/// asked about here keeps §9.2.2's nominal line, 1 above the baseline and 0 below.
fn unstated_extent(
    document: &Document,
    font: &Dictionary,
    descriptor: Option<&Dictionary>,
    program: Option<(&[u8], Program)>,
) -> (f32, f32) {
    /// §9.2.2's nominal line.
    const EM_BOX: (f32, f32) = (1.0, 0.0);
    /// Table 115's default `/DW2` is `[880 -1000]`: a cell 1000 high that begins at 880.
    const VERTICAL_CELL: (f32, f32) = (0.88, -0.12);

    if !extent_required(document, font) {
        return EM_BOX;
    }
    let of_the_program = |wanted: Program, read: fn(&[u8]) -> Option<(f32, f32)>| {
        program
            .filter(|(_, kind)| *kind == wanted)
            .and_then(|(data, _)| read(data))
            .and_then(|(ascent, descent)| measured_extent(ascent, descent))
    };
    let composite = document
        .get_key(font, "Subtype")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes().starts_with(b"CIDFont"));
    let published = |descriptor| {
        let request = substitute::Request::derive(document, font, descriptor);
        let (ascent, descent) = standard_metrics::StandardFont::for_request(request).reach();
        measured_extent(ascent, descent)
    };
    of_the_program(Program::Sfnt, sfnt_reach)
        .or_else(|| {
            // The name settles which of the fourteen it is, whatever a descriptor adds.
            (!composite && within_the_fourteen(document, font))
                .then(|| published(None))
                .flatten()
        })
        .or_else(|| {
            let [_, bottom, _, top] = descriptor.and_then(|it| stated_box(document, it))?;
            measured_extent(top, bottom)
        })
        .or_else(|| of_the_program(Program::BareCff, cff_reach))
        .or_else(|| (!composite).then(|| published(descriptor)).flatten())
        // not a repair: Table 115's own default, for a font none of whose places states a reach.
        .unwrap_or(VERTICAL_CELL)
}

/// Table 120's `/FontBBox` in thousandths of an em, its corners in §7.9.5's normal order.
fn stated_box(document: &Document, descriptor: &Dictionary) -> Option<[f32; 4]> {
    let stated = document.get_key(descriptor, "FontBBox");
    let [a, b, c, d] = stated.as_array()? else {
        return None;
    };
    let number = |item: &Object| document.resolve(item).as_number().map(narrow);
    let (x0, y0, x1, y1) = (number(a)?, number(b)?, number(c)?, number(d)?);
    Some([x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)])
}

/// The ascender and the descender an sfnt program's `hhea` table states, in thousandths of an em.
fn sfnt_reach(program: &[u8]) -> Option<(f32, f32)> {
    // not a repair: a table that will not read states no reach, and the next source is asked.
    let font = FontRef::new(program).ok()?;
    let units = f32::from(font.head().ok()?.units_per_em());
    let table = font.hhea().ok()?;
    let thousandths = |value: i16| f32::from(value) * EM / units;
    (units > 0.0).then(|| {
        (
            thousandths(table.ascender().to_i16()),
            thousandths(table.descender().to_i16()),
        )
    })
}

/// The upper and the lower edge of a bare Compact Font Format program's `FontBBox`, in
/// thousandths of an em.
fn cff_reach(program: &[u8]) -> Option<(f32, f32)> {
    // not a repair: a program that will not read states no reach, and the next source is asked.
    let font = CffFontRef::new_cff(program, 0, None).ok()?;
    let units = f32::from(u16::try_from(font.upem()).ok()?);
    let stated = font.metadata()?.bbox();
    let thousandths = |value: f32| value * EM / units;
    (units > 0.0).then(|| {
        (
            thousandths(stated.y_max.to_f32()),
            thousandths(stated.y_min.to_f32()),
        )
    })
}

/// Whether ISO 32000-2 §9.8.1's Table 120 requires `/Ascent` and `/Descent` of the descriptor of
/// `font`, a simple font's dictionary or a `CIDFont`'s: of every font but a Type 3 one, the
/// exception both entries' rows state.
pub(crate) fn extent_required(document: &Document, font: &Dictionary) -> bool {
    document
        .get_key(font, "Subtype")
        .as_name()
        .is_none_or(|subtype| subtype.as_bytes() != b"Type3")
}

/// ISO 32000-2 §9.7.4.3's vertical metrics: `/DW2` and `/W2`, in glyph space.
///
/// > Glyphs from a CIDFont may be shown in vertical writing mode. This is selected by the
/// > WMode entry in the associated CMap dictionary … To be used in this way, the CIDFont
/// > shall define the vertical displacement for each glyph and the position vector that
/// > relates the horizontal and vertical writing origins.
///
/// Two vectors per glyph, and only three of their four components are ever stated: the
/// displacement `w1` has a horizontal component the clause fixes at 0, and the position
/// vector `v`'s horizontal component defaults to "half the glyph width" — which is why this
/// carries the *horizontal* width in as an argument rather than duplicating it.
#[derive(Debug)]
pub(crate) struct Vertical {
    /// `/DW2`'s two numbers: the vertical component of `v`, then that of `w1`.
    ///
    /// Table 115's default is `[880 -1000]`, and the sign is the clause's own NOTE: "a
    /// negative value for the vertical component places the origin of the next glyph below
    /// the current glyph because vertical coordinates in a standard coordinate system
    /// increase from bottom to top".
    default: [f32; 2],
    /// `/W2`, by CID: the vertical displacement `w1y`, then `v`'s two components.
    metrics: Runs<[f32; 3]>,
}

impl Vertical {
    /// Reads `/DW2` and `/W2` from a `CIDFont` dictionary.
    ///
    /// Table 115 states `/DW2` as "\[a]n array of two numbers": another shape is logged as
    /// `DW2_MALFORMED`, and read as its first two elements where both are numbers.
    pub(crate) fn read(document: &Document, descendant: &Dictionary) -> Self {
        /// Table 115's default for an absent `/DW2`.
        const DEFAULT: [f32; 2] = [880.0, -1000.0];
        let stated = document.get_key(descendant, "DW2");
        let default = if matches!(stated, Object::Null) {
            DEFAULT
        } else {
            let items = stated.as_array();
            let number = |at: usize| {
                items
                    .and_then(|items| items.get(at))
                    .map(|item| document.resolve(item))
                    .and_then(|item| item.as_number())
                    .map(narrow)
            };
            let read = number(0).zip(number(1)).map(|(v, w1)| [v, w1]);
            if read.is_none() || items.is_some_and(|items| items.len() != 2) {
                crate::repair::noted(
                    document,
                    &crate::repair::DW2_MALFORMED,
                    crate::repair::site(descendant, "DW2"),
                );
            }
            read.unwrap_or(DEFAULT)
        };

        Self {
            default,
            metrics: composite_vertical_metrics(document, descendant),
        }
    }

    /// The displacement `w1` and position vector `v` for one CID, in glyph space.
    ///
    /// `width` is the same glyph's horizontal displacement `w0`, because the clause defines
    /// `v`'s horizontal component as half of it whenever `/W2` does not state one.
    pub(crate) fn metrics(&self, cid: u32, width: f32) -> ([f32; 2], [f32; 2]) {
        match self.metrics.get(cid) {
            Some([w1y, vx, vy]) => ([0.0, w1y], [vx, vy]),
            None => ([0.0, self.default[1]], [width / 2.0, self.default[0]]),
        }
    }
}

/// §9.7.4.3's vertical displacement of each CID in a composite font, read from its descendant's
/// `/DW2` and `/W2` for a caller that needs where writing mode 1 moves the pen and not the glyph
/// program.
///
/// > To be used in this way, the CIDFont shall define the vertical displacement for each glyph
/// > and the position vector that relates the horizontal and vertical writing origins.
///
/// The same reading [`crate::LoadedFont::vertical_metrics`] places glyphs with, so a caller that
/// restores a removed glyph's advance moves the pen exactly as far as the interpreter did.
#[derive(Debug)]
pub struct VerticalDisplacements(Vertical);

impl VerticalDisplacements {
    /// Reads a Type 0 font dictionary's descendant `CIDFont` (Table 119's `/DescendantFonts`, a
    /// one-element array), or `None` where it names no dictionary.
    #[must_use]
    pub fn of_composite(document: &Document, font: &Dictionary) -> Option<Self> {
        let descendants = document.get_key(font, "DescendantFonts");
        let first = descendants
            .as_array()?
            .first()
            .map(|item| document.resolve(item))?;
        let descendant = first.as_dict()?;
        Some(Self(Vertical::read(document, descendant)))
    }

    /// The vertical component of the displacement `w1` for one CID, in glyph space's thousandths
    /// of a unit of text space — `/W2`'s where it states the CID, `/DW2`'s second number where it
    /// does not.
    #[must_use]
    pub fn w1y(&self, cid: u32) -> f32 {
        self.0.metrics(cid, 0.0).0[1]
    }
}

/// Reads §9.7.4.3's `/W2` array, whose two formats mirror `/W`'s with three numbers per CID.
///
/// > The elements of the array shall be organised in groups of two or five … In the first
/// > format, c is a starting CID and shall be followed by an array containing numbers
/// > interpreted in groups of three.
fn composite_vertical_metrics(document: &Document, descendant: &Dictionary) -> Runs<[f32; 3]> {
    let mut metrics = RunsBuilder::default();
    let array = document.get_key(descendant, "W2");
    let Some(items) = array.as_array() else {
        return metrics.finish();
    };
    let at = |index: usize| items.get(index).map(|item| resolved(document, item));
    let number = |index: usize| at(index).and_then(|item| item.as_number()).map(narrow);

    let mut index = 0usize;
    let mut malformed = false;
    while let Some(first) = at(index) {
        let Some(first) = document
            .integer(&first, Site::WholeFile)
            // A first element that is no CID ends the read, and the array is logged as
            // CID_WIDTHS_MALFORMED below.
            .and_then(|value| u32::try_from(value).ok())
        else {
            malformed = true;
            break;
        };
        match at(index.saturating_add(1)).as_deref() {
            Some(Object::Array(list)) => {
                let values: Vec<f32> = list
                    .iter()
                    .map_while(|item| resolved(document, item).as_number().map(narrow))
                    .collect();
                malformed |= values.len() != list.len() || !values.len().is_multiple_of(3);
                // "Specifying a given CID value more than once should not be done. In the
                // case where it is done, the first specification is the one that shall be
                // used" — §9.7.4.3, of `/W`, and `/W2` is the same array one field wider.
                metrics.list(
                    first,
                    values.as_chunks::<3>().0.iter().map(|group| Some(*group)),
                );
                index = index.saturating_add(2);
            }
            Some(second) => {
                let Some(last) = document
                    .integer(second, Site::WholeFile)
                    // A range end that is no CID ends the read, and the array is logged as
                    // CID_WIDTHS_MALFORMED below.
                    .and_then(|value| u32::try_from(value).ok())
                else {
                    malformed = true;
                    break;
                };
                let group = [
                    number(index.saturating_add(2)),
                    number(index.saturating_add(3)),
                    number(index.saturating_add(4)),
                ];
                let [Some(w1y), Some(vx), Some(vy)] = group else {
                    malformed = true;
                    break;
                };
                metrics.range(first, last, [w1y, vx, vy]);
                index = index.saturating_add(5);
            }
            None => {
                malformed = true;
                break;
            }
        }
    }

    if malformed {
        crate::repair::noted(
            document,
            &crate::repair::CID_WIDTHS_MALFORMED,
            crate::repair::site(descendant, "W2"),
        );
    }
    metrics.finish()
}

/// ISO 32000-2 §9.8.1's Table 120, on the one entry of it that moves a glyph.
///
/// A width is not a picture, so no rendering test can be pointed at this: what it changes
/// is where the *next* glyph goes, and only on a code the document's own `/Widths` does
/// not cover. `issue7439.pdf` is the corpus's one witness and the oracle holds it by name;
/// these state the rule itself, which is what survives that file being deleted.
#[cfg(test)]
mod missing_width_tests {
    use crate::fixture::font_dictionary;

    use super::missing_width;

    /// `/MissingWidth` is read from the descriptor when it is there.
    #[test]
    fn a_stated_missing_width_is_the_width() {
        let (document, dict) = font_dictionary("/FontDescriptor << /MissingWidth 321 >>");
        let descriptor = document.get_key(&dict, "FontDescriptor");

        assert_eq!(missing_width(&document, descriptor.as_dict()), 321.0);
    }

    /// Table 120's default value is 0, not a guess at an average glyph.
    #[test]
    fn an_absent_missing_width_is_zero() {
        let (document, dict) = font_dictionary("/FontDescriptor << /Flags 32 >>");
        let descriptor = document.get_key(&dict, "FontDescriptor");

        assert_eq!(missing_width(&document, descriptor.as_dict()), 0.0);
        assert_eq!(missing_width(&document, None), 0.0);
    }
}

/// ISO 32000-2 §9.8.2's one sentence about the *word* rather than its bits.
#[cfg(test)]
mod flag_tests {
    use crate::fixture::font_dictionary;

    use super::flag;

    /// Bit 3, Table 121's Symbolic — the bit a wrong reading would cost a page an encoding.
    const SYMBOLIC: u32 = 1 << 2;

    fn symbolic(flags: &str) -> bool {
        let (document, dict) = font_dictionary(&format!("/FontDescriptor << /Flags {flags} >>"));
        let descriptor = document.get_key(&dict, "FontDescriptor");
        flag(
            &document,
            descriptor
                .as_dict()
                .expect("the fixture states a descriptor"),
            SYMBOLIC,
        )
    }

    /// A word inside the unsigned 32-bit range is read bit by bit, up to bit 32.
    #[test]
    fn a_word_in_range_is_read_by_its_bits() {
        assert!(symbolic("4"));
        assert!(!symbolic("32"));
        assert!(
            symbolic("4294967295"),
            "bit 3 of an all-ones 32-bit word is set"
        );
    }

    /// "[S]hall be an unsigned 32-bit integer": a negative integer and one wider than 32 bits
    /// are neither, and both read as no entry at all — every flag clear — rather than as the
    /// bits a guess about the writer would recover from them.
    #[test]
    fn a_word_outside_thirty_two_unsigned_bits_sets_nothing() {
        assert!(
            !symbolic("-2147483644"),
            "a signed word with bit 3 set is not an unsigned 32-bit integer"
        );
        assert!(
            !symbolic("4294967300"),
            "a word wider than 32 bits with bit 3 set is not one either"
        );
        assert!(
            symbolic("4.0"),
            "a real of integral value is that integer (ADR 9716)"
        );
        assert!(!symbolic("4.5"), "a fraction is not an integer");
    }

    /// Table 120 requires `/Flags` and §9.8.2 states its type, so a descriptor that omits the
    /// word, or states one that is not an unsigned 32-bit integer, is read as every flag clear and
    /// logged at the entry's place — here the whole file, the descriptor being a direct one. A
    /// word in range is the file's own, and logs nothing.
    #[test]
    fn a_word_absent_or_out_of_range_is_logged() {
        let unusable = &[("font/flags-unusable", pdf_syntax::Site::WholeFile)][..];
        for (flags, logged) in [
            ("/Flags 32", &[][..]),
            ("", unusable),
            ("/Flags -4", unusable),
            ("/Flags 4.5", unusable),
        ] {
            let (document, dict) = font_dictionary(&format!("/FontDescriptor << {flags} >>"));
            let descriptor = document.get_key(&dict, "FontDescriptor");
            let descriptor = descriptor
                .as_dict()
                .expect("the fixture states a descriptor");
            assert!(!flag(&document, descriptor, SYMBOLIC), "{flags:?}");
            let said: Vec<_> = document
                .repairs()
                .iter()
                .map(|repair| (repair.class.name, repair.at))
                .collect();
            assert_eq!(said, logged, "{flags:?}");
        }
    }
}

/// The third source of a simple font's advances: the program this processor actually draws.
///
/// ISO 32000-2 Table 109 lets a standard-14 dictionary omit `/Widths` altogether, so a processor
/// that means to draw the page has to supply the advances itself — and the metrics and the
/// substitution face are the two things it can supply them from. Errata Collection 3 strikes
/// §9.6.2.1's closing `shall` and §9.6.2.2's sentence on these fonts' metrics, and
/// [`crate::standard`] carries the reading that replaces them (ADR 0254). Adobe's published metrics
/// name only the standard character set, so a `/Differences` reaching any other glyph — `.notdef`
/// is the one every Type 1 program is required to have (§9.6.5.2) — is answered by the program.
///
/// `issue4304.pdf` is the corpus's witness; these state the rule, which is what survives that
/// file being deleted.
#[cfg(test)]
mod substituted_width_tests {
    use crate::fixture::font_dictionary;
    use crate::standard_metrics::StandardFont;
    use crate::{Code, LoadedFont};

    /// A code the published metrics do not name takes the substitute program's own advance.
    ///
    /// `/Times-Roman` with no `/Widths` resolves to a compiled-in bare CFF face, whose
    /// `.notdef` charstring states 250 — the same number every metric clone of that face
    /// carries, because each of them gives `.notdef` its own `space` width.
    #[test]
    fn a_differences_entry_naming_notdef_takes_the_programs_advance() {
        let (document, dict) =
            font_dictionary("/BaseFont /Times-Roman /Encoding << /Differences [32 /.notdef] >>");
        let font = LoadedFont::load(&document, &dict, "F1").expect("a standard 14 name loads");

        assert!((font.advance(Code::single_byte(32)) - 0.250).abs() < 1e-6);
        // The rest of the encoding is untouched: `A` is Adobe's published 722.
        assert!((font.advance(Code::single_byte(b'A')) - 0.722).abs() < 1e-6);
    }

    /// One of the fourteen stated by name alone, showing a glyph neither its published metrics nor
    /// the drawn program hold, is advanced by that program's `.notdef` (ADR 2942): §9.6.5.2
    /// substitutes `.notdef` for the name, §9.2.4 makes the width the painted glyph's, and with no
    /// descriptor stated Table 120's `/MissingWidth` is nowhere stated to answer instead. Times'
    /// metrics name no `beta` (Annex D.2's Latin set), and its `.notdef` is the 250 of
    /// [`Self::a_differences_entry_naming_notdef_takes_the_programs_advance`].
    #[test]
    fn a_name_the_standard_font_lacks_takes_the_notdef_advance() {
        let (document, dict) = font_dictionary(
            "/BaseFont /Times-Roman /Encoding << /Differences [66 /beta 67 /.notdef] >>",
        );
        let font = LoadedFont::load(&document, &dict, "F1").expect("a standard 14 name loads");

        let beta = Code::single_byte(66);
        assert!(
            (font.advance(beta) - 0.250).abs() < 1e-6,
            "{}",
            font.advance(beta)
        );
        assert!(font.advanced_by_notdef(beta));
        // `/.notdef` named outright reaches the glyph itself, and `A` is the published 722.
        assert!(!font.advanced_by_notdef(Code::single_byte(67)));
        assert!(!font.advanced_by_notdef(Code::single_byte(b'A')));
        assert!((font.advance(Code::single_byte(b'A')) - 0.722).abs() < 1e-6);
        // Nothing is drawn for the beta, and the face's `.notdef` paints nothing either.
        assert!(font.outline(beta).is_none(), "the drawing is unchanged");
        assert!(
            font.outline(Code::single_byte(67))
                .is_none_or(|path| path.is_empty())
        );
        assert_eq!(font.supplied_widths(), None, "the layout is the standard's");
    }

    /// Every one of the fourteen takes the same route: a name no face holds is advanced by the
    /// drawn face's `.notdef`, which is the advance of the code naming `.notdef` outright, and is
    /// not 0.
    #[test]
    fn every_standard_font_advances_an_absent_name_by_its_notdef() {
        for base in [
            "Times-Roman",
            "Times-Bold",
            "Times-Italic",
            "Times-BoldItalic",
            "Helvetica",
            "Helvetica-Bold",
            "Helvetica-Oblique",
            "Helvetica-BoldOblique",
            "Courier",
            "Courier-Bold",
            "Courier-Oblique",
            "Courier-BoldOblique",
            "Symbol",
            "ZapfDingbats",
        ] {
            let (document, dict) = font_dictionary(&format!(
                "/BaseFont /{base} /Encoding << /Differences [66 /nonesuch 67 /.notdef] >>"
            ));
            let font = LoadedFont::load(&document, &dict, "F1").expect("a standard 14 name loads");
            let (absent, notdef) = (Code::single_byte(66), Code::single_byte(67));
            assert!(font.advanced_by_notdef(absent), "{base}");
            assert!(font.advance(absent) > 0.0, "{base}");
            assert!(
                (font.advance(absent) - font.advance(notdef)).abs() < 1e-6,
                "{base}: {} against {}",
                font.advance(absent),
                font.advance(notdef)
            );
        }
    }

    /// A code the encoding assigns no character to — code 10, empty in `StandardEncoding` (the
    /// built-in encoding of a name-alone `Times-Roman`) and in `MacRomanEncoding` — names
    /// `.notdef` in the Type 1 encoding array, so it is advanced by `.notdef` as the code naming
    /// it outright is (ADR 2948), and draws nothing. A `/Differences` entry naming `.notdef` is
    /// the comparison; a descriptor keeps ADR 2687's `/MissingWidth` here too.
    #[test]
    fn an_empty_encoding_slot_takes_the_notdef_advance() {
        for encoding in ["", "/BaseEncoding /MacRomanEncoding"] {
            let (document, dict) = font_dictionary(&format!(
                "/BaseFont /Times-Roman /Encoding << {encoding} /Differences [67 /.notdef] >>"
            ));
            let font = LoadedFont::load(&document, &dict, "F1").expect("a standard 14 name loads");
            let (empty, notdef) = (Code::single_byte(10), Code::single_byte(67));
            assert!(font.advanced_by_notdef(empty), "{encoding}");
            assert!(
                (font.advance(empty) - 0.250).abs() < 1e-6,
                "{encoding}: {}",
                font.advance(empty)
            );
            assert!((font.advance(empty) - font.advance(notdef)).abs() < 1e-6);
            assert!(font.outline(empty).is_none_or(|path| path.is_empty()));
        }
        let (document, dict) = font_dictionary("/BaseFont /Courier /Encoding /MacRomanEncoding");
        let font = LoadedFont::load(&document, &dict, "F1").expect("a standard 14 name loads");
        assert!((font.advance(Code::single_byte(10)) - 0.600).abs() < 1e-6);

        let (document, dict) = font_dictionary(
            "/BaseFont /Times-Roman /FontDescriptor << /Type /FontDescriptor /Flags 34 >>",
        );
        let font = LoadedFont::load(&document, &dict, "F1").expect("a standard 14 name loads");
        assert!(!font.advanced_by_notdef(Code::single_byte(10)));
        assert!(font.advance(Code::single_byte(10)).abs() < 1e-6);
    }

    /// The boundary ADR 2687 drew: a dictionary that states a descriptor states where
    /// `/MissingWidth` lives, so a name the metrics do not name keeps it, stated or 0.
    #[test]
    fn a_standard_font_stating_a_descriptor_keeps_its_missing_width() {
        for (entries, missing) in [
            ("/FontDescriptor << /Type /FontDescriptor /Flags 34 >>", 0.0),
            (
                "/FontDescriptor << /Type /FontDescriptor /Flags 34 /MissingWidth 333 >>",
                0.333,
            ),
        ] {
            let (document, dict) = font_dictionary(&format!(
                "/BaseFont /Times-Roman /Encoding << /Differences [66 /beta] >> {entries}"
            ));
            let font = LoadedFont::load(&document, &dict, "F1").expect("a standard 14 name loads");
            let beta = Code::single_byte(66);
            assert!(!font.advanced_by_notdef(beta), "{entries}");
            assert!((font.advance(beta) - missing).abs() < 1e-6, "{entries}");
        }
    }

    /// A font outside the fourteen stating neither `/Widths` nor a descriptor (ADR 3046): a code
    /// no encoding names (code 10, empty in `WinAnsiEncoding`) and a code naming a glyph no face
    /// holds are advanced by the drawn face's `.notdef`, which is the advance of the code naming
    /// `.notdef` outright and is not 0 — Table 120's `/MissingWidth`, ADR 2898's last step, is an
    /// entry of a descriptor the font does not have. Codes the published metrics name keep them
    /// (Helvetica's 667 for `A`, the face `/Arial` resembles), and the report counts the rest.
    #[test]
    fn a_font_with_no_descriptor_advances_a_code_no_encoding_names_by_its_notdef() {
        for encoding in [
            "/Encoding << /BaseEncoding /WinAnsiEncoding /Differences [66 /nonesuch 67 /.notdef] >>",
            "/Encoding << /Differences [66 /nonesuch 67 /.notdef] >>",
        ] {
            let (document, dict) = font_dictionary(&format!("/BaseFont /Garamond {encoding}"));
            let font = LoadedFont::load(&document, &dict, "F1").expect("a named face loads");
            let (empty, absent, notdef) = (
                Code::single_byte(10),
                Code::single_byte(66),
                Code::single_byte(67),
            );
            let width = font.advance(notdef);
            assert!(width > 0.0, "{encoding}: {width}");
            for code in [empty, absent] {
                assert!(
                    font.advanced_by_notdef(code),
                    "{encoding}: {}",
                    code.value()
                );
                assert!(
                    (font.advance(code) - width).abs() < 1e-6,
                    "{encoding}: code {} advances {}, .notdef {width}",
                    code.value(),
                    font.advance(code)
                );
                assert!(font.outline(code).is_none_or(|path| path.is_empty()));
            }
            assert!((font.advance(Code::single_byte(b'A')) - 0.722).abs() < 1e-6);
            let supplied = font.supplied_widths().expect("the layout is this viewer's");
            assert_eq!(supplied.standard, StandardFont::TimesRoman, "{encoding}");
            assert!(supplied.from_drawn_face >= 2, "{supplied:?}");
            assert!(
                font.supplied_widths()
                    .is_some_and(|supplied| supplied.detail("F1").contains(".notdef")),
                "the report says which step answered"
            );
        }
    }

    /// A font stating `/Widths` and no descriptor keeps every width it states (§9.2.4, Table
    /// 109), and a code outside `/FirstChar` to `/LastChar`, which the table sends to a
    /// `/MissingWidth` the absent descriptor does not state, takes the drawn face's `.notdef`
    /// (ADR 3046). A descriptor states where `/MissingWidth` lives, and keeps it.
    #[test]
    fn a_code_outside_the_widths_of_a_font_with_no_descriptor_takes_the_notdef_advance() {
        let (document, dict) = font_dictionary(
            "/BaseFont /Garamond /FirstChar 65 /LastChar 66 /Widths [500 0] \
             /Encoding /WinAnsiEncoding",
        );
        let font = LoadedFont::load(&document, &dict, "F1").expect("a named face loads");
        assert!((font.advance(Code::single_byte(b'A')) - 0.5).abs() < 1e-6);
        assert!(
            font.advance(Code::single_byte(b'B')).abs() < 1e-6,
            "a width of 0 the file states is the file's"
        );
        // `C` reaches the drawn face's own glyph, and code 10, empty in `WinAnsiEncoding`, its
        // `.notdef`.
        let (outside, empty) = (Code::single_byte(b'C'), Code::single_byte(10));
        assert!(!font.advanced_by_notdef(outside));
        assert!(font.advance(outside) > 0.0, "{}", font.advance(outside));
        assert!(font.advanced_by_notdef(empty));
        assert!(font.advance(empty) > 0.0, "{}", font.advance(empty));
        assert_eq!(font.supplied_widths(), None, "the layout is the file's");

        let (document, dict) = font_dictionary(
            "/BaseFont /Garamond /FirstChar 65 /LastChar 66 /Widths [500 0] \
             /Encoding /WinAnsiEncoding /FontDescriptor << /Type /FontDescriptor /Flags 34 \
             /MissingWidth 333 >>",
        );
        let font = LoadedFont::load(&document, &dict, "F1").expect("a named face loads");
        assert!(!font.advanced_by_notdef(outside));
        assert!((font.advance(outside) - 0.333).abs() < 1e-6);
    }

    /// Table 109 requires `/FontDescriptor` of every font outside §9.6.2.2's fourteen, and only
    /// such a font is found stating none (ADR 3119): one of the fourteen stated by name alone is
    /// what the table admits, and a font stating a descriptor has met it. The finding names the
    /// font and the table. Planted: with the fourteen's exemption dropped, `Times-Roman` is found.
    #[test]
    fn a_font_outside_the_fourteen_stating_no_descriptor_is_found() {
        let (document, dict) = font_dictionary(
            "/BaseFont /Garamond /FirstChar 65 /LastChar 66 /Widths [500 0] \
             /Encoding /WinAnsiEncoding",
        );
        let font = LoadedFont::load(&document, &dict, "F1").expect("a named face loads");
        assert!(font.states_no_descriptor());
        assert!(LoadedFont::missing_descriptor_detail("F1").contains("Table 109"));

        let (document, dict) = font_dictionary("/BaseFont /Times-Roman");
        let font = LoadedFont::load(&document, &dict, "F1").expect("a standard 14 name loads");
        assert!(!font.states_no_descriptor());

        let (document, dict) = font_dictionary(
            "/BaseFont /Garamond /FirstChar 65 /LastChar 66 /Widths [500 0] \
             /FontDescriptor << /Type /FontDescriptor /Flags 34 >>",
        );
        let font = LoadedFont::load(&document, &dict, "F1").expect("a named face loads");
        assert!(!font.states_no_descriptor());
    }

    /// Without the `/Differences`, code 32 is the base encoding's `space` and is 250 too.
    ///
    /// The pair is what says the fix did not simply hard-code a number: the two routes to
    /// 250 are the published metrics for `space` and the program's charstring for `.notdef`.
    #[test]
    fn an_unmodified_code_thirty_two_is_the_published_space_width() {
        let (document, dict) = font_dictionary("/BaseFont /Times-Roman");
        let font = LoadedFont::load(&document, &dict, "F1").expect("a standard 14 name loads");

        assert!((font.advance(Code::single_byte(32)) - 0.250).abs() < 1e-6);
    }

    /// A substitute outside the fourteen that states no `/Widths` is laid out by ADR 2898's order
    /// (`doc/questions/A859`): it embeds no program, so the published metrics of the standard font
    /// its request resembles come first — `/Arial` is sans serif, and Helvetica's `A` is 667 — and
    /// Table 120's `/MissingWidth` answers a code they do not name. The face's own advance is no
    /// statement of the file's and is not a step: Helvetica's metrics name no `afii10017`
    /// (Cyrillic А), so it is the descriptor's 333 whatever the face this machine offers states.
    /// Where no descriptor is stated there is no `/MissingWidth` to read, and the code takes the
    /// advance of the glyph the drawn face paints, never 0 (ADR 3046).
    #[test]
    fn a_substitute_with_no_widths_keeps_the_resembling_standard_metrics() {
        for (entries, missing) in [
            (
                "/BaseFont /Arial /Encoding << /Differences [66 /afii10017] >>",
                None,
            ),
            (
                "/BaseFont /Arial /Encoding << /Differences [66 /afii10017] >> \
                 /FontDescriptor << /Type /FontDescriptor /FontName /Arial /Flags 32 \
                 /MissingWidth 333 >>",
                Some(0.333),
            ),
        ] {
            let (document, dict) = font_dictionary(entries);
            let font = LoadedFont::load(&document, &dict, "F1").expect("a substitute loads");

            assert!(
                (font.advance(Code::single_byte(b'A')) - 0.667).abs() < 1e-6,
                "{entries}"
            );
            let advance = font.advance(Code::single_byte(66));
            match missing {
                Some(missing) => assert!((advance - missing).abs() < 1e-6, "{entries}: {advance}"),
                None => assert!(advance > 0.0, "{entries}: the painted glyph's, not 0"),
            }
            let supplied = font.supplied_widths().expect("the layout is this reader's");
            assert_eq!(supplied.standard, StandardFont::Helvetica, "{entries}");
        }
    }

    /// The control: an embedded program stating `/Widths` is laid out by them, and nothing is this
    /// reader's. The program is the compiled-in Symbol face filed as `/Type1C` under `/Arial`.
    #[test]
    fn an_embedded_program_that_states_widths_is_laid_out_by_them() {
        let font = embedded_symbol_as_arial("/FirstChar 65 /LastChar 67 /Widths [500 500 500]");
        for code in 65..=67 {
            assert!((font.advance(Code::single_byte(code)) - 0.5).abs() < 1e-6);
        }
        assert_eq!(font.supplied_widths(), None);
    }

    /// The Symbol face embedded as `/FontFile3 /Subtype /Type1C` under `/BaseFont /Arial`, with a
    /// `/Differences` reaching `A` (65), `Alpha` (66) and `g123` (67), `/MissingWidth 333` and the
    /// further entries `widths`.
    fn embedded_symbol_as_arial(widths: &str) -> LoadedFont {
        let program = crate::standard::face(crate::substitute::Request {
            family: crate::substitute::Family::Symbol,
            bold: false,
            italic: false,
            standard: true,
        })
        .0;
        let font = format!(
            "1 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Arial {widths} \
             /Encoding << /Differences [65 /A /Alpha /g123] >> /FontDescriptor << \
             /Type /FontDescriptor /FontName /Arial /Flags 32 /MissingWidth 333 \
             /FontFile3 2 0 R >> >>\nendobj\n"
        );
        let mut stream = format!(
            "2 0 obj\n<< /Subtype /Type1C /Length {} >>\nstream\n",
            program.len()
        )
        .into_bytes();
        stream.extend_from_slice(program);
        stream.extend_from_slice(b"\nendstream\nendobj\n");
        let (document, dict) = crate::fixture::document_of(&[font.as_bytes(), &stream]);
        LoadedFont::load(&document, &dict, "F1").expect("the Symbol face reads")
    }

    /// The control: a `Type1` dictionary under one of the fourteen keeps §9.6.2.2's metrics,
    /// whatever its descriptor's `/MissingWidth` — Helvetica's `A` is 667.
    #[test]
    fn a_standard_14_font_with_no_widths_keeps_its_published_metrics() {
        let (document, dict) = font_dictionary(
            "/BaseFont /Helvetica /FontDescriptor << /Type /FontDescriptor \
             /FontName /Helvetica /Flags 32 /MissingWidth 300 >>",
        );
        let font = LoadedFont::load(&document, &dict, "F1").expect("a standard 14 name loads");

        assert!((font.advance(Code::single_byte(b'A')) - 0.667).abs() < 1e-6);
    }

    /// A font stating no `/Widths` and outside the fourteen is laid out by its program's own
    /// widths, and a charstring omitting its width states one: the Private DICT's `defaultWidthX`,
    /// 0 where the DICT is silent (Adobe Technical Note #5177 section 3.1, #5176 Table 23; ADR
    /// 3185). Code 65 reaches `space`, glyph 1, which omits its width under a Private DICT
    /// stating only `nominalWidthX` 100: it advances by the program's 0, not by the resembling
    /// Helvetica's 278 — and by 300 where the DICT states `defaultWidthX` 300.
    #[test]
    fn an_omitted_charstring_width_is_the_programs_default_width() {
        let advance = |private: &[u8]| {
            let program = crate::cff::width_tests::name_keyed_with(&[&[14], &[14]], private);
            let font = "1 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Arial \
                        /Encoding << /Differences [65 /space] >> /FontDescriptor << \
                        /Type /FontDescriptor /FontName /Arial /Flags 32 /FontFile3 2 0 R >> >>\n\
                        endobj\n";
            let mut stream = format!(
                "2 0 obj\n<< /Subtype /Type1C /Length {} >>\nstream\n",
                program.len()
            )
            .into_bytes();
            stream.extend_from_slice(&program);
            stream.extend_from_slice(b"\nendstream\nendobj\n");
            let (document, dict) = crate::fixture::document_of(&[font.as_bytes(), &stream]);
            LoadedFont::load(&document, &dict, "F1")
                .expect("the program reads")
                .advance(Code::single_byte(65))
        };
        // nominalWidthX 100 alone: `100 21`, as five-byte integers.
        let nominal_only = [&crate::cff::int5(100)[..], &[21]].concat();
        assert!(advance(&nominal_only).abs() < 1e-6);
        let default_300 = [&crate::cff::int5(300)[..], &[20], &nominal_only].concat();
        assert!((advance(&default_300) - 0.3).abs() < 1e-6);
    }
}

/// What a substituted face's *shape* is scaled by, and what leaves it alone (ADR 0358).
///
/// Every fixture here names `/Times-Roman`, so the face is [`crate::standard`]'s compiled-in
/// one and the assertions are properties of this program rather than of this machine's font
/// collection. Adobe's published advance for `A` in that face is 722, which is also the
/// program's own — Table 109's "[t]hese widths shall be consistent with the actual widths given
/// in the font program", one file over — so a fixture stating a different number is a file
/// disagreeing with the face by exactly the fraction it writes.
#[cfg(test)]
mod substitute_stretch_tests {
    use pdf_render::Transform;

    use crate::fixture::font_dictionary;
    use crate::{Code, LoadedFont};

    /// A font of one code, whose `/Widths` states `width` for the capital `A`.
    fn one_code(width: u32) -> LoadedFont {
        let (document, dict) = font_dictionary(&format!(
            "/BaseFont /Times-Roman /FirstChar 65 /LastChar 65 /Widths [{width}]"
        ));
        LoadedFont::load(&document, &dict, "F1").expect("a standard 14 name loads")
    }

    /// The width and height of a code's outline, in ems.
    fn outline_extent(font: &LoadedFont, code: u8) -> (f32, f32) {
        let outline = font
            .outline(Code::single_byte(code))
            .expect("the compiled-in face draws a capital A");
        let bounds = outline
            .bounds(Transform::scale(1.0, 1.0))
            .expect("a drawn glyph has bounds");
        (bounds.width(), bounds.height())
    }

    /// A file stating half the face's widths gets glyphs half as wide and exactly as tall.
    ///
    /// The A/B is one number of one fixture, which is what makes it a statement about the rule
    /// rather than about the face: 722 is the advance the program itself states, so it must
    /// leave the outline alone, and 361 is the same file saying the font it meant drew that
    /// glyph in half the room.
    #[test]
    fn a_substitute_is_condensed_to_the_widths_the_file_states() {
        let unchanged = one_code(722);
        let condensed = one_code(361);

        assert!(
            (unchanged.stretch() - 1.0).abs() < 1e-3,
            "722 is the face's own advance"
        );
        assert!(
            (condensed.stretch() - 0.5).abs() < 1e-3,
            "361 is half of it"
        );

        let (wide, tall) = outline_extent(&unchanged, b'A');
        let (narrow, still_tall) = outline_extent(&condensed, b'A');
        assert!(
            (narrow - wide / 2.0).abs() < 1e-4,
            "the glyph is drawn half as wide: {narrow} against {wide}"
        );
        assert!(
            (still_tall - tall).abs() < 1e-6,
            "Table 120's /FontStretch axis is horizontal: {still_tall} against {tall}"
        );
    }

    /// A file whose widths no cut of the face could have is refused rather than obeyed.
    ///
    /// A tenth of the face's advance is not a condensed design; it is evidence that the code
    /// reached a glyph the file was not describing, and a glyph shrunk tenfold is a confident
    /// wrong mark. See `substitute_stretch`'s `MIN_STRETCH`.
    #[test]
    fn widths_no_cut_of_the_face_could_have_are_refused() {
        assert!((one_code(72).stretch() - 1.0).abs() < 1e-6);
    }

    /// A file giving a glyph *more* room than the face needs is not asking for a wider glyph.
    ///
    /// §9.2.4 makes a width the displacement to the next glyph, so it bounds the ink from above
    /// and says nothing about how much of the room the ink fills. Ten times the advance and
    /// twice it are both room; drawing into it would invent ink out of white space.
    #[test]
    fn a_file_that_leaves_a_glyph_room_is_not_asking_for_a_wider_glyph() {
        assert!((one_code(7220).stretch() - 1.0).abs() < 1e-6);
        assert!((one_code(1444).stretch() - 1.0).abs() < 1e-6);
        assert!((one_code(800).stretch() - 1.0).abs() < 1e-6);
    }

    /// A standard-14 font stating no `/Widths` has said nothing to compare the face against.
    ///
    /// Table 109 lets exactly those fonts omit the array, and §9.6.2.2's published metrics are
    /// then where the advances come from — the same numbers the compiled-in face states, so
    /// there is no disagreement to answer even if one asked.
    #[test]
    fn a_font_stating_no_widths_is_drawn_as_the_face_has_it() {
        let (document, dict) = font_dictionary("/BaseFont /Times-Roman");
        let font = LoadedFont::load(&document, &dict, "F1").expect("a standard 14 name loads");
        assert!((font.stretch() - 1.0).abs() < 1e-6);
    }
}

/// The band on a descriptor's line, as arithmetic (ADR 0216).
///
/// Stated here rather than only through a fixture because the rule is arithmetic on two numbers:
/// `crates/pdf-model/tests/selection_geometry.rs` checks that the rule reaches a quadrilateral,
/// and these check the rule.
#[cfg(test)]
mod measured_extent_tests {
    use super::measured_extent;

    /// A face's real measurements are believed to the number, and the corpus's malformed shapes
    /// are not.
    ///
    /// Every rejected row is a pair the corpus actually states — `font_metric_census` names the
    /// document beside each — and every one of them passed the `ascent > descent` guard this
    /// replaced.
    #[test]
    fn a_pair_is_believed_where_it_could_be_a_measurement() {
        assert_eq!(measured_extent(718.0, -207.0), Some((0.718, -0.207)));
        // A face no glyph of which goes below the baseline. Table 120, as Issue #190 corrects
        // it, has `/Descent` be a number less than or equal to zero, so zero is the entry's own
        // permission (ADR 3581: an agreed erratum is the standard).
        assert_eq!(measured_extent(1000.0, 0.0), Some((1.0, 0.0)));

        assert_eq!(measured_extent(0.0, -205.0), None, "zero_descent.pdf");
        assert_eq!(measured_extent(8.0, -2.0), None, "bug868745.pdf");
        assert_eq!(
            measured_extent(4000.0, -1140.0),
            None,
            "PDFJS-9279-reduced.pdf"
        );
        assert_eq!(measured_extent(3116.0, -2463.0), None, "issue13193.pdf");
        assert_eq!(measured_extent(282.0, 0.0), None, "pr4922.pdf");
        assert_eq!(measured_extent(f32::NAN, -200.0), None, "not a number");
    }

    /// The band's own edges, which are §14.8.5.4.4's 1.2 em either multiplied or divided by two.
    #[test]
    fn the_band_is_closed_at_six_tenths_of_an_em_and_at_two_and_two_fifths() {
        assert!(measured_extent(600.0, 0.0).is_some(), "0.6 em is inside");
        assert!(
            measured_extent(599.0, 0.0).is_none(),
            "and just under is not"
        );
        assert!(measured_extent(2400.0, 0.0).is_some(), "2.4 em is inside");
        assert!(
            measured_extent(2401.0, 0.0).is_none(),
            "and just over is not"
        );
    }

    /// A `/Descent` written without Table 120's sign is the depth it states.
    ///
    /// 42 of the corpus's 1629 font dictionaries do this, and `905 211` is Arial's real metrics
    /// with the sign dropped.
    #[test]
    fn a_positive_descent_is_read_as_a_depth() {
        assert_eq!(measured_extent(905.0, 211.0), Some((0.905, -0.211)));
        assert_eq!(measured_extent(891.0, 216.0), Some((0.891, -0.216)));
        // The repair is not a licence: the band still applies to what it produces.
        assert_eq!(measured_extent(100.0, 50.0), None, "still a sliver");
    }

    /// The reach read for the font dictionary `entries` makes, and the departures logged over it.
    fn read(entries: &str) -> (super::Extent, Vec<&'static str>) {
        let (document, dict) = crate::fixture::font_dictionary(entries);
        let descriptor = document.get_key(&dict, "FontDescriptor");
        let extent = super::vertical_extent(&document, &dict, descriptor.as_dict(), None);
        let said = document
            .repairs()
            .iter()
            .map(|repair| repair.class.name)
            .collect();
        (extent, said)
    }

    /// A pair this file states.
    fn stated(ascent: f32, descent: f32) -> super::Extent {
        super::Extent {
            reach: (ascent, descent),
            stated: true,
        }
    }

    /// A reach something else than the pair states.
    fn otherwise(ascent: f32, descent: f32) -> super::Extent {
        super::Extent {
            reach: (ascent, descent),
            stated: false,
        }
    }

    /// What a font states of its reach beside the pair, each source where the nearer ones say
    /// nothing (ADR 11362): the published metrics of one of §9.6.2.2's fourteen, `/FontBBox`, and
    /// the metrics of the standard font it resembles. Table 120 has `/Descent` be the depth the
    /// glyphs reach, so none of the three is a line that ends at the baseline.
    #[test]
    fn a_font_without_a_pair_reaches_as_far_as_what_else_states_it() {
        assert_eq!(
            read("/BaseFont /Helvetica").0,
            otherwise(0.775, -0.225),
            "one of the fourteen, with no descriptor"
        );
        assert_eq!(
            read("/BaseFont /Fremd /FontDescriptor << /FontBBox [-100 890 900 -240] >>").0,
            otherwise(0.89, -0.24),
            "the box, its corners in either order (§7.9.5)"
        );
        assert_eq!(
            read("/BaseFont /TimesNewRoman /FontDescriptor << /FontBBox [0 0 0 0] /Flags 34 >>").0,
            otherwise(0.782, -0.218),
            "a box that encloses nothing says nothing"
        );
    }

    /// An embedded program's own `hhea` pair comes before the box, which holds the
    /// accents as well.
    #[test]
    fn an_embedded_programs_own_pair_is_read_where_the_descriptor_states_none() {
        let reach = |family, descriptor: &str| {
            let (program, format) = crate::standard::face(crate::substitute::Request {
                family,
                bold: false,
                italic: false,
                standard: true,
            });
            let (document, dict) = crate::fixture::font_dictionary(&format!(
                "/BaseFont /Fremd /FontDescriptor << {descriptor} >>"
            ));
            let descriptor = document.get_key(&dict, "FontDescriptor");
            let program = Some((program, crate::program::Program::from(format)));
            super::vertical_extent(&document, &dict, descriptor.as_dict(), program)
        };
        // Liberation Sans' `hhea`: 1854 and -434 of 2048 units.
        assert_eq!(
            reach(
                crate::substitute::Family::SansSerif,
                "/FontBBox [-600 -400 2000 1100]"
            ),
            otherwise(1854.0 / 2048.0, -434.0 / 2048.0)
        );
        // A bare Compact Font Format program states no such pair: the descriptor's box answers,
        // and the program's own where the descriptor has none.
        let serif = crate::substitute::Family::Serif;
        assert_eq!(
            reach(serif, "/FontBBox [-600 -300 2000 900]"),
            otherwise(0.9, -0.3)
        );
        let own = reach(serif, "/Flags 34").reach;
        assert!(own.1 < -0.2 && own != (0.782, -0.218), "{own:?}");
    }

    /// A stated pair that could measure no face is set aside and logged, a measured pair is the
    /// file's own, and a font with no descriptor states nothing to depart from.
    #[test]
    fn a_pair_that_measures_no_face_is_set_aside_and_logged() {
        assert_eq!(
            read("/BaseFont /Helvetica /FontDescriptor << /Ascent 8 /Descent -2 >>"),
            (
                otherwise(0.775, -0.225),
                vec!["font/descriptor-extent-implausible"]
            ),
            "bug868745.pdf's pair"
        );
        assert_eq!(
            read("/FontDescriptor << /Ascent 718 /Descent -207 >>"),
            (stated(0.718, -0.207), vec![])
        );
        assert!(read("").1.is_empty(), "no descriptor");
    }

    /// ISO 32000-2 §9.8.1's Table 120 requires `/Ascent` and `/Descent`, both numbers, of every
    /// font but a Type 3 one, and Issue #190 has `/Descent` be less than or equal to zero: each
    /// departure is the file's and is logged, beside the reading it was given (ADR 6493).
    #[test]
    fn an_unstated_extent_and_a_descent_above_zero_are_logged() {
        let unstated = "font/descriptor-extent-unstated";
        for (entries, said) in [
            ("/Descent -207", vec![unstated]),
            ("/Ascent 718 /Descent /Deep", vec![unstated]),
            ("/Descent 211", vec!["font/descent-positive", unstated]),
        ] {
            let read = read(&format!(
                "/BaseFont /Helvetica /FontDescriptor << /Flags 32 {entries} >>"
            ));
            assert_eq!(read, (otherwise(0.775, -0.225), said), "{entries}");
        }
        // Arial's metrics with the sign dropped: read as the depth, and the departure logged.
        assert_eq!(
            read("/FontDescriptor << /Ascent 905 /Descent 211 >>"),
            (stated(0.905, -0.211), vec!["font/descent-positive"])
        );
        assert_eq!(
            read("/FontDescriptor << /Ascent 718 /Descent 0 >>"),
            (stated(0.718, 0.0), vec![]),
            "zero is Issue #190's floor"
        );
    }

    /// Table 120's two rows except a Type 3 font and no other.
    #[test]
    fn every_font_but_type_3_owes_the_extent() {
        let (document, mut font) = crate::fixture::font_dictionary("");
        assert!(super::extent_required(&document, &font), "Type1");
        font.insert(
            pdf_syntax::Name::new(&b"Subtype"[..]),
            pdf_syntax::Object::Name(pdf_syntax::Name::new(&b"Type3"[..])),
        );
        assert!(!super::extent_required(&document, &font), "Type3");
    }
}

/// Table 115's `/DW2`: "An array of two numbers", whose absence is the table's own default.
#[cfg(test)]
mod vertical_default_tests {
    use crate::fixture::font_dictionary;

    use super::Vertical;

    /// What `/DW2` reads as, and the classes reading it logged, by name and place.
    fn read(entry: &str) -> ([f32; 2], Vec<(&'static str, pdf_syntax::Site)>) {
        let (document, dict) = font_dictionary(entry);
        let vertical = Vertical::read(&document, &dict);
        let said = document
            .repairs()
            .iter()
            .map(|repair| (repair.class.name, repair.at))
            .collect();
        (vertical.default, said)
    }

    /// An absent entry is Table 115's default and no repair; one of the stated shape is read as
    /// written; any other shape is logged, read as its first two elements where both are numbers
    /// and as the default where they are not.
    #[test]
    fn a_dw2_not_of_two_numbers_is_logged() {
        let malformed = vec![("font/dw2-malformed", pdf_syntax::Site::WholeFile)];
        assert_eq!(read(""), ([880.0, -1000.0], vec![]));
        assert_eq!(read("/DW2 [900 -1100]"), ([900.0, -1100.0], vec![]));
        assert_eq!(read("/DW2 [900]"), ([880.0, -1000.0], malformed.clone()));
        assert_eq!(read("/DW2 /Wide"), ([880.0, -1000.0], malformed.clone()));
        assert_eq!(read("/DW2 [900 /X]"), ([880.0, -1000.0], malformed.clone()));
        assert_eq!(read("/DW2 [900 -1100 5]"), ([900.0, -1100.0], malformed));
    }
}

/// §9.7.4.3's `/W` and `/W2`, read from a dictionary, at the sizes a producer can ask for.
#[cfg(test)]
mod composite_widths_tests {
    use std::fmt::Write as _;
    use std::time::{Duration, Instant};

    use crate::fixture::font_dictionary;

    use super::{composite_vertical_metrics, composite_widths};

    /// The clause's EXAMPLE 1, read from the array as written.
    #[test]
    fn the_clauses_example_is_read_from_the_array() {
        let (document, dict) = font_dictionary("/W [120 [400 325 500] 7080 8032 1000]");
        let widths = composite_widths(&document, &dict);
        assert_eq!(widths.get(120), Some(400.0));
        assert_eq!(widths.get(122), Some(500.0));
        assert_eq!(widths.get(123), None);
        assert_eq!(widths.get(8032), Some(1000.0));
        assert_eq!(widths.run_count(), 2);
    }

    /// The clause's EXAMPLE 3, `/W2 [120 [-1000 250 772] ]`, and a range beside it.
    #[test]
    fn the_w2_example_and_a_range_are_read_from_the_array() {
        let (document, dict) = font_dictionary("/W2 [120 [-1000 250 772] 0 200 -900 1 2]");
        let metrics = composite_vertical_metrics(&document, &dict);
        assert_eq!(metrics.get(120), Some([-1000.0, 250.0, 772.0]));
        assert_eq!(metrics.get(121), Some([-900.0, 1.0, 2.0]));
        assert_eq!(metrics.get(201), None);
    }

    /// Four thousand ranges of 65 536 CIDs each, and one over every CID there is, are a run each.
    ///
    /// One entry per CID was 268 million entries for the first array, from about 70 KiB of file;
    /// held as runs it is as many runs as statements, and the time is the array's to read.
    #[test]
    fn ranges_of_every_width_cost_one_run_each() {
        let mut entries = String::from("/W [");
        let mut vertical = String::from("/W2 [");
        for n in 0..4096u32 {
            let first = n
                .checked_mul(65_536)
                .expect("4096 × 65 536 fits in 32 bits");
            let last = first.checked_add(65_535).expect("so does its last CID");
            let _ = write!(entries, "{first} {last} {n} ");
            let _ = write!(vertical, "{first} {last} -{n} 0 880 ");
        }
        entries.push_str("0 4294967295 7]");
        vertical.push(']');
        let (document, dict) = font_dictionary(&format!("{entries} {vertical}"));

        let started = Instant::now();
        let widths = composite_widths(&document, &dict);
        let metrics = composite_vertical_metrics(&document, &dict);
        let elapsed = started.elapsed();

        assert_eq!(
            widths.run_count(),
            4097,
            "the last range claims only what is left"
        );
        assert_eq!(widths.get(0), Some(0.0));
        assert_eq!(widths.get(65_536 * 4095 + 65_535), Some(4095.0));
        assert_eq!(
            widths.get(u32::MAX),
            Some(7.0),
            "past the 4096 ranges, the last one"
        );
        assert_eq!(metrics.run_count(), 4096);
        assert_eq!(metrics.get(65_536 * 17 + 3), Some([-17.0, 0.0, 880.0]));
        assert!(
            elapsed < Duration::from_secs(1),
            "reading the arrays took {elapsed:?}"
        );
    }
}
