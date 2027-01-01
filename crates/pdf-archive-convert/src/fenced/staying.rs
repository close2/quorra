//! An annotation that stays in the output and whose appearance holds the fault: its marks go into
//! the picture of its page, and it keeps an appearance that draws nothing (ADR 9980).
//!
//! A picture takes a page's `/Contents` and `/Resources` and leaves its `/Annots`, so a fault in an
//! appearance stream (ISO 32000-2 section 12.5.5) would still be in the file under the picture. The
//! annotation itself is no fault: its `/Contents`, its action, its field and its place are the
//! producer's, and only its drawing cannot be written. So the drawing goes where the page's own
//! does.
//!
//! **What the window painted over what stays.** Marks in the picture lie under every annotation, so
//! an annotation painted before this one, and overlapping it, would come to lie over it. It goes
//! into the picture with it, and so does what lies under that one.
//!
//! **Only the appearance the page shows is in the picture.** Section 12.5.5 has an annotation state
//! one appearance for each of its states, a check box ticked and one that is not, and `/AS` names
//! the one shown. A state that is not shown keeps its stream where that holds no fault, so the box
//! still shows its tick when somebody sets it; where it does, the state draws nothing from then on
//! and is named ([`Unshown`], ADR 10063).

use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::{Outcome, Report};
use pdf_model::Pages;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};

use super::super::prepare::stated_rect;
use super::super::preserve::{normalise_rect, overlaps};
use super::held::everything_from;
use super::page_with_annotations;

/// How many pairs of annotations one document's are compared in (`CLAUDE.md` principle 3). Past it
/// the page's rows keep their refusal, as they did before any annotation was taken.
const MOST_OVERLAP_TESTS: usize = 1 << 24;

/// How many annotations of one document are followed to the objects their appearances reach, and how
/// many states of them.
const MOST_FOLLOWED: usize = 1 << 14;

/// Each page's (zero-based) annotations that stay and are to be drawn into its picture, for the
/// `faults` ([`faulty_objects`]). `removed` are the annotations the output does not keep.
pub(in super::super) fn with_a_fault(
    document: &Document,
    faults: &BTreeSet<ObjectId>,
    removed: &BTreeSet<ObjectId>,
) -> BTreeMap<usize, BTreeSet<ObjectId>> {
    let mut taken = BTreeMap::new();
    if faults.is_empty() {
        return taken;
    }
    let mut listed: Vec<(usize, Vec<ObjectId>)> = Vec::new();
    let mut times: BTreeMap<ObjectId, usize> = BTreeMap::new();
    for (index, page) in Pages::new(document).every().into_iter().enumerate() {
        let Some(page) = page else { continue };
        let ids: Vec<ObjectId> = pdf_model::page_annots(document, &page.dict)
            .as_array()
            .map_or_default(|ids| ids.iter().filter_map(Object::as_reference).collect());
        for id in &ids {
            let seen = times.entry(*id).or_default();
            *seen = seen.saturating_add(1);
        }
        if !ids.is_empty() {
            listed.push((index, ids));
        }
    }
    let (mut follows, mut compares) = (MOST_FOLLOWED, MOST_OVERLAP_TESTS);
    for (index, ids) in listed {
        // Section 12.5.2: "A given annotation dictionary shall be referenced from the Annots array
        // of only one page." One that two name would lose its marks on the page that is not pictured.
        let staying: Vec<ObjectId> = ids
            .into_iter()
            .filter(|id| !removed.contains(id) && times.get(id) == Some(&1))
            .collect();
        let with_one: BTreeSet<ObjectId> = staying
            .iter()
            .copied()
            .filter(|id| {
                follows = follows.saturating_sub(1);
                follows > 0 && holds_one(document, *id, faults)
            })
            .collect();
        if with_one.is_empty() {
            continue;
        }
        if let Some(all) = with_what_lies_under(document, &staying, with_one, &mut compares) {
            taken.insert(index, all);
        }
    }
    taken
}

/// Every object the failures of `rows` name, with the streams section 5.1 refuses
/// (`super::KeptAsPictures`' `refused`) where that row is one of them: the reader's log names no
/// object for damaged stream data, so the row's places do not either.
pub(in super::super) fn faulty_objects(
    input: &Report,
    rows: &[&'static str],
    refused: &BTreeSet<ObjectId>,
) -> BTreeSet<ObjectId> {
    let mut objects = BTreeSet::new();
    if rows.contains(&super::BASE_STANDARD) {
        objects.extend(refused);
    }
    for judgement in input.failures().filter(|one| rows.contains(&one.id)) {
        if let Outcome::Failed { places, .. } = &judgement.outcome {
            objects.extend(places.iter().filter_map(|finding| finding.place.object));
        }
        objects.extend(judgement.named.objects().iter().copied());
    }
    objects
}

/// What becomes of the appearances of an annotation that stays and that its page does not show.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in super::super) struct Unshown {
    /// The states whose streams hold no fault and stay.
    kept: BTreeSet<Name>,
    /// The states whose streams hold one, each as the report names it.
    pub(in super::super) lost: Vec<String>,
}

impl Unshown {
    /// The appearance streams of the annotation `id` that are kept for a state it does not show.
    pub(super) fn streams_kept(&self, document: &Document, id: ObjectId) -> Vec<Object> {
        let annotation = document.get(id);
        let appearance = annotation
            .as_dict()
            .map(|annotation| document.get_key(annotation, "AP"));
        let normal = appearance
            .as_ref()
            .and_then(Object::as_dict)
            .map(|appearance| document.get_key(appearance, "N"));
        let Some(Object::Dictionary(states)) = normal else {
            return Vec::new();
        };
        states
            .iter()
            .filter(|(state, _)| self.kept.contains(*state))
            .map(|(_, stream)| stream.clone())
            .collect()
    }

    /// Of the annotation `id`, whose states are judged by whether they reach one of `faults`; past
    /// `follows` states each is taken to.
    fn of(
        document: &Document,
        id: ObjectId,
        faults: &BTreeSet<ObjectId>,
        follows: &mut usize,
    ) -> Self {
        let mut unshown = Self::default();
        let annotation = document.get(id);
        let Some(annotation) = annotation.as_dict() else {
            return unshown;
        };
        let appearance = document.get_key(annotation, "AP");
        let normal = appearance
            .as_dict()
            .map(|appearance| document.get_key(appearance, "N"));
        let Some(Object::Dictionary(states)) = normal else {
            return unshown;
        };
        // A button may leave `/AS` out, and its page then shows the state its field's value names
        // (ISO 32000-2 section 12.7.5.2.3, ADR 9798): that one is in the picture.
        let shown = pdf_model::shown_state(document, annotation);
        for (state, stream) in states.iter() {
            if shown.as_ref() == Some(state) {
                continue;
            }
            *follows = follows.saturating_sub(1);
            if *follows > 0 && everything_from(document, vec![stream.clone()]).is_disjoint(faults) {
                unshown.kept.insert(state.clone());
            } else {
                unshown.lost.push(format!(
                    "/{} of the annotation at {} {}",
                    String::from_utf8_lossy(state.as_bytes()),
                    id.number,
                    id.generation
                ));
            }
        }
        unshown
    }
}

/// [`Unshown`] of each annotation of `taken`, for `faults`.
pub(in super::super) fn unshown(
    document: &Document,
    faults: &BTreeSet<ObjectId>,
    taken: impl Iterator<Item = ObjectId>,
) -> BTreeMap<ObjectId, Unshown> {
    let mut follows = MOST_FOLLOWED;
    taken
        .map(|id| (id, Unshown::of(document, id, faults, &mut follows)))
        .collect()
}

/// Whether the appearance of the annotation `id` reaches one of `faults`.
fn holds_one(document: &Document, id: ObjectId, faults: &BTreeSet<ObjectId>) -> bool {
    let mut alone = Dictionary::new();
    alone.insert(
        Name::new(&b"Annots"[..]),
        Object::Array(vec![Object::Reference(id)].into()),
    );
    let alone = page_with_annotations(document, &alone, |_| true);
    let streams = super::super::rewrite::appearance_streams(document, &alone);
    !everything_from(document, streams).is_disjoint(faults)
}

/// `taken`, with each of `staying` that was painted before one of them and overlaps it, and what
/// lies under those; `None` past `left` comparisons.
fn with_what_lies_under(
    document: &Document,
    staying: &[ObjectId],
    mut taken: BTreeSet<ObjectId>,
    left: &mut usize,
) -> Option<BTreeSet<ObjectId>> {
    let rects: Vec<(ObjectId, Option<[f32; 4]>)> = staying
        .iter()
        .map(|id| {
            let rect = document
                .get(*id)
                .as_dict()
                .and_then(|annotation| stated_rect(document, annotation))
                .map(normalise_rect);
            (*id, rect)
        })
        .collect();
    // From the last painted to the first, so that what lies under one taken on the way is asked
    // about in the same pass.
    for (place, (id, rect)) in rects.iter().enumerate().rev() {
        let Some(rect) = rect.filter(|_| taken.contains(id)) else {
            continue;
        };
        *left = left.checked_sub(place)?;
        for (under, other) in rects.iter().take(place) {
            if other.is_some_and(|other| overlaps(rect, other)) {
                taken.insert(*under);
            }
        }
    }
    Some(taken)
}

/// A form that draws nothing, for the appearance whose marks are in the picture.
pub(in super::super) fn draws_nothing() -> Object {
    let mut dict = Dictionary::new();
    let name = |word: &[u8]| Object::Name(Name::new(word));
    for (key, value) in [
        ("Type", name(b"XObject")),
        ("Subtype", name(b"Form")),
        (
            "BBox",
            Object::Array([0, 0, 1, 1].map(Object::Integer).to_vec().into()),
        ),
        ("Resources", Object::Dictionary(Dictionary::new())),
        ("Length", Object::Integer(0)),
    ] {
        dict.insert(Name::new(key.as_bytes()), value);
    }
    Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: Vec::new().into(),
        decryption_failed: false,
    }))
}

/// `appearance` (section 12.5.5, Table 170) with the stream of its normal appearance the one at
/// `nothing` and its other two gone. A subdictionary of states keeps its states, because ISO
/// 19005-2 section 6.3.3 asks one of a check box or a radio button, and the streams of those
/// `unshown` keeps.
pub(in super::super) fn emptied(
    document: &Document,
    appearance: &Dictionary,
    nothing: ObjectId,
    unshown: &Unshown,
) -> Dictionary {
    let nothing = Object::Reference(nothing);
    let normal = match document.get_key(appearance, "N") {
        Object::Dictionary(states) => {
            let mut emptied = Dictionary::new();
            for (state, stream) in states.iter() {
                let written = if unshown.kept.contains(state) {
                    stream
                } else {
                    &nothing
                };
                emptied.insert(state.clone(), written.clone());
            }
            Object::Dictionary(emptied)
        }
        _ => nothing,
    };
    let mut out = Dictionary::new();
    out.insert(Name::new(&b"N"[..]), normal);
    out
}
