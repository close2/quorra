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

use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::{Outcome, Report};
use pdf_model::Pages;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};

use super::super::prepare::stated_rect;
use super::super::preserve::{normalise_rect, overlaps};
use super::{page_with_annotations, reached_from};

/// How many pairs of annotations one document's are compared in (`CLAUDE.md` principle 3). Past it
/// the page's rows keep their refusal, as they did before any annotation was taken.
const MOST_OVERLAP_TESTS: usize = 1 << 24;

/// How many annotations of one document are followed to the objects their appearances reach.
const MOST_FOLLOWED: usize = 1 << 14;

/// Each page's (zero-based) annotations that stay and are to be drawn into its picture, for the
/// faults `input` found of `rows`. `removed` are the annotations the output does not keep.
pub(in super::super) fn with_a_fault(
    document: &Document,
    input: &Report,
    rows: &[&'static str],
    removed: &BTreeSet<ObjectId>,
) -> BTreeMap<usize, BTreeSet<ObjectId>> {
    let faults = faulty_objects(input, rows);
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
                follows > 0 && holds_one(document, *id, &faults)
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

/// Every object the failures of `rows` name.
fn faulty_objects(input: &Report, rows: &[&'static str]) -> BTreeSet<ObjectId> {
    let mut objects = BTreeSet::new();
    for judgement in input.failures().filter(|one| rows.contains(&one.id)) {
        if let Outcome::Failed { places, .. } = &judgement.outcome {
            objects.extend(places.iter().filter_map(|finding| finding.place.object));
        }
        objects.extend(judgement.named.objects().iter().copied());
    }
    objects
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
    !reached_from(document, streams).is_disjoint(faults)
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

/// `appearance` (section 12.5.5, Table 170) with every stream of its normal appearance the one at
/// `nothing` and its other two gone: a subdictionary of states keeps its states, because ISO
/// 19005-2 section 6.3.3 asks one of a check box or a radio button.
pub(in super::super) fn emptied(
    document: &Document,
    appearance: &Dictionary,
    nothing: ObjectId,
) -> Dictionary {
    let nothing = Object::Reference(nothing);
    let normal = match document.get_key(appearance, "N") {
        Object::Dictionary(states) => {
            let mut emptied = Dictionary::new();
            for (state, _) in states.iter() {
                emptied.insert(state.clone(), nothing.clone());
            }
            Object::Dictionary(emptied)
        }
        _ => nothing,
    };
    let mut out = Dictionary::new();
    out.insert(Name::new(&b"N"[..]), normal);
    out
}
