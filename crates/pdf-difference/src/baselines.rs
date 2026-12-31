//! What every signature that holds says of the document at hand (ADR 11104).
//!
//! Anna signs 100 euro, somebody makes it 900, and Jonas signs. Both signatures hold, and since the
//! last one nothing changed. So the last is not the only one asked: every version somebody signed is
//! held against the present one, and a place says which of them it differs from.

use std::collections::BTreeSet;

use pdf_model::{Page as SourcePage, Pages};
use pdf_signature::revision::{Comparison, NotComparable};
use pdf_signature::signature::{
    Authenticity, Integrity, Modification, Signature, certification, earlier_signatures,
    every_signature, every_usage_rights_signature, permissions,
};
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
    /// Which signature: its place in [`every_signature`]'s order, in which a window counts them too.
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

    /// Which later changes the signer said may be made, where they said so and thereby certified the
    /// document (ISO 32000-2 §12.8.2.2).
    #[must_use]
    pub fn allows(&self) -> Option<Modification> {
        certification(self.signed(), self.stated())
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

impl Since {
    /// Of what `differs_from` these versions, ascending, of `many`.
    pub(crate) fn after(differs_from: &[usize], many: usize) -> Self {
        let next = differs_from.last().map_or(0, |last| last.saturating_add(1));
        if next < many {
            Self::Before(next)
        } else {
            Self::TheLast
        }
    }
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
    /// The pictures that are made of other samples and in which no difference was found
    /// ([`Page::stored_again`]), each with the versions that have the other samples, by their places in
    /// [`Baselines::versions`], ascending, as in what follows.
    pub stored_again: Vec<(pdf_render::Rect, Vec<usize>)>,
    /// The versions in which the page itself is drawn from other objects, what lies over it left out.
    /// Where there is no place then, the page was written anew and looks the same.
    pub written_anew: Vec<usize>,
    /// The versions that show another part of the sheet, or have it turned or of another size
    /// ([`Page::reshaped`]).
    pub reshaped: Vec<usize>,
}

impl Baselines {
    /// Reads the signatures of `document` and follows what changed since each.
    ///
    /// **An unknown signer's signature is a baseline**: what was signed is known, only not by whom
    /// (ADR 11104, point 7). A document time stamp is not one: nobody signed by it, and it stands
    /// for no version a person agreed to (ISO 32000-2 §12.8.5). Nor is a usage rights signature, which
    /// a program makes to switch on features and nobody signs a text with (§12.8.2.3). One that a
    /// later save took out of the document is one: what was signed is still in the file.
    #[must_use]
    pub fn of(document: &Document, budget: &Budget) -> Self {
        let earlier = earlier_signatures(document);
        let rights = every_usage_rights_signature(&earlier, document);
        let every = every_signature(&permissions(document), &rights, &earlier, document);
        let grants_rights = |signature: &Signature| {
            rights
                .iter()
                .any(|rights| rights.is_the_same_signature_as(signature))
        };
        let mut found: Vec<(usize, Signature)> = every
            .into_iter()
            .enumerate()
            .filter(|(_, signature)| !(signature.timestamp || grants_rights(signature)))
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

    /// The signatures that are none, by their places in [`every_signature`]'s order, each with why.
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
            if page.reshaped {
                seen.reshaped.push(version);
            }
            if is_written_anew(baseline, (document, &now), &then, budget) {
                seen.written_anew.push(version);
            }
            for &area in &page.stored_again {
                let held = seen.stored_again.iter_mut().find(|(held, _)| *held == area);
                match held {
                    Some((_, versions)) => versions.push(version),
                    None => seen.stored_again.push((area, vec![version])),
                }
            }
            for place in &page.places {
                let held = found.iter_mut().find(|held| {
                    !held.differs_from.contains(&version) && are_one(&held.place, place)
                });
                match held {
                    Some(held) => {
                        held.differs_from.push(version);
                        held.place.was_signed_in(place);
                    }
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
            held.since = Since::after(&held.differs_from, self.versions.len());
        }
        seen
    }
}

/// Whether what a page itself is drawn from changed since `baseline`, its annotations left out. Where
/// the budget ends first it is said to have.
fn is_written_anew(
    baseline: &Baseline,
    (document, now): (&Document, &SourcePage),
    then: &SourcePage,
    budget: &Budget,
) -> bool {
    let own = |page: &SourcePage| {
        let of_the_page = ["Contents", "Group", "OutputIntents"]
            .map(|key| page.dict.get(key).cloned().unwrap_or(Object::Null));
        let resources = Object::Dictionary((*page.resources).clone());
        Object::Array(of_the_page.into_iter().chain([resources]).collect())
    };
    let (was, is) = (own(then), own(now));
    let touched = |document: &Document, value: &Object| {
        let changed = baseline.changed.objects();
        let pages = baseline.plan.pages_were();
        !met_from(document, value, changed, pages, budget, &mut |_| {}).is_empty()
    };
    was != is || touched(document, &is) || touched(baseline.signed(), &was) || budget.is_spent()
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
