//! A text-showing operator, a font selection, and a Type 3 font's glyph procedures.

use pdf_model::content::ledger::Route as Via;
use pdf_syntax::Dictionary;
use pdf_syntax::Object;
use pdf_syntax::Site;
use pdf_syntax::object::Name;
use std::collections::BTreeMap;
use std::collections::HashMap;

use std::collections::BTreeSet;

use pdf_syntax::object::ObjectId;

use crate::repairs;

use super::{
    Context, FontKey, Glyph, GlyphsShown, Mark, Operands, Replacement, SHOWN_BUDGET, SelectedFont,
    State, Walk, WrittenBy, widen,
};

impl Walk<'_> {
    /// Hands each font's strings from the walk's hash maps to its [`SelectedFont::shown`].
    ///
    /// Once, when the walk is done, and into an empty tree: nothing else writes `shown` while
    /// the walk runs. The tree orders its strings by their bytes whatever order a hash map held
    /// them in, so every reader of the survey sees what it saw when the tree was searched per
    /// string.
    ///
    /// Where a bound left content unread, what stands there may show any of these fonts, so none
    /// of the trees is known to be whole (ADR 10002).
    pub(super) fn settle_shown(&mut self) {
        // Each key was entered beside its font's own entry, at the one place either is made, so
        // every lookup below finds the font.
        for (key, shown) in std::mem::take(&mut self.survey.shown_index) {
            if let Some(font) = self.survey.fonts.get_mut(&key) {
                font.shown = shown.into_iter().collect();
            }
        }
        for (name, shown) in std::mem::take(&mut self.survey.undefined_index) {
            if let Some(font) = self.survey.undefined_fonts.get_mut(&name) {
                font.shown = shown.into_iter().collect();
            }
        }
        if self.survey.content_unread {
            let fonts = self.survey.fonts.values_mut();
            for font in fonts.chain(self.survey.undefined_fonts.values_mut()) {
                font.shown_complete = false;
            }
        }
    }

    /// Records the cut where a font's strings did not all fit the budget for them.
    fn note_shown_budget(&mut self, kept: bool, context: &Context<'_>) {
        if !kept {
            self.cut(
                &repairs::SURVEY_SHOWN_BYTES,
                Site::Content(context.object),
                SHOWN_BUDGET,
            );
        }
    }

    /// A text-showing operator: the font it ran with, and the marks it made.
    pub(super) fn show(&mut self, state: &State, operands: &Operands<'_>, context: &Context<'_>) {
        self.survey.running.shows_text = true;
        if let Some((font, id, set_by)) = &state.font_set_by_gs {
            self.select_stated(font, *id, set_by, context, state.mode != 3, operands);
            let fills = matches!(state.mode, 0 | 2 | 4 | 6);
            let strokes = matches!(state.mode, 1 | 2 | 5 | 6);
            self.paint(fills, strokes, state, context);
            // The font is used for rendering like one a `Tf` selects, so a Type 3 font's glyph
            // procedures are Annex Q.5's content on this route too (ADR 3790).
            let (font, id) = (font.clone(), *id);
            if let Some(id) = id {
                self.note_type3_glyphs(&font, id, operands, context.page);
            }
            self.type3(&font, state, context);
            return;
        }
        let Some(name) = state.font.clone() else {
            // No `Tf` has run, so ISO 32000-2 §9.3.1's font parameter has no value and this
            // reader draws no glyph. The operator still paints in the colour space in force:
            // ISO 19005-2 and ISO 19005-4 section 6.2.4.3 restrict the colour space a painting
            // operator uses, not the marks one reader salvages from it, and a reader that
            // supplies a face of its own paints in it (`doc/adr/3445`).
            let fills = matches!(state.mode, 0 | 2 | 4 | 6);
            let strokes = matches!(state.mode, 1 | 2 | 5 | 6);
            self.paint(fills, strokes, state, context);
            return;
        };
        // Mode 3 alone is exempt: mode 7 adds the glyphs to the clipping path, which is a mark
        // on the page by way of everything drawn afterwards.
        let font = self.select(
            &name,
            context,
            (state.mode != 3, state.written_by),
            operands,
        );
        if font.is_none() {
            self.select_undefined(&name, context, state.mode != 3, operands);
            // Whether an empty font would have done more than the reader did without one: see
            // [`MovingShow`]. A clipping mode adds the glyphs to the clip, and an empty set of
            // glyphs is not the clip the reader kept, so it is recorded at once; a spacing moves
            // the position, which is a mark only if a later glyph is placed from it, and the
            // stream's loop decides that.
            if !(0..=3).contains(&state.mode) {
                if let Some(show) = self.moving_show(&name, context) {
                    self.record_moving_show(show);
                }
            } else if state.char_spaced || state.word_spaced {
                self.displacing = self.moving_show(&name, context);
            }
        }
        // ISO 32000-2 §9.3.6: modes 0, 2, 4 and 6 fill and modes 1, 2, 5 and 6 stroke, so the
        // colour space in force is used exactly as a path-painting operator would use it.
        let fills = matches!(state.mode, 0 | 2 | 4 | 6);
        let strokes = matches!(state.mode, 1 | 2 | 5 | 6);
        self.paint(fills, strokes, state, context);
        if let Some((font, id)) = font {
            if let Some(id) = id {
                self.note_type3_glyphs(&font, id, operands, context.page);
            }
            self.type3(&font, state, context);
        }
    }

    /// Records that a content stream showed text in the font a graphics state's `/Font` set
    /// (ADR 3411), under the name `ExtGState /<set_by>` so a report can say where it came from.
    ///
    /// A font written directly inside the graphics state is keyed by that name on its page, as a
    /// direct font resource is by its resource name.
    fn select_stated(
        &mut self,
        font: &Dictionary,
        id: Option<ObjectId>,
        set_by: &[u8],
        context: &Context<'_>,
        rendered: bool,
        operands: &Operands<'_>,
    ) {
        let name = format!("ExtGState /{}", String::from_utf8_lossy(set_by));
        let key = id.map_or_else(
            || FontKey::Direct(context.page, name.clone().into_bytes()),
            FontKey::Indirect,
        );
        let shown = self.survey.shown_index.entry(key.clone()).or_default();
        let entry = self
            .survey
            .fonts
            .entry(key)
            .or_insert_with(|| SelectedFont {
                dict: font.clone(),
                id,
                page: context.page,
                name,
                rendered: false,
                shown: BTreeMap::new(),
                shown_complete: true,
            });
        let kept = note_shown(
            entry,
            shown,
            rendered,
            operands,
            &self.marks,
            &mut self.shown_budget,
        );
        self.note_shown_budget(kept, context);
    }

    /// Records that a content stream selected the font a resource name stands for.
    fn select(
        &mut self,
        name: &[u8],
        context: &Context<'_>,
        (rendered, written_by): (bool, WrittenBy),
        operands: &Operands<'_>,
    ) -> Option<(Dictionary, Option<ObjectId>)> {
        let entry = self.look_up("Font", name, context, context.what)?;
        let id = entry.as_reference();
        // **A font the construction writes itself is not one the document holds** (ADR 6686): a
        // `/DA` font no `/DR` defines, or a face of the converting machine's, is written as a
        // direct dictionary inside the stream the conversion inserts, where no rewrite of the
        // document's objects reaches it, and the second conversion reads it as the content it
        // then is (ADR 2534). The document's own fonts in the same stream are read here, so the
        // glyphs it shows in them are the embedding's to keep.
        if written_by == WrittenBy::Construction && id.is_none() {
            return None;
        }
        let Object::Dictionary(dict) = self.document.resolve(&entry) else {
            return None;
        };
        let key = id.map_or_else(
            || FontKey::Direct(context.page, name.to_vec()),
            FontKey::Indirect,
        );
        let shown = self.survey.shown_index.entry(key.clone()).or_default();
        let entry = self
            .survey
            .fonts
            .entry(key)
            .or_insert_with(|| SelectedFont {
                dict: dict.clone(),
                id,
                page: context.page,
                name: String::from_utf8_lossy(name).into_owned(),
                rendered: false,
                shown: BTreeMap::new(),
                shown_complete: true,
            });
        let kept = note_shown(
            entry,
            shown,
            rendered,
            operands,
            &self.marks,
            &mut self.shown_budget,
        );
        self.note_shown_budget(kept, context);
        Some((dict, id))
    }

    /// Records the text shown under a font name nothing defines, where the name is one of
    /// §9.6.2.2's fourteen, which this reader draws from its own faces (`doc/adr/2500`).
    ///
    /// Kept apart from [`super::Survey::fonts`], which holds the fonts a file defines: the entry's
    /// dictionary is [`standard_font_definition`], the one a conversion would write for the name,
    /// so that the codes drawn are known before it is written. One entry for each distinct name,
    /// whichever page or stream made the miss, because every miss of a name is defined as the same
    /// font.
    pub(super) fn select_undefined(
        &mut self,
        name: &[u8],
        context: &Context<'_>,
        rendered: bool,
        operands: &Operands<'_>,
    ) {
        if self.peek("Font", name, context).is_some() {
            return;
        }
        let Some(dict) = standard_font_definition(name) else {
            return;
        };
        let shown = self
            .survey
            .undefined_index
            .entry(name.to_vec())
            .or_default();
        let entry = self
            .survey
            .undefined_fonts
            .entry(name.to_vec())
            .or_insert_with(|| SelectedFont {
                dict,
                id: None,
                page: context.page,
                name: String::from_utf8_lossy(name).into_owned(),
                rendered: false,
                shown: BTreeMap::new(),
                shown_complete: true,
            });
        let kept = note_shown(
            entry,
            shown,
            rendered,
            operands,
            &self.marks,
            &mut self.shown_budget,
        );
        self.note_shown_budget(kept, context);
    }

    /// Records which glyph procedures of a Type 3 font stating no `/Resources` this show
    /// selected on this page (`doc/adr/2746`).
    ///
    /// ISO 32000-2 §9.6.4's Table 110: a Type 3 font is simple, so each byte is a code, and its
    /// `Encoding` "shall" be a dictionary whose `Differences` array specifies the complete
    /// character encoding, mapping each code to a name that `CharProcs` maps to its procedure.
    /// Anything that does not follow that path is [`GlyphsShown::Unknown`], which counts every
    /// procedure as shown.
    fn note_type3_glyphs(
        &mut self,
        font: &Dictionary,
        id: ObjectId,
        operands: &Operands<'_>,
        page: usize,
    ) {
        if !is_type3_without_resources(self.document, font) {
            return;
        }
        let document = self.document;
        let codes = self
            .type3_codes
            .entry(id)
            .or_insert_with(|| type3_codes(document, font));
        let mut shown = BTreeSet::new();
        let mut unknown = !operands.strings_complete;
        for code in operands.strings.iter().flatten() {
            // A code is a byte and the table has 256 entries, so the index is always in it.
            match codes[usize::from(*code)] {
                Glyph::Procedure(procedure) => {
                    shown.insert(procedure);
                }
                Glyph::Absent => {}
                Glyph::Unknown => unknown = true,
            }
        }
        let entry = self
            .survey
            .type3_glyphs
            .entry((page, id))
            .or_insert_with(|| GlyphsShown::These(BTreeSet::new()));
        match entry {
            GlyphsShown::These(_) if unknown => *entry = GlyphsShown::Unknown,
            GlyphsShown::These(set) => set.extend(shown),
            GlyphsShown::Unknown => {}
        }
    }

    /// ISO 32000-2 §9.6.4: a Type 3 font's glyphs are content streams of their own.
    ///
    /// **The number used to be §9.6.5, which is a subclause of both editions and is neither of
    /// the ones meant.** It is *Type 3 fonts* in ISO 32000-1:2008 — the edition PDF/A-2 adheres
    /// to — and *Character encoding* in ISO 32000-2, whose Type 3 subclause is §9.6.4;
    /// `crate::table::fonts`'s module comment carries the whole mapping.
    ///
    /// Annex Q.5 says the same thing for transparency, and section 6.2.4.3's corpus says it for
    /// colour: what a glyph procedure paints is painted on the page that showed the glyph.
    fn type3(&mut self, font: &Dictionary, state: &State, context: &Context<'_>) {
        let subtype = self.document.get_key(font, "Subtype");
        if subtype
            .as_name()
            .is_none_or(|name| name.as_bytes() != b"Type3")
        {
            return;
        }
        // §9.6.4: a Type 3 font's own `/Resources` are what its glyph procedures are read
        // against, and a font that states none is read against the **page's**. §7.8.3's search
        // ends there — the glyph description's own dictionary, the font's, then the page and
        // what §7.7.3.4 gave it (Errata Collection 3, Issue #128) — and not at the stream whose
        // text-showing operator reached the glyph, which is a different dictionary whenever that
        // stream is a form with `/Resources` of its own. The same reading `pdf_model`'s
        // interpreter has since ADR 1059, and the cross-check is calibrated on the place the two
        // part. A glyph description's own `/Resources`, that search's first step, is read where
        // the glyph is opened.
        let own = self.document.get_key(font, "Resources");
        let stated = own.as_dict().is_some();
        let resources = own
            .as_dict()
            .cloned()
            .unwrap_or_else(|| (*self.page_resources).clone());
        let procedures = self.document.get_key(font, "CharProcs");
        let Some(procedures) = procedures.as_dict() else {
            return;
        };
        for (_, procedure) in procedures.iter() {
            let id = procedure.as_reference();
            let Object::Stream(stream) = self.document.resolve(procedure) else {
                continue;
            };
            self.nested(
                &stream,
                id,
                &resources,
                context.page,
                context.depth,
                state,
                "a Type 3 glyph procedure",
                stated,
                Via::Type3Glyph,
                false,
            );
        }
    }
}

/// Whether a font is a Type 3 font that states no `/Resources`, whose glyph procedures ISO 32000-2
/// §9.6.4 reads against the resources of the page showing them.
fn is_type3_without_resources(document: &pdf_syntax::Document, font: &Dictionary) -> bool {
    document
        .get_key(font, "Subtype")
        .as_name()
        .is_some_and(|name| name.as_bytes() == b"Type3")
        && document.get_key(font, "Resources").as_dict().is_none()
}

/// What each of a Type 3 font's 256 codes selects, from its `Encoding`'s `Differences` and its
/// `CharProcs` (ISO 32000-2 §9.6.4, Table 110; §9.6.5.1, Table 112's `Differences`).
fn type3_codes(document: &pdf_syntax::Document, font: &Dictionary) -> Vec<Glyph> {
    let mut codes = vec![Glyph::Unknown; 256];
    let encoding = document.get_key(font, "Encoding");
    let Some(encoding) = encoding.as_dict() else {
        return codes;
    };
    let procedures = document.get_key(font, "CharProcs");
    let procedures = procedures.as_dict();
    let differences = document.get_key(encoding, "Differences");
    let Some(differences) = differences.as_array() else {
        return codes;
    };
    let mut next: Option<usize> = None;
    for item in differences {
        match document.resolve(item) {
            Object::Integer(code) => next = usize::try_from(code).ok(),
            Object::Name(name) => {
                if let Some(slot) = next.and_then(|code| codes.get_mut(code)) {
                    *slot = match procedures.and_then(|table| table.get_by_name(&name)) {
                        None => Glyph::Absent,
                        Some(Object::Reference(procedure)) => Glyph::Procedure(*procedure),
                        Some(_) => Glyph::Unknown,
                    };
                }
                next = next.map(|code| code.saturating_add(1));
            }
            _ => next = None,
        }
    }
    codes
}

/// The font dictionary a conversion writes for a resource name that is one of §9.6.2.2's fourteen
/// and that no resource dictionary defines: a plain `Type1` font of that `BaseFont`.
///
/// ISO 32000-2 §9.6.2.1's Table 109 lets such a font leave out `FirstChar`, `LastChar`, `Widths`
/// and `FontDescriptor`, and the reader draws the name unaided from its own faces, so this is the
/// font the page already shows. The leave-out holds for PDF 1.0 to 1.7 only: at part 4 those entries
/// are required, so this definition is never what a part 4 output keeps, and the embedding route
/// (`doc/adr/2522`) replaces it with a font that states its widths and its descriptor. `None` for
/// any other name.
#[must_use]
pub fn standard_font_definition(name: &[u8]) -> Option<Dictionary> {
    let base = std::str::from_utf8(name)
        .ok()
        .filter(|name| pdf_font::standard::is_standard_name(name))?;
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Font"[..])),
    );
    dict.insert(
        Name::new(&b"Subtype"[..]),
        Object::Name(Name::new(&b"Type1"[..])),
    );
    dict.insert(
        Name::new(&b"BaseFont"[..]),
        Object::Name(Name::new(base.as_bytes().to_vec())),
    );
    Some(dict)
}

/// Adds one text-showing operator's strings to a font's record of what it drew.
///
/// The marks are read once rather than per string: every string a single text-showing operator
/// draws stands inside the same sequences. The stack is lent to `widen` rather than collected
/// into a list, because collecting one would be a heap allocation per text-showing operator on a
/// tagged page — which is most of them. The strings go to the walk's hash map for the font, which
/// `Walk::settle_shown` hands to [`SelectedFont::shown`] when the walk is done.
///
/// Answers whether every string was kept: `false` where the budget dropped one.
fn note_shown(
    entry: &mut SelectedFont,
    shown: &mut HashMap<Vec<u8>, Replacement>,
    rendered: bool,
    operands: &Operands<'_>,
    marks: &[Mark],
    budget: &mut usize,
) -> bool {
    let settled = marks.iter().any(|mark| mark.settles);
    let bare = !settled && !marks.iter().any(|mark| mark.identifier.is_some());
    let enclosing: &[Mark] = if settled { &[] } else { marks };
    entry.rendered |= rendered;
    let mut kept = operands.strings_complete;
    entry.shown_complete &= kept;
    for text in operands.strings {
        if let Some(replacement) = shown.get_mut(text) {
            widen(replacement, rendered, bare, enclosing);
            continue;
        }
        if text.len() > *budget {
            // The font is not reported on a prefix of its text; see `SHOWN_BUDGET`.
            entry.shown_complete = false;
            kept = false;
            continue;
        }
        *budget = budget.saturating_sub(text.len());
        let mut replacement = Replacement::default();
        widen(&mut replacement, rendered, bare, enclosing);
        shown.insert(text.clone(), replacement);
    }
    kept
}
