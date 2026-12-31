//! Where a document's signatures stand on its pages, and what on a page only looks like one.
//!
//! A page is a picture its producer drew, and a box that says who signed is part of it whether anybody
//! signed or not. A window ties each real signature to its own frame by what [`crate::Viewer::signature_marks`]
//! answers (ADR 11106), and says of a drawn one that it is part of the page (ADR 11107). ISO 32000-2
//! §12.7.5.5 has the marks be the window's and never the field's appearance:
//!
//! > A PDF processor shall not incorporate the validation status of a signature (e.g. a checkmark for passed or an X for failed) into the appearance of the signature field.
//!
//! Places are answered for the pages that are on the screen. A place that was changed after signing
//! (ADR 11102) is one more kind of [`Marked`] when something finds them; nothing here depends on the
//! kinds being these.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use pdf_model::content::Placed;
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use crate::open::Open;

/// One place a window has something to say about beside the page.
#[derive(Debug, Clone, PartialEq)]
pub struct SignatureMark {
    /// What stands there.
    pub what: Marked,
    /// The page it is on, from zero; `None` for a signature with no box on any page.
    pub page: Option<usize>,
    /// Its corners in device pixels of the viewport, where its page is on the screen. They may lie
    /// outside the viewport.
    pub quad: Option<[f32; 8]>,
}

/// What a [`SignatureMark`] marks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Marked {
    /// A signature, by its place as [`crate::Command::OpenSignedRevision`] counts them.
    Signature(usize),
    /// Something drawn that looks like a signature where the file holds none.
    LooksSigned(LooksSigned),
}

/// What makes a place look signed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LooksSigned {
    /// Text that begins as signing programs begin it, with the name after it where one stands there.
    Words(Option<String>),
    /// A picture in a signature field nobody has signed.
    PictureInAnEmptyField,
}

/// The widgets of the document's signature fields, with the page each is on.
#[derive(Debug, Default)]
pub(crate) struct Boxes(Vec<SignatureBox>);

/// One widget of a signature field.
#[derive(Debug)]
struct SignatureBox {
    widget: ObjectId,
    signature: Option<usize>,
    /// The page's object, where it is on a page and has a size: an index moves when the pages do.
    page: Option<ObjectId>,
    /// Whether the field is empty and shows a picture.
    pictured: bool,
}

/// What was found in one open document.
#[derive(Debug, Default)]
pub(crate) struct Found {
    /// The widgets of its signature fields, found when the marks are first asked for.
    boxes: OnceLock<Boxes>,
    /// What looked like a signature on each page shown so far, by the page's object: an index moves when
    /// the pages do.
    looked: BTreeMap<ObjectId, Vec<Drawn>>,
}

/// Words on a page that look like a signature.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Drawn {
    name: Option<String>,
    /// Their corners in the display list's space.
    quad: [f32; 8],
}

/// How a signing program begins the text it puts in a signature's box, in small letters: the digital
/// signature first, *by* last. A line of a page that begins with one of them looks signed; a sentence
/// that speaks of signing begins otherwise.
///
/// No standard states these words. They are the ones the usual programs print, and a language that is
/// missing here means that nothing is said (ADR 11107, point 4).
const PHRASES: &[&str] = &[
    // English
    "digitally signed by",
    "electronically signed by",
    // German
    "digital unterschrieben von",
    "digital unterschrieben durch",
    "digital signiert von",
    "digital signiert durch",
    "elektronisch unterschrieben von",
    "elektronisch unterschrieben durch",
    "elektronisch signiert von",
    "elektronisch signiert durch",
    // French
    "signé numériquement par",
    "signé électroniquement par",
    "signature numérique de",
    // Spanish
    "firmado digitalmente por",
    "firmado electrónicamente por",
    // Italian
    "firmato digitalmente da",
    "firmato elettronicamente da",
    // Portuguese
    "assinado de forma digital por",
    "assinado digitalmente por",
    "assinado eletronicamente por",
    // Dutch
    "digitaal ondertekend door",
    "elektronisch ondertekend door",
    // Polish
    "podpisany cyfrowo przez",
    "podpisany elektronicznie przez",
    "podpisane cyfrowo przez",
    "podpisane elektronicznie przez",
    "podpisano cyfrowo",
    "podpisano elektronicznie",
    // Czech
    "digitálně podepsal",
    "elektronicky podepsal",
];

/// The most drawn signatures kept of one page.
const MOST_ON_A_PAGE: usize = 32;
/// The most lines that belong to the one that begins with a phrase: a name, a date, a reason, a place
/// and what they wrap to.
const MOST_LINES: usize = 7;
/// The longest name kept, in characters.
const LONGEST_NAME: usize = 60;
/// The most pages whose `/Annots` are looked through for a widget that does not name its page: Table
/// 166's `/P` is optional.
const PAGES_LOOKED_THROUGH: usize = 2_000;
/// How deep a picture is looked for in the forms an appearance draws.
const DEEPEST_FORM: usize = 4;

/// How a line of a page looks signed: how many of its bytes are the phrase, blanks before it included.
fn phrase(line: &str) -> Option<usize> {
    let start = line.len().saturating_sub(line.trim_start().len());
    let rest = line.get(start..)?;
    PHRASES.iter().find_map(|phrase| {
        let mut wanted = phrase.chars();
        let mut end = 0;
        let mut spaces = false;
        for (at, letter) in rest.char_indices() {
            // A line is spaced as its producer liked: any run of blanks is one.
            if letter.is_whitespace() && spaces {
                end = at.saturating_add(letter.len_utf8());
                continue;
            }
            spaces = letter.is_whitespace();
            for lower in letter.to_lowercase() {
                let want = wanted.next();
                let Some(want) = want else {
                    // What follows the phrase is not the rest of a longer word.
                    return (!letter.is_alphanumeric()).then(|| start.saturating_add(end));
                };
                let same = if want == ' ' { spaces } else { lower == want };
                if !same {
                    return None;
                }
            }
            end = at.saturating_add(letter.len_utf8());
        }
        wanted.next().is_none().then(|| start.saturating_add(end))
    })
}

/// The name that `text` begins with: up to where the next thing a signing program prints begins.
fn name_in(text: &str) -> Option<String> {
    let name = text.trim_matches(|c: char| c.is_whitespace() || c == ':');
    // *Digitally signed by Jonas Vale Date: 2026…* on one line; every language prints a colon after
    // the word, and no name holds one.
    let name = match name.split_once(':') {
        Some((before, _)) => before.rsplit_once(char::is_whitespace)?.0.trim_end(),
        None => name,
    };
    let name: String = name.chars().take(LONGEST_NAME).collect();
    (!name.is_empty()).then_some(name)
}

/// The rectangle round shapes, as left, bottom, right, top.
fn round(quads: &[[f32; 8]]) -> Option<[f32; 4]> {
    let mut corners = quads.iter().flat_map(|quad| quad.as_chunks::<2>().0);
    let [x, y] = *corners.next()?;
    Some(corners.fold([x, y, x, y], |[x0, y0, x1, y1], [x, y]| {
        [x0.min(*x), y0.min(*y), x1.max(*x), y1.max(*y)]
    }))
}

/// Whether two rectangles share a point.
fn meet(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

/// What on a page looks like a signature by its words, in the display list's space.
pub(crate) fn drawn(text: &str, placed: &[Placed]) -> Vec<Drawn> {
    let mut found = Vec::new();
    let mut at = 0_usize;
    let mut lines = Vec::new();
    for line in text.split('\n') {
        lines.push((at, line));
        at = at.saturating_add(line.len()).saturating_add(1);
    }
    for (index, (start, line)) in lines.iter().enumerate() {
        let Some(said) = phrase(line) else {
            continue;
        };
        if found.len() >= MOST_ON_A_PAGE {
            break;
        }
        let shape = |start: usize, line: &str| {
            round(&crate::select::quads_for(
                placed,
                (start, start.saturating_add(line.len())),
            ))
        };
        let Some(mut frame) = shape(*start, line) else {
            continue;
        };
        let height = (frame[3] - frame[1]).max(1.0);
        let mut name = name_in(line.get(said..).unwrap_or_default());
        for (start, line) in lines.iter().skip(index.saturating_add(1)).take(MOST_LINES) {
            let Some(next) = shape(*start, line) else {
                continue;
            };
            let beneath = frame[1] - next[3];
            let near = beneath <= height && beneath >= -height;
            if !near || next[0] > frame[2] || frame[0] > next[2] || phrase(line).is_some() {
                break;
            }
            if name.is_none() {
                name = name_in(line);
            }
            frame = [
                frame[0].min(next[0]),
                frame[1].min(next[1]),
                frame[2].max(next[2]),
                frame[3].max(next[3]),
            ];
        }
        let edge = height * 0.4;
        let [x0, y0, x1, y1] = [
            frame[0] - edge,
            frame[1] - edge,
            frame[2] + edge,
            frame[3] + edge,
        ];
        found.push(Drawn {
            name,
            quad: [x0, y1, x1, y1, x1, y0, x0, y0],
        });
    }
    found
}

/// Whether an appearance draws a picture: an image among its resources, or among those of a form it
/// draws (ISO 32000-2 §8.9.5, §8.10).
fn shows_a_picture(document: &Document, stream: &Dictionary, depth: usize) -> bool {
    if depth > DEEPEST_FORM {
        return false;
    }
    let resources = document.get_key(stream, "Resources");
    let Some(resources) = resources.as_dict() else {
        return false;
    };
    let objects = document.get_key(resources, "XObject");
    let Some(objects) = objects.as_dict() else {
        return false;
    };
    objects.iter().take(MOST_ON_A_PAGE).any(|(_, object)| {
        let object = document.resolve(object);
        let Some(dict) = object.as_stream().map(|stream| &stream.dict) else {
            return false;
        };
        match document.get_key(dict, "Subtype").as_name() {
            Some(kind) if kind.as_bytes() == b"Image" => true,
            Some(kind) if kind.as_bytes() == b"Form" => {
                shows_a_picture(document, dict, depth.saturating_add(1))
            }
            _ => false,
        }
    })
}

/// Whether a widget's normal appearance shows a picture (§12.5.5).
fn is_pictured(document: &Document, widget: &Dictionary) -> bool {
    let appearances = document.get_key(widget, "AP");
    let Some(appearances) = appearances.as_dict() else {
        return false;
    };
    let normal = document.get_key(appearances, "N");
    normal
        .as_stream()
        .is_some_and(|stream| shows_a_picture(document, &stream.dict, 0))
}

/// Whether an annotation's rectangle has a size: one of none is a signature that shows nothing.
fn has_a_size(document: &Document, annotation: &Dictionary) -> bool {
    let sides = document.get_key(annotation, "Rect");
    let sides: Vec<f64> = sides
        .as_array()
        .unwrap_or_default()
        .iter()
        .filter_map(|side| document.resolve(side).as_number())
        .collect();
    let [x0, y0, x1, y1] = sides.as_slice() else {
        return false;
    };
    (x1 - x0).abs() > 0.0 && (y1 - y0).abs() > 0.0
}

impl Boxes {
    /// The boxes of the file as it was opened: what a person adds since is signed by nobody.
    pub(crate) fn of(open: &Open) -> Self {
        let document: &Document = &open.opened;
        let widgets = pdf_signature::signature::signature_widgets(document);
        if widgets.is_empty() {
            return Self::default();
        }
        let pages = open.page_indices();
        // Those with a size that name no page.
        let mut sought = Vec::new();
        let mut boxes = Vec::new();
        for field in widgets {
            let object = document.get(field.widget);
            let Some(dict) = object.as_dict() else {
                continue;
            };
            let page = dict
                .get("P")
                .and_then(Object::as_reference)
                .filter(|page| pages.contains_key(page));
            let sized = has_a_size(document, dict);
            if sized && page.is_none() {
                sought.push((field.widget, boxes.len()));
            }
            boxes.push(SignatureBox {
                page: page.filter(|_| sized),
                pictured: field.signature.is_none() && is_pictured(document, dict),
                widget: field.widget,
                signature: field.signature,
            });
        }
        for id in pages.keys().take(PAGES_LOOKED_THROUGH) {
            if sought.is_empty() {
                break;
            }
            let page = document.get(*id);
            let Some(page) = page.as_dict() else {
                continue;
            };
            let listed = pdf_model::page_annots(document, page);
            let listed: std::collections::BTreeSet<ObjectId> = listed
                .as_array()
                .unwrap_or_default()
                .iter()
                .filter_map(Object::as_reference)
                .collect();
            sought.retain(|(widget, at)| {
                let is_here = listed.contains(widget);
                if is_here && let Some(one) = boxes.get_mut(*at) {
                    one.page = Some(*id);
                }
                !is_here
            });
        }
        Self(boxes)
    }
}

impl crate::Viewer {
    /// Where the signatures of the document in front stand, and what on its pages only looks like one:
    /// the signatures first, in the order they were made, then the rest down the pages.
    ///
    /// Empty until [`crate::Command::Report`] was answered, so nothing is looked for before page one. The
    /// text looked through is that of pages already read for the screen, each once; what was found on a
    /// page stays in the answer, without its corners, when the page is off the screen.
    pub fn signature_marks(&mut self) -> Vec<SignatureMark> {
        let Some(open) = self.focused() else {
            return Vec::new();
        };
        let Some(about) = open.about.get() else {
            return Vec::new();
        };
        let boxes = open.signatures.boxes.get_or_init(|| Boxes::of(open));
        let found: Vec<(ObjectId, Vec<Drawn>)> = open
            .on_screen
            .iter()
            .filter_map(|on_screen| {
                let drawn = on_screen.drawn_signatures()?;
                let signed: Vec<[f32; 4]> = boxes
                    .0
                    .iter()
                    .filter(|one| one.page.is_some() && one.page == on_screen.object.id)
                    .filter(|one| one.signature.is_some() || one.pictured)
                    .filter_map(|one| round(&[self.box_quad(open, one.widget)?]))
                    .collect();
                let alone = drawn
                    .iter()
                    .filter(|one| {
                        let here = self.device_shapes(open, on_screen.page, vec![one.quad]);
                        round(&here).is_none_or(|here| !signed.iter().any(|it| meet(*it, here)))
                    })
                    .cloned()
                    .collect();
                Some((on_screen.object.id?, alone))
            })
            .collect();
        let signatures: Vec<usize> = about.signed.iter().map(|by| by.place).collect();
        if let Some(open) = self.focused_mut() {
            open.signatures.looked.extend(found);
        }
        self.marks_of(&signatures)
    }

    /// [`Self::signature_marks`], with the places of the signatures and the pages in sight looked through.
    fn marks_of(&self, signatures: &[usize]) -> Vec<SignatureMark> {
        let Some(open) = self.focused() else {
            return Vec::new();
        };
        let boxes = open.signatures.boxes.get_or_init(|| Boxes::of(open));
        if boxes.0.is_empty()
            && signatures.is_empty()
            && open.signatures.looked.values().all(Vec::is_empty)
        {
            return Vec::new();
        }
        let pages = open.page_indices();
        let page_of = |one: &SignatureBox| pages.get(&one.page?).copied();
        let present = |one: &&SignatureBox| {
            page_of(one).is_some()
                && !pdf_model::view::annotation_withheld(&open.document, one.widget, &open.view)
        };
        let mut marks: Vec<SignatureMark> = signatures
            .iter()
            .map(|place| {
                let on_a_page = boxes
                    .0
                    .iter()
                    .filter(present)
                    .find(|one| one.signature == Some(*place));
                SignatureMark {
                    what: Marked::Signature(*place),
                    page: on_a_page.and_then(page_of),
                    quad: on_a_page.and_then(|one| self.box_quad(open, one.widget)),
                }
            })
            .collect();
        let mut rest: Vec<SignatureMark> = boxes
            .0
            .iter()
            .filter(present)
            .filter(|one| one.pictured)
            .map(|one| SignatureMark {
                what: Marked::LooksSigned(LooksSigned::PictureInAnEmptyField),
                page: page_of(one),
                quad: self.box_quad(open, one.widget),
            })
            .collect();
        for (page, found) in &open.signatures.looked {
            // A page taken out of the document is on none of its pages.
            let Some(page) = pages.get(page).copied() else {
                continue;
            };
            rest.extend(found.iter().map(|drawn| {
                SignatureMark {
                    what: Marked::LooksSigned(LooksSigned::Words(drawn.name.clone())),
                    page: Some(page),
                    quad: self
                        .device_shapes(open, page, vec![drawn.quad])
                        .first()
                        .copied(),
                }
            }));
        }
        rest.sort_by_key(|mark| mark.page);
        marks.append(&mut rest);
        marks
    }
}

#[cfg(test)]
mod tests {
    use super::{name_in, phrase};

    #[test]
    fn a_line_that_begins_as_signing_programs_begin_it_looks_signed() {
        for (line, rest) in [
            ("Digitally signed by Jonas Vale", " Jonas Vale"),
            ("  DIGITALLY  SIGNED BY: Jonas Vale", ": Jonas Vale"),
            ("Digital unterschrieben von", ""),
            ("Signé numériquement par Ève", " Ève"),
            ("SIGNÉ NUMÉRIQUEMENT PAR Ève", " Ève"),
            ("Podpisano cyfrowo", ""),
        ] {
            let said = phrase(line).unwrap_or_else(|| panic!("{line} looks signed"));
            assert_eq!(line.get(said..).unwrap(), rest, "{line}");
        }
    }

    #[test]
    fn a_sentence_that_speaks_of_signing_does_not() {
        for line in [
            "This document is digitally signed by Anna Berg.",
            "Digitally signed",
            "Digitally signed bylaws are kept here",
            "Signed by Anna Berg",
            "",
            "   ",
        ] {
            assert_eq!(phrase(line), None, "{line}");
        }
    }

    #[test]
    fn the_name_ends_where_the_next_thing_printed_begins() {
        let name = |text: &str| name_in(text);
        assert_eq!(name(" Jonas Vale").as_deref(), Some("Jonas Vale"));
        assert_eq!(
            name(": Jonas Vale Date: 2026.12.28 09:00").as_deref(),
            Some("Jonas Vale")
        );
        assert_eq!(name("  "), None);
        assert_eq!(name("Date: 2026.12.28"), None);
        assert_eq!(name(&"x".repeat(200)).unwrap().len(), 60);
    }
}
