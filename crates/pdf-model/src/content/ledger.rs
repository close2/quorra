//! The named-resource lookups one interpretation made, kept only where a caller asked for them.
//!
//! # What this is, and what it is not
//!
//! ISO 32000-2 §7.8.3 makes a content stream's named resources a question with one answer per
//! operator: the operand names an entry in one subdictionary of the resource dictionary in force,
//! and that entry — or its absence — is what the operator selects. This module records those
//! answers as the interpreter gives them, one [`Selection`] per distinct (stream, category, name,
//! outcome), so that another reader of the same document can be held to the same answers.
//!
//! **It is a ledger of lookups and not an observer of the interpreter's state.** `doc/questions/A61`
//! declined an observer — a surface exposing the resolved graphics state and resources dictionary
//! at every operator, which every future operator would have to feed — and asked for a test that
//! holds `pdf-archive`'s survey and this interpreter to each other over the corpus instead. That
//! test needs one fact from this side, and it is a fact the interpreter already produces at one
//! place: the entry a lookup found. So the recording sits in `resources.rs`'s three lookup
//! functions and nowhere an operator has to remember, and a caller that does not ask pays one
//! `Option` test per lookup. ADR 1055 is the decision, and it names the constructs the comparison
//! is scoped to.
//!
//! # Where a selection is made
//!
//! Every selection carries the run of [`Frame`]s it was made under — the page's content, the form
//! `XObject` invoked from it, the glyph description that form's text ran — so that the same form
//! reached along two routes with two different resource dictionaries in force is two different
//! places rather than one. A frame names the [`Route`] by which its stream was entered because the
//! comparison A61 asked for is scoped by route: a soft mask's group is one the survey deliberately
//! does not walk, and a selection made under it is not one the survey failed to judge.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_syntax::{Object, ObjectId};

use super::placed_pictures::PlacedPictures;
use super::survey::Survey;

/// How many distinct selections one ledger keeps before it stops and says so.
///
/// A ledger is asked for by a test over a corpus, and every entry it keeps is one a content
/// stream produced by naming a distinct resource — which a hostile stream can do once per
/// operator, and no count of operators bounds an interpretation (ADR 1809). So this is the
/// ledger's own bound on its memory, a million entries of a few dozen bytes, and reaching it is
/// reported by [`Ledger::truncated`] rather than silently dropped.
pub const MAX_SELECTIONS: usize = 1 << 20;

/// By which of §7.8.2's routes a content stream was entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Route {
    /// The page's own `/Contents` (§7.7.3.3).
    Page,
    /// A form `XObject` invoked by `Do` (§8.10).
    Form,
    /// A tiling pattern's cell, painted where the pattern was selected (§8.7.3).
    TilingPattern,
    /// A Type 3 font's glyph description, run by a text-showing operator (§9.6.4).
    Type3Glyph,
    /// An annotation's appearance stream, drawn by §12.5.3's pass (§12.5.5).
    Appearance,
    /// The transparency group of a soft mask, evaluated at the `gs` that set it (§11.6.5.1).
    SoftMask,
}

/// One content stream a selection was made under: how it was entered, and which object it is.
///
/// `stream` is `None` for the page's own content, which is a sequence of streams rather than one
/// object, and for a stream this program composed (§12.7.4.3's constructed appearance).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Frame {
    /// By which route the stream was entered.
    pub route: Route,
    /// The stream's own object, where the file names it by reference.
    pub stream: Option<ObjectId>,
}

/// What a lookup found.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    /// The entry is an indirect reference, and this is the object it names.
    Reference(ObjectId),
    /// The entry is a direct object, printed as `Debug` prints it.
    ///
    /// A direct entry has no identity but its value, and two readers that found the same value
    /// selected the same thing. The value is the entry as the resource dictionary states it — an
    /// array naming a colour space family, an inline dictionary — and never a stream, which
    /// §7.3.8.1 requires to be indirect.
    Direct(String),
    /// The subdictionary defines no such name (§7.8.3).
    Missing,
}

/// One distinct named-resource selection.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Selection {
    /// The streams the selection was made under, outermost first.
    pub frames: Vec<Frame>,
    /// Which of Table 34's subdictionaries was asked: `Font`, `XObject`, `ExtGState`, and so on.
    pub category: &'static str,
    /// The name the operator gave, as §7.3.5's bytes.
    pub name: Vec<u8>,
    /// What the lookup found.
    pub outcome: Outcome,
}

/// Where a selection was first made, for a report that has to point at an operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    /// The operator that made it, as the stream wrote it.
    pub operator: Vec<u8>,
    /// How many operators of the innermost frame had run before it, counting this one.
    pub ordinal: usize,
}

/// A font through which the page asked for marks this reader did not make.
///
/// Apart from [`super::Unsupported::Font`], which also says of a font that it was drawn in another
/// way than its file states: a glyph drawn without its instructions, a layout this reader supplied,
/// a face standing in for one it could not read. Those are remarks on marks the page has. A caller
/// that keeps the page as it is drawn has to tell the two apart, because a mark that is missing
/// from what it keeps is lost (ADR 10058).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Undrawn {
    /// The font's object, or `None` for one a resource dictionary states directly and for text
    /// shown with no font of the file's at all.
    pub font: Option<ObjectId>,
    /// The resource name the page's reports call the font by.
    pub name: String,
    /// What of it is not drawn, and why.
    pub detail: String,
}

/// A font as a page shows text in it: what a caller finds the font's own name by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ShownFont {
    /// The font's object, or `None` for one a resource dictionary states directly.
    pub font: Option<ObjectId>,
    /// The resource name it was selected by.
    pub name: String,
}

/// A marked-content sequence whose content ISO 32000-2 section 14.9.4's `/ActualText` replaces.
#[derive(Debug, Clone, PartialEq)]
pub struct Replaced {
    /// The range of [`super::Interpretation::text`] the replacement is.
    pub span: std::ops::Range<usize>,
    /// The marks of the sequence.
    pub marks: Marks,
}

/// The marks a [`Replaced`] sequence made, or why it made none. The four are different facts about
/// the text that stands for them: only one of them is text the page has and hides (ADR 10066).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Marks {
    /// The rectangle that bounds them, `[x0, y0, x1, y1]` in the display list's space, clipped as
    /// they were.
    Within([f32; 4]),
    /// None, because this reader could not draw what is there, with the rectangle it would lie in
    /// where that is known: an image has the unit square of ISO 32000-2 section 8.9.5.
    Refused(Option<[f32; 4]>),
    /// None, because the clip in force left nothing of them (section 8.5.4).
    ClippedAway,
    /// None at all: there is nothing in the sequence that marks a page, or section 8.11 hides it.
    Nothing,
}

/// The selections one interpretation made, deduplicated, with where each was first made.
#[derive(Debug, Clone, Default)]
pub struct Ledger {
    /// The streams being run, outermost first.
    frames: Vec<Frame>,
    /// How many operators each frame has run, parallel to `frames`.
    ordinals: Vec<usize>,
    /// The operator running now, in the innermost frame.
    operator: Vec<u8>,
    /// Every distinct selection, with its first occurrence.
    selections: BTreeMap<Selection, Occurrence>,
    /// Whether [`MAX_SELECTIONS`] stopped the ledger keeping more.
    truncated: bool,
    /// What the marks and the shown strings came to, where the caller asked for it
    /// ([`Ledger::surveying`]).
    survey: Option<Survey>,
    /// How large the page places each picture, where the caller asked for that and for no picture
    /// to be drawn ([`Ledger::placing`]).
    pictures: Option<PlacedPictures>,
    /// The entries of [`super::Interpretation::text_layer`] whose text the file does not state, with
    /// the font each is shown in.
    assumed_text: BTreeMap<usize, Arc<ShownFont>>,
    /// The fonts of `assumed_text`, each held once.
    assumed_fonts: BTreeSet<Arc<ShownFont>>,
    /// Those of `assumed_text` this reader counted on to past the last code a range defines.
    counted_text: BTreeSet<usize>,
    /// The entries whose text is a placeholder, with the characters the file states elsewhere.
    stated_text: BTreeMap<usize, String>,
    /// The entries of [`super::Interpretation::text_layer`] the clip in force left nothing of.
    clipped_away: BTreeSet<usize>,
    /// The sequences a replacement was written for, in the order of their text.
    replaced: Vec<Replaced>,
    /// The fonts the page's text lacks marks of.
    undrawn: BTreeSet<Undrawn>,
    /// How many steps the question what a clip leaves has taken in this run ([`super::clipped`]).
    clip_steps: usize,
    /// How many shown strings' codes were never read, so that the text layer lacks them.
    text_unread: usize,
}

impl Ledger {
    /// An empty ledger, with no stream running.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty ledger that also keeps a [`Survey`] of the marks and the shown strings.
    #[must_use]
    pub fn surveying() -> Self {
        Self {
            survey: Some(Survey::default()),
            ..Self::default()
        }
    }

    /// An empty ledger that keeps how large each picture stands, for a run that draws none
    /// ([`super::place_pictures`]).
    pub(super) fn placing() -> Self {
        Self {
            pictures: Some(PlacedPictures::default()),
            ..Self::default()
        }
    }

    /// What [`Self::placing`] kept, and the ledger spent.
    pub(super) fn into_pictures(self) -> Option<PlacedPictures> {
        self.pictures
    }

    /// The pictures' places, where this ledger keeps them.
    pub(super) const fn pictures(&mut self) -> Option<&mut PlacedPictures> {
        self.pictures.as_mut()
    }

    /// The survey, where this ledger was made by [`Ledger::surveying`].
    #[must_use]
    pub const fn survey(&self) -> Option<&Survey> {
        self.survey.as_ref()
    }

    /// The survey, where this ledger was made by [`Ledger::surveying`], and the ledger spent.
    #[must_use]
    pub fn into_survey(self) -> Option<Survey> {
        self.survey
    }

    /// Whether this ledger keeps a survey.
    #[must_use]
    pub const fn surveys(&self) -> bool {
        self.survey.is_some()
    }

    /// The entries of [`super::Interpretation::text_layer`] whose text is this reader's own choice
    /// and no statement of the file's (`pdf_font::LoadedFont::stated_text`), or that have none
    /// because nothing names their code, for a caller that writes a page's text into a file (ADR
    /// 10001). Each with the font it is shown in, for that caller to name.
    #[must_use]
    pub const fn assumed_text(&self) -> &BTreeMap<usize, Arc<ShownFont>> {
        &self.assumed_text
    }

    /// Those of [`Self::assumed_text`] whose text is the character this reader counted on to, past the
    /// last code ISO 32000-2 §9.10.3 defines of a range of the font's `/ToUnicode`
    /// (`pdf_font::LoadedFont::counted_text`): a caller that writes a page's text may write it as this
    /// reader's (ADR 10626).
    #[must_use]
    pub const fn counted_text(&self) -> &BTreeSet<usize> {
        &self.counted_text
    }

    /// What the file states for the entry `at` of [`super::Interpretation::text_layer`], where that is
    /// other than the text the page reads back there: a map that gives a placeholder answers a reader
    /// of text, and is no character to write down (`pdf_font::LoadedFont::stated_text`, ADR 10098).
    #[must_use]
    pub fn stated_text(&self, at: usize) -> Option<&str> {
        self.stated_text.get(&at).map(String::as_str)
    }

    /// Every font through which the page shows text that is not drawn, or not all of it, with why:
    /// each cause of each font once.
    #[must_use]
    pub const fn undrawn(&self) -> &BTreeSet<Undrawn> {
        &self.undrawn
    }

    /// The entries of [`super::Interpretation::text_layer`] that lie wholly outside the clip they
    /// were shown under, so that ISO 32000-2 section 8.5.4 leaves nothing of them on the page.
    #[must_use]
    pub const fn clipped_away(&self) -> &BTreeSet<usize> {
        &self.clipped_away
    }

    /// The marked-content sequences whose content a replacement stands for, in the order of the
    /// text, for a caller that places the page's text: one may hold a drawing and no glyph, and
    /// then no entry of [`super::Interpretation::text_layer`] says where its text is.
    #[must_use]
    pub fn replaced(&self) -> &[Replaced] {
        &self.replaced
    }

    /// Records the entry `at` of the text layer as clipped away.
    pub(super) fn clipped(&mut self, at: usize) {
        self.clipped_away.insert(at);
    }

    /// Records a replaced sequence, which takes the place of those inside it.
    pub(super) fn replaced_by(&mut self, replaced: Replaced) {
        let from = replaced.span.start;
        while self
            .replaced
            .last()
            .is_some_and(|last| last.span.start >= from)
        {
            self.replaced.pop();
        }
        if !replaced.span.is_empty() {
            self.replaced.push(replaced);
        }
    }

    /// Applies `restate` to every range recorded over the text.
    pub(super) fn each_range(&mut self, restate: impl Fn(&mut std::ops::Range<usize>)) {
        for replaced in &mut self.replaced {
            restate(&mut replaced.span);
        }
    }

    /// A run of the page's content begins, which writes the whole of its text: what one before it
    /// recorded of the text layer was of another copy of it.
    pub(super) fn begin_run(&mut self) {
        self.rewind(0, 0, 0);
        self.clip_steps = 0;
    }

    /// Forgets what was recorded of the text layer from the entry `at` and of the text from the byte
    /// `from`, which the interpreter takes back: another run of the content writes them anew, or none
    /// does because a soft mask's group shows no text of the page.
    ///
    /// A string whose codes were not read has no entry to be found by, so `unread` is how many there
    /// were at the place gone back to.
    pub(super) fn rewind(&mut self, at: usize, from: usize, unread: usize) {
        self.text_unread = self.text_unread.min(unread);
        self.stated_from(at);
        self.clipped_away.split_off(&at);
        // The sequences are in the order of their text and none holds another's, so those to forget
        // are the last ones.
        while self
            .replaced
            .last()
            .is_some_and(|last| last.span.end > from)
        {
            self.replaced.pop();
        }
    }

    /// What is left of the steps this page's text may take of its clips, for `ask` to take from.
    pub(super) fn with_clip_steps<T>(&mut self, ask: impl FnOnce(&mut usize) -> T) -> T {
        let mut left = super::clipped::MOST_STEPS.saturating_sub(self.clip_steps);
        let answer = ask(&mut left);
        self.clip_steps = super::clipped::MOST_STEPS.saturating_sub(left);
        answer
    }

    /// Records marks of a font as not made.
    pub(super) fn lacks(&mut self, undrawn: Undrawn) {
        self.undrawn.insert(undrawn);
    }

    /// Whether the page shows a string none of whose codes this reader read: one shown with no font
    /// to read it by, or in a font whose codes cannot be told apart. Such a string has no entry in
    /// the text layer, so what it says is not known to be missing from there. A string in a font
    /// that is drawn wrongly or not at all is read all the same and is none of these (ADR 8709).
    #[must_use]
    pub const fn text_unread(&self) -> bool {
        self.text_unread > 0
    }

    /// How many shown strings that is, for a mark to rewind to.
    pub(super) const fn strings_unread(&self) -> usize {
        self.text_unread
    }

    /// Records a shown string whose codes were not read.
    pub(super) fn left_text_unread(&mut self) {
        self.text_unread = self.text_unread.saturating_add(1);
    }

    /// Records the entries `at` of the text layer, all shown in `font`, as ones whose text this reader
    /// assumed.
    pub(super) fn assumed(&mut self, at: impl IntoIterator<Item = usize>, font: ShownFont) {
        let font = if let Some(held) = self.assumed_fonts.get(&font) {
            Arc::clone(held)
        } else {
            let font = Arc::new(font);
            self.assumed_fonts.insert(Arc::clone(&font));
            font
        };
        self.assumed_text
            .extend(at.into_iter().map(|at| (at, Arc::clone(&font))));
    }

    /// Records the entries `at` as ones whose text this reader counted on to.
    pub(super) fn counted(&mut self, at: impl IntoIterator<Item = usize>) {
        self.counted_text.extend(at);
    }

    /// Records `text` as what the file states for the entry `at` of the text layer.
    pub(super) fn stated(&mut self, at: usize, text: String) {
        self.stated_text.insert(at, text);
    }

    /// The file states the text of every entry from `at` on, by a replacement written over them.
    pub(super) fn stated_from(&mut self, at: usize) {
        self.assumed_text.split_off(&at);
        self.counted_text.split_off(&at);
        self.stated_text.split_off(&at);
    }

    /// The streams being run, outermost first, and the survey, for the interpreter to fill.
    pub(super) fn surveyed(&mut self) -> Option<(&[Frame], &mut Survey)> {
        let survey = self.survey.as_mut()?;
        Some((&self.frames, survey))
    }

    /// A content stream has started running.
    pub fn enter(&mut self, route: Route, stream: Option<ObjectId>) {
        if route == Route::Form
            && let Some(survey) = self.survey.as_mut()
        {
            survey.form_entered(&self.frames, stream);
        }
        if let Some(pictures) = self.pictures.as_mut() {
            pictures.begun(stream);
        }
        self.frames.push(Frame { route, stream });
        self.ordinals.push(0);
    }

    /// The innermost content stream has finished.
    pub fn leave(&mut self) {
        self.frames.pop();
        self.ordinals.pop();
    }

    /// One more operator has begun in the innermost stream.
    pub fn operator(&mut self, word: &[u8]) {
        if let Some(count) = self.ordinals.last_mut() {
            *count = count.saturating_add(1);
        }
        self.operator.clear();
        self.operator.extend_from_slice(word);
    }

    /// A named-resource lookup was made, and this is what it found.
    pub fn select(&mut self, category: &'static str, name: &[u8], entry: Option<&Object>) {
        let outcome = match entry {
            None => Outcome::Missing,
            Some(Object::Reference(id)) => Outcome::Reference(*id),
            Some(other) => Outcome::Direct(format!("{other:?}")),
        };
        let selection = Selection {
            frames: self.frames.clone(),
            category,
            name: name.to_vec(),
            outcome,
        };
        if self.selections.contains_key(&selection) {
            return;
        }
        if self.selections.len() >= MAX_SELECTIONS {
            self.truncated = true;
            return;
        }
        let occurrence = Occurrence {
            operator: self.operator.clone(),
            // not a repair: the top of this reader's own ordinal stack, not a value the file
            // states.
            ordinal: self.ordinals.last().copied().unwrap_or(0),
        };
        self.selections.insert(selection, occurrence);
    }

    /// Every distinct selection, in a stable order, with where each was first made.
    pub fn selections(&self) -> impl Iterator<Item = (&Selection, &Occurrence)> {
        self.selections.iter()
    }

    /// Whether [`MAX_SELECTIONS`] stopped this ledger keeping more.
    #[must_use]
    pub const fn truncated(&self) -> bool {
        self.truncated
    }

    /// How deep the stream being run is nested — zero when nothing is running.
    #[must_use]
    pub fn depth(&self) -> usize {
        self.frames.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selection_is_kept_once_with_its_first_occurrence() {
        let mut ledger = Ledger::new();
        ledger.enter(Route::Page, None);
        ledger.operator(b"q");
        ledger.operator(b"Tf");
        let entry = Object::Reference(ObjectId::new(7, 0));
        ledger.select("Font", b"F1", Some(&entry));
        ledger.operator(b"Tf");
        ledger.select("Font", b"F1", Some(&entry));
        ledger.select("Font", b"F2", None);
        ledger.leave();
        assert_eq!(ledger.depth(), 0);

        let kept: Vec<_> = ledger.selections().collect();
        assert_eq!(kept.len(), 2);
        let (first, at) = kept[0];
        assert_eq!(first.name, b"F1");
        assert_eq!(first.outcome, Outcome::Reference(ObjectId::new(7, 0)));
        assert_eq!(
            at.ordinal, 2,
            "the first `Tf` is the second operator of the page"
        );
        assert_eq!(at.operator, b"Tf");
        assert_eq!(kept[1].0.outcome, Outcome::Missing);
    }

    #[test]
    fn a_nested_stream_is_its_own_place() {
        let mut ledger = Ledger::new();
        ledger.enter(Route::Page, None);
        ledger.operator(b"Do");
        ledger.enter(Route::Form, Some(ObjectId::new(3, 0)));
        ledger.operator(b"gs");
        ledger.select("ExtGState", b"GS0", None);
        ledger.leave();
        ledger.operator(b"gs");
        ledger.select("ExtGState", b"GS0", None);
        let kept: Vec<_> = ledger.selections().collect();
        assert_eq!(
            kept.len(),
            2,
            "the same name under two streams is two selections"
        );
        assert_eq!(kept[0].0.frames.len(), 1);
        assert_eq!(kept[1].0.frames.len(), 2);
        assert_eq!(kept[1].0.frames[1].route, Route::Form);
        assert_eq!(kept[1].1.ordinal, 1, "the form's own count, not the page's");
    }
}
