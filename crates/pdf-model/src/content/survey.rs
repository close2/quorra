//! What a page's content streams did that ISO 14289's content rules read: how each mark stood
//! towards §14.7.5.2's marked-content tagging and §14.8.2.2.2's artifacts, and which strings each
//! font showed and whether it rendered them.
//!
//! # Why this rides the ledger rather than a walk of its own
//!
//! `pdf-archive`'s survey answers ISO 19005's content questions with a token walk of its own over
//! [`crate::content::reader`]. A second such walk here would be a second reading of which stream
//! is entered where, which resource dictionary is in force, and which font a `Tf` selected —
//! the questions the interpreter already answers for every page it draws, and the ones on which
//! two walks would drift apart. So the survey is a part of the [`crate::content::Ledger`]: it is
//! filled at the places the interpreter has already produced the fact — the operator it is about
//! to dispatch, the font a `Tf` named, the stream a `Do` entered — and a caller that asks for no
//! ledger pays one `Option` test per operator, as it does for the ledger's lookups. It is not
//! `doc/questions/A61`'s declined observer: nothing reads the graphics state through it, and an
//! operator added later owes it nothing unless it marks the page. ADR 4685 is the decision.
//!
//! # What is recorded
//!
//! - **A mark's standing.** Each path painted (§8.5.3's painting operators other than `n`), each
//!   text-showing operator, each image `XObject` or inline image and each `sh` is one mark, and
//!   its [`Standing`] is read from the marked-content sections open around it — those of its own
//!   stream and those around each `Do` that entered it. A sequence is tagged where its `/MCID` is
//!   one the stream's parent tree claims (§14.7.5.4): an identifier no structure element holds puts
//!   nothing in the tree. Only marks of a page's own content and of
//!   the forms it draws are judged: a Type 3 glyph's description paints a glyph of the text that
//!   showed it, a pattern's cell paints the paint, a soft mask's group is no mark at all, and an
//!   annotation's appearance is the annotation's, which §14.7.5.3 tags by object reference.
//! - **A font's shown strings.** Every string a text-showing operator showed, per font, with
//!   whether any showing of it was in a rendering mode other than 3 (§9.3.6: mode 3 neither
//!   fills, strokes nor clips). Recorded on every route, because a glyph a form, an appearance or a
//!   Type 3 description shows is a glyph referenced from a content stream all the same.

use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_syntax::{Dictionary, ObjectId};

use super::ledger::{Frame, Route};

/// How many bytes of shown strings a survey keeps before it stops and says so.
///
/// A hostile stream can show a distinct string per operator, and no count of operators bounds an
/// interpretation (ADR 1809); this is the survey's own bound on its memory, and reaching it is
/// reported by [`Survey::truncated`] so that a reader of the fonts judges none of them rather than
/// part of them.
pub const MAX_SHOWN_BYTES: usize = 1 << 24;

/// How a mark stands towards the structure tree, read from the marked-content sections open
/// around it (§14.6, §14.7.5.2, §14.8.2.2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Standing {
    /// Inside a sequence that states an `/MCID`, and inside no `Artifact` sequence.
    Tagged,
    /// Inside an `Artifact` sequence, and inside no sequence stating an `/MCID`.
    Artifact,
    /// Inside both — an artifact within tagged content, or tagged content within an artifact.
    Both,
    /// Inside neither.
    Neither,
}

impl Standing {
    /// The standing of what is enclosed by sections stating, between them, `tagged` and
    /// `artifact`.
    const fn of(tagged: bool, artifact: bool) -> Self {
        match (tagged, artifact) {
            (true, false) => Self::Tagged,
            (false, true) => Self::Artifact,
            (true, true) => Self::Both,
            (false, false) => Self::Neither,
        }
    }
}

/// Which of Table 50's families a mark came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mark {
    /// A path painted by §8.5.3's `S`, `s`, `f`, `F`, `f*`, `B`, `B*`, `b` or `b*`.
    Path,
    /// A string shown by §9.4.3's `Tj`, `TJ`, `'` or `"`.
    Text,
    /// An image `XObject` drawn by `Do` (§8.9.5).
    Image,
    /// An inline image (§8.9.7).
    InlineImage,
    /// A shading painted by `sh` (§8.7.4.2).
    Shading,
}

/// What the marked-content sections open in one stream state, read by the interpreter where it
/// has the stream's parent tree in force.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Open {
    /// One of them states an `/MCID` the stream's parent tree claims (§14.7.5.4): content the
    /// structure tree holds. An `/MCID` no entry claims tags nothing.
    pub tagged: bool,
    /// One of them is an `Artifact` sequence (§14.8.2.2.2).
    pub artifact: bool,
}

/// A font a text-showing operator ran with, as the resource dictionary in force named it.
#[derive(Debug, Clone)]
pub struct SurveyedFont {
    /// The font dictionary's object, where it is an indirect object.
    pub id: Option<ObjectId>,
    /// The font dictionary.
    pub dict: Dictionary,
    /// The resource name the `Tf` used, for a report.
    pub name: String,
}

/// One font's shown strings.
#[derive(Debug, Clone)]
pub struct ShownFont {
    /// The font.
    pub font: Arc<SurveyedFont>,
    /// Each distinct string shown with it, and whether any showing was rendered (§9.3.6: a
    /// rendering mode other than 3).
    pub strings: BTreeMap<Vec<u8>, bool>,
}

impl ShownFont {
    /// Whether any string was shown with this font in a rendering mode other than 3.
    #[must_use]
    pub fn rendered(&self) -> bool {
        self.strings.values().any(|rendered| *rendered)
    }
}

/// What the survey saw of one form `XObject` a `Do` painted on the page, from its own content or
/// from a form that content drew (§14.7.5.2's two ways a form's content joins the structure).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Painted {
    /// How many `Do`s painted it.
    pub times: usize,
    /// Whether one of those `Do`s was inside a sequence the parent tree claims: the first of
    /// §14.7.5.2's ways, the whole form part of that element's content.
    pub within_content_item: bool,
}

/// The survey of one interpretation; see the module documentation.
#[derive(Debug, Clone, Default)]
pub struct Survey {
    /// How many marks of each kind stood each way.
    marks: BTreeMap<(Standing, Mark), usize>,
    /// The fonts shown with, keyed by object where they are indirect and by name where not.
    fonts: BTreeMap<(Option<ObjectId>, String), ShownFont>,
    /// For each `Do` being run, what the sections open around it stated, outermost first.
    enclosing: Vec<Open>,
    /// The form `XObject`s painted on the page or in a form it drew, by object.
    forms: BTreeMap<ObjectId, Painted>,
    /// How many bytes [`Self::fonts`] holds in strings.
    shown_bytes: usize,
    /// Whether [`MAX_SHOWN_BYTES`] stopped the survey keeping strings, or the page's allowance of
    /// nested content streams stopped the reading.
    truncated: bool,
}

impl Survey {
    /// How many marks of each kind stood each way, in a stable order.
    pub fn marks(&self) -> impl Iterator<Item = (Standing, Mark, usize)> + '_ {
        self.marks
            .iter()
            .map(|(&(standing, mark), &count)| (standing, mark, count))
    }

    /// The fonts strings were shown with, each with its strings.
    pub fn fonts(&self) -> impl Iterator<Item = &ShownFont> {
        self.fonts.values()
    }

    /// The form `XObject`s a `Do` painted from the page's content or from a form it drew, each
    /// with how it was painted.
    pub fn forms(&self) -> impl Iterator<Item = (ObjectId, Painted)> + '_ {
        self.forms.iter().map(|(&form, &painted)| (form, painted))
    }

    /// The page was not read to its end, so what it showed is not all here (ADR 10507).
    pub(super) fn stopped_short(&mut self) {
        self.truncated = true;
    }

    /// Whether [`MAX_SHOWN_BYTES`] stopped the survey keeping shown strings, or the page past
    /// [`super::HEADLESS_FORM_ENTRIES`] was not read to its end, so that [`Self::fonts`] is not
    /// every string the page showed.
    #[must_use]
    pub const fn truncated(&self) -> bool {
        self.truncated
    }

    /// The standing of a mark whose own stream's open sections state `open` — whether one of them
    /// is a sequence the stream's parent tree claims, and whether one is an `Artifact` — together
    /// with those open around each `Do` that entered its stream.
    fn standing(&self, open: Open) -> Standing {
        let tagged = open.tagged || self.enclosing.iter().any(|outer| outer.tagged);
        let artifact = open.artifact || self.enclosing.iter().any(|outer| outer.artifact);
        Standing::of(tagged, artifact)
    }

    /// A mark was made under `frames`, with `open` what its own stream's sections state.
    pub(super) fn mark(&mut self, frames: &[Frame], open: Open, mark: Mark) {
        if !frames
            .iter()
            .all(|frame| matches!(frame.route, Route::Page | Route::Form))
        {
            return;
        }
        let standing = self.standing(open);
        let count = self.marks.entry((standing, mark)).or_default();
        *count = count.saturating_add(1);
    }

    /// A `Do` is about to run whatever it names, with `open` what its own stream's sections state.
    pub(super) fn enter_do(&mut self, open: Open) {
        self.enclosing.push(open);
    }

    /// The `Do` [`Self::enter_do`] began is entering `form`, under `frames`, the streams already
    /// running. Recorded on the routes a mark is judged on, and only for a form the file names
    /// by reference, which §7.3.8.1 makes every stream.
    pub(super) fn form_entered(&mut self, frames: &[Frame], form: Option<ObjectId>) {
        let Some(form) = form else {
            return;
        };
        if !frames
            .iter()
            .all(|frame| matches!(frame.route, Route::Page | Route::Form))
        {
            return;
        }
        let within = self.enclosing.iter().any(|outer| outer.tagged);
        let painted = self.forms.entry(form).or_default();
        painted.times = painted.times.saturating_add(1);
        painted.within_content_item |= within;
    }

    /// The companion of [`Self::enter_do`].
    pub(super) fn leave_do(&mut self) {
        self.enclosing.pop();
    }

    /// `font` showed `string`, rendered unless its rendering mode was 3.
    pub(super) fn shown(&mut self, font: &Arc<SurveyedFont>, string: &[u8], rendered: bool) {
        let key = (
            font.id,
            if font.id.is_some() {
                String::new()
            } else {
                font.name.clone()
            },
        );
        let entry = self.fonts.entry(key).or_insert_with(|| ShownFont {
            font: Arc::clone(font),
            strings: BTreeMap::new(),
        });
        if let Some(seen) = entry.strings.get_mut(string) {
            *seen |= rendered;
            return;
        }
        if self.shown_bytes.saturating_add(string.len()) > MAX_SHOWN_BYTES {
            self.truncated = true;
            return;
        }
        self.shown_bytes = self.shown_bytes.saturating_add(string.len());
        entry.strings.insert(string.to_vec(), rendered);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAGGED: Open = Open {
        tagged: true,
        artifact: false,
    };

    const ARTIFACT: Open = Open {
        tagged: false,
        artifact: true,
    };

    fn frames(routes: &[Route]) -> Vec<Frame> {
        routes
            .iter()
            .map(|&route| Frame {
                route,
                stream: None,
            })
            .collect()
    }

    #[test]
    fn a_mark_stands_by_every_section_open_around_it_across_a_do() {
        let mut survey = Survey::default();
        let page = frames(&[Route::Page]);
        let form = frames(&[Route::Page, Route::Form]);
        survey.mark(&page, Open::default(), Mark::Path);
        survey.mark(&page, TAGGED, Mark::Text);
        survey.enter_do(ARTIFACT);
        survey.mark(&form, TAGGED, Mark::Image);
        survey.mark(&form, Open::default(), Mark::Path);
        survey.leave_do();
        survey.mark(&page, ARTIFACT, Mark::Shading);
        let marks: Vec<_> = survey.marks().collect();
        assert_eq!(
            marks,
            [
                (Standing::Tagged, Mark::Text, 1),
                (Standing::Artifact, Mark::Path, 1),
                (Standing::Artifact, Mark::Shading, 1),
                (Standing::Both, Mark::Image, 1),
                (Standing::Neither, Mark::Path, 1),
            ]
        );
    }

    #[test]
    fn a_glyph_description_an_appearance_and_a_pattern_cell_are_not_judged() {
        let mut survey = Survey::default();
        for route in [
            Route::Type3Glyph,
            Route::Appearance,
            Route::TilingPattern,
            Route::SoftMask,
        ] {
            survey.mark(&frames(&[Route::Page, route]), Open::default(), Mark::Path);
        }
        assert_eq!(survey.marks().count(), 0);
    }

    #[test]
    fn a_string_shown_in_mode_3_and_once_rendered_is_rendered() {
        let mut survey = Survey::default();
        let font = Arc::new(SurveyedFont {
            id: Some(ObjectId::new(4, 0)),
            dict: Dictionary::new(),
            name: "F1".to_owned(),
        });
        survey.shown(&font, b"ab", false);
        survey.shown(&font, b"cd", false);
        assert!(!survey.fonts().any(ShownFont::rendered));
        survey.shown(&font, b"ab", true);
        let shown: Vec<_> = survey.fonts().collect();
        assert_eq!(shown.len(), 1);
        assert!(shown[0].rendered());
        assert_eq!(shown[0].strings.get(&b"ab"[..]), Some(&true));
        assert_eq!(shown[0].strings.get(&b"cd"[..]), Some(&false));
    }
}
