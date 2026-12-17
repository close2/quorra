//! What the template says about pages: where an object may be split and what it is kept with
//! (`keep`, XFA 3.3 pages 291–292 and 311–314), where it breaks to a new content area or page
//! (`breakBefore`, `breakAfter` and the deprecated `break`, pages 269–270, 360–363 and 632–636),
//! the leaders and trailers it lays down around a break, its content or an overflow (`bookend`
//! and `overflow`, pages 314–326, 625 and 791), and how a page set chooses its pages
//! (`relation`, `pagePosition`, `oddOrEven` and `blankOrNotBlank`, pages 295–310). The layout
//! processor ([`crate::layout`]) reads it.

use crate::xml::{Element, Tree};

/// A `keep`'s `intact`, `next` or `previous` value (pages 291 and 311–312).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Keeping {
    /// `none`: free to split, or not kept with its neighbour.
    #[default]
    None,
    /// `contentArea`: within one content area.
    ContentArea,
    /// `pageArea`: within one page.
    PageArea,
}

impl Keeping {
    fn of(value: Option<&str>) -> Option<Self> {
        match value.map(str::trim)? {
            "none" => Some(Self::None),
            "contentArea" => Some(Self::ContentArea),
            "pageArea" => Some(Self::PageArea),
            _ => None,
        }
    }
}

/// A `keep` element (pages 291–292 and 311–312).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Keep {
    /// Its `intact` where it states one: page 292's default depends on the object's context,
    /// which the layout knows and the template does not.
    pub intact: Option<Keeping>,
    /// Its `next`, `none` where absent (page 312).
    pub next: Keeping,
    /// Its `previous`, `none` where absent (page 312).
    pub previous: Keeping,
}

impl Keep {
    /// Reads the `keep` child of the element at `at`, where it has one.
    pub(crate) fn read(tree: &Tree, at: usize) -> Self {
        tree.child(at, "keep")
            .and_then(|keep| tree.get(keep))
            .map_or_else(Self::default, |keep| Self {
                intact: Keeping::of(keep.attribute("intact")),
                // not a repair: page 312, `next` and `previous` are `none` where absent.
                next: Keeping::of(keep.attribute("next")).unwrap_or_default(),
                previous: Keeping::of(keep.attribute("previous")).unwrap_or_default(),
            })
    }
}

/// A break's `targetType` (page 635), or the deprecated `break` element's `before` or `after`
/// (page 632).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakTo {
    /// The next content area, or the one the target names.
    ContentArea,
    /// A new page, or the page area the target names.
    PageArea,
    /// The next page whose number is even (page 270).
    PageEven,
    /// The next page whose number is odd (page 270).
    PageOdd,
}

/// A break before or after an object (pages 269–270 and 360–363).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Break {
    /// Where it goes.
    pub to: BreakTo,
    /// Its `target`, where it states a non-blank one: `#` and an XML ID, or a SOM expression.
    pub target: Option<String>,
    /// Its `startNew` (page 634).
    pub start_new: bool,
    /// Its `leader`, where it states a non-blank one: laid down before the transition (page 315).
    pub leader: Option<String>,
    /// Its `trailer`, where it states a non-blank one: laid down after it (page 315).
    pub trailer: Option<String>,
    /// Whether it holds a non-blank script, which decides at layout time whether it is taken
    /// (page 363).
    pub scripted: bool,
}

impl Break {
    /// A break of `to` (a `targetType`, `before` or `after` value), `None` for `auto` (page 632:
    /// no transition is forced) and for a value the grammar does not list.
    fn of(to: Option<&str>) -> Option<BreakTo> {
        match to.map(str::trim)? {
            "contentArea" => Some(BreakTo::ContentArea),
            "pageArea" => Some(BreakTo::PageArea),
            "pageEven" => Some(BreakTo::PageEven),
            "pageOdd" => Some(BreakTo::PageOdd),
            _ => None,
        }
    }

    /// Reads the `breakBefore` or `breakAfter` element `element` at `at` (page 635).
    fn read(tree: &Tree, at: usize, element: &Element) -> Option<Self> {
        Some(Self {
            to: Self::of(element.attribute("targetType"))?,
            target: stated(element, "target"),
            start_new: element.attribute("startNew").map(str::trim) == Some("1"),
            leader: stated(element, "leader"),
            trailer: stated(element, "trailer"),
            scripted: tree
                .child(at, "script")
                .and_then(|script| tree.get(script))
                .is_some_and(|script| !script.text.trim().is_empty()),
        })
    }
}

/// A page set's `relation`, its pagination strategy (pages 295 and 302).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pagination {
    /// `orderedOccurrence`, the default: page areas in document order, by their `occur`.
    #[default]
    Ordered,
    /// `simplexPaginated`: page areas by their qualifications, every page a front surface.
    Simplex,
    /// `duplexPaginated`: page areas by their qualifications, odd and even surfaces alternating.
    Duplex,
}

/// A page area's `pagePosition` (page 302).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PagePosition {
    /// `any`, the default.
    #[default]
    Any,
    /// `first`.
    First,
    /// `last`.
    Last,
    /// `rest`.
    Rest,
    /// `only`.
    Only,
}

/// A page area's `oddOrEven` (page 303).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Parity {
    /// `any`, the default.
    #[default]
    Any,
    /// `odd`: a front surface.
    Odd,
    /// `even`: a back surface.
    Even,
}

/// A page area's `blankOrNotBlank` (page 303).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Blank {
    /// `any`, the default.
    #[default]
    Any,
    /// `blank`: only a page put in to satisfy a break to an odd or even page.
    Blank,
    /// `notBlank`: only a page that holds content or satisfies a minimum occurrence.
    NotBlank,
}

/// What a container says about pages: its `id`, its `keep`, its breaks, whether it names a
/// leader or trailer, and for a page set or page area its strategy and qualifications.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Paging {
    /// Its `id`, which a break's `#` target names (page 360).
    pub id: Option<String>,
    /// Its `keep`.
    pub keep: Keep,
    /// Its `breakBefore`, or its `break`'s `before`, where one forces a transition.
    pub before: Option<Break>,
    /// Its `breakAfter`, or its `break`'s `after`, where one forces a transition.
    pub after: Option<Break>,
    /// Its `bookend`'s leader and trailer (pages 317–318 and 625).
    pub bookend: Leaders,
    /// Its `overflow`'s leader and trailer lists (pages 318–325 and 791).
    pub overflow: Leaders,
    /// Its `overflow`'s `target`, where it states a non-blank one: the content area or page area
    /// that becomes the next layout container when it overflows (pages 366 and 791), by `#` and
    /// an XML ID or by a SOM expression.
    pub overflow_target: Option<String>,
    /// A page set's `relation` (page 295).
    pub pagination: Pagination,
    /// A page area's `pagePosition` (page 302).
    pub position: PagePosition,
    /// A page area's `oddOrEven` (page 303).
    pub parity: Parity,
    /// A page area's `blankOrNotBlank` (page 303).
    pub blank: Blank,
}

impl Paging {
    /// Reads what the element `element` at `at` says about pages.
    pub(crate) fn read(tree: &Tree, at: usize, element: &Element) -> Self {
        let mut paging = Self {
            id: stated(element, "id"),
            keep: Keep::read(tree, at),
            pagination: match element.attribute("relation").map(str::trim) {
                Some("simplexPaginated") => Pagination::Simplex,
                Some("duplexPaginated") => Pagination::Duplex,
                _ => Pagination::Ordered,
            },
            position: match element.attribute("pagePosition").map(str::trim) {
                Some("first") => PagePosition::First,
                Some("last") => PagePosition::Last,
                Some("rest") => PagePosition::Rest,
                Some("only") => PagePosition::Only,
                _ => PagePosition::Any,
            },
            parity: match element.attribute("oddOrEven").map(str::trim) {
                Some("odd") => Parity::Odd,
                Some("even") => Parity::Even,
                _ => Parity::Any,
            },
            blank: match element.attribute("blankOrNotBlank").map(str::trim) {
                Some("blank") => Blank::Blank,
                Some("notBlank") => Blank::NotBlank,
                _ => Blank::Any,
            },
            ..Self::default()
        };
        let Some(own) = tree.get(at) else {
            return paging;
        };
        for &child in &own.children {
            let Some(property) = tree.get(child) else {
                continue;
            };
            match property.local.as_str() {
                "breakBefore" => paging.before = Break::read(tree, child, property),
                "breakAfter" => paging.after = Break::read(tree, child, property),
                // Page 632: the deprecated `break` says both in attributes, its targets only
                // XML IDs, and its leaders and trailers beside them.
                "break" => {
                    let side = |to: &str, target: &str| {
                        Break::of(property.attribute(to)).map(|to| Break {
                            to,
                            target: stated(property, target),
                            start_new: property.attribute("startNew").map(str::trim) == Some("1"),
                            leader: None,
                            trailer: None,
                            scripted: false,
                        })
                    };
                    paging.before = paging
                        .before
                        .take()
                        .or_else(|| side("before", "beforeTarget"));
                    paging.after = paging.after.take().or_else(|| side("after", "afterTarget"));
                    // Pages 625 and 791: `bookend` and `overflow` replace these attributes, so
                    // an element of the new form, read in either order, is not overridden.
                    paging.bookend.fill(
                        asserted(property, "bookendLeader"),
                        asserted(property, "bookendTrailer"),
                    );
                    paging.overflow.fill(
                        asserted(property, "overflowLeader"),
                        asserted(property, "overflowTrailer"),
                    );
                    paging.overflow_target = paging
                        .overflow_target
                        .take()
                        .or_else(|| stated(property, "overflowTarget"));
                }
                "bookend" => {
                    paging.bookend = Leaders::default();
                    paging
                        .bookend
                        .fill(asserted(property, "leader"), asserted(property, "trailer"));
                }
                "overflow" => {
                    paging.overflow = Leaders::default();
                    paging
                        .overflow
                        .fill(asserted(property, "leader"), asserted(property, "trailer"));
                    paging.overflow_target = stated(property, "target");
                }
                _ => {}
            }
        }
        paging
    }
}

/// A `bookend`'s or an `overflow`'s leader and trailer, each as the template asserts it: `None`
/// where it is not stated, which an overflow leader or trailer inherits (page 325), and a blank
/// value where it is stated empty, which lays nothing down and stops that inheritance (pages 325
/// and 791). An overflow's value is a list of targets separated by spaces (page 322).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Leaders {
    /// The leader, laid down first.
    pub leader: Option<String>,
    /// The trailer, laid down last.
    pub trailer: Option<String>,
}

impl Leaders {
    /// Takes `leader` and `trailer` where this states neither already.
    fn fill(&mut self, leader: Option<String>, trailer: Option<String>) {
        if self.leader.is_none() {
            self.leader = leader;
        }
        if self.trailer.is_none() {
            self.trailer = trailer;
        }
    }
}

/// An attribute's value, trimmed, wherever it is stated, blank or not.
fn asserted(element: &Element, name: &str) -> Option<String> {
    element.attribute(name).map(|value| value.trim().to_owned())
}

/// An attribute's value where it states a non-blank one.
fn stated(element: &Element, name: &str) -> Option<String> {
    element
        .attribute(name)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}
