//! One page of two versions, held against each other.

use std::sync::Arc;

use pdf_model::content::{FontCache, base_transform, interpret_with_fonts};
use pdf_model::structure::annotation_rectangles;
use pdf_model::view::ViewState;
use pdf_model::{Interpretation, Page as SourcePage};
use pdf_render::{Command, Point, Rect};
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use crate::budget::Budget;
use crate::marks::{self, Side};
use crate::place::{Finding, On, Place, overlap, places};
use crate::words::{self, Word, words as words_of};

/// How far outside its annotation's box a mark may reach and still be that annotation's: what a
/// stroke along the edge has on the outer side, with some to spare.
const OUTSIDE: f32 = 2.0;

/// What a page looks like in two versions.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    /// Where the two differ, in the later version's space.
    pub places: Vec<Place>,
    /// Whether a part of either version could not be drawn, or not all of it was compared.
    ///
    /// Then it cannot be said that the page is the same where no place is marked: two blanks are
    /// equal (ADR 11103, point 6). The places that were found stand all the same.
    pub undrawn: bool,
    /// Whether another part of the sheet is shown, or it is turned, or it has another size. The
    /// places are then of the page as it lies now, and may be all of it.
    pub reshaped: bool,
}

/// Compares one page of two documents by its marks and its words.
///
/// The two may be versions of one file or any two pages somebody holds to be the same. Both are
/// interpreted here, held while they are compared and let go.
#[must_use]
pub fn look(was: (&Document, &SourcePage), is: (&Document, &SourcePage), budget: &Budget) -> Page {
    let before = Version::of(was.0, was.1);
    let after = Version::of(is.0, is.1);
    let mut page = Page {
        places: Vec::new(),
        undrawn: before.undrawn || after.undrawn,
        reshaped: was.1.rotate != is.1.rotate
            || (was.1.user_unit - is.1.user_unit).abs() > f32::EPSILON
            || before.whole.display_list.page_bounds() != after.whole.display_list.page_bounds(),
    };

    let own = compared(
        &before.own_marks(),
        &after.own_marks(),
        &before.own_words,
        &after.own_words,
        budget,
    );
    match own {
        Some((marks, words)) => page.places.extend(places(
            marks,
            words,
            &before.own_words,
            &after.own_words,
            &On::ThePage,
        )),
        None => page.undrawn = true,
    }

    let over = compared(
        &before.marks_over(),
        &after.marks_over(),
        &before.words_over,
        &after.words_over,
        budget,
    );
    match over {
        Some((marks, words)) => page
            .places
            .extend(over_the_page(marks, words, &before, &after)),
        None => page.undrawn = true,
    }
    page
}

type Findings = (Vec<Finding>, Vec<Finding>);

fn compared(
    marks_were: &Side<'_>,
    marks_are: &Side<'_>,
    words_were: &[Word],
    words_are: &[Word],
    budget: &Budget,
) -> Option<Findings> {
    Some((
        marks::differences(marks_were, marks_are, budget)?,
        words::differences(words_were, words_are, budget)?,
    ))
}

/// The places among what lies over the page, each filed under its annotation, so that a comment
/// beside a signature's box is not one place with it.
fn over_the_page(
    marks: Vec<Finding>,
    words: Vec<Finding>,
    before: &Version,
    after: &Version,
) -> Vec<Place> {
    let owner = |area: Rect| {
        let holding = |version: &Version| {
            version
                .annotations
                .iter()
                .filter(|one| one.area.grown(OUTSIDE).contains(area))
                .min_by(|a, b| size(a.area).total_cmp(&size(b.area)))
                .cloned()
        };
        holding(after).or_else(|| holding(before))
    };
    let mut by_owner: Vec<(Option<Annotation>, Findings)> = Vec::new();
    let mut file = |finding: Finding, is_a_word: bool| {
        let owner = owner(finding.area);
        let object = owner.as_ref().map(|one| one.object);
        let at = by_owner
            .iter()
            .position(|(held, _)| held.as_ref().map(|one| one.object) == object);
        let at = at.unwrap_or_else(|| {
            by_owner.push((owner, Findings::default()));
            by_owner.len().saturating_sub(1)
        });
        let Some((_, held)) = by_owner.get_mut(at) else {
            return;
        };
        if is_a_word {
            held.1.push(finding);
        } else {
            held.0.push(finding);
        }
    };
    for mark in marks {
        file(mark, false);
    }
    for word in words {
        file(word, true);
    }

    let mut found = Vec::new();
    for (owner, (marks, words)) in by_owner {
        let on = On::AnAnnotation {
            object: owner.as_ref().map(|one| one.object),
            signature: owner.as_ref().is_some_and(|one| one.signature),
            covers_words: false,
        };
        for mut place in places(marks, words, &before.words_over, &after.words_over, &on) {
            if let On::AnAnnotation { covers_words, .. } = &mut place.on {
                *covers_words = before
                    .own_words
                    .iter()
                    .any(|word| overlap(word.area, place.area));
            }
            found.push(place);
        }
    }
    found
}

fn size(area: Rect) -> f32 {
    area.width() * area.height()
}

#[derive(Debug, Clone)]
struct Annotation {
    object: ObjectId,
    area: Rect,
    signature: bool,
}

/// One version of a page, drawn into marks and read into words.
struct Version {
    whole: Interpretation,
    /// How many of the marks are the page's own. The annotations are drawn after them
    /// (ISO 32000-2 §12.5.2: an annotation's appearance is on top of the page).
    own: usize,
    own_words: Vec<Word>,
    words_over: Vec<Word>,
    annotations: Vec<Annotation>,
    undrawn: bool,
}

impl Version {
    fn of(document: &Document, page: &SourcePage) -> Self {
        let fonts = FontCache::new();
        let state = ViewState::of(document);
        let whole = interpret_with_fonts(document, page, &state, &fonts);
        let marks = whole.display_list.command_count();
        let glyphs = whole.text_layer.len();
        let has_annotations = document
            .get_key(&page.dict, "Annots")
            .as_array()
            .is_some_and(|list| !list.is_empty());
        let (own, own_glyphs) = if has_annotations {
            let mut bare = page.clone();
            let mut dict: Dictionary = bare.dict.clone();
            dict.remove("Annots");
            bare.dict = dict;
            bare.resources = Arc::clone(&page.resources);
            let bare = interpret_with_fonts(document, &bare, &state, &fonts);
            (
                bare.display_list.command_count().min(marks),
                bare.text_layer.len().min(glyphs),
            )
        } else {
            (marks, glyphs)
        };
        let (own_layer, layer_over) = whole.text_layer.split_at(own_glyphs);
        let own_words = words_of(&whole.text, own_layer);
        let words_over = words_of(&whole.text, layer_over);
        let base = base_transform(page);
        let annotations = annotation_rectangles(document, &page.dict)
            .into_iter()
            .map(|(object, [x0, y0, x1, y1])| Annotation {
                object,
                area: Rect::from_corners(
                    base.apply(Point::new(x0, y0)),
                    base.apply(Point::new(x1, y1)),
                ),
                signature: is_a_signatures_box(document, object),
            })
            .collect();
        Self {
            undrawn: !whole.unsupported.is_empty(),
            own,
            own_words,
            words_over,
            annotations,
            whole,
        }
    }

    fn commands(&self) -> (&[Command], &[Command]) {
        let commands = self.whole.display_list.commands();
        commands.split_at(self.own.min(commands.len()))
    }

    fn own_marks(&self) -> Side<'_> {
        Side {
            list: &self.whole.display_list,
            commands: self.commands().0,
        }
    }

    fn marks_over(&self) -> Side<'_> {
        Side {
            list: &self.whole.display_list,
            commands: self.commands().1,
        }
    }
}

/// Whether an annotation is a signature field's box, by its own `/FT` or one it inherits
/// (§12.7.4.1).
fn is_a_signatures_box(document: &Document, id: ObjectId) -> bool {
    let mut node = document.get(id);
    for _ in 0..u8::BITS {
        let Some(dict) = node.as_dict() else {
            return false;
        };
        if let Some(kind) = document
            .get_key(dict, "FT")
            .as_name()
            .map(|name| name.as_bytes() == b"Sig")
        {
            return kind;
        }
        let above: Object = document.get_key(dict, "Parent");
        node = above;
    }
    false
}
