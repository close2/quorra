//! What a person is told of the changes: each with its kind and how loud it is (ADR 11105).
//!
//! A [`Report`] is filled as the answers come, the [`Survey`] first and then page by page in whatever
//! order the pages were looked at. What it says at any moment is a function of what has come, so that
//! nothing has to be taken back but by another answer: a field whose box nobody has looked at yet is
//! filled in, and turns out to show another value once its page was drawn.
//!
//! **A grade follows from what is drawn and said and not from the kind of object.** A comment is
//! harmless until it lies over a sum.

use std::collections::{BTreeMap, BTreeSet};

use pdf_render::Rect;
use pdf_signature::signature::Modification;
use pdf_syntax::ObjectId;

use crate::baselines::{Found, Seen, Since};
use crate::elsewhere::{Elsewhere, WhatHappened};
use crate::pages::Gap;
use crate::place::{On, Place};
use crate::survey::{OfTheFile, Survey};

/// How loud a change is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    /// Said where a person asks, and nowhere else: a further signature, a field filled in by leave.
    Quiet,
    /// Said, and no warning: a comment that covers nothing.
    Told,
    /// A warning: what the page says is another, or something hides, or nobody knows what it is.
    Loud,
}

/// What stands at a place that changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// Words of the page.
    Text,
    /// A picture of the page.
    Picture,
    /// Lines, shapes or colours of the page.
    Drawing,
    /// A comment, a mark, a stamp or anything else that lies over the page and belongs to no form.
    Comment,
    /// The box of a form's field, with the field's value where that is another too.
    Field(Option<Value>),
    /// The box of a signature.
    Signature,
    /// Something over the page of which it is not known what it belongs to.
    Unknown,
}

/// The value of a field, before and after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value {
    /// The field's full name (ISO 32000-2 §12.7.4.2).
    pub name: String,
    /// What it was.
    pub was: Option<String>,
    /// What it is.
    pub is: Option<String>,
}

/// One thing that changed.
#[derive(Debug, Clone, PartialEq)]
pub enum What {
    /// A place on this page of the present document, counted from nought.
    Place {
        /// The page.
        page: usize,
        /// Where, which words, and whether it is to be seen.
        place: Place,
        /// What stands there.
        kind: Kind,
    },
    /// A field that shows what it showed, and says something else.
    FieldUnlikeItsBox {
        /// Its value.
        value: Value,
        /// The page of its box and the box, where one has it.
        at: Option<(usize, ObjectId)>,
    },
    /// The whole page is new.
    PageAdded(usize),
    /// A page is gone.
    PageTakenOut(Gap),
    /// The pages stand in another order.
    PagesReordered,
    /// Another part of the page is shown, or it is turned, or it has another size.
    PageReshaped(usize),
    /// The page was written anew, and no difference was found in what it shows.
    PageWrittenAnew(usize),
    /// A picture on the page was stored again, and no difference was found in what it shows.
    PictureStoredAgain {
        /// The page.
        page: usize,
        /// Where the picture stands.
        area: Rect,
    },
    /// Something no page shows. A field's value is told as [`Kind::Field`] or as
    /// [`Self::FieldUnlikeItsBox`] once its page was looked at.
    Elsewhere(Elsewhere),
}

/// Something that changed after a signature.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// What.
    pub what: What,
    /// How loud.
    pub grade: Grade,
    /// The signatures whose version is another there, the earliest signed first, by their places among
    /// the document's.
    pub differs_from: Vec<usize>,
    /// The first signature made after the change, which covers what is there now; `None` where none is.
    pub before: Option<usize>,
}

impl Change {
    /// The page it is on, or was put in at, counted from nought.
    #[must_use]
    pub fn page(&self) -> Option<usize> {
        match &self.what {
            What::Place { page, .. }
            | What::PageAdded(page)
            | What::PageReshaped(page)
            | What::PageWrittenAnew(page)
            | What::PictureStoredAgain { page, .. } => Some(*page),
            What::FieldUnlikeItsBox { at, .. } => at.map(|(page, _)| page),
            What::PageTakenOut(_) | What::PagesReordered | What::Elsewhere(_) => None,
        }
    }

    /// Whether it is at a place of a page and nobody sees it there.
    #[must_use]
    pub fn is_hidden(&self) -> bool {
        matches!(&self.what, What::Place { place, .. } if !place.by.dots)
    }

    /// Whether it lies over something that was signed.
    #[must_use]
    pub fn covers(&self) -> bool {
        matches!(&self.what, What::Place { place, .. } if covers(place))
    }
}

/// Of what it cannot be said whether it changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CannotSay {
    /// Of nothing: everything was looked at, or still will be.
    Nothing,
    /// Of these pages, ascending.
    Pages(Vec<usize>),
    /// Of the document: no version could be compared, or the comparison ended before it had begun.
    TheDocument,
}

/// What is known so far of the changes to a document.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    survey: Option<Survey>,
    seen: BTreeMap<usize, Seen>,
    given_up: BTreeSet<usize>,
    ended: bool,
}

impl Report {
    /// Takes in the survey, which is the first answer.
    pub fn surveyed(&mut self, survey: Survey) {
        self.survey = Some(survey);
    }

    /// Takes in what page `page` shows.
    pub fn seen(&mut self, page: usize, seen: Seen) {
        self.given_up.remove(&page);
        self.seen.insert(page, seen);
    }

    /// Page `page` cannot be looked at: whatever tried did not come back.
    pub fn given_up(&mut self, page: usize) {
        if !self.seen.contains_key(&page) {
            self.given_up.insert(page);
        }
    }

    /// Nothing more will come. What was not looked at will not be.
    pub fn ended(&mut self) {
        self.ended = true;
        let left: Vec<usize> = self.left().collect();
        self.given_up.extend(left);
    }

    /// The first answer, once it is there.
    #[must_use]
    pub fn survey(&self) -> Option<&Survey> {
        self.survey.as_ref()
    }

    fn left(&self) -> impl Iterator<Item = usize> {
        self.survey
            .iter()
            .flat_map(|survey| &survey.to_look_at)
            .copied()
            .filter(|page| !self.seen.contains_key(page) && !self.given_up.contains(page))
    }

    /// Whether more is to come.
    #[must_use]
    pub fn is_coming(&self) -> bool {
        !self.ended && (self.survey.is_none() || self.left().next().is_some())
    }

    /// Whether what [`Self::changes`] holds is *at least* what changed: more is to come, or not all
    /// could be looked at.
    #[must_use]
    pub fn at_least(&self) -> bool {
        self.is_coming()
            || self.cannot_say() != CannotSay::Nothing
            || self.survey.as_ref().is_none_or(|survey| !survey.complete)
    }

    /// Of what it cannot be said whether it changed.
    #[must_use]
    pub fn cannot_say(&self) -> CannotSay {
        let Some(survey) = &self.survey else {
            return if self.ended {
                CannotSay::TheDocument
            } else {
                CannotSay::Nothing
            };
        };
        if survey.versions.is_empty() && !survey.left_out.is_empty() {
            return CannotSay::TheDocument;
        }
        let mut pages = self.given_up.clone();
        pages.extend(
            self.seen
                .iter()
                .filter(|(_, seen)| seen.undrawn)
                .map(|(page, _)| *page),
        );
        if pages.is_empty() {
            CannotSay::Nothing
        } else {
            CannotSay::Pages(pages.into_iter().collect())
        }
    }

    /// Whether everything was compared with every version somebody signed, and nothing found.
    ///
    /// The one case in which it may be said that what is there is what was signed.
    #[must_use]
    pub fn is_unchanged(&self) -> bool {
        !self.at_least()
            && self
                .survey
                .as_ref()
                .is_some_and(|survey| !survey.versions.is_empty() && survey.left_out.is_empty())
            && self
                .changes()
                .iter()
                .all(|change| change.grade == Grade::Quiet)
    }

    /// What changed, as far as it is known: page by page from the top, and then what no page shows.
    #[must_use]
    pub fn changes(&self) -> Vec<Change> {
        let Some(survey) = &self.survey else {
            return Vec::new();
        };
        let mut shown = Shown::of(survey);
        let mut changes: Vec<Change> = Vec::new();
        for (&page, seen) in &self.seen {
            for found in &seen.places {
                changes.push(shown.place(page, found));
            }
            let of_the_page = |what, grade, versions: &[usize]| {
                let since = Since::after(versions, survey.versions.len());
                shown.change(what, grade, versions, since)
            };
            changes.extend(seen.stored_again.iter().map(|(area, versions)| {
                let what = What::PictureStoredAgain { page, area: *area };
                of_the_page(what, Grade::Told, versions)
            }));
            if !seen.reshaped.is_empty() {
                let what = What::PageReshaped(page);
                changes.push(of_the_page(what, Grade::Loud, &seen.reshaped));
            }
            let looks_the_same = !seen.undrawn
                && seen.reshaped.is_empty()
                && seen.stored_again.is_empty()
                && seen
                    .places
                    .iter()
                    .all(|found| found.place.on != On::ThePage);
            if !seen.written_anew.is_empty() && looks_the_same {
                let what = What::PageWrittenAnew(page);
                changes.push(of_the_page(what, Grade::Told, &seen.written_anew));
            }
        }
        for found in &survey.in_the_file {
            let Some((what, grade)) = self.in_the_file(&shown, &found.what, &found.differs_from)
            else {
                continue;
            };
            changes.push(shown.change(what, grade, &found.differs_from, found.since));
        }
        let height = |change: &Change| match &change.what {
            What::Place { place, .. } => place.area.max.y,
            What::PictureStoredAgain { area, .. } => area.max.y,
            _ => f32::INFINITY,
        };
        changes.sort_by(|a, b| {
            let page = |change: &Change| change.page().unwrap_or(usize::MAX);
            page(a).cmp(&page(b)).then(height(b).total_cmp(&height(a)))
        });
        changes
    }

    /// What of the file is told by itself, and how loud; `None` for what a place on a page tells.
    fn in_the_file(
        &self,
        shown: &Shown<'_>,
        what: &OfTheFile,
        differs_from: &[usize],
    ) -> Option<(What, Grade)> {
        let elsewhere = match what {
            OfTheFile::PageAdded(page) => return Some((What::PageAdded(*page), Grade::Loud)),
            OfTheFile::PageTakenOut(gap) => return Some((What::PageTakenOut(*gap), Grade::Loud)),
            OfTheFile::PagesReordered => return Some((What::PagesReordered, Grade::Loud)),
            OfTheFile::Elsewhere(elsewhere) => elsewhere,
        };
        let grade = match elsewhere {
            Elsewhere::Attachment { .. } | Elsewhere::Property { .. } => Grade::Told,
            Elsewhere::Annotation {
                object, subtype, ..
            } => {
                if shown.placed.contains(object) {
                    return None;
                }
                // The window of a note is told with the note.
                if subtype == "Popup" {
                    return None;
                }
                Grade::Told
            }
            Elsewhere::FieldValue {
                name,
                was,
                is,
                boxes,
            } => {
                if boxes
                    .iter()
                    .any(|(object, _)| shown.placed.contains(object))
                {
                    return None;
                }
                let all_looked_at = boxes.iter().all(|(_, page)| {
                    page.is_none_or(|page| self.seen.get(&page).is_some_and(|seen| !seen.undrawn))
                });
                if all_looked_at {
                    let value = Value {
                        name: name.clone(),
                        was: was.clone(),
                        is: is.clone(),
                    };
                    let at = boxes
                        .iter()
                        .find_map(|&(object, page)| page.map(|page| (page, object)));
                    return Some((What::FieldUnlikeItsBox { value, at }, Grade::Loud));
                }
                shown.by_leave(differs_from, Doing::FillingIn)
            }
            Elsewhere::Script(_)
            | Elsewhere::Action(_)
            | Elsewhere::SignatureTakenOut { .. }
            | Elsewhere::Layers
            | Elsewhere::Unnamed { .. } => Grade::Loud,
        };
        Some((What::Elsewhere(elsewhere.clone()), grade))
    }
}

/// What somebody did, as Table 257 tells them apart.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Doing {
    /// Filled in a field.
    FillingIn,
    /// Signed.
    Signing,
    /// Made, changed or took away a comment.
    Commenting,
}

/// What the survey says that the places on the pages are read with.
struct Shown<'a> {
    survey: &'a Survey,
    /// The values that changed, by the boxes that show them.
    values: BTreeMap<ObjectId, Value>,
    /// The annotations that have a place.
    placed: BTreeSet<ObjectId>,
}

impl<'a> Shown<'a> {
    fn of(survey: &'a Survey) -> Self {
        let mut values = BTreeMap::new();
        for found in &survey.in_the_file {
            if let OfTheFile::Elsewhere(Elsewhere::FieldValue {
                name,
                was,
                is,
                boxes,
            }) = &found.what
            {
                for (object, _) in boxes {
                    // The earliest version's: what its signer saw.
                    values.entry(*object).or_insert_with(|| Value {
                        name: name.clone(),
                        was: was.clone(),
                        is: is.clone(),
                    });
                }
            }
        }
        Self {
            survey,
            values,
            placed: BTreeSet::new(),
        }
    }

    fn change(&self, what: What, grade: Grade, differs_from: &[usize], since: Since) -> Change {
        let signature = |version: usize| {
            self.survey
                .versions
                .get(version)
                .map(|version| version.signature)
        };
        Change {
            what,
            grade,
            differs_from: differs_from
                .iter()
                .filter_map(|&version| signature(version))
                .collect(),
            before: match since {
                Since::TheLast => None,
                Since::Before(version) => signature(version),
            },
        }
    }

    fn place(&mut self, page: usize, found: &Found) -> Change {
        let place = &found.place;
        let (kind, grade) = match &place.on {
            On::ThePage => (of_the_page(place), Grade::Loud),
            On::AnAnnotation {
                object,
                signature,
                was_signed,
                field,
                ..
            } => {
                self.placed.extend(object);
                let value = object.and_then(|object| self.values.get(&object).cloned());
                let (kind, doing) = match object {
                    None => (Kind::Unknown, None),
                    Some(_) if *signature => (Kind::Signature, Some(Doing::Signing)),
                    Some(_) if *field => (Kind::Field(value.clone()), Some(Doing::FillingIn)),
                    Some(_) => (Kind::Comment, Some(Doing::Commenting)),
                };
                let grade =
                    if covers(place) || !place.by.dots || *was_signed || is_unlike(&kind, place) {
                        Grade::Loud
                    } else {
                        doing.map_or(Grade::Loud, |doing| {
                            self.by_leave(&found.differs_from, doing)
                        })
                    };
                (kind, grade)
            }
        };
        let what = What::Place {
            page,
            place: place.clone(),
            kind,
        };
        self.change(what, grade, &found.differs_from, found.since)
    }

    /// How loud it is that somebody did this after `versions` were signed, where it covers nothing.
    ///
    /// Loud where a signer's own word forbids it. Where none said anything, a further signature is what
    /// signing one after another is, and a field filled in is told, for nobody gave leave.
    fn by_leave(&self, versions: &[usize], doing: Doing) -> Grade {
        let mut said = versions
            .iter()
            .filter_map(|&version| self.survey.versions.get(version)?.allows)
            .filter_map(|level| match level {
                Modification::None => Some(false),
                Modification::FormFilling => Some(doing != Doing::Commenting),
                Modification::FormFillingAndAnnotation => Some(true),
                // Table 257 gives it no meaning.
                Modification::Unknown(_) => None,
            })
            .peekable();
        let anybody = said.peek().is_some();
        match (said.all(|allowed| allowed), doing) {
            (false, _) => Grade::Loud,
            (true, Doing::Signing) => Grade::Quiet,
            (true, Doing::FillingIn) if anybody => Grade::Quiet,
            (true, Doing::FillingIn | Doing::Commenting) => Grade::Told,
        }
    }
}

fn of_the_page(place: &Place) -> Kind {
    if place.by.words {
        Kind::Text
    } else if place.picture {
        Kind::Picture
    } else {
        Kind::Drawing
    }
}

fn covers(place: &Place) -> bool {
    matches!(
        &place.on,
        On::AnAnnotation { covers_words, covers_drawing, .. } if !covers_words.is_empty() || *covers_drawing
    )
}

/// Whether a field's box and its value do not go together: the value is another and the words in the
/// box are not, or the words are another and the value is not.
///
/// A program that fills in one field draws the others again, in its own type; such a box says the same
/// words as before.
fn is_unlike(kind: &Kind, place: &Place) -> bool {
    let Kind::Field(value) = kind else {
        return false;
    };
    let same_words = place.was == place.is;
    match value {
        Some(_) => same_words && !place.is.is_empty(),
        None => !same_words,
    }
}

impl WhatHappened {
    /// Whether the present document has it.
    #[must_use]
    pub fn is_there(self) -> bool {
        self != Self::Removed
    }
}
