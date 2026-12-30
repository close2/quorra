//! What every signature that holds says of the document at hand (ADR 11104).
//!
//! Anna signs 100 euro, somebody makes it 900, and Jonas signs. Both signatures hold, and since the
//! last one nothing changed. So the last is not the only one asked: every version somebody signed is
//! held against the present one, and a place says which of them it differs from.

use std::collections::BTreeSet;

use pdf_model::{Page as SourcePage, Pages};
use pdf_signature::revision::{Comparison, NotComparable};
use pdf_signature::signature::{Authenticity, Integrity, Signature, signatures};
use pdf_syntax::{Document, Object};

use crate::budget::Budget;
use crate::look::{Page, look};
use crate::place::{On, Place, overlap};
use crate::plan::{Changed, Plan, geometry, met_from};

/// Why a signature is no baseline.
#[derive(Debug)]
#[non_exhaustive]
pub enum NoBaseline {
    /// Its digest does not fit the bytes, or cannot be compared with them.
    ///
    /// Both versions would be cut from the altered bytes and agree about them, so a comparison
    /// would say *no difference* of a document that was falsified (ADR 11104, point 6).
    TheBytesDoNotFit(Integrity),
    /// The digest fits and the signature over it does not hold, or cannot be calculated here.
    TheSignatureDoesNotHold,
    /// The version it signed cannot be put beside the present one.
    NotComparable(NotComparable),
}

/// One version somebody signed, held against the present one.
#[derive(Debug)]
pub struct Baseline {
    /// Which signature: its place in [`signatures`]' order.
    pub signature: usize,
    comparison: Comparison,
    changed: Changed,
    plan: Plan,
}

impl Baseline {
    /// The signature as the version it signed states it.
    #[must_use]
    pub fn stated(&self) -> &Signature {
        self.comparison.stated()
    }

    /// The two versions' objects held against each other.
    #[must_use]
    pub fn comparison(&self) -> &Comparison {
        &self.comparison
    }

    /// The version that was signed.
    #[must_use]
    pub fn signed(&self) -> &Document {
        self.comparison.signed_revision()
    }

    /// What the objects say: the pages added, taken out and to be looked at, and what no page
    /// shows.
    #[must_use]
    pub fn plan(&self) -> &Plan {
        &self.plan
    }
}

/// When a place was changed, by the signatures it lies between. It never says who changed it: the
/// file does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Since {
    /// After the last signature there is that holds.
    TheLast,
    /// Before this one was made, by its place in [`Baselines::versions`]: it covers the present
    /// text.
    Before(usize),
}

/// A place, and the versions it differs from.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// The place, as the earliest of [`Self::differs_from`] has it.
    pub place: Place,
    /// The versions that are different there, by their places in [`Baselines::versions`],
    /// ascending.
    pub differs_from: Vec<usize>,
    /// The first signature after the last of those, which signed what is there now.
    pub since: Since,
}

/// Every version of a document that somebody signed and whose signature holds, in the order they
/// were signed.
#[derive(Debug)]
pub struct Baselines {
    versions: Vec<Baseline>,
    left_out: Vec<(usize, NoBaseline)>,
}

/// What a page of the present document shows otherwise than the versions somebody signed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seen {
    /// Where, and against which versions.
    pub places: Vec<Found>,
    /// Whether against any of them [`Page::undrawn`] is set.
    pub undrawn: bool,
    /// The pictures any of them has in other samples and with no difference found
    /// ([`Page::stored_again`]).
    pub stored_again: Vec<pdf_render::Rect>,
}

impl Baselines {
    /// Reads the signatures of `document` and follows what changed since each.
    ///
    /// **An unknown signer's signature is a baseline**: what was signed is known, only not by whom
    /// (ADR 11104, point 7). A document time stamp is not one: nobody signed by it, and it stands
    /// for no version a person agreed to (ISO 32000-2 §12.8.5).
    #[must_use]
    pub fn of(document: &Document, budget: &Budget) -> Self {
        let mut found: Vec<(usize, Signature)> = signatures(document)
            .into_iter()
            .enumerate()
            .filter(|(_, signature)| !signature.timestamp)
            .collect();
        found.sort_by_key(|(_, signature)| {
            signature
                .byte_range
                .last()
                .map(|&(start, size)| start.saturating_add(size))
        });
        let mut baselines = Self {
            versions: Vec::new(),
            left_out: Vec::new(),
        };
        for (at, signature) in found {
            match baseline(document, at, &signature, budget) {
                Ok(version) => baselines.versions.push(version),
                Err(why) => baselines.left_out.push((at, why)),
            }
        }
        baselines
    }

    /// The versions, the earliest signed first.
    #[must_use]
    pub fn versions(&self) -> &[Baseline] {
        &self.versions
    }

    /// The signatures that are none, by their places in [`signatures`]' order, each with why.
    #[must_use]
    pub fn left_out(&self) -> &[(usize, NoBaseline)] {
        &self.left_out
    }

    /// The pages of the present document that differ from any version by what they are drawn from,
    /// ascending. Whoever shows them looks at those in view first.
    #[must_use]
    pub fn pages_to_look_at(&self) -> Vec<usize> {
        let mut pages: Vec<usize> = self
            .versions
            .iter()
            .flat_map(|version| version.plan.to_look_at())
            .map(|pair| pair.is)
            .collect();
        pages.sort_unstable();
        pages.dedup();
        pages
    }

    /// Looks at page `at` of `document`, the one these were made of, against every version that may
    /// differ there.
    ///
    /// Two versions whose page is drawn from equal objects are looked at once. Where nothing is
    /// found and [`Seen::undrawn`] is not set, the page looks as every signer saw it.
    #[must_use]
    pub fn look(&self, document: &Document, at: usize, budget: &Budget) -> Seen {
        let mut seen = Seen::default();
        let Some(now) = Pages::new(document).get(at) else {
            seen.undrawn = true;
            return seen;
        };
        let mut looked: Vec<(&Baseline, SourcePage, Page)> = Vec::new();
        let found = &mut seen.places;
        for (version, baseline) in self.versions.iter().enumerate() {
            let Some(pair) = baseline.plan.to_look_at().iter().find(|pair| pair.is == at) else {
                continue;
            };
            let Some(then) = Pages::new(baseline.signed()).get(pair.was) else {
                seen.undrawn = true;
                continue;
            };
            let shared = looked
                .iter()
                .find(|(other, page, _)| are_drawn_alike((other, page), (baseline, &then), budget));
            let page = match shared {
                Some((_, _, page)) => page.clone(),
                None => look((baseline.signed(), &then), (document, &now), budget),
            };
            seen.undrawn |= page.undrawn;
            for &area in &page.stored_again {
                if !seen.stored_again.contains(&area) {
                    seen.stored_again.push(area);
                }
            }
            for place in &page.places {
                let held = found.iter_mut().find(|held| {
                    !held.differs_from.contains(&version) && are_one(&held.place, place)
                });
                match held {
                    Some(held) => held.differs_from.push(version),
                    None => found.push(Found {
                        place: place.clone(),
                        differs_from: vec![version],
                        since: Since::TheLast,
                    }),
                }
            }
            looked.push((baseline, then, page));
        }
        for held in found {
            let after = held
                .differs_from
                .last()
                .map_or(0, |last| last.saturating_add(1));
            if after < self.versions.len() {
                held.since = Since::Before(after);
            }
        }
        seen
    }
}

/// Whether a place found against two versions is one place of the present page.
fn are_one(a: &Place, b: &Place) -> bool {
    let same_owner = match (&a.on, &b.on) {
        (On::ThePage, On::ThePage) => true,
        (On::AnAnnotation { object: a, .. }, On::AnAnnotation { object: b, .. }) => a == b,
        _ => false,
    };
    same_owner && overlap(a.area, b.area)
}

fn baseline(
    document: &Document,
    at: usize,
    signature: &Signature,
    budget: &Budget,
) -> Result<Baseline, NoBaseline> {
    let integrity = signature.integrity(document.bytes());
    if !matches!(
        integrity,
        Integrity::Unchanged { .. } | Integrity::UnderTheSignersKey
    ) {
        return Err(NoBaseline::TheBytesDoNotFit(integrity));
    }
    if !matches!(
        signature.authenticity(document.bytes()),
        Authenticity::Verified { .. }
    ) {
        return Err(NoBaseline::TheSignatureDoesNotHold);
    }
    let comparison = Comparison::of(signature, document).map_err(NoBaseline::NotComparable)?;
    let changed = Changed::since(&comparison);
    let plan = Plan::of(comparison.signed_revision(), document, &changed, budget);
    Ok(Baseline {
        signature: at,
        comparison,
        changed,
        plan,
    })
}

/// Whether a page of two signed versions is drawn from equal objects, so that what the one differs
/// in from the present page the other does too.
///
/// More is followed than decides how the page looks, which can only find two alike less often.
fn are_drawn_alike(
    a: (&Baseline, &SourcePage),
    b: (&Baseline, &SourcePage),
    budget: &Budget,
) -> bool {
    let (earlier, later) = (a.0.signed(), b.0.signed());
    let changed: BTreeSet<u32> =
        a.0.changed
            .objects()
            .union(b.0.changed.objects())
            .copied()
            .collect();
    let reached = |(baseline, page): (&Baseline, &SourcePage)| {
        let document = baseline.signed();
        let mut dict = page.dict.clone();
        dict.remove("Parent");
        let form = document
            .catalog()
            .ok()
            .and_then(|catalog| document.get_key(&catalog, "AcroForm").as_dict().cloned())
            .unwrap_or_default();
        let roots = Object::Array(std::sync::Arc::from([
            Object::Dictionary(dict),
            Object::Dictionary((*page.resources).clone()),
            layers(document),
            form.get("DR").cloned().unwrap_or(Object::Null),
        ]));
        let pages = baseline.plan.pages_were();
        met_from(document, &roots, &changed, pages, budget, &mut |_| {})
    };
    a.1.dict == b.1.dict
        && a.1.resources == b.1.resources
        && geometry(a.1) == geometry(b.1)
        && layers(earlier) == layers(later)
        && {
            let (one, other) = (reached(a), reached(b));
            one == other
                && !budget.is_spent()
                && one.iter().all(|&number| {
                    earlier.get(earlier.defined_id(number)) == later.get(later.defined_id(number))
                })
        }
}

fn layers(document: &Document) -> Object {
    document
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get("OCProperties").cloned())
        .unwrap_or(Object::Null)
}
