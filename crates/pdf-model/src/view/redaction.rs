//! The marks that say what is to be taken out of a page: ISO 32000-2 §12.5.6.23's redaction
//! annotations, as a person sets them and as a window shows them.
//!
//! > Up until the next step is performed, the user can see, move and redefine these annotations.
//!
//! So a mark says where, and nothing is gone while it stands. The clause has two steps, and this is the
//! first; the second is `pdf-transform`'s, which writes another file (ADR 11410).
//!
//! # How a mark looks
//!
//! A red frame, with the text in it readable, and the colour that will stand there while the pointer or
//! the keyboard is on it. §12.5.5 has a place for each: the normal appearance and the rollover one. A
//! mark set here carries both, so another program that draws appearances shows the same.
//!
//! What is framed is the bounding box of each quadrilateral, because that is the region the removal
//! takes: a slanted line's frame is as large as what will go, and not as small as the line.

use std::borrow::Cow;
use std::collections::BTreeSet;

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};

use pdf_render::{Point, Rect};

use super::{Added, ViewState};
use crate::Page;
use crate::inheritance::Inherited;

/// What is painted over the place something was taken out of: Table 195's `/IC`, one of three
/// (`doc/scope-ratifications.md` allows a plain fill there and no words).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum MarkFill {
    /// Black, which is what a page with something taken out of it is known by.
    #[default]
    Black,
    /// White, for a page that is printed.
    White,
    /// A light grey.
    Grey,
}

impl MarkFill {
    /// Every one, in the order they are offered.
    pub const ALL: [Self; 3] = [Self::Black, Self::White, Self::Grey];

    /// The colour in `DeviceRGB`.
    #[must_use]
    pub const fn rgb(self) -> [f32; 3] {
        match self {
            Self::Black => [0.0, 0.0, 0.0],
            Self::White => [1.0, 1.0, 1.0],
            Self::Grey => [0.75, 0.75, 0.75],
        }
    }
}

/// How the marks of a document are shown. A window sets it; nothing here is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct MarksShown {
    /// Whether a mark the file states without an appearance is given the frame.
    pub(super) framed: bool,
    /// The mark the keyboard is on, which shows what will stand there.
    pub(super) aimed: Option<ObjectId>,
}

/// The frame's red, and how wide it is, in units of the page.
const FRAME: [f32; 3] = [0.84, 0.0, 0.0];
/// See [`FRAME`].
const FRAME_WIDTH: f32 = 1.0;

impl ViewState {
    /// Marks the places `quads` cover, in default user space, for removal: one annotation of `page`,
    /// however many quadrilaterals it has. The object it will be written under, or `None` where there
    /// is no place, or one that is no place on a page.
    pub fn add_redaction(
        &mut self,
        document: &Document,
        page: ObjectId,
        fill: MarkFill,
        quads: &[[f32; 8]],
    ) -> Option<ObjectId> {
        if quads.is_empty() || quads.iter().flatten().any(|edge| !edge.is_finite()) {
            return None;
        }
        let boxes: Vec<[f32; 4]> = quads.iter().map(bounds).collect();
        let whole = around(&boxes);
        let mut dict = Dictionary::default();
        for (key, name) in [("Type", "Annot"), ("Subtype", "Redact")] {
            dict.insert(
                Name::new(key.as_bytes()),
                Object::Name(Name::new(name.as_bytes())),
            );
        }
        dict.insert(Name::new(&b"Rect"[..]), numbers(&whole));
        dict.insert(Name::new(&b"QuadPoints"[..]), numbers(quads.as_flattened()));
        dict.insert(Name::new(&b"IC"[..]), numbers(&fill.rgb()));
        dict.insert(Name::new(&b"C"[..]), numbers(&FRAME));
        // Table 167's `Print`, as every other mark a person makes here has it (ADR 11410).
        dict.insert(Name::new(&b"F"[..]), Object::Integer(4));
        dict.insert(
            Name::new(&b"AP"[..]),
            Object::Dictionary(looks(whole, &boxes, fill.rgb())),
        );
        let id = self.allocate(document);
        self.added.push(Added {
            id,
            page,
            dict,
            imported: false,
            retyped: false,
        });
        Some(id)
    }

    /// Takes back every mark this session set, with what answers one, and leaves those the file
    /// states. How many marks went.
    pub fn discard_redactions(&mut self) -> usize {
        let marks: BTreeSet<ObjectId> = self.redactions().map(|(id, _)| id).collect();
        let mut gone = marks.clone();
        loop {
            let before = gone.len();
            for added in &self.added {
                let answers = added.dict.get("IRT").and_then(Object::as_reference);
                if answers.is_some_and(|to| gone.contains(&to)) {
                    gone.insert(added.id);
                }
            }
            if gone.len() == before {
                break;
            }
        }
        self.added.retain(|added| !gone.contains(&added.id));
        marks.len()
    }

    /// The marks this session set, in the order they were, each with its page.
    pub fn redactions(&self) -> impl Iterator<Item = (ObjectId, ObjectId)> + '_ {
        self.added
            .iter()
            .filter(|added| is_mark(&added.dict))
            .map(|added| (added.id, added.page))
    }

    /// The quadrilaterals of each mark this session set, as it stands now, with its page.
    pub fn redaction_places(&self) -> impl Iterator<Item = (ObjectId, Vec<[f32; 8]>)> + '_ {
        self.added
            .iter()
            .filter(|added| is_mark(&added.dict))
            .map(|added| {
                let points: Vec<f32> = added
                    .dict
                    .get("QuadPoints")
                    .and_then(Object::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Object::as_number)
                    .map(narrow)
                    .collect();
                (added.page, points.as_chunks::<8>().0.to_vec())
            })
    }

    /// Has the marks a file states without an appearance shown as those a person sets are.
    ///
    /// A window's to ask. A reader of pages alone draws what the file states, and Table 195 states no
    /// look for a mark that has no appearance.
    pub fn frame_the_marks(&mut self, framed: bool) {
        self.marks.framed = framed;
    }

    /// Says which annotation the keyboard is on, which where it is a mark shows what will stand there.
    /// Whether it is another than before.
    pub fn aim_at(&mut self, annotation: Option<ObjectId>) -> bool {
        let another = self.marks.aimed != annotation;
        self.marks.aimed = annotation;
        another
    }

    /// Whether `annotation`, as this session shows it, is a mark for removal.
    #[must_use]
    pub fn is_redaction(&self, document: &Document, annotation: ObjectId) -> bool {
        self.dictionary_shown(document, annotation)
            .is_some_and(|dict| subtype_is_redact(document, &dict))
    }

    /// Whether `annotation` is a mark that looks another way under the pointer.
    #[must_use]
    pub fn redaction_answers_the_pointer(&self, document: &Document, annotation: ObjectId) -> bool {
        self.dictionary_shown(document, annotation)
            .is_some_and(|dict| {
                subtype_is_redact(document, &dict)
                    && document
                        .get_key(&self.framed(document, Cow::Borrowed(&dict)), "AP")
                        .as_dict()
                        .is_some_and(|looks| looks.get("R").is_some())
            })
    }

    /// `dict` with the look of a mark where it is one and the window asked for it: the frame where the
    /// file states no normal appearance, and the colour that will stand there where it states none for
    /// the pointer.
    pub(crate) fn framed<'a>(
        &self,
        document: &Document,
        dict: Cow<'a, Dictionary>,
    ) -> Cow<'a, Dictionary> {
        if !self.marks.framed || !subtype_is_redact(document, &dict) {
            return dict;
        }
        let stated = document.get_key(&dict, "AP");
        // not a repair: a mark without /AP has none to keep, and is given the frame.
        let mut appearances = stated.as_dict().cloned().unwrap_or_default();
        let lacks = |key: &str| document.get_key(&appearances, key).is_null();
        if !lacks("N") && !lacks("R") {
            return dict;
        }
        let boxes = regions(document, &dict);
        let Some(rect) = crate::annotation::rectangle(document, &dict, "Rect") else {
            return dict;
        };
        if boxes.is_empty() {
            return dict;
        }
        for (key, look) in looks(rect, &boxes, fill_of(document, &dict)).iter() {
            if document.get_key(&appearances, &key.to_string()).is_null() {
                appearances.insert(key.clone(), look.clone());
            }
        }
        let mut dict = dict.into_owned();
        dict.insert(Name::new(&b"AP"[..]), Object::Dictionary(appearances));
        Cow::Owned(dict)
    }
}

/// Whether a dictionary this session made is a mark.
fn is_mark(dict: &Dictionary) -> bool {
    dict.get("Subtype")
        .and_then(Object::as_name)
        .is_some_and(|name| name.as_bytes() == b"Redact")
}

/// Whether Table 166's `/Subtype` is `Redact`.
pub(crate) fn subtype_is_redact(document: &Document, dict: &Dictionary) -> bool {
    document
        .get_key(dict, "Subtype")
        .as_name()
        .is_some_and(|name| name.as_bytes() == b"Redact")
}

/// A page as it was before anything on it was marked to go: without its `Redact` annotations (ISO 32000-2
/// §12.5.6.23), and what each of them names, in the space a display list of the page has.
#[derive(Debug, Clone)]
pub struct Unmarked {
    /// The page, which looks as it did.
    pub page: Page,
    /// The boxes the marks name.
    pub places: Vec<Rect>,
    /// The rectangles of its other annotations.
    pub notes: Vec<Rect>,
    /// Those of them that show a signature somebody gave. No new file can hold one (§12.8.1).
    pub signatures: Vec<Rect>,
}

impl Unmarked {
    /// `page` of `document` without its marks.
    #[must_use]
    pub fn of(document: &Document, page: &Page) -> Self {
        let to_display = crate::content::base_transform(page);
        let mut page = page.clone();
        let (mut places, mut notes, mut signatures) = (Vec::new(), Vec::new(), Vec::new());
        let annots = document.get_key(&page.dict, "Annots").clone();
        if let Some(annots) = annots.as_array() {
            let mut stay = Vec::with_capacity(annots.len());
            for one in annots {
                let annotation = document.resolve(one);
                let dict = annotation.as_dict();
                if let Some(mark) = dict.filter(|dict| subtype_is_redact(document, dict)) {
                    places.extend(regions(document, mark));
                    continue;
                }
                let rect =
                    dict.and_then(|dict| crate::annotation::rectangle(document, dict, "Rect"));
                notes.extend(rect);
                if dict.is_some_and(|dict| is_signed(document, dict)) {
                    signatures.extend(rect);
                }
                stay.push(one.clone());
            }
            page.dict
                .insert(Name::new(&b"Annots"[..]), Object::Array(stay.into()));
        }
        let displayed = |boxes: Vec<[f32; 4]>| {
            (boxes.into_iter())
                .map(|[left, bottom, right, top]| {
                    let corners = [Point::new(left, bottom), Point::new(right, top)];
                    let [one, other] = corners.map(|corner| to_display.apply(corner));
                    Rect::from_corners(one, other)
                })
                .collect()
        };
        Self {
            places: displayed(places),
            notes: displayed(notes),
            signatures: displayed(signatures),
            page,
        }
    }
}

/// Whether `widget` belongs to a signature field that somebody signed (ISO 32000-2 Table 226's `/FT` and
/// `/V`, both inheritable).
fn is_signed(document: &Document, widget: &Dictionary) -> bool {
    let field = Inherited::of(document, widget);
    (field.name(document, "FT")).is_some_and(|kind| kind.as_bytes() == b"Sig")
        && !matches!(field.get(document, "V"), Object::Null)
}

/// ISO 32000-2 §12.5.6.23, Table 195's region as boxes: each quadrilateral of `/QuadPoints`, else `/Rect`.
///
/// > If present, these quadrilaterals denote the content region that is intended to be removed. If this
/// > entry is not present, the Rect entry denotes the content region that is intended to be removed.
fn regions(document: &Document, dict: &Dictionary) -> Vec<[f32; 4]> {
    let stated: Option<Vec<f32>> = document.get_key(dict, "QuadPoints").as_array().map(|all| {
        all.iter()
            .filter_map(|entry| document.resolve(entry).as_number())
            .map(narrow)
            .collect()
    });
    match stated {
        Some(points) if !points.is_empty() && points.len().is_multiple_of(8) => {
            points.as_chunks::<8>().0.iter().map(bounds).collect()
        }
        _ => crate::annotation::rectangle(document, dict, "Rect")
            .into_iter()
            .collect(),
    }
}

/// A coordinate as this program computes with them.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a coordinate past f32's range is on no page"
)]
fn narrow(value: f64) -> f32 {
    value as f32
}

/// Table 195's `/IC` in `DeviceRGB`, or black where the file states none.
fn fill_of(document: &Document, dict: &Dictionary) -> [f32; 3] {
    let stated: Vec<f32> = document
        .get_key(dict, "IC")
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| document.resolve(entry).as_number())
        .map(narrow)
        .collect();
    // not a repair: Table 195 lets the entry be left out, and what is shown then is this program's.
    stated.try_into().unwrap_or(MarkFill::Black.rgb())
}

/// The box round a quadrilateral.
fn bounds(quad: &[f32; 8]) -> [f32; 4] {
    let mut out = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for [x, y] in quad.as_chunks::<2>().0 {
        out = [
            out[0].min(*x),
            out[1].min(*y),
            out[2].max(*x),
            out[3].max(*y),
        ];
    }
    out
}

/// The box round boxes.
fn around(boxes: &[[f32; 4]]) -> [f32; 4] {
    boxes.iter().fold(
        [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ],
        |all, one| {
            [
                all[0].min(one[0]),
                all[1].min(one[1]),
                all[2].max(one[2]),
                all[3].max(one[3]),
            ]
        },
    )
}

/// An array of numbers.
fn numbers(values: &[f32]) -> Object {
    Object::Array(
        values
            .iter()
            .map(|value| Object::Real(f64::from(*value)))
            .collect(),
    )
}

/// Table 170's three appearances of a mark over `boxes`.
fn looks(rect: [f32; 4], boxes: &[[f32; 4]], fill: [f32; 3]) -> Dictionary {
    use std::fmt::Write as _;
    let [red, green, blue] = FRAME;
    let mut frames = format!("{red} {green} {blue} RG {FRAME_WIDTH} w\n");
    let mut filled = format!("{} {} {} rg\n", fill[0], fill[1], fill[2]);
    for [left, bottom, right, top] in boxes {
        let (width, height) = (right - left, top - bottom);
        // Writing to a String cannot fail.
        let _ = writeln!(filled, "{left} {bottom} {width} {height} re f");
        // The frame's line is inside its box, where the box has room for it.
        let inside = (FRAME_WIDTH / 2.0).min(width / 2.0).min(height / 2.0);
        let _ = writeln!(
            frames,
            "{} {} {} {} re S",
            left + inside,
            bottom + inside,
            width - 2.0 * inside,
            height - 2.0 * inside
        );
    }
    let form = |content: String| {
        crate::appearance::form_xobject(rect, Dictionary::new(), content.into_bytes())
    };
    let over = form(format!("{filled}{frames}"));
    let mut out = Dictionary::default();
    out.insert(Name::new(&b"N"[..]), form(frames));
    out.insert(Name::new(&b"R"[..]), over.clone());
    out.insert(Name::new(&b"D"[..]), over);
    out
}
