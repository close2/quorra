//! Fuzzes the finding of what was changed after a signature (ADR 11103): the objects followed to
//! their pages, the marks and the words held against each other, and what no page shows.
//!
//! The signature is not asked whether it holds, because no mutated file's does: the version it
//! states is cut out and compared all the same, which is the work a hostile file with an honest
//! signature would ask for. `Baselines::of`, which does ask, is run beside it.
//!
//! Properties: no panic, no unbounded loop; a page held against itself has no place that differs;
//! every place has numbers for corners.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_difference::{Baselines, Budget, Changed, Page, Plan, look};
use pdf_model::Pages;
use pdf_signature::revision::Comparison;
use pdf_signature::signature;
use pdf_syntax::{Document, Limits};

/// What one question may cost here: enough for every seed, and few enough that a run is short.
const STEPS: u64 = 1 << 18;
const MOST_SIGNATURES: usize = 3;
const MOST_PAGES: usize = 2;

fn corners_are_numbers(page: &Page) {
    for place in &page.places {
        let (min, max) = (place.area.min, place.area.max);
        assert!(
            [min.x, min.y, max.x, max.y]
                .iter()
                .all(|corner| corner.is_finite()),
            "a place nobody can draw: {place:?}"
        );
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(document) = Document::open_with_limits(data.to_vec(), Limits::DEFAULT) else {
        return;
    };
    let budget = || Budget::new(STEPS, None);
    let baselines = Baselines::of(&document, &budget());
    for page in baselines.pages_to_look_at().into_iter().take(MOST_PAGES) {
        let _ = baselines.look(&document, page, &budget());
    }

    let pages = Pages::new(&document);
    for signature in signature::signatures(&document)
        .iter()
        .take(MOST_SIGNATURES)
    {
        let Ok(comparison) = Comparison::of(signature, &document) else {
            continue;
        };
        let signed = comparison.signed_revision();
        let plan = Plan::of(signed, &document, &Changed::since(&comparison), &budget());
        for pair in plan.to_look_at().iter().take(MOST_PAGES) {
            if let (Some(was), Some(is)) = (Pages::new(signed).get(pair.was), pages.get(pair.is)) {
                corners_are_numbers(&look((signed, &was), (&document, &is), &budget()));
            }
        }
    }

    if let Some(first) = pages.get(0) {
        let same = look((&document, &first), (&document, &first), &budget());
        assert!(
            same.places.is_empty(),
            "a page differs from itself: {:?}",
            same.places
        );
        if let Some(second) = pages.get(1) {
            corners_are_numbers(&look((&document, &first), (&document, &second), &budget()));
        }
    }
});
