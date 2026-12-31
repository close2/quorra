//! What an annotation draws, stated as a mark the page's own content can make.
//!
//! ISO 32000-2 §12.5.5 makes an appearance a form `XObject` and states the matrix that puts it on the
//! page, so what an annotation draws can be drawn by the page's content as well: a `cm` of that matrix
//! and the form's `Do`. [`Reader::answer`] says for one annotation of a page whether that is so, from the
//! same decision its drawing takes, on the screen and on paper alike. A caller writes what
//! [`Answer::Moves`] says and nothing of its own (ADR 11524).

use std::sync::Arc;

use pdf_render::Transform;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, ObjectId, Stream};

use crate::annotation::{Content, Decision, ViewGeometry, decide};
use crate::optional_content::Purpose;
use crate::page::Page;
use crate::variable_text::LayoutFonts;
use crate::view::ViewState;

/// The producer's form and how the page's content draws it.
#[derive(Debug, Clone)]
pub struct Moved {
    /// The object the form is.
    pub appearance: ObjectId,
    /// The form as the file states it.
    pub form: Arc<Stream>,
    /// §12.5.5's `A`, with what §12.5.3's `NoRotate` turns: the operand of the `cm` before the `Do`,
    /// which supplies the form's own `/Matrix` (§8.10.1).
    pub matrix: [f32; 6],
    /// The box the marks are clipped to, in the form's own space; the form's `/BBox` where it states a
    /// usable one.
    pub bbox: [f32; 4],
    /// Table 166's `/BM`, where the annotation is painted under another mode than the page.
    pub blend: Option<String>,
}

/// Why an annotation stays one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stays {
    /// The file holds no picture of it that a reader shows: what is seen, a reader made.
    NoPicture,
    /// It is hidden.
    Hidden,
    /// It is on the screen and not on paper, or the other way round (Table 167).
    OneOutput,
    /// Its picture cannot be read whole.
    Damaged,
}

/// What [`Reader::answer`] says of one annotation.
#[derive(Debug, Clone)]
pub enum Answer {
    /// The page's content can draw it, and it looks the same.
    Moves(Box<Moved>),
    /// It cannot.
    Stays(Stays),
}

/// One annotation: what it is to do, and where its marks are.
#[derive(Debug, Clone)]
pub struct Read {
    /// Whether the page's content can draw it.
    pub answer: Answer,
    /// Where it draws, upright in default user space.
    pub reach: Reach,
}

/// Where an annotation draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reach {
    /// Nowhere.
    Nowhere,
    /// In this box, its corners ordered.
    Within([f32; 4]),
    /// Where nothing bounds it.
    Anywhere,
}

impl Reach {
    /// Whether the two may share a place.
    #[must_use]
    pub fn meets(self, other: Self) -> bool {
        match (self, other) {
            (Self::Nowhere, _) | (_, Self::Nowhere) => false,
            (Self::Anywhere, _) | (_, Self::Anywhere) => true,
            (Self::Within(a), Self::Within(b)) => {
                a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
            }
        }
    }
}

/// A document's annotations, read as the document opens: nothing pointed at, nothing filled in.
#[expect(
    missing_debug_implementations,
    reason = "it holds the loaded fonts, whose tables are nobody's to print"
)]
pub struct Reader<'a> {
    document: &'a Document,
    screen: ViewState,
    paper: ViewState,
    fonts: LayoutFonts<'a>,
}

impl<'a> Reader<'a> {
    /// The annotations of `document`.
    #[must_use]
    pub fn of(document: &'a Document) -> Self {
        let screen = ViewState::of(document);
        let mut paper = ViewState::of(document);
        paper.set_purpose(Purpose::Print);
        Self {
            document,
            screen,
            paper,
            fonts: LayoutFonts::new(document),
        }
    }

    /// Whether the content of `page` can draw `annotation`, which is the object `id`.
    ///
    /// §8.11.3.3's optional content is not asked: the caller writes the annotation's `/OC` around the
    /// marks, where §8.11.3.2 has it mean the same.
    #[must_use]
    pub fn answer(&self, page: &Page, annotation: &Dictionary, id: Option<ObjectId>) -> Read {
        let on = |state: &ViewState| {
            let geometry = ViewGeometry {
                rotate: page.rotate,
                magnification: None,
                media_box: page.media_box,
            };
            let view = state.annotation_on(page, id);
            decide(self.document, annotation, view, geometry, &self.fonts)
        };
        let (screen, paper) = (on(&self.screen), on(&self.paper));
        let reach = reach(self.document, annotation, &screen, &paper);
        let answer = match (&screen, &paper) {
            (Decision::Draw { .. }, Decision::Draw { .. }) => {
                self.moved(annotation, &screen, &paper)
            }
            (Decision::Draw { .. }, _) | (_, Decision::Draw { .. }) => {
                Answer::Stays(Stays::OneOutput)
            }
            _ => Answer::Stays(if self.is_hidden(page, annotation, id) {
                Stays::Hidden
            } else {
                Stays::NoPicture
            }),
        };
        Read { answer, reach }
    }

    /// Whether the flags alone keep `annotation` off the screen and off the paper.
    fn is_hidden(&self, page: &Page, annotation: &Dictionary, id: Option<ObjectId>) -> bool {
        [&self.screen, &self.paper].iter().all(|state| {
            !crate::annotation::displayed(self.document, annotation, state.annotation_on(page, id))
        })
    }

    /// What two drawings, on the screen and on paper, come to in the page's content.
    fn moved(&self, annotation: &Dictionary, screen: &Decision, paper: &Decision) -> Answer {
        let (
            Decision::Draw {
                appearance: seen,
                adjust,
                ..
            },
            Decision::Draw {
                appearance: printed,
                adjust: on_paper,
                ..
            },
        ) = (screen, paper)
        else {
            return Answer::Stays(Stays::OneOutput);
        };
        let (Content::Stored(form), Content::Stored(_), Some(at)) =
            (&seen.content, &printed.content, seen.source)
        else {
            return Answer::Stays(Stays::NoPicture);
        };
        if printed.source != Some(at) || adjust.transform != on_paper.transform {
            return Answer::Stays(Stays::OneOutput);
        }
        let placed = crate::appearance::placement(self.document, annotation, &form.dict);
        let (Some(placed), Some(bbox), None) = (placed, seen.bbox, &seen.damaged) else {
            return Answer::Stays(Stays::Damaged);
        };
        // A box of no extent has no map onto the rectangle, and a stream that does not decode no marks.
        let matrix = placed.then(adjust.transform);
        let matrix = [matrix.a, matrix.b, matrix.c, matrix.d, matrix.e, matrix.f];
        if !matrix.iter().all(|value| value.is_finite())
            || self.document.decoded_stream_data(form).is_none()
        {
            return Answer::Stays(Stays::Damaged);
        }
        Answer::Moves(Box::new(Moved {
            appearance: at,
            form: Arc::clone(form),
            matrix,
            bbox,
            blend: seen.blend.clone(),
        }))
    }
}

/// Where either drawing makes marks.
fn reach(
    document: &Document,
    annotation: &Dictionary,
    screen: &Decision,
    paper: &Decision,
) -> Reach {
    let mut within: Option<[f32; 4]> = None;
    for decision in [screen, paper] {
        let Decision::Draw {
            appearance, adjust, ..
        } = decision
        else {
            continue;
        };
        let Some(bbox) = appearance.bbox else {
            return Reach::Anywhere;
        };
        let to_the_page: Transform = appearance.transform.then(adjust.transform);
        let mut boxes = vec![crate::annotation::transformed(bbox, to_the_page)];
        boxes.extend(crate::annotation::rectangle(document, annotation, "Rect"));
        for one in boxes {
            within = Some(within.map_or(one, |all| {
                [
                    all[0].min(one[0]),
                    all[1].min(one[1]),
                    all[2].max(one[2]),
                    all[3].max(one[3]),
                ]
            }));
        }
    }
    within.map_or(Reach::Nowhere, Reach::Within)
}
