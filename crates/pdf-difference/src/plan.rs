//! What the objects say: which pages have to be looked at, and what changed that no page shows.

use std::collections::BTreeSet;

use pdf_model::{Page, Pages};
use pdf_signature::revision::{Comparison, Kind};
use pdf_syntax::{Document, Object, ObjectId};

use crate::budget::Budget;
use crate::elsewhere::{self, Elsewhere, Ledger, Versions};
use crate::pages::{Matched, Pair};
use crate::reach::{Reach, Wide};

/// The objects two versions of one file disagree about.
///
/// By number, because ISO 32000-2 §7.5.6 leaves an object its number through every update. Two
/// documents that are not versions of one file have no such numbers in common, and are compared
/// page by page with [`crate::look()`].
#[derive(Debug, Clone, Default)]
pub struct Changed {
    objects: BTreeSet<u32>,
    /// Those of them that are the writing of an update or the making of a signature, and are
    /// nothing a person is told of beside what a page shows.
    quiet: BTreeSet<u32>,
}

impl Changed {
    /// The objects that changed since the revision `comparison` was made for.
    #[must_use]
    pub fn since(comparison: &Comparison) -> Self {
        let kinds = comparison.changed_objects();
        Self {
            objects: kinds.keys().copied().collect(),
            quiet: kinds
                .iter()
                .filter(|&(_, &kind)| is_quiet(kind))
                .map(|(&number, _)| number)
                .collect(),
        }
    }

    /// The numbers of the objects.
    #[must_use]
    pub fn objects(&self) -> &BTreeSet<u32> {
        &self.objects
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }
}

/// Whether an object of `kind` belongs to how a later signature or an update is written, which is
/// what signing one after another is (ADR 11104, point 5). What such an object *shows* is looked at
/// all the same: a signature's box may lie over the price.
fn is_quiet(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::CrossReferenceStream
            | Kind::ObjectStream
            | Kind::Signing
            | Kind::SignatureFlags
            | Kind::UnsignedSignatureField
            | Kind::ValidationMaterial
            | Kind::ExtensionDeclared
            | Kind::ModificationDate
    )
}

/// What the objects of two versions say, before any page is looked at.
#[derive(Debug, Clone)]
pub struct Plan {
    matched: Matched,
    to_look_at: Vec<Pair>,
    elsewhere: Vec<Elsewhere>,
    /// The earlier version's pages, where a walk from one of them stops.
    pages_were: BTreeSet<ObjectId>,
    complete: bool,
}

impl Plan {
    /// Follows `changed` through both versions.
    ///
    /// Where nothing changed neither is read. The page tree of both is, otherwise, and what the
    /// pages are drawn from is followed within `budget`; where that ends first, every page is to be
    /// looked at, since any may be the one.
    #[must_use]
    pub fn of(was: &Document, is: &Document, changed: &Changed, budget: &Budget) -> Self {
        if changed.is_empty() && was.trailer().get("Root") == is.trailer().get("Root") {
            let pages = Pages::new(is).len();
            return Self {
                matched: Matched {
                    both: (0..pages).map(|at| Pair { was: at, is: at }).collect(),
                    ..Matched::default()
                },
                to_look_at: Vec::new(),
                elsewhere: Vec::new(),
                pages_were: BTreeSet::new(),
                complete: true,
            };
        }
        let pages_was = Pages::new(was).every();
        let pages_is = Pages::new(is).every();
        let ids = |pages: &[Option<Page>]| -> Vec<Option<ObjectId>> {
            pages
                .iter()
                .map(|page| page.as_ref().and_then(|page| page.id))
                .collect()
        };
        let matched = Matched::by_object(&ids(&pages_was), &ids(&pages_is));

        let mut ledger = Ledger::new(
            Versions { was, is },
            changed.objects(),
            pages_was
                .iter()
                .chain(&pages_is)
                .flatten()
                .filter_map(|page| page.id)
                .collect(),
            budget,
        );
        let wide = Wide {
            layers: ledger.layers_changed(),
            form: ledger.form_defaults_changed(),
        };
        let before = Reach::of(was, &pages_was, changed.objects(), wide, budget);
        let after = Reach::of(is, &pages_is, changed.objects(), wide, budget);

        let same_shape = |pair: &Pair| match (page(&pages_was, pair.was), page(&pages_is, pair.is))
        {
            (Some(a), Some(b)) => geometry(a) == geometry(b),
            (a, b) => a.is_none() && b.is_none(),
        };
        let followed = before.complete && after.complete;
        let to_look_at = matched
            .both
            .iter()
            .copied()
            .filter(|pair| {
                !followed
                    || before.pages.contains(&pair.was)
                    || after.pages.contains(&pair.is)
                    || !same_shape(pair)
            })
            .collect();

        elsewhere::collect(
            &mut ledger,
            &elsewhere::Pages {
                was: &pages_was,
                is: &pages_is,
                before: &before,
                after: &after,
                matched: &matched,
            },
            &changed.quiet,
        );
        Self {
            matched,
            to_look_at,
            pages_were: ids(&pages_was).into_iter().flatten().collect(),
            complete: followed && !budget.is_spent(),
            elsewhere: ledger.into_found(),
        }
    }

    /// The pages of both versions, matched.
    #[must_use]
    pub fn pages(&self) -> &Matched {
        &self.matched
    }

    /// The pages both have that a changed object can be seen on, in the later version's order. A
    /// page that is not among them is the same.
    #[must_use]
    pub fn to_look_at(&self) -> &[Pair] {
        &self.to_look_at
    }

    /// What changed that no page shows.
    #[must_use]
    pub fn elsewhere(&self) -> &[Elsewhere] {
        &self.elsewhere
    }

    pub(crate) fn pages_were(&self) -> &BTreeSet<ObjectId> {
        &self.pages_were
    }

    /// Whether everything was followed. Where it was not, [`Self::elsewhere`] is *at least* what
    /// changed.
    #[must_use]
    pub fn complete(&self) -> bool {
        self.complete
    }
}

fn page(pages: &[Option<Page>], at: usize) -> Option<&Page> {
    pages.get(at).and_then(Option::as_ref)
}

/// What decides which part of a page is shown and how large, as the page tree gives it.
pub(crate) fn geometry(page: &Page) -> ([f32; 4], [f32; 4], u16, f32) {
    (page.display_box, page.clip_box, page.rotate, page.user_unit)
}

/// Every number of `objects` a walk from `value` meets, pages and what hangs on them left out.
pub(crate) fn met_from(
    document: &Document,
    value: &Object,
    objects: &BTreeSet<u32>,
    pages: &BTreeSet<ObjectId>,
    budget: &Budget,
    each: &mut dyn FnMut(&Object),
) -> BTreeSet<u32> {
    let mut met = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut waiting = vec![(value.clone(), usize::from(u8::MAX))];
    while let Some((value, depth)) = waiting.pop() {
        if !budget.step() {
            break;
        }
        let depth = depth.saturating_sub(1);
        match &value {
            Object::Reference(id) => {
                if pages.contains(id) || !seen.insert(id.number) {
                    continue;
                }
                if objects.contains(&id.number) {
                    met.insert(id.number);
                }
                waiting.push((document.get(*id), usize::from(u8::MAX)));
            }
            _ if depth == 0 => {}
            Object::Array(values) => {
                waiting.extend(values.iter().map(|value| (value.clone(), depth)));
            }
            Object::Dictionary(dict) => {
                each(&value);
                waiting.extend(dict.iter().map(|(_, value)| (value.clone(), depth)));
            }
            Object::Stream(stream) => {
                each(&value);
                waiting.extend(stream.dict.iter().map(|(_, value)| (value.clone(), depth)));
            }
            _ => {}
        }
    }
    met
}
