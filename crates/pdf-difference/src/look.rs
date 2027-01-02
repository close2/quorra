//! One page of two versions, held against each other.

use std::sync::Arc;

use pdf_model::content::{
    FontCache, Unsupported, base_transform, interpret_with_fonts, leaves_content_out,
};
use pdf_model::structure::annotation_rectangles;
use pdf_model::view::ViewState;
use pdf_model::{Interpretation, Page as SourcePage};
use pdf_render::{Command, DisplayList, Medium, Point, Rect};
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use crate::budget::Budget;
use crate::dots::{Compared, Grid, alone};
use crate::marks::{self, Side, StoredAgain};
use crate::place::{Finding, FoundBy, MOST_WORDS, On, Place, overlap, places};
use crate::words::{self, Word, words as words_of};

/// How far outside its annotation's box a mark may reach and still be that annotation's: what a
/// stroke along the edge has on the outer side, with some to spare.
const OUTSIDE: f32 = 2.0;

/// What a page looks like in two versions.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    /// Where the two differ, in the later version's space.
    pub places: Vec<Place>,
    /// Whether a part of either version could not be drawn, or not all of it was compared. What is
    /// drawn with every mark and only mixed otherwise than the standard has it is no such part.
    ///
    /// Then it cannot be said that the page is the same where no place is marked: two blanks are
    /// equal (ADR 11103, point 6). The places that were found stand all the same.
    pub undrawn: bool,
    /// The pictures that are made of other samples and in which no difference was found.
    ///
    /// They were stored again, as a program does that makes a file smaller. What a person has to
    /// know is that a difference as faint as that storing leaves would not have been found.
    pub stored_again: Vec<Rect>,
    /// Whether another part of the sheet is shown, or it is turned, or it has another size. The
    /// places are then of the page as it lies now, and may be all of it.
    pub reshaped: bool,
}

/// Compares one page of two documents by its marks, its words and the page as it is drawn.
///
/// The two may be versions of one file or any two pages somebody holds to be the same. Both are
/// interpreted and drawn here, held while they are compared and let go.
#[must_use]
pub fn look(was: (&Document, &SourcePage), is: (&Document, &SourcePage), budget: &Budget) -> Page {
    let before = Version::of(was.0, was.1);
    let after = Version::of(is.0, is.1);
    let (sheet_was, sheet_is) = (
        before.whole.display_list.page_bounds(),
        after.whole.display_list.page_bounds(),
    );
    let grid = Grid::over(sheet_was, sheet_is);
    let mut page = Page {
        places: Vec::new(),
        undrawn: grid.is_none() || hides_something(&before, &after),
        stored_again: Vec::new(),
        reshaped: was.1.rotate != is.1.rotate
            || (was.1.user_unit - is.1.user_unit).abs() > f32::EPSILON
            || sheet_was != sheet_is,
    };

    let mut own = Vec::new();
    let held = budget.for_what_is_held();
    let found = compared(
        &before.own_marks(),
        &after.own_marks(),
        &before.own_words,
        &after.own_words,
        &held,
    );
    budget.take_back(&held);
    match found {
        Some((marks, words)) => {
            let marks = page.with_pictures(marks, grid, budget);
            own = places(
                marks,
                words,
                &before.own_words,
                &after.own_words,
                &On::ThePage,
            );
        }
        None => page.undrawn = true,
    }
    let mut over = Vec::new();
    let held = budget.for_what_is_held();
    let found = compared(
        &before.marks_over(),
        &after.marks_over(),
        &before.words_over,
        &after.words_over,
        &held,
    );
    budget.take_back(&held);
    match found {
        Some((marks, words)) => {
            let marks = page.with_pictures(marks, grid, budget);
            over = over_the_page(marks, words, &before, &after);
        }
        None => page.undrawn = true,
    }

    if grid
        .and_then(|grid| drawn(grid, (&before, &after), &mut own, &mut over, budget))
        .is_none()
    {
        page.undrawn = true;
    }
    page.places = own;
    page.places.append(&mut over);
    page
}

type Findings = (Vec<Finding>, Vec<Finding>);

fn compared<'a>(
    marks_were: &Side<'a>,
    marks_are: &Side<'a>,
    words_were: &[Word],
    words_are: &[Word],
    budget: &'a Budget,
) -> Option<(marks::Differences<'a>, Vec<Finding>)> {
    Some((
        marks::differences(marks_were, marks_are, budget)?,
        words::differences(words_were, words_are, budget)?,
    ))
}

impl Page {
    /// The places of `marks`, with those in each picture that was stored again. One in which none
    /// is found is told beside them, and one that could not be drawn is a place as large as it is.
    fn with_pictures(
        &mut self,
        marks: marks::Differences<'_>,
        grid: Option<Grid>,
        budget: &Budget,
    ) -> Vec<Finding> {
        let mut found = marks.found;
        let finding = |area| Finding {
            area,
            by_words: false,
            picture: true,
        };
        for picture in marks.stored_again {
            match grid.and_then(|grid| in_a_picture(grid, &picture, budget)) {
                Some(places) if places.is_empty() => self.stored_again.push(picture.area),
                Some(places) => found.extend(places.into_iter().map(finding)),
                None => {
                    self.undrawn = true;
                    found.push(finding(picture.area));
                }
            }
        }
        found
    }
}

/// Where a picture that was stored again shows another thing, each by itself on nothing: what lies
/// over it on the page may hide the difference, and does not take it away.
fn in_a_picture(grid: Grid, picture: &StoredAgain<'_>, budget: &Budget) -> Option<Vec<Rect>> {
    let list = |command| alone(grid.size(), command);
    let (was, is) = (list(picture.was)?, list(picture.is)?);
    let window = grid.window(picture.area)?;
    let compared = Compared::of(&was, &is, (grid, window), Medium::NONE, budget)?;
    let places = compared.places_in_a_picture(budget)?;
    Some(
        places
            .into_iter()
            .filter_map(|place| place.intersection(picture.area))
            .collect(),
    )
}

/// Draws both versions, without what lies over the page and with it, and says of each place whether
/// it is to be seen, and of each that lies over the page whether it covers anything. What differs
/// in the drawn page and in no place is one more place.
///
/// `None` where not all could be drawn.
fn drawn(
    grid: Grid,
    (before, after): (&Version, &Version),
    own: &mut Vec<Place>,
    over: &mut Vec<Place>,
    budget: &Budget,
) -> Option<()> {
    let compare = |was: &DisplayList, is: &DisplayList| {
        Compared::of(was, is, (grid, grid.all()), Medium::PAGE_ONLY, budget)
    };
    let page = compare(before.own_list(), after.own_list())?;
    let rest = seen(&page, own, budget)?;
    own.extend(
        places(
            rest,
            Vec::new(),
            &before.own_words,
            &after.own_words,
            &On::ThePage,
        )
        .into_iter()
        .map(only_seen),
    );
    if before.bare.is_none() && after.bare.is_none() {
        return Some(());
    }
    let with_all = compare(&before.whole.display_list, &after.whole.display_list)?;
    let with_all = with_all.without(&page);
    let rest = seen(&with_all, over, budget)?;
    over.extend(
        over_the_page(rest, Vec::new(), before, after)
            .into_iter()
            .map(only_seen),
    );
    for place in over {
        if let On::AnAnnotation { covers_drawing, .. } = &mut place.on {
            *covers_drawing = page.is_covered(&with_all, place.area);
        }
    }
    Some(())
}

/// Tells each of `places` that is to be seen so, and gives what is seen in none of them.
fn seen(drawn: &Compared, places: &mut [Place], budget: &Budget) -> Option<Vec<Finding>> {
    let known: Vec<Rect> = places.iter().map(|place| place.area).collect();
    let tell = |at: usize| {
        if let Some(place) = places.get_mut(at) {
            place.by.dots = true;
        }
    };
    let rest = drawn.places_beside(&known, tell, budget)?;
    Some(
        rest.into_iter()
            .map(|area| Finding {
                area,
                by_words: false,
                picture: false,
            })
            .collect(),
    )
}

/// A place the drawn page alone knows of.
fn only_seen(place: Place) -> Place {
    Place {
        by: FoundBy {
            dots: true,
            ..FoundBy::default()
        },
        ..place
    }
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
            // A box that is gone is told as a signature taken out of the file.
            was_signed: owner.as_ref().is_some_and(|one| {
                let is = |version: &Version, signed: bool| {
                    version
                        .annotations
                        .iter()
                        .any(|then| then.object == one.object && (then.is_signed || !signed))
                };
                is(before, true) && is(after, false)
            }),
            field: owner.as_ref().is_some_and(|one| one.field),
            covers_words: Vec::new(),
            covers_drawing: false,
        };
        for mut place in places(marks, words, &before.words_over, &after.words_over, &on) {
            if let On::AnAnnotation { covers_words, .. } = &mut place.on {
                *covers_words = before
                    .own_words
                    .iter()
                    .filter(|word| overlap(word.area, place.area))
                    .take(MOST_WORDS)
                    .map(|word| word.text.clone())
                    .collect();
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
    is_signed: bool,
    field: bool,
}

/// One version of a page, drawn into marks and read into words.
struct Version {
    whole: Interpretation,
    /// The page without what lies over it, where anything does.
    bare: Option<DisplayList>,
    /// How many of the marks are the page's own. The annotations are drawn after them
    /// (ISO 32000-2 §12.5.2: an annotation's appearance is on top of the page).
    own: usize,
    own_words: Vec<Word>,
    words_over: Vec<Word>,
    annotations: Vec<Annotation>,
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
        let (own, own_glyphs, bare) = if has_annotations {
            let mut bare = page.clone();
            let mut dict: Dictionary = bare.dict.clone();
            dict.remove("Annots");
            bare.dict = dict;
            bare.resources = Arc::clone(&page.resources);
            let bare = interpret_with_fonts(document, &bare, &state, &fonts);
            (
                bare.display_list.command_count().min(marks),
                bare.text_layer.len().min(glyphs),
                Some(bare.display_list),
            )
        } else {
            (marks, glyphs, None)
        };
        let (own_layer, layer_over) = whole.text_layer.split_at(own_glyphs);
        let own_words = words_of(&whole.text, own_layer);
        let words_over = words_of(&whole.text, layer_over);
        let to_the_sheet = base_transform(page);
        let annotations = annotation_rectangles(document, &page.dict)
            .into_iter()
            .map(|(object, [x0, y0, x1, y1])| {
                let signature = is_a_signatures_box(document, object);
                Annotation {
                    object,
                    area: Rect::from_corners(
                        to_the_sheet.apply(Point::new(x0, y0)),
                        to_the_sheet.apply(Point::new(x1, y1)),
                    ),
                    signature,
                    is_signed: signature && holds_a_value(document, object),
                    field: !signature && is_a_fields_box(document, object),
                }
            })
            .collect();
        Self {
            whole,
            bare,
            own,
            own_words,
            words_over,
            annotations,
        }
    }

    fn own_list(&self) -> &DisplayList {
        self.bare.as_ref().unwrap_or(&self.whole.display_list)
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

/// Whether the interpreter reports something of either version that a change could hide behind.
///
/// A report that all is among the marks and only their mixing departs from the standard hides
/// nothing, as long as both versions make the same: the marks are compared as the file states them.
/// Where one version makes it and the other does not, or of something else, it is not known what
/// the difference looks like.
fn hides_something(before: &Version, after: &Version) -> bool {
    let sorted = |version: &Version| {
        let mut reports = version.whole.unsupported.clone();
        reports.sort_unstable();
        reports
    };
    let (was, is) = (sorted(before), sorted(after));
    was != is || !was.iter().all(leaves_every_mark)
}

/// Whether a report leaves every mark the file states among the marks, with its own shape, place,
/// colour and blend mode.
///
/// A list of those that do, so that a report nobody has judged yet makes a page one that cannot be
/// said to be the same. A colour space or a mask that was not read is not among them: another one
/// in its place would look the same here and nowhere else.
pub(crate) fn leaves_every_mark(report: &Unsupported) -> bool {
    match report {
        Unsupported::TextKnockout { .. }
        | Unsupported::CompositedInParts { .. }
        | Unsupported::Overprint { .. }
        | Unsupported::UnknownBlendMode { .. }
        | Unsupported::AppearanceRepaired { .. } => true,
        Unsupported::Operator { operator } => !leaves_content_out(operator),
        _ => false,
    }
}

/// Whether an annotation is the box of a form's field (§12.5.6.19).
fn is_a_fields_box(document: &Document, id: ObjectId) -> bool {
    document.get(id).as_dict().is_some_and(|dict| {
        document
            .get_key(dict, "Subtype")
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"Widget")
    })
}

/// Whether the field of the box `id` has a value, which a signature field has once somebody signed
/// (ISO 32000-2 §12.7.5.5); a value stands at the field or above it (Table 226).
fn holds_a_value(document: &Document, id: ObjectId) -> bool {
    let mut node = document.get(id);
    for _ in 0..u8::BITS {
        let Some(dict) = node.as_dict() else {
            return false;
        };
        if !document.get_key(dict, "V").is_null() {
            return true;
        }
        let above: Object = document.get_key(dict, "Parent");
        node = above;
    }
    false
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
