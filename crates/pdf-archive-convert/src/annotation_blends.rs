//! An annotation's `/BM`, which a PDF 1.7 reader does not know, written into its appearance.
//!
//! # Why the two draw the same
//!
//! ISO 32000-2 Table 166 gives an annotation a blend mode and §12.5.5 composites the appearance's group
//! with it. ISO 32000-1 has no such key: its section 12.5.5 composites that group in `Normal`, over the same
//! backdrop, the page's content with the annotations painted before. What it does know is a blend
//! mode in a graphics state (§8.4.5, §11.6.3), inside the appearance. So the appearance written is a form that
//! sets the blend mode and paints the producer's appearance, and the annotation states no `/BM`:
//!
//! - **The form written is a non-isolated, non-knockout group**, which ISO 32000-1 section 12.5.5 makes of an
//!   appearance without a `/Group`. Its one element is composited against the group's own backdrop,
//!   which is the annotation's (§11.4.4), and the group's result goes over that backdrop in `Normal`:
//!   §11.4.8 removes the backdrop from a group's result for exactly this, so that what is seen is that one
//!   element blended with the page.
//! - **The producer's appearance is painted as one group**, as §12.5.5 has it. One that states a
//!   `/Group` is a group as it stands; any other is painted inside a second form that states one, since
//!   a form without the entry is no group where `Do` paints it and its marks would each be blended
//!   with the one before (§11.6.6).
//! - **The place is the same.** §12.5.5 maps the box an appearance's `/Matrix` and `/BBox` give onto the
//!   annotation's `/Rect`. The form written has that box as its `/BBox` and no `/Matrix`, and `Do`
//!   concatenates the producer's.
//!
//! The producer's stream keeps its number and its bytes, whatever else this conversion writes in it.
//! A reader of PDF 2.0 blends once as well, since the annotation's own mode is `Normal` by default
//! (`doc/adr/11613`).

use std::collections::BTreeMap;

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};

use super::prepare::Spare;
use super::preserve;

/// The appearances written in place of the ones annotations name.
#[derive(Debug, Default)]
pub(super) struct Blended {
    /// For each annotation, the form written for each appearance stream it may name.
    pub(super) at: BTreeMap<ObjectId, BTreeMap<ObjectId, ObjectId>>,
    /// The forms.
    pub(super) written: Vec<(ObjectId, Object)>,
}

/// Why the forms cannot be written.
pub(super) const NO_SPARE: &str = "no unused object number could be found for the forms that paint \
     an annotation's appearance in the blend mode the annotation states";

/// Every stream an annotation's appearance dictionary names: §12.5.5's three appearances, each a
/// stream or a dictionary of one for each state.
pub(super) fn streams_of(document: &Document, annotation: &Dictionary) -> Vec<ObjectId> {
    let appearance = document.get_key(annotation, "AP");
    let Some(appearance) = appearance.as_dict() else {
        return Vec::new();
    };
    let mut streams = Vec::new();
    for (_, entry) in appearance.iter() {
        match document.resolve(entry) {
            Object::Stream(_) => streams.extend(entry.as_reference()),
            Object::Dictionary(states) => streams.extend(
                states
                    .iter()
                    .filter(|(_, state)| document.resolve(state).as_stream().is_some())
                    .filter_map(|(_, state)| state.as_reference()),
            ),
            _ => {}
        }
    }
    streams
}

/// The box §12.5.5 maps onto the annotation's rectangle: the smallest upright one around an
/// appearance's `/BBox` under its `/Matrix`. `None` where either is not numbers, or the box has no
/// area, so that no form around it would be drawn as it is.
pub(super) fn appearance_box(document: &Document, appearance: &Dictionary) -> Option<[f64; 4]> {
    let numbers = |key: &str| -> Option<Vec<f64>> {
        document
            .get_key(appearance, key)
            .as_array()?
            .iter()
            .map(|item| document.resolve(item).as_number().filter(|n| n.is_finite()))
            .collect()
    };
    let [x0, y0, x1, y1]: [f64; 4] = numbers("BBox")?.try_into().ok()?;
    let matrix: [f64; 6] = if document.get_key(appearance, "Matrix").is_null() {
        [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
    } else {
        numbers("Matrix")?.try_into().ok()?
    };
    let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)]
        // §8.3.3's transformation of a point.
        .map(|(x, y)| {
            (
                matrix[0] * x + matrix[2] * y + matrix[4],
                matrix[1] * x + matrix[3] * y + matrix[5],
            )
        });
    let least = |of: fn(&(f64, f64)) -> f64| corners.iter().map(of).fold(f64::INFINITY, f64::min);
    let most =
        |of: fn(&(f64, f64)) -> f64| corners.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
    let placed = [
        least(|corner| corner.0),
        least(|corner| corner.1),
        most(|corner| corner.0),
        most(|corner| corner.1),
    ];
    (placed[2] > placed[0] && placed[3] > placed[1]).then_some(placed)
}

/// The forms for each of `annotations`, whose mode each is to be painted in. `constructed` is every
/// appearance this conversion wrote for an annotation: the annotation, the stream's number, and the stream.
pub(super) fn written(
    document: &Document,
    annotations: &BTreeMap<ObjectId, Name>,
    constructed: &[(ObjectId, ObjectId, Object)],
    spare: &mut Spare,
) -> Result<Blended, &'static str> {
    let mut out = Blended::default();
    // One form for each stream and mode, however many annotations share the two.
    let mut made: BTreeMap<(ObjectId, Name), ObjectId> = BTreeMap::new();
    for (annotation, mode) in annotations {
        let stated = document.get(*annotation);
        let Some(stated) = stated.as_dict() else {
            continue;
        };
        let mut streams: Vec<(ObjectId, Object)> = streams_of(document, stated)
            .into_iter()
            .map(|id| (id, document.get(id)))
            .collect();
        streams.extend(
            constructed
                .iter()
                .filter(|(of, _, _)| of == annotation)
                .map(|(_, id, stream)| (*id, stream.clone())),
        );
        let forms = out.at.entry(*annotation).or_default();
        for (id, stream) in streams {
            let Some(stream) = stream.as_stream() else {
                continue;
            };
            let Some(placed) = appearance_box(document, &stream.dict) else {
                continue;
            };
            let form = if let Some(form) = made.get(&(id, mode.clone())) {
                *form
            } else {
                let painted = if is_a_group(document, stream) {
                    id
                } else {
                    let group = spare.take(document).ok_or(NO_SPARE)?;
                    out.written
                        .push((group, a_form(placed, id, None).ok_or(NO_SPARE)?));
                    group
                };
                let form = spare.take(document).ok_or(NO_SPARE)?;
                out.written
                    .push((form, a_form(placed, painted, Some(mode)).ok_or(NO_SPARE)?));
                made.insert((id, mode.clone()), form);
                form
            };
            forms.insert(id, form);
        }
    }
    Ok(out)
}

/// Whether a form is a transparency group where `Do` paints it (§11.6.6).
fn is_a_group(document: &Document, form: &Stream) -> bool {
    let group = document.get_key(&form.dict, "Group");
    group.as_dict().is_some_and(|group| {
        document
            .get_key(group, "S")
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"Transparency")
    })
}

/// A form of the box `placed` that paints `painted`: in `mode` where there is one, and as a
/// non-isolated, non-knockout group where there is none.
fn a_form(placed: [f64; 4], painted: ObjectId, mode: Option<&Name>) -> Option<Object> {
    let named = |key: &str, value: Object| {
        let mut dict = Dictionary::new();
        dict.insert(Name::new(key.as_bytes()), value);
        Object::Dictionary(dict)
    };
    let content: &[u8] = if mode.is_some() {
        b"/Blend gs /Appearance Do\n"
    } else {
        b"/Appearance Do\n"
    };
    let Object::Stream(stream) = preserve::content_stream(content)? else {
        return None;
    };
    let mut stream = Stream::clone(&stream);
    let mut resources = Dictionary::new();
    resources.insert(
        Name::new(&b"XObject"[..]),
        named("Appearance", Object::Reference(painted)),
    );
    if let Some(mode) = mode {
        resources.insert(
            Name::new(&b"ExtGState"[..]),
            named("Blend", named("BM", Object::Name(mode.clone()))),
        );
    } else {
        stream.dict.insert(
            Name::new(&b"Group"[..]),
            named("S", Object::Name(Name::new(&b"Transparency"[..]))),
        );
    }
    stream.dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"XObject"[..])),
    );
    stream.dict.insert(
        Name::new(&b"Subtype"[..]),
        Object::Name(Name::new(&b"Form"[..])),
    );
    stream.dict.insert(
        Name::new(&b"BBox"[..]),
        Object::Array(placed.iter().map(|side| Object::Real(*side)).collect()),
    );
    stream
        .dict
        .insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
    Some(Object::Stream(stream.into()))
}

impl Blended {
    /// The annotation `id`'s dictionary with each appearance it names replaced by the form that paints
    /// it in the annotation's blend mode, and without `/BM`; whether it is one of them.
    pub(super) fn write(&self, document: &Document, id: ObjectId, out: &mut Dictionary) -> bool {
        let Some(forms) = self.at.get(&id) else {
            return false;
        };
        let replaced = |entry: &Object| -> Object {
            entry
                .as_reference()
                .and_then(|at| forms.get(&at))
                .map_or_else(|| entry.clone(), |form| Object::Reference(*form))
        };
        if let Some(appearance) = document.get_key(out, "AP").as_dict() {
            let mut written = Dictionary::new();
            for (key, entry) in appearance.iter() {
                let value = match document.resolve(entry) {
                    Object::Dictionary(states) => {
                        let mut of_states = Dictionary::new();
                        for (state, stream) in states.iter() {
                            of_states.insert(state.clone(), replaced(stream));
                        }
                        Object::Dictionary(of_states)
                    }
                    _ => replaced(entry),
                };
                written.insert(key.clone(), value);
            }
            out.insert(Name::new(&b"AP"[..]), Object::Dictionary(written));
        }
        out.remove("BM");
        true
    }
}
