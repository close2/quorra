//! Pagination: a flowing root subform poured into content areas and pages (XFA 3.3 pages
//! 288–326, ADRs 7613 and 7637).
//!
//! The root subform is laid out once, into a *galley* as tall as its content, by the rules the
//! rest of this module places a page with. Page 280 places a flowed member below the one before,
//! so moving the rest of a flow to the next content area moves every later member by the same
//! distance; pagination is therefore a choice of *cuts*, heights in the galley, each the top of
//! what the next content area holds. A cut is where every object it crosses may split (pages
//! 290–294): between the lines of text (page 291), leaving a paragraph's `orphans` above and its
//! `widows` below (pages 67, 801 and 803), never through a barcode, a figure, an image, a
//! widget or rotated text (page 291), never within a top or bottom margin (page 291), nowhere in
//! an object kept intact (page 292), and inside a container only where every member it crosses
//! agrees — page 294's consensus, the cut creeping upward until none objects. An object that
//! cannot split at the bottom of a content area is moved whole to the next one, which is the cut
//! at its top (page 290); a table's row is such an object unless it says otherwise (page 291),
//! and a table is cut between its rows like a `tb` flow. Two siblings that adhere (pages 311–314)
//! cannot be cut apart, so the cut creeps into the first of them; a subform set has no node of its
//! own, so the subforms it holds are siblings of those beside it, as page 357 has them.
//!
//! The content areas are taken in document order within a page area (page 294), then pages by
//! the page set's strategy (pages 295–310): `orderedOccurrence` by each page area's and the page
//! set's `occur` (pages 296–302), `simplexPaginated` and `duplexPaginated` by each page area's
//! `pagePosition`, `oddOrEven` and `blankOrNotBlank` (pages 302–308). A page set nested in an
//! ordered one is a member of it, entered for each of its own occurrences and left for its
//! parent's next member when they are spent (pages 309–310); one nested in a qualified one is
//! entered only by a break, which terminates the page set it leaves (pages 310–311). Breaks
//! (pages 269–270 and 360–363) are cuts made where the subform that states them begins or ends;
//! a subform that overflows goes on in the content area or page area its overflow's `target`
//! names, where it names one (pages 366 and 791, ADR 8230). A target names its layout container
//! by `#` and an XML ID or by a SOM expression, evaluated in the context of the object that
//! states it at the moment the break or the cut is taken (page 360, ADR 8253): in the template
//! where it answers, over the Form DOM's instances where an index counts them (ADR 8261).
//!
//! Leaders and trailers (pages 314–326) sit at the edges of the galley's stretches. A break's
//! leader ends the stretch before it and its trailer begins the next (page 315); an overflow's
//! trailer ends the stretch a cut through a subform closes, with its height reserved before the
//! cut is chosen, and its leader begins the next (pages 318–320); a bookend's are the subform's
//! own first and last content, laid out in the galley (pages 317–318). Each is laid down at the
//! left of the subform it belongs to, which grows to hold it.
//!
//! **The pour makes progress** (ADR 9543). Page 295 refuses "to allow content overflow to result
//! in leaving both the current and next content areas empty", so that the processor does not run
//! away "churning out page after page of boilerplate with no content"; page 298 forbids a page
//! set or a page area of pure boilerplate to repeat without limit for the same reason. So every
//! page laid down either takes some of the galley, or is asked for by a count that ends — a break,
//! a minimum, an occurrence limit. The pour leaves a content area empty only for one that takes
//! something, asked by the very cut the pour will make there; a page set with no content area in
//! it is entered once; and a count is laid down within the layout's node budget, whose end is
//! [`LayoutError::TooLarge`] and not a shorter form.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use super::cuts::{Lines, Looks, Spans, looked};
use super::{
    Cut, Flow, LOOKS_FOR_EACH_NODE, LayoutError, Node, Page, Rect, Remark, Run, Scope, Source,
};
use crate::merge::FormDom;
use crate::som_declined;
use crate::template::{
    Blank, Break, BreakTo, Class, Construct, Fixed, Keeping, Member, PagePosition, Pagination,
    Parity, Presence, SomNode, Template, Unresolved,
};

/// How close two heights are to be one, in points: far below anything a page shows, and far
/// above the rounding of the sums that place the galley's nodes.
pub(super) const EPSILON: f64 = 1e-6;

/// The most page areas of no content area a qualified page set may choose in a row: after three
/// its state — first or not, odd or even — has repeated, so a fourth would be chosen for ever.
const BOILERPLATE_RUN: usize = 3;

/// The root subform laid out once, as tall as its content: every node's rectangles from the top
/// left of the content area it starts in, and what each says about where it may be cut.
pub(super) struct Galley {
    nodes: Vec<Node>,
    /// Each node's members, in document order.
    children: Vec<Vec<usize>>,
    /// Each node's nominal extent as it lies on the page: the box it covers turned, for a node
    /// that is turned or lies in one that is (pages 55 and 732), its extent for every other.
    footprints: Vec<Rect>,
    /// For a node that is turned or lies in one that is, the outermost turned node it lies in, or
    /// itself: the subtree that moves onto a page whole and uncut (page 291: "\[t]ext within
    /// rotated containers cannot be split").
    turned: Vec<Option<usize>>,
    /// The lowest bottom of a node and everything in it.
    reach: Vec<f64>,
    /// Each node's members by the heights they reach, each known by its place in `children`.
    spans: Vec<Spans>,
    /// Each node's own lines of text, which page 291 splits it between.
    lines: Vec<Lines>,
    /// Each node's flow, `None` where it lays out positioned.
    flows: Vec<Option<Flow>>,
    /// How each node may be cut, by its content and its `keep`.
    rules: Vec<Rule>,
    /// The root subform's node; `None` where its presence keeps it out of layout.
    root: Option<usize>,
    /// How many looks its cuts have taken, which [`LOOKS_FOR_EACH_NODE`] bounds.
    looks: Looks,
}

/// What a cut is asked for.
#[derive(Debug, Clone, Copy)]
struct Cutting {
    /// Where the pour stands: a cut no lower lays nothing down.
    top: f64,
    /// Whether the content area after the cut is on the same page, which a `pageArea` keep
    /// allows (pages 292 and 312).
    same_page: bool,
}

/// What a galley node says about cuts.
#[derive(Debug, Clone, Copy, Default)]
struct Rule {
    /// Its content never splits (page 291): a widget, an image, a figure, a barcode, or the
    /// content of a rotated container.
    whole: bool,
    /// Its `keep`'s `intact`, or page 292's default for its context.
    intact: Keeping,
    /// Its `keep`'s `next` and `previous` (page 312).
    next: Keeping,
    previous: Keeping,
}

impl Galley {
    /// The bottom of the tiled line the node `at`, whose footprint is `extent`, lies on, where
    /// its parent is tiled: the lowest bottom of the members placed on that line, which all
    /// begin at its top (page 281); the node's own bottom where its parent flows otherwise or
    /// is positioned.
    fn line_bottom(&self, at: usize, extent: Rect) -> f64 {
        let parent = self.nodes.get(at).and_then(|node| node.parent);
        let tiled = parent
            .and_then(|parent| self.flows.get(parent).copied().flatten())
            .is_some_and(|flow| matches!(flow, Flow::LeftToRight | Flow::RightToLeft));
        if !tiled {
            return extent.bottom();
        }
        let Some(parent) = parent else {
            return extent.bottom();
        };
        self.spans
            .get(parent)
            .into_iter()
            .flat_map(|spans| spans.level(extent.y))
            .filter_map(|place| self.children.get(parent)?.get(place))
            .filter_map(|&mate| self.footprints.get(mate))
            .fold(extent.bottom(), |bottom, mate| bottom.max(mate.bottom()))
    }

    /// Whether a cut at `y` crosses a member of a tiled or positioned container the node `at`
    /// lies in other than the one on the way to it: a member, or something in it, that begins
    /// above `y` and reaches below it. A container that flows top to bottom is cut at any
    /// height, as the breaks of its own members are.
    fn crossed(&self, at: usize, y: f64) -> bool {
        let mut child = at;
        while Some(child) != self.root {
            let Some(parent) = self.nodes.get(child).and_then(|node| node.parent) else {
                return false;
            };
            let downward = self
                .flows
                .get(parent)
                .copied()
                .flatten()
                .is_some_and(Flow::downward);
            let crosses = !downward && self.crossing(parent, y).any(|member| member != child);
            if crosses {
                return true;
            }
            child = parent;
        }
        false
    }

    /// The members of the node `at` that a cut at `y` crosses: each that begins above it and
    /// reaches, itself or something in it, below it.
    fn crossing(&self, at: usize, y: f64) -> impl Iterator<Item = usize> + '_ {
        let members = self.children.get(at).map_or(&[][..], Vec::as_slice);
        self.spans
            .get(at)
            .into_iter()
            .flat_map(move |spans| spans.crossing(y, &self.looks))
            .filter_map(|(place, _)| members.get(place).copied())
    }

    /// The highest cut at or above `want` that the node `at`, and everything in it, accepts;
    /// `want` itself where the node lies wholly above or below it. `cutting` says what the caller
    /// asks of the cut: one at or above its `top` lays nothing down, so the search ends there and
    /// answers any height it has reached.
    fn cut(&self, at: usize, want: f64, cutting: Cutting) -> f64 {
        let (Some(node), Some(extent)) = (self.nodes.get(at), self.footprints.get(at)) else {
            return want;
        };
        let (top, bottom) = (extent.y, extent.bottom());
        // not a repair: `galley` gives every node its reach, so the node's own bottom is never
        //   taken.
        let reach = self.reach.get(at).copied().unwrap_or(bottom);
        if want >= reach - EPSILON || want <= top + EPSILON {
            return want;
        }
        if want >= bottom - EPSILON {
            // The node itself fits; only members placed past its extent are crossed.
            return self.members_cut(at, want, cutting);
        }
        // not a repair: `galley` gives every node its rule, so the default is never taken.
        let rule = self.rules.get(at).copied().unwrap_or_default();
        let splits = !rule.whole
            && match rule.intact {
                Keeping::None => true,
                Keeping::ContentArea => false,
                Keeping::PageArea => cutting.same_page,
            };
        if !splits {
            return top;
        }
        // Page 291: never within the top or the bottom margin.
        let (lowest, highest) = (node.content.y, node.content.bottom());
        let mut y = want.min(highest);
        loop {
            if y <= lowest + EPSILON {
                return top;
            }
            if y <= cutting.top + EPSILON {
                return y;
            }
            let was = y;
            if let Some(lines) = self.lines.get(at) {
                y = lines.cut(y, &self.looks);
            }
            y = self.members_cut(at, y, cutting);
            y = self.adhesion_cut(at, y, cutting);
            if was - y <= EPSILON {
                return y;
            }
        }
    }

    /// Page 294's consensus: the highest cut every member of `at` accepts at or above `y`, the
    /// members a lower cut newly crosses asked in their turn.
    fn members_cut(&self, at: usize, mut y: f64, cutting: Cutting) -> f64 {
        loop {
            let was = y;
            for member in self.crossing(at, was) {
                y = y.min(self.cut(member, y, cutting));
            }
            if was - y <= EPSILON || y <= cutting.top + EPSILON {
                return y;
            }
        }
    }

    /// Pages 311–314: a cut between two members of a `tb` flow that adhere moves into the first,
    /// so that its last fragment and the next one's first share a content area.
    fn adhesion_cut(&self, at: usize, y: f64, cutting: Cutting) -> f64 {
        if !self
            .flows
            .get(at)
            .copied()
            .flatten()
            .is_some_and(Flow::downward)
        {
            return y;
        }
        let members = self.children.get(at).map_or(&[][..], Vec::as_slice);
        // Page 280 places each member below the one before, so the first that begins at or below
        // the cut is found by its height, and the pairs the cut lies between begin with it.
        let below = members.partition_point(|&member| {
            self.footprints
                .get(member)
                .is_some_and(|extent| extent.y < y - EPSILON)
        });
        for pair in members
            .get(below.saturating_sub(1)..)
            // not a repair: `below` is a place among the members, or their end.
            .unwrap_or(&[])
            .windows(2)
        {
            looked(&self.looks, 1);
            let &[first, second] = pair else {
                continue;
            };
            let (Some(above), Some(below)) =
                (self.footprints.get(first), self.footprints.get(second))
            else {
                continue;
            };
            let boundary = above.bottom();
            if boundary > y + EPSILON {
                break;
            }
            if y <= below.y + EPSILON && self.adhere(first, second, cutting.same_page) {
                return self.cut(first, boundary - 2.0 * EPSILON, cutting);
            }
        }
        y
    }

    /// Whether `first` and the `second` after it adhere across a cut (page 312): either says so,
    /// for the next content area, or for the next page where the cut leaves the page.
    fn adhere(&self, first: usize, second: usize, same_page: bool) -> bool {
        let next = self
            .rules
            .get(first)
            .map_or(Keeping::None, |rule| rule.next);
        let previous = self
            .rules
            .get(second)
            .map_or(Keeping::None, |rule| rule.previous);
        [next, previous].iter().any(|keeping| match keeping {
            Keeping::None => false,
            Keeping::ContentArea => true,
            Keeping::PageArea => !same_page,
        })
    }
}

/// A page area of the page set tree, as pagination reads it.
#[derive(Debug, Clone)]
struct Area {
    /// Its Form DOM node, whose members are the page's background.
    form: usize,
    /// Its template container.
    template: usize,
    /// The page set it is a member of, by its index in [`Pager::sets`].
    set: usize,
    /// Its content areas: each one's index and its rectangle on the page.
    contents: Vec<(usize, Rect, Option<String>)>,
    min: u32,
    /// Its occurrence limit; `None` for no limit.
    max: Option<u32>,
    /// Its instances in its page set's current instance (pages 298–302).
    count: u32,
    id: Option<String>,
    position: PagePosition,
    parity: Parity,
    blank: Blank,
}

/// A member of a page set, in document order: a page area or a page set nested in it (page 309).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    Area(usize),
    Set(usize),
}

/// A page set of the tree the root subform's first page set heads (pages 295–311).
#[derive(Debug, Clone)]
struct Set {
    /// Its parent page set; `None` for the root's.
    parent: Option<usize>,
    members: Vec<Entry>,
    strategy: Pagination,
    min: u32,
    /// Its occurrence limit; `None` for no limit.
    max: Option<u32>,
    /// Its instances begun within its parent's current instance (pages 298–302 and 309).
    count: u32,
    /// The ordered strategy's place among its members.
    index: usize,
    /// Whether its current instance has laid down a page: one that has not is not begun again,
    /// which would lay down nothing for ever.
    yielded: bool,
    /// How many pages were laid down before its current instance began, which `first` and
    /// `only` count from (pages 302 and 308).
    began: usize,
}

/// A page laid down: its page area.
#[derive(Debug, Clone, Copy)]
struct Sheet {
    area: usize,
}

/// A content area of a page laid down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Slot {
    sheet: usize,
    content: usize,
}

/// A stretch of the galley poured into one content area: from `top` to `bottom`, starting `at`
/// below the content area's top, after the leader or trailer `start` and before `end` (pages
/// 314–326).
#[derive(Debug, Clone, Copy)]
struct Band {
    slot: Slot,
    top: f64,
    bottom: f64,
    at: f64,
    start: Option<Piece>,
    end: Option<Piece>,
    /// Whether it ends at a break rather than where the content area is full.
    broke: bool,
}

impl Band {
    /// A band of `slot` from `top` to `bottom`, with nothing laid down before or after it.
    fn plain(slot: Slot, top: f64, bottom: f64) -> Self {
        Self {
            slot,
            top,
            bottom,
            at: 0.0,
            start: None,
            end: None,
            broke: false,
        }
    }

    /// How far down its content area it reaches.
    fn depth(&self) -> f64 {
        self.at + self.start.map_or(0.0, |piece| piece.height) + (self.bottom - self.top)
    }
}

/// A leader or trailer laid down at a band's top or bottom: its instance's Form DOM index, the
/// galley node it is laid down in (`None` for the content area itself), and its height.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Piece {
    form: usize,
    holder: Option<usize>,
    height: f64,
}

/// A break the galley states: where, what, whose, and its leader and trailer (pages 314–316).
struct Event {
    y: f64,
    rule: Break,
    form: usize,
    before: bool,
    leader: Option<Piece>,
    trailer: Option<Piece>,
}

/// Where the galley's pour is: the content area, the height of the galley it has reached, how
/// far down the content area that is laid down, the leader or trailer it begins with, and what
/// the overflows have spent, for that page's termination.
struct Pour {
    slot: Slot,
    top: f64,
    at: f64,
    start: Option<Piece>,
    /// The page `spent` counts the overflows of.
    page: usize,
    spent: Spent,
}

impl Pour {
    /// Notes what the overflows have spent where the pour has moved to a new page.
    fn mark(&mut self) {
        if self.page != self.slot.sheet {
            self.page = self.slot.sheet;
            self.spent.turn_page();
        }
    }
}

/// What laying a leader or trailer down on a page reads: the galley's nodes, where each of the
/// band's was copied to, the content area's node and left edge, and the band's shift across.
struct Edge<'a> {
    nodes: &'a [Node],
    moved: &'a BTreeMap<usize, usize>,
    area: usize,
    x: f64,
    shift: f64,
}

/// The Form DOM node stating an overflow target, an instance of the template container
/// `template`: the context the target is evaluated in (page 360).
#[derive(Debug, Clone, Copy)]
struct Stated {
    form: usize,
    template: usize,
}

/// An overflow target with the context its stating node gives it.
fn scoped<'t, 's>(
    (template, dom, searches): (&'t Template, &'t FormDom, &'t Cell<usize>),
    target: Option<(&'s str, Stated)>,
) -> Option<(&'s str, Scope<'t>)> {
    target.map(|(target, stated)| {
        let scope = Scope {
            template,
            dom,
            searches,
            form: Some(stated.form),
            here: stated.template,
        };
        (target, scope)
    })
}

/// What resolving a target said, where it names no layout container.
#[derive(Debug, Clone, Copy)]
enum Said {
    /// A target that names nothing of its type, of which pages 361 and 366 make a warning.
    Warned(&'static str),
    /// A SOM construction this layout does not follow.
    Declined(&'static str),
}

/// Where a [`Pager`] stands: all that choosing a page changes, without what the page set tree
/// states and the pages laid down, so that a look ahead can be taken back at the tree's cost and
/// not at the form's.
struct Place {
    active: usize,
    boilerplate: usize,
    room: usize,
    refused: bool,
    /// Each page set's count, index, whether it yielded, and where it began.
    sets: Vec<(u32, usize, bool, usize)>,
    /// Each page area's count.
    areas: Vec<u32>,
    sheets: usize,
    warned: usize,
    declined: usize,
}

/// The pages of the page set tree, chosen as content needs them (pages 294–311).
#[derive(Debug)]
struct Pager {
    sets: Vec<Set>,
    /// The page set the layout is in.
    active: usize,
    areas: Vec<Area>,
    /// Page areas of no content area chosen in a row by a qualified strategy.
    boilerplate: usize,
    sheets: Vec<Sheet>,
    /// How many more pages and page set instances the layout's node budget has room for.
    room: usize,
    /// Whether one was asked for past it, which ends the layout.
    refused: bool,
    /// The content areas the layout has entered of the page it is on, the first of the pair: the
    /// rest of that page's are its unused ones (pages 269–270 and 360). A page left is not come
    /// back to.
    entered: (usize, BTreeSet<usize>),
    /// What was said, with the page each is on; drained into the layout's remarks.
    warned: Vec<&'static str>,
    declined: Vec<&'static str>,
    /// How many looks choosing pages has taken at the page sets, their page areas and their
    /// content areas, and how many it may take: a template may state as many page areas as breaks,
    /// and each break asks among all of them (ADR 9890).
    looks: Looks,
    most_looks: usize,
}

impl Pager {
    /// Counts `n` looks at the page set tree.
    fn looked(&self, n: usize) {
        looked(&self.looks, n);
    }

    /// Counts `n` looks taken on the way to a page, `None` where they are past what the layout may
    /// take, which ends the walk to it; the pour reads the count and ends the layout.
    fn walked(&self, n: usize) -> Option<()> {
        self.looked(n);
        (!self.overlooked()).then_some(())
    }

    /// Whether choosing pages has looked at the page set tree more than the layout may.
    fn overlooked(&self) -> bool {
        self.looks.get() > self.most_looks
    }

    /// The first page area `wanted` holds of, in document order, each one asked counted.
    fn first_area(&self, wanted: impl Fn(&Area) -> bool) -> Option<usize> {
        self.areas
            .iter()
            .inspect(|_| self.looked(1))
            .position(wanted)
    }

    /// The first content area of the page area `area` that `wanted` holds of, in document order,
    /// each one asked counted.
    fn content_named(
        &self,
        area: &Area,
        wanted: impl Fn(&(usize, Rect, Option<String>)) -> bool,
    ) -> Option<usize> {
        area.contents
            .iter()
            .inspect(|_| self.looked(1))
            .position(wanted)
    }

    /// The strategy of the page set the layout is in.
    fn strategy(&self) -> Pagination {
        self.sets
            .get(self.active)
            .map_or(Pagination::Ordered, |set| set.strategy)
    }

    /// The height of the content area `slot`.
    fn height(&self, slot: Slot) -> f64 {
        self.contents(slot.sheet)
            .get(slot.content)
            .map_or(0.0, |(_, rect, _)| rect.h)
    }

    /// The content areas of the page `sheet`.
    fn contents(&self, sheet: usize) -> &[(usize, Rect, Option<String>)] {
        self.sheets
            .get(sheet)
            .and_then(|sheet| self.areas.get(sheet.area))
            .map_or(&[][..], |area| area.contents.as_slice())
    }

    /// Whether the content area after `slot` is on the same page.
    fn has_next_content(&self, slot: Slot) -> bool {
        slot.content.saturating_add(1) < self.contents(slot.sheet).len()
    }

    /// Page 294: the next content area of the page in document order, or the first of the next
    /// page that has one.
    fn next_slot(&mut self, slot: Slot) -> Option<Slot> {
        if self.has_next_content(slot) {
            return Some(Slot {
                sheet: slot.sheet,
                content: slot.content.saturating_add(1),
            });
        }
        self.next_content_page()
    }

    /// `slot`, recorded among the content areas entered.
    fn entering(&mut self, slot: Option<Slot>) -> Option<Slot> {
        if let Some(slot) = slot {
            if self.entered.0 != slot.sheet {
                self.entered = (slot.sheet, BTreeSet::new());
            }
            self.entered.1.insert(slot.content);
        }
        slot
    }

    /// What `look` answers of the content area an overflow from `slot` goes to, every page that
    /// choosing it lays down taken back; `None` where the page sets have none left.
    fn ahead<T>(
        &mut self,
        slot: Slot,
        target: Option<(&str, Scope<'_>)>,
        look: impl FnOnce(&Self, Slot) -> T,
    ) -> Option<T> {
        self.walked(self.sets.len().saturating_add(self.areas.len()))?;
        let place = Place {
            active: self.active,
            boilerplate: self.boilerplate,
            room: self.room,
            refused: self.refused,
            sets: self
                .sets
                .iter()
                .map(|set| (set.count, set.index, set.yielded, set.began))
                .collect(),
            areas: self.areas.iter().map(|area| area.count).collect(),
            sheets: self.sheets.len(),
            warned: self.warned.len(),
            declined: self.declined.len(),
        };
        let seen = self
            .overflowing_to(slot, target)
            .map(|next| look(self, next));
        self.active = place.active;
        self.boilerplate = place.boilerplate;
        self.room = place.room;
        self.refused = place.refused;
        for (set, was) in self.sets.iter_mut().zip(place.sets) {
            (set.count, set.index, set.yielded, set.began) = was;
        }
        for (area, count) in self.areas.iter_mut().zip(place.areas) {
            area.count = count;
        }
        self.sheets.truncate(place.sheets);
        self.warned.truncate(place.warned);
        self.declined.truncate(place.declined);
        seen
    }

    /// The page area, and the content area where it names one, that `target` names for the
    /// object `scope` lays down, of the type `to` allows (`None` for either, as an overflow's
    /// target has no type, page 366): by `#` and an XML ID, or by a SOM expression evaluated in
    /// that object's context (page 360, ADR 8253). What it names otherwise is said: a SOM
    /// construction this layout does not follow is declined, a target naming nothing of the
    /// type, or text that is no SOM expression, is warned of (pages 361 and 366, ADR 9070).
    fn locate(
        &self,
        target: &str,
        to: Option<BreakTo>,
        scope: Scope<'_>,
    ) -> Result<(usize, Option<usize>), Said> {
        let page_area = to.is_none_or(|to| to == BreakTo::PageArea);
        let content_area = to.is_none_or(|to| to == BreakTo::ContentArea);
        let found = if let Some(id) = target.strip_prefix('#') {
            self.areas.iter().enumerate().find_map(|(at, area)| {
                self.looked(1);
                if page_area && area.id.as_deref() == Some(id) {
                    return Some((at, None));
                }
                self.content_named(area, |(_, _, own)| own.as_deref() == Some(id))
                    .filter(|_| content_area)
                    .map(|content| (at, Some(content)))
            })
        } else {
            match scope.resolve(target) {
                Ok(SomNode::Container(named)) if page_area => self
                    .first_area(|area| area.template == named)
                    .map(|at| (at, None)),
                Ok(SomNode::ContentArea(named)) if content_area => {
                    self.areas.iter().enumerate().find_map(|(at, area)| {
                        self.looked(1);
                        self.content_named(area, |&(index, _, _)| index == named)
                            .map(|content| (at, Some(content)))
                    })
                }
                // Text that is no expression of chapter 3's grammar resolves to no area at all,
                // which is the template error pages 361 and 366 name: "It is recommended that in
                // such a case the layout processor emit a warning and go to the next available
                // pageArea or contentArea" (ADR 9070).
                Ok(_) | Err(Unresolved::Nothing | Unresolved::Declined(Construct::NotSom)) => None,
                Err(Unresolved::Declined(construct)) => {
                    return Err(Said::Declined(if to.is_some() {
                        som_declined!(
                            construct,
                            "names its break target by a SOM expression using ",
                            ", which this layout does not resolve (page 360); the next content \
                             area or page is taken"
                        )
                    } else {
                        som_declined!(
                            construct,
                            "names its overflow target by a SOM expression using ",
                            ", which this layout does not resolve (page 791); the next content \
                             area is taken"
                        )
                    }));
                }
            }
        };
        found.ok_or(Said::Warned(if to.is_some() {
            "names a break target that is no page area or content area of its type, or is no SOM \
             expression (page 361); the next content area or page is taken"
        } else {
            "names an overflow target that is no page area or content area, or is no SOM \
             expression (pages 366 and 791); the next content area is taken"
        }))
    }

    /// The break an overflow's `target` makes (pages 366 and 791): to the content area or page
    /// area it names, which "becomes the next layout container" — never the one that overflowed,
    /// so it starts a new one.
    fn overflow_break(&self, target: &str, scope: Scope<'_>) -> Result<Break, Said> {
        let (_, content) = self.locate(target, None, scope)?;
        Ok(Break {
            to: if content.is_some() {
                BreakTo::ContentArea
            } else {
                BreakTo::PageArea
            },
            target: Some(target.to_owned()),
            start_new: true,
            leader: None,
            trailer: None,
            scripted: false,
        })
    }

    /// Whether the layout container an overflow from `slot` goes to is on the same page: the
    /// next content area of the page, or the content area `target` names where it names one
    /// later on this page (pages 366 and 791). A `pageArea` keep reads it (page 292).
    fn overflows_on_page(&self, slot: Slot, target: Option<(&str, Scope<'_>)>) -> bool {
        let Some((target, scope)) = target else {
            return self.has_next_content(slot);
        };
        let Ok(found) = self.locate(target, None, scope) else {
            return self.has_next_content(slot);
        };
        let on = self.sheets.get(slot.sheet).map(|sheet| sheet.area);
        matches!(found, (area, Some(content)) if Some(area) == on && content > slot.content)
    }

    /// The layout container an overflow from `slot` goes to: the one `target` names, where the
    /// overflowing subform states one (pages 366 and 791), else the next content area (page
    /// 294). A target that names no content area or page area is warned of, one this layout
    /// cannot resolve declined, and the next content area taken.
    fn overflow_to(&mut self, slot: Slot, target: Option<(&str, Scope<'_>)>) -> Option<Slot> {
        let to = self.overflowing_to(slot, target);
        self.entering(to)
    }

    /// [`Self::overflow_to`], the slot it reaches not yet recorded as entered.
    fn overflowing_to(&mut self, slot: Slot, target: Option<(&str, Scope<'_>)>) -> Option<Slot> {
        let Some((target, scope)) = target else {
            return self.next_slot(slot);
        };
        match self.overflow_break(target, scope) {
            Ok(rule) => self.breaking_to(Some(slot), &rule, scope),
            Err(said) => {
                self.say(said);
                self.next_slot(slot)
            }
        }
    }

    /// Records what [`Self::locate`] said.
    fn say(&mut self, said: Said) {
        match said {
            Said::Warned(what) => self.warned.push(what),
            Said::Declined(what) => self.declined.push(what),
        }
    }

    /// The next page holding a content area; a page area of none between is laid down as it is
    /// reached (page 296).
    fn next_content_page(&mut self) -> Option<Slot> {
        loop {
            let sheet = self.next_page(false)?;
            if !self.contents(sheet).is_empty() {
                return Some(Slot { sheet, content: 0 });
            }
        }
    }

    /// Lays down the next page by the page set's strategy; `blank` for a filler page.
    fn next_page(&mut self, blank: bool) -> Option<usize> {
        let area = match self.strategy() {
            Pagination::Ordered => self.ordered(),
            Pagination::Simplex | Pagination::Duplex => self.qualified(blank),
        }?;
        self.lay(area)
    }

    /// Adds a page of the page area `area`, within the layout's budget.
    fn lay(&mut self, area: usize) -> Option<usize> {
        self.charge()?;
        self.sheets.push(Sheet { area });
        self.sheets.len().checked_sub(1)
    }

    /// Counts one more page or page set instance, each a node page 299 adds to the Layout DOM;
    /// `None` where the budget has no room for it, which ends the layout.
    fn charge(&mut self) -> Option<()> {
        if let Some(room) = self.room.checked_sub(1) {
            self.room = room;
            Some(())
        } else {
            self.refused = true;
            None
        }
    }

    /// Pages 298–300 and 309: the current page area while its maximum allows another instance,
    /// else the next member of the page set — a page set nested in it entered while its own
    /// maximum allows, for each of its instances in turn — else a new instance of the page set
    /// while its maximum allows, else the parent page set's next member.
    fn ordered(&mut self) -> Option<usize> {
        // Each step moves a place forward, enters a page set or leaves one, and a page set is
        // begun again only after its instance laid down a page, so the walk ends; it is bounded
        // all the same, by the tree's size.
        let bound = self
            .areas
            .len()
            .saturating_add(self.sets.len())
            .saturating_mul(4)
            .saturating_add(4);
        for _ in 0..bound {
            self.walked(1)?;
            let at = self.active;
            let set = self.sets.get(at)?;
            match set.members.get(set.index).copied() {
                Some(Entry::Area(area)) => {
                    let it = self.areas.get_mut(area)?;
                    if it.max.is_none_or(|max| it.count < max) {
                        it.count = it.count.saturating_add(1);
                        self.yielded(at);
                        return Some(area);
                    }
                    self.step(at);
                }
                Some(Entry::Set(child)) => {
                    let room = self
                        .sets
                        .get(child)
                        .is_some_and(|it| it.max.is_none_or(|max| it.count < max));
                    if room {
                        self.renew(child)?;
                        self.active = child;
                    } else {
                        self.step(at);
                    }
                }
                None => {
                    let room = set.yielded && set.max.is_none_or(|max| set.count < max);
                    if room {
                        self.renew(at)?;
                    } else {
                        let parent = set.parent?;
                        self.active = parent;
                        self.step(parent);
                    }
                }
            }
        }
        None
    }

    /// Marks the page set `at` and the page sets it lies in as having laid down a page.
    fn yielded(&mut self, at: usize) {
        let mut next = Some(at);
        for _ in 0..self.sets.len() {
            let Some(set) = next.and_then(|at| self.sets.get_mut(at)) else {
                return;
            };
            set.yielded = true;
            next = set.parent;
        }
    }

    /// Moves the page set `at`'s place to its next member.
    fn step(&mut self, at: usize) {
        if let Some(set) = self.sets.get_mut(at) {
            set.index = set.index.saturating_add(1);
        }
    }

    /// Begins a new instance of the page set `at` (pages 299 and 309): its page areas and the
    /// page sets nested in it begin again. `None` where the budget has no room for it.
    fn renew(&mut self, at: usize) -> Option<()> {
        self.charge()?;
        let began = self.sheets.len();
        let set = self.sets.get_mut(at)?;
        set.count = set.count.saturating_add(1);
        set.index = 0;
        set.yielded = false;
        set.began = began;
        let members = set.members.clone();
        self.walked(members.len())?;
        for member in members {
            match member {
                Entry::Area(area) => {
                    if let Some(it) = self.areas.get_mut(area) {
                        it.count = 0;
                    }
                }
                Entry::Set(child) => {
                    if let Some(it) = self.sets.get_mut(child) {
                        it.count = 0;
                        it.index = 0;
                    }
                }
            }
        }
        Some(())
    }

    /// Page 301: each member of the page set `at` from `from` to before `to` laid down as often
    /// as its minimum asks beyond what it has, with no content — a page area its pages, a page
    /// set nested in it its instances, each filled the same way. `None` where the budget ends.
    fn pad(&mut self, at: usize, from: usize, to: usize) -> Option<()> {
        let members: Vec<Entry> = self
            .sets
            .get(at)
            .and_then(|set| set.members.get(from..to.min(set.members.len())))
            // not a repair: a range past the members pads nothing; `pad`'s callers pass places
            //   among them.
            .unwrap_or_default()
            .to_vec();
        self.walked(members.len())?;
        for member in members {
            match member {
                Entry::Area(area) => {
                    let Some(it) = self.areas.get_mut(area) else {
                        continue;
                    };
                    let missing = it.min.saturating_sub(it.count);
                    it.count = it.count.max(it.min);
                    for _ in 0..missing {
                        self.lay(area)?;
                    }
                }
                Entry::Set(child) => self.pad_instances(child)?,
            }
        }
        Some(())
    }

    /// Instances of the page set `at` begun and filled while its minimum asks for them. One that
    /// lays down no page changes nothing, and neither would the next, so the first such ends it.
    fn pad_instances(&mut self, at: usize) -> Option<()> {
        while self
            .sets
            .get(at)
            .is_some_and(|it| it.count < it.min && it.max.is_none_or(|max| it.count < max))
        {
            let laid = self.sheets.len();
            self.renew(at)?;
            self.pad(at, 0, usize::MAX)?;
            if self.sheets.len() == laid {
                break;
            }
        }
        Some(())
    }

    /// Page 301 when the page set `at` is left: the members after its place filled to their
    /// minimums, then further instances while its own minimum asks for them.
    fn close(&mut self, at: usize) -> Option<()> {
        let index = self.sets.get(at).map_or(0, |set| set.index);
        self.pad(at, index, usize::MAX)?;
        self.pad_instances(at)
    }

    /// Pages 302–304: the first page area of the page set the layout is in, in document order,
    /// whose qualifications match the layout state — first page of the set or not, odd or even
    /// surface, filler page or not. `last` and `only` are left to termination (page 306); a page
    /// set nested in it is entered only by a break (page 310).
    fn qualified(&mut self, blank: bool) -> Option<usize> {
        let Some(found) = self.qualifying(blank) else {
            self.declined.push(
                "has no page area that qualifies for the next page, a fatal error page 304 \
                 asks a catch-all page area against; no more is laid out",
            );
            return None;
        };
        if self
            .areas
            .get(found)
            .is_some_and(|area| area.contents.is_empty())
        {
            self.boilerplate = self.boilerplate.saturating_add(1);
            if self.boilerplate > BOILERPLATE_RUN {
                self.declined.push(
                    "qualifies only page areas of no content area for every state it reaches \
                     (page 296); no more is laid out",
                );
                return None;
            }
        } else {
            self.boilerplate = 0;
        }
        Some(found)
    }

    /// The page area [`Self::qualified`] finds for the layout's state.
    fn qualifying(&self, blank: bool) -> Option<usize> {
        let first = self
            .sets
            .get(self.active)
            .is_some_and(|set| set.began == self.sheets.len());
        // Page 303: simplex is always a front surface; the surface count starts at one.
        let odd = self.strategy() == Pagination::Simplex || self.sheets.len().is_multiple_of(2);
        let active = self.active;
        self.first_area(|area| {
            let position = match area.position {
                PagePosition::Any => true,
                PagePosition::First => first,
                PagePosition::Rest => !first,
                PagePosition::Last | PagePosition::Only => false,
            };
            let parity = match area.parity {
                Parity::Any => true,
                Parity::Odd => odd,
                Parity::Even => !odd,
            };
            let filler = match area.blank {
                Blank::Any => true,
                Blank::Blank => blank,
                Blank::NotBlank => !blank,
            };
            area.set == active && position && parity && filler
        })
    }

    /// Example 8.27's last page (page 306): content that ends "on the front side of the last
    /// sheet" of a duplex form has "another blank page for the back of the sheet". It holds no
    /// content, so it is chosen as page 305's filler page is, among the page areas that qualify
    /// for a blank page; where none does, no content is lost with it, and page 304's fatal error
    /// is a warning (ADR 9545).
    fn back(&mut self) {
        if self.strategy() != Pagination::Duplex || self.sheets.len().is_multiple_of(2) {
            return;
        }
        match self.qualifying(true) {
            Some(area) => {
                self.lay(area);
            }
            None => self.warned.push(
                "ends on the front of a sheet and has no page area that qualifies for the blank \
                 page page 306 lays down for its back; the sheet's back is left out",
            ),
        }
    }

    /// The page sets from the root's down to `at`, `at` last.
    fn path(&self, at: usize) -> Vec<usize> {
        let mut path = Vec::new();
        let mut next = Some(at);
        for _ in 0..self.sets.len() {
            let Some(here) = next else {
                break;
            };
            path.push(here);
            next = self.sets.get(here).and_then(|set| set.parent);
        }
        path.reverse();
        path
    }

    /// Moves the layout into the page set `to` for a break (page 310): the page sets it leaves
    /// terminated — an ordered one's minimums met (page 301), a qualified one's last page left
    /// to the caller — and each it enters begun, an ordered one within its maximum. `None`
    /// where a page set to be entered has no instance left.
    fn enter(&mut self, to: usize) -> Option<()> {
        if to == self.active {
            return Some(());
        }
        let target = self.path(to);
        let mut here = self.active;
        while !target.contains(&here) {
            if self.strategy() == Pagination::Ordered {
                self.close(here)?;
            }
            here = self.sets.get(here).and_then(|set| set.parent)?;
            self.active = here;
        }
        let below: Vec<usize> = target
            .iter()
            .copied()
            .skip_while(|&set| set != here)
            .skip(1)
            .collect();
        for child in below {
            let parent = self.active;
            self.walked(self.sets.get(parent).map_or(0, |set| set.members.len()))?;
            let ordered = self.sets.get(child)?.strategy == Pagination::Ordered;
            if let Some(set) = self.sets.get_mut(parent)
                && let Some(entry) = set.members.iter().position(|m| *m == Entry::Set(child))
            {
                set.index = entry;
            }
            let it = self.sets.get(child)?;
            if ordered && it.max.is_some_and(|max| it.count >= max) {
                return None;
            }
            self.renew(child)?;
            self.active = child;
        }
        if self.strategy() != Pagination::Ordered
            && let Some(set) = self.sets.get_mut(to)
        {
            set.began = self.sheets.len();
        }
        Some(())
    }

    /// A new page of the page area `area`, as a break to it asks (pages 310 and 360): its page
    /// set entered where the layout is in another, then by the ordered strategy forward through
    /// the page set, padding what it passes to its minimum, or in a new instance of the set; by
    /// a qualified one, the page area itself (page 310).
    fn page_of(&mut self, area: usize) -> Option<usize> {
        let set = self.areas.get(area)?.set;
        self.enter(set)?;
        if self.strategy() != Pagination::Ordered {
            if self
                .areas
                .get(area)
                .is_some_and(|it| it.blank == Blank::Blank)
            {
                self.warned.push(
                    "breaks to a page area qualified blank, which page 310 forbids; the next \
                     page is taken",
                );
                return self.next_page(false);
            }
            return self.lay(area);
        }
        let (max, count) = self.areas.get(area).map(|it| (it.max, it.count))?;
        self.walked(self.sets.get(set).map_or(0, |it| it.members.len()))?;
        let (index, at, set_max, set_count) = self.sets.get(set).map(|it| {
            let at = it.members.iter().position(|m| *m == Entry::Area(area));
            (it.index, at, it.max, it.count)
        })?;
        let at = at?;
        let ahead = at > index || (at == index && max.is_none_or(|max| count < max));
        if !ahead {
            self.pad(set, index, usize::MAX)?;
            if set_max.is_some_and(|max| set_count >= max) {
                return None;
            }
            self.renew(set)?;
        }
        let index = self.sets.get(set).map_or(0, |it| it.index);
        self.pad(set, index, at)?;
        if let Some(it) = self.sets.get_mut(set) {
            it.index = at;
        }
        let it = self.areas.get_mut(area)?;
        if max.is_some_and(|max| it.count >= max) {
            return None;
        }
        it.count = it.count.saturating_add(1);
        self.yielded(set);
        self.lay(area)
    }

    /// Page 301: the ordered strategy's minimums met once content runs out — in the page set
    /// the layout is in and each it lies in, the members after its place, then further
    /// instances while the set's own minimum asks for them. `None` where the budget ends.
    fn finish_ordered(&mut self) -> Option<()> {
        let mut at = self.active;
        for _ in 0..self.sets.len() {
            self.close(at)?;
            let Some(parent) = self.sets.get(at).and_then(|set| set.parent) else {
                break;
            };
            self.step(parent);
            at = parent;
        }
        Some(())
    }

    /// The page area and content area a break's target names (page 360), `None` where it states
    /// none, or what is said where it names none.
    fn find_target(
        &self,
        rule: &Break,
        scope: Scope<'_>,
    ) -> Result<Option<(usize, Option<usize>)>, Said> {
        match rule.target.as_deref() {
            Some(target) => self.locate(target, Some(rule.to), scope).map(Some),
            None => Ok(None),
        }
    }

    /// [`Self::find_target`], what it says recorded.
    fn target(&mut self, rule: &Break, scope: Scope<'_>) -> Option<(usize, Option<usize>)> {
        match self.find_target(rule, scope) {
            Ok(found) => found,
            Err(said) => {
                self.say(said);
                None
            }
        }
    }

    /// Whether `rule` takes the layout out of the page set it is in (page 310).
    fn leaves_set(&self, rule: &Break, scope: Scope<'_>) -> bool {
        matches!(self.find_target(rule, scope), Ok(Some((area, _)))
            if self.areas.get(area).is_some_and(|it| it.set != self.active))
    }

    /// Where `rule` sends the layout from `slot` (`None` before the first page): pages 269–270,
    /// 305 and 360–363.
    fn break_to(&mut self, slot: Option<Slot>, rule: &Break, scope: Scope<'_>) -> Option<Slot> {
        let to = self.breaking_to(slot, rule, scope);
        self.entering(to)
    }

    /// [`Self::break_to`], the slot it reaches not yet recorded as entered.
    fn breaking_to(&mut self, slot: Option<Slot>, rule: &Break, scope: Scope<'_>) -> Option<Slot> {
        let current = slot.and_then(|slot| self.sheets.get(slot.sheet).map(|it| (slot, it.area)));
        match (rule.to, self.target(rule, scope)) {
            (BreakTo::ContentArea | BreakTo::PageArea, Some((area, content))) => {
                // not a repair: page 361 takes a page area's first content area.
                let content = content.unwrap_or_default();
                if let Some((slot, on)) = current
                    && on == area
                {
                    // Page 634: without `startNew` the content area or page it is in already
                    // satisfies a target it is an instance of; page 269 takes an unused content
                    // area of the same page before a new page, and page 360 "breaks to the
                    // specified target" without an order among the page's content areas, so an
                    // unused one before the current one in document order is taken too (ADR 8374).
                    let here = rule.to == BreakTo::PageArea || content == slot.content;
                    if here && !rule.start_new {
                        return Some(slot);
                    }
                    let named = Slot {
                        sheet: slot.sheet,
                        content,
                    };
                    if rule.to == BreakTo::ContentArea
                        && content != slot.content
                        && !(self.entered.0 == named.sheet && self.entered.1.contains(&content))
                    {
                        return Some(named);
                    }
                }
                let sheet = self.page_of(area)?;
                if self.contents(sheet).is_empty() {
                    return self.next_content_page();
                }
                Some(Slot { sheet, content })
            }
            (BreakTo::ContentArea, None) => match current {
                Some((slot, _)) => self.next_slot(slot),
                None => self.next_content_page(),
            },
            (BreakTo::PageArea, None) => self.next_content_page(),
            (BreakTo::PageEven | BreakTo::PageOdd, _) => {
                let odd = rule.to == BreakTo::PageOdd;
                // Page 306's Example 8.27: without `startNew` a page of the asked parity already
                // satisfies the break.
                if let Some((slot, _)) = current
                    && (slot.sheet.is_multiple_of(2)) == odd
                    && !rule.start_new
                {
                    return Some(slot);
                }
                // Pages 270 and 305: a page of the other parity between is a filler page.
                if (self.sheets.len().is_multiple_of(2)) != odd {
                    self.next_page(true)?;
                }
                self.next_content_page()
            }
        }
    }
}

/// The most times the space reserved for an overflow trailer moves a cut up before the cut is
/// taken: each move is to a lower cut, below which the trailer that cut needs is laid down, and
/// a template that keeps finding a taller one ends here rather than never.
const RESERVATIONS: usize = 16;

/// The leaders and trailers laid out once, apart, by their instance roots' Form DOM index.
type Pieces = BTreeMap<usize, Vec<Node>>;

/// How tall the leader or trailer `form` is.
fn piece_height(pieces: &Pieces, form: usize) -> f64 {
    pieces
        .get(&form)
        .and_then(|nodes| nodes.first())
        .map_or(0.0, |root| root.extent.h)
}

/// A leader or trailer of an overflow list: its instance root, its template container, its
/// maximum occurrence and its height (pages 320–322).
#[derive(Debug, Clone, Copy)]
struct Target {
    form: usize,
    template: usize,
    max: Option<u32>,
    height: f64,
}

/// An overflow leader or trailer chosen: the subform whose list it is, the subform it is laid
/// down in, and the target.
type Chosen = (usize, usize, Target);

/// The occurrences the overflows have spent, by asserting galley node and leader or trailer
/// template container, leader and trailer together (page 322): up to the page the pour is on, and
/// on it. The first is shared, since a termination lays the page out again from what was spent
/// before it (page 306) and a form that overflows often has spent of many.
#[derive(Debug, Clone, Default)]
struct Spent {
    before: Rc<BTreeMap<(usize, usize), u32>>,
    page: BTreeMap<(usize, usize), u32>,
}

impl Spent {
    /// How many occurrences of `target` the asserting node has spent.
    fn of(&self, key: (usize, usize)) -> u32 {
        // not a repair: a leader or trailer not yet laid down has spent none.
        let of = |spent: &BTreeMap<_, u32>| spent.get(&key).copied().unwrap_or_default();
        of(&self.before).saturating_add(of(&self.page))
    }

    /// What had been spent when the page began.
    fn before_page(&self) -> Self {
        Self {
            before: Rc::clone(&self.before),
            page: BTreeMap::new(),
        }
    }

    /// Begins a new page.
    fn turn_page(&mut self) {
        if self.page.is_empty() {
            return;
        }
        let before = Rc::make_mut(&mut self.before);
        for (key, more) in std::mem::take(&mut self.page) {
            let spent = before.entry(key).or_default();
            *spent = spent.saturating_add(more);
        }
    }

    /// Spends one occurrence of `chosen`, and gives it as a piece to lay down.
    fn spend(&mut self, chosen: Option<Chosen>) -> Option<Piece> {
        let (asserting, subform, target) = chosen?;
        let spent = self.page.entry((asserting, target.template)).or_default();
        *spent = spent.saturating_add(1);
        Some(Piece {
            form: target.form,
            holder: Some(subform),
            height: target.height,
        })
    }
}

/// The galley's overflow leaders and trailers (pages 318–325): what each subform and each subform
/// set asserts. An asserter is known by its number: a galley node by its own, and a subform set,
/// which has no node (page 851 gives it no box), by one past the galley's nodes.
#[derive(Debug, Default)]
struct Overflow {
    /// Beside each galley node, whether it is a subform.
    subform: Vec<bool>,
    /// Beside each asserter, its overflow leaders and trailers: `None` where it asserts none,
    /// which inherits, and an empty list where it asserts an empty one, which stops that.
    leaders: Vec<Option<Vec<Target>>>,
    trailers: Vec<Option<Vec<Target>>>,
    /// Beside each asserter, its overflow's `target` where it states one (pages 366 and 791),
    /// with the template container that states it, the context a SOM target is evaluated in.
    targets: Vec<Option<(String, Stated)>>,
    /// Beside each asserter, the one it inherits from: the subform set it lies in, or the galley
    /// node of its parent.
    inherits: Vec<Option<usize>>,
}

impl Overflow {
    /// The innermost subform the cut at `y` crosses, which overflows there (page 320).
    fn overflowing(&self, galley: &Galley, y: f64) -> Option<usize> {
        let crosses = |at: usize| {
            galley.footprints.get(at).is_some_and(|extent| {
                // not a repair: `galley` gives every node its reach.
                let reach = galley.reach.get(at).copied().unwrap_or_default();
                extent.y < y - EPSILON && reach > y + EPSILON
            })
        };
        let mut at = galley.root.filter(|&root| crosses(root))?;
        let mut found = None;
        for _ in 0..galley.nodes.len() {
            // not a repair: `overflow` gives every galley node its flag.
            if self.subform.get(at).copied().unwrap_or_default() {
                found = Some(at);
            }
            // A node comes after its parent and before what follows it, so the first in document
            // order is the lowest index.
            let next = galley.crossing(at, y).min();
            match next {
                Some(next) => at = next,
                None => break,
            }
        }
        found
    }

    /// The innermost asserter the cut at `y` crosses in the subform `subform`, the one it
    /// overflows: the subform set whose members lie on both sides of the cut, where there is one,
    /// else the subform itself.
    fn asserting(&self, galley: &Galley, subform: usize, y: f64) -> usize {
        let sets = |member: usize| {
            std::iter::successors(self.inherits.get(member).copied().flatten(), |&at| {
                self.inherits.get(at).copied().flatten()
            })
            .take_while(|&at| at >= galley.nodes.len())
        };
        let members = galley.children.get(subform).map_or(&[][..], Vec::as_slice);
        // Page 280's flow places each member below the one before.
        let below = members.partition_point(|&member| {
            galley
                .footprints
                .get(member)
                .is_some_and(|extent| extent.y < y - EPSILON)
        });
        let above = below.checked_sub(1).and_then(|above| members.get(above));
        // not a repair: a cut with members of no common subform set beside it is the subform's own.
        above
            .zip(members.get(below))
            .and_then(|(&above, &below)| sets(above).find(|&set| sets(below).any(|it| it == set)))
            .unwrap_or(subform)
    }

    /// The overflow target for a cut at `y` (pages 366 and 791): that of the innermost subform the
    /// cut crosses that states one, as page 366's "\[a] layout object may specify that when it
    /// does not fit" has each object that does not fit state where it goes (ADR 8230).
    fn target_at(&self, galley: &Galley, y: f64) -> Option<(&str, Stated)> {
        let subform = self.overflowing(galley, y)?;
        let mut at = self.asserting(galley, subform, y);
        for _ in 0..self.inherits.len() {
            if let Some((target, here)) = self.targets.get(at).and_then(Option::as_ref) {
                return Some((target, *here));
            }
            at = self.inherits.get(at).copied().flatten()?;
        }
        None
    }

    /// Pages 320 and 322–325: the leader or trailer the asserter `from` lays down next — the
    /// first of its own list whose maximum is not spent, else the same of what it inherits, a
    /// level at a time; none where an empty list stops the inheritance.
    fn next(
        &self,
        looks: &Looks,
        spent: &Spent,
        from: usize,
        trailer: bool,
    ) -> Option<(usize, Target)> {
        let lists = if trailer {
            &self.trailers
        } else {
            &self.leaders
        };
        let mut at = Some(from);
        for _ in 0..self.inherits.len() {
            let here = at?;
            looked(looks, 1);
            if let Some(list) = lists.get(here).and_then(Option::as_ref) {
                if list.is_empty() {
                    return None;
                }
                let open = list.iter().inspect(|_| looked(looks, 1)).find(|target| {
                    target
                        .max
                        .is_none_or(|max| spent.of((here, target.template)) < max)
                });
                if let Some(&target) = open {
                    return Some((here, target));
                }
            }
            at = self.inherits.get(here).copied().flatten();
        }
        None
    }

    /// The overflow leader or trailer for a cut at `y`: the next of the subform overflowing
    /// there.
    fn at(&self, galley: &Galley, spent: &Spent, y: f64, trailer: bool) -> Option<Chosen> {
        let subform = self.overflowing(galley, y)?;
        let from = self.asserting(galley, subform, y);
        self.next(&galley.looks, spent, from, trailer)
            .map(|(asserting, target)| (asserting, subform, target))
    }

    /// Page 320: the cut at or above `floor` with room below it for the trailer of the subform
    /// it overflows, and that trailer. The space is reserved in advance, so a cut that needs a
    /// trailer is moved up until the trailer fits under it, which can make an overflow that
    /// would not otherwise have happened (Example 8.40).
    fn cut(
        &self,
        galley: &Galley,
        spent: &Spent,
        root: usize,
        floor: f64,
        cutting: Cutting,
    ) -> (f64, Option<Chosen>) {
        let mut cut = galley.cut(root, floor, cutting);
        for _ in 0..RESERVATIONS {
            let chosen = self.at(galley, spent, cut, true);
            let height = chosen.map_or(0.0, |(_, _, target)| target.height);
            if cut + height <= floor + EPSILON {
                return (cut, chosen);
            }
            cut = galley.cut(root, floor - height, cutting);
        }
        (cut, self.at(galley, spent, cut, true))
    }
}

impl<'a> Run<'a> {
    /// The context a target stated by the Form DOM node `form` is evaluated in (page 360).
    fn scope(&self, form: usize) -> Scope<'a> {
        Scope {
            template: self.template,
            dom: self.dom,
            searches: self.searches,
            form: Some(form),
            // not a repair: every Form DOM node the layout lays down is one of its own, and an
            //   index past the template's names no container, from which a SOM target names
            //   nothing.
            here: self.node(form).map_or(usize::MAX, |node| node.template),
        }
    }

    /// Page 288's start and pages 294–310's pagination: the root subform laid out into its
    /// first page set's content areas, page after page.
    pub(super) fn paginate(&mut self, root: usize) -> Result<(), LayoutError> {
        let set = self
            .form_children(root)
            .find(|&child| self.class_of(child) == Some(Class::PageSet));
        let Some(mut pager) = set.and_then(|set| self.pager(set)) else {
            self.decline(
                root,
                "holds no pageSet with a pageArea, where page 288 starts the layout",
            );
            return Ok(());
        };
        if pager.areas.iter().all(|area| area.contents.is_empty()) {
            // Page 288 places content in a content area; with none, the first page holds its
            // background alone and the content is not laid out.
            if let Some(area) = pager.areas.first() {
                let form = area.form;
                self.decline(form, "holds no contentArea, where page 288 places content");
            }
            pager.sheets.push(Sheet { area: 0 });
            return self.lay_pages(&pager, None, &[], &Pieces::new());
        }
        let galley = self.galley(root)?;
        let mut pieces = Pieces::new();
        let overflow = self.overflow(&galley, &mut pieces)?;
        let events = self.events(&galley, &mut pieces)?;
        pager.room = self.budget.saturating_sub(self.placed);
        let bands = self.bands(&galley, &mut pager, root, events, &overflow);
        self.looked_at = self
            .looked_at
            .saturating_add(galley.looks.get())
            .saturating_add(pager.looks.get());
        let bands = bands?;
        // The last page's termination looks at the galley after the pour's own check.
        self.bounded(&galley.looks)?;
        self.bounded(&pager.looks)?;
        if pager.refused {
            return Err(LayoutError::TooLarge);
        }
        for what in std::mem::take(&mut pager.warned) {
            self.note(root, what, true);
        }
        for what in std::mem::take(&mut pager.declined) {
            self.note(root, what, false);
        }
        self.lay_pages(&pager, Some(&galley), &bands, &pieces)
    }

    /// The page set `root` and those nested in it (page 309) as pagination reads them; `None`
    /// where they hold no page area.
    fn pager(&mut self, root: usize) -> Option<Pager> {
        let template = self.template;
        let mut sets: Vec<Set> = Vec::new();
        let mut areas = Vec::new();
        // Each page set with its parent, read breadth first: a page set's index is its place in
        // the queue, so a nested one's is known when its parent's entries are made.
        let mut queue = vec![(root, None::<usize>)];
        while let Some(&(form, parent)) = queue.get(sets.len()) {
            let set_container = self.node(form).and_then(|n| template.get(n.template))?;
            let strategy = set_container.paging.pagination;
            let at = sets.len();
            let mut members = Vec::new();
            let mut nested = Vec::new();
            let children: Vec<usize> = self.form_children(form).collect();
            for child in children {
                match self.class_of(child) {
                    Some(Class::PageArea) => {}
                    Some(Class::PageSet) => {
                        let ordered = |p: Pagination| p == Pagination::Ordered;
                        let own = self
                            .node(child)
                            .and_then(|n| template.get(n.template))
                            .map(|c| c.paging.pagination);
                        if own.is_some_and(|own| ordered(own) != ordered(strategy)) {
                            self.decline(
                                child,
                                "nests a qualified page set in an ordered one or the reverse, \
                                 which page 310 forbids; it is not entered",
                            );
                        } else {
                            // The queue grows by the nested page sets once this one is read.
                            members.push(Entry::Set(queue.len().saturating_add(nested.len())));
                            nested.push(child);
                        }
                        continue;
                    }
                    _ => continue,
                }
                let Some(area) = self.page_area(child, at) else {
                    continue;
                };
                members.push(Entry::Area(areas.len()));
                areas.push(area);
            }
            sets.push(Set {
                parent,
                members,
                strategy,
                min: set_container.occur.min,
                max: set_container.occur.max,
                count: u32::from(parent.is_none()),
                index: 0,
                yielded: false,
                began: 0,
            });
            queue.extend(nested.iter().map(|&child| (child, Some(at))));
        }
        if areas.is_empty() {
            return None;
        }
        self.limit_boilerplate(&mut sets, &areas, &queue);
        Some(Pager {
            sets,
            active: 0,
            areas,
            boilerplate: 0,
            sheets: Vec::new(),
            room: usize::MAX,
            refused: false,
            entered: (0, BTreeSet::new()),
            warned: Vec::new(),
            declined: Vec::new(),
            looks: Looks::default(),
            most_looks: self.most_looks(),
        })
    }

    /// Page 298: "a pageSet element that contains only pure boilerplate pageArea elements must
    /// not have a value of -1 for its maximum occurrence property", and where one does, the
    /// processor is to warn and take the maximum as 1. What a page set contains is every page
    /// area under it, those of the page sets nested in it with its own (page 309), of those that
    /// may occur at all: one of a maximum of 0 is laid down for no content. `forms` is each page
    /// set's Form DOM node.
    fn limit_boilerplate(
        &mut self,
        sets: &mut [Set],
        areas: &[Area],
        forms: &[(usize, Option<usize>)],
    ) {
        let limits: Vec<Option<u32>> = sets.iter().map(|set| set.max).collect();
        // Whether each page set holds a page area, and one of a content area.
        let mut holds = vec![(false, false); sets.len()];
        // A nested page set comes after the one it lies in, so a walk from the end carries what
        // each holds upward.
        for at in (0..sets.len()).rev() {
            let Some(set) = sets.get_mut(at) else {
                continue;
            };
            let (mut any, mut content) = (false, false);
            for member in &set.members {
                let (some, contents, max) = match *member {
                    Entry::Area(area) => areas.get(area).map_or((false, false, None), |it| {
                        (true, !it.contents.is_empty(), it.max)
                    }),
                    // not a repair: every nested page set has its place in `holds`.
                    Entry::Set(child) => {
                        let (some, contents) = holds.get(child).copied().unwrap_or_default();
                        // The limit this walk gives a page set of boilerplate is no zero.
                        (some, contents, limits.get(child).copied().flatten())
                    }
                };
                any |= some;
                content |= contents && max != Some(0);
            }
            if let Some(held) = holds.get_mut(at) {
                *held = (any, content);
            }
            if set.max.is_some() || content {
                continue;
            }
            set.max = Some(1);
            // The qualified strategies ignore `occur` (page 296), and a page set of no page area
            // lays down nothing to repeat.
            if any
                && set.strategy == Pagination::Ordered
                && let Some(&(form, _)) = forms.get(at)
            {
                self.note(
                    form,
                    "is a page set of no content area with no occurrence limit, which page 298 \
                     forbids; it is laid down once",
                    true,
                );
            }
        }
    }

    /// The page area `child` of the page set `set`, as pagination reads it.
    fn page_area(&mut self, child: usize, set: usize) -> Option<Area> {
        let template = self.template;
        let at = self.node(child).map(|node| node.template)?;
        let container = template.get(at)?;
        let contents: Vec<_> = container
            .members
            .iter()
            .filter_map(|member| match member {
                Member::ContentArea(index) => template.content_area(*index).map(|area| {
                    let model = &area.box_model;
                    // not a repair: `ContentArea::read` has put page 265's inferred size in
                    //   every absent one, so these defaults are never taken.
                    let rect = Rect {
                        x: model.x,
                        y: model.y,
                        w: model.w.unwrap_or_default(),
                        h: model.h.unwrap_or_default(),
                    };
                    (*index, rect, area.id.clone())
                }),
                _ => None,
            })
            .collect();
        let mut max = container.occur.max;
        if contents.is_empty() && max.is_none() {
            // Page 298: a page of pure boilerplate may not repeat without limit; the
            // recommended course is a warning and a maximum of one.
            self.layout.warned.push(Remark {
                object: super::label(container),
                what: "is a page area of no content area with no occurrence limit, which \
                       page 298 forbids; it is laid down once",
            });
            max = Some(1);
        }
        Some(Area {
            form: child,
            template: at,
            set,
            contents,
            min: container.occur.min,
            count: 0,
            max,
            id: container.paging.id.clone(),
            position: container.paging.position,
            parity: container.paging.parity,
            blank: container.paging.blank,
        })
    }

    /// The root subform `root` laid out into `stand_in`, the galley's content area. Page 290
    /// pours only a flowing root into content areas, so only there are breaks taken, and only
    /// there does a tiled member that breaks begin a new line (ADR 8934).
    fn lay_root(&mut self, root: usize, stand_in: usize) -> Result<(), LayoutError> {
        self.breaking = self
            .node(root)
            .and_then(|node| self.template.get(node.template))
            .is_some_and(|container| {
                matches!(Flow::of(&container.box_model.strategy), Ok(Some(_)))
            });
        let laid = self.lay_container(root, stand_in);
        self.breaking = false;
        laid
    }

    /// The root subform `root` laid out into a galley: under a stand-in for a content area at
    /// the origin, every rectangle then made absolute from it.
    fn galley(&mut self, root: usize) -> Result<Galley, LayoutError> {
        let stand_in = self.push(Node {
            source: Source::ContentArea(0),
            parent: None,
            extent: Rect::default(),
            content: Rect::default(),
            visible: true,
            text: Vec::new(),
            border: None,
            figure: None,
            cut: Cut::default(),
            widget: None,
            image: None,
            caption_graphic: None,
            barcode: None,
            turn: None,
        })?;
        self.lay_root(root, stand_in)?;
        let mut nodes = std::mem::take(&mut self.nodes);
        self.reach.clear();
        self.flowing.clear();
        let flows = std::mem::take(&mut self.flows);
        let mut tagged = std::mem::take(&mut self.paragraphs);
        super::absolute(&mut nodes);
        let count = nodes.len();
        let mut children = vec![Vec::new(); nodes.len()];
        for (at, node) in nodes.iter().enumerate() {
            if let Some(list) = node.parent.and_then(|parent| children.get_mut(parent)) {
                list.push(at);
            }
        }
        let composed = super::turn::composed(&nodes);
        let footprints: Vec<Rect> = nodes
            .iter()
            .zip(&composed)
            .map(|(node, matrix)| {
                matrix.map_or(node.extent, |matrix| {
                    super::turn::footprint(node.extent, matrix)
                })
            })
            .collect();
        let mut turned: Vec<Option<usize>> = Vec::with_capacity(nodes.len());
        for (at, (node, matrix)) in nodes.iter().zip(&composed).enumerate() {
            let outer = node
                .parent
                .and_then(|parent| turned.get(parent).copied().flatten());
            // not a repair: a turned node that lies in no turned node is its subtree's outermost.
            turned.push(matrix.map(|_| outer.unwrap_or(at)));
        }
        let reach = reaches(&nodes, &footprints);
        let spans = children
            .iter()
            .map(|members| members_spans(members, &footprints, &reach))
            .collect();
        let lines = nodes
            .iter()
            .enumerate()
            .map(|(at, node)| {
                let lines: Vec<(f64, f64)> = node
                    .text
                    .iter()
                    .map(|run| {
                        let line = self.metrics.line(&run.font);
                        (run.baseline - line.ascent, run.baseline + line.descent)
                    })
                    .collect();
                // not a repair: a node that sets no text has no paragraph.
                Lines::new(&lines, &tagged.remove(&at).unwrap_or_default())
            })
            .collect();
        let flows: Vec<Option<Flow>> = (0..count).map(|at| flows.get(&at).copied()).collect();
        let rules = (0..count)
            .map(|at| {
                let parent = nodes.get(at).and_then(|node| node.parent);
                let in_flow = parent.is_some_and(|p| flows.get(p).copied().flatten().is_some());
                let mut rule = nodes
                    .get(at)
                    .map_or_default(|node| self.rule(node, in_flow, parent == Some(stand_in)));
                // Page 291: nothing in a turned container splits.
                rule.whole |= turned.get(at).copied().flatten().is_some();
                rule
            })
            .collect();
        Ok(Galley {
            root: nodes.iter().position(|node| node.parent == Some(stand_in)),
            nodes,
            children,
            footprints,
            turned,
            reach,
            spans,
            lines,
            flows,
            rules,
            looks: Looks::default(),
        })
    }

    /// How the node `node` may be cut (pages 291–292 and 311–312): `in_flow` where its parent
    /// flows, `root` for the root subform.
    fn rule(&self, node: &Node, in_flow: bool, root: bool) -> Rule {
        match node.source {
            Source::Container { template: at, .. } | Source::Laid(at) => {
                let Some(container) = self.template.get(at) else {
                    return Rule::default();
                };
                let rotated = container.box_model.rotate % 360.0 != 0.0;
                let keep = container.paging.keep;
                let (whole, intact) = match container.class {
                    // Page 291: text splits between lines; a widget does not split.
                    Class::Field => (
                        rotated
                            || !matches!(
                                container.ui.as_ref().map(|(ui, _)| ui.as_str()),
                                None | Some(
                                    "textEdit" | "numericEdit" | "dateTimeEdit" | "passwordEdit"
                                )
                            ),
                        Keeping::None,
                    ),
                    // Page 292: a subform in a positioned container is kept intact unless it
                    // says otherwise. The root subform's container is the content area, which
                    // pages 292 and 296 pour a flowing root across, so it is not.
                    // Page 291: a row of a table is kept in one content area unless it says
                    // otherwise.
                    Class::Subform
                        if matches!(
                            Flow::of(&container.box_model.strategy),
                            Ok(Some(flow)) if flow.row()
                        ) =>
                    {
                        (rotated, Keeping::ContentArea)
                    }
                    Class::Subform => (
                        rotated,
                        if in_flow || root {
                            Keeping::None
                        } else {
                            Keeping::ContentArea
                        },
                    ),
                    Class::ExclGroup | Class::Area => (rotated, Keeping::None),
                    Class::SubformSet | Class::PageArea | Class::PageSet => (true, Keeping::None),
                };
                Rule {
                    whole,
                    // not a repair: page 292's default for the object's context.
                    intact: keep.intact.unwrap_or(intact),
                    next: keep.next,
                    previous: keep.previous,
                }
            }
            Source::Draw(at) => {
                let Some(draw) = self.template.draw(at) else {
                    return Rule::default();
                };
                Rule {
                    // Page 291: a figure and an image never split; text does, between lines.
                    whole: draw.box_model.rotate % 360.0 != 0.0
                        || !matches!(
                            draw.content,
                            Fixed::Empty | Fixed::Text(_) | Fixed::Rich(_) | Fixed::Typed(..)
                        ),
                    // Page 292: a draw is kept in one content area unless it says otherwise.
                    // not a repair: page 292, a draw's default is always `contentArea`.
                    intact: draw.keep.intact.unwrap_or(Keeping::ContentArea),
                    next: draw.keep.next,
                    previous: draw.keep.previous,
                }
            }
            Source::PageArea(_) | Source::ContentArea(_) => Rule::default(),
        }
    }

    /// The galley's overflow leaders and trailers, each laid out once into `pieces`: what each
    /// subform of the galley asserts, and each subform set its members lie in (pages 314 and
    /// 318–325).
    fn overflow(&mut self, galley: &Galley, pieces: &mut Pieces) -> Result<Overflow, LayoutError> {
        let mut overflow = Overflow {
            subform: vec![false; galley.nodes.len()],
            leaders: vec![None; galley.nodes.len()],
            trailers: vec![None; galley.nodes.len()],
            targets: vec![None; galley.nodes.len()],
            inherits: galley.nodes.iter().map(|node| node.parent).collect(),
        };
        // Each subform set met, by its Form DOM node.
        let mut sets: BTreeMap<usize, usize> = BTreeMap::new();
        for (at, node) in galley.nodes.iter().enumerate() {
            let Source::Container { form, .. } = node.source else {
                continue;
            };
            if self.class_of(form) == Some(Class::Subform) {
                if let Some(flag) = overflow.subform.get_mut(at) {
                    *flag = true;
                }
                self.assert(galley, &mut overflow, pieces, at, (form, form))?;
            }
            // The subform sets between this node and its galley parent, innermost first.
            let table = node.parent.and_then(|parent| galley.nodes.get(parent));
            let mut inheriting = at;
            let mut above = self.node(form).and_then(|node| node.parent);
            while let Some(set) = above
                && self.class_of(set) == Some(Class::SubformSet)
            {
                let met = sets.get(&set).copied();
                // not a repair: a subform set not met yet takes the next asserter's number.
                let asserter = met.unwrap_or(overflow.inherits.len());
                if let Some(from) = overflow.inherits.get_mut(inheriting) {
                    *from = Some(asserter);
                }
                if met.is_some() {
                    break;
                }
                sets.insert(set, asserter);
                overflow.leaders.push(None);
                overflow.trailers.push(None);
                overflow.targets.push(None);
                overflow.inherits.push(node.parent);
                let holder = match table.map(|table| table.source) {
                    Some(Source::Container { form, .. }) => form,
                    _ => set,
                };
                self.assert(galley, &mut overflow, pieces, asserter, (set, holder))?;
                inheriting = asserter;
                above = self.node(set).and_then(|node| node.parent);
            }
        }
        Ok(overflow)
    }

    /// What the asserter `at` of `overflow`, the subform or subform set `form`, asserts: its
    /// overflow's leaders and trailers, laid out into `pieces`, and its target. `holder` is the
    /// subform they are laid down in, whose columns a row among them takes where it is a table
    /// (page 332).
    fn assert(
        &mut self,
        galley: &Galley,
        overflow: &mut Overflow,
        pieces: &mut Pieces,
        at: usize,
        (form, holder): (usize, usize),
    ) -> Result<(), LayoutError> {
        let Some(t) = self.node(form).map(|node| node.template) else {
            return Ok(());
        };
        let Some(container) = self.template.get(t) else {
            return Ok(());
        };
        if let Some(target) = overflow.targets.get_mut(at) {
            *target = container
                .paging
                .overflow_target
                .clone()
                .map(|target| (target, Stated { form, template: t }));
        }
        self.leading_table = self.plans.contains_key(&holder).then_some(holder);
        let asserted = &container.paging.overflow;
        for (spec, lists) in [
            (&asserted.leader, &mut overflow.leaders),
            (&asserted.trailer, &mut overflow.trailers),
        ] {
            let Some(spec) = spec else {
                continue;
            };
            let mut list = Vec::new();
            // Page 322: a list of targets, each separated by a single space.
            for target in spec.split(' ').filter(|target| !target.is_empty()) {
                // An instance of the asserting object for each row may name as many again.
                looked(&galley.looks, 1);
                self.bounded(&galley.looks)?;
                let Some(piece) = self.piece_of(form, target) else {
                    continue;
                };
                let height = self.piece(pieces, piece)?;
                let Some(template) = self.node(piece).map(|n| n.template) else {
                    continue;
                };
                let max = self
                    .template
                    .get(template)
                    .filter(|leader| leader.occur.stated)
                    .and_then(|leader| leader.occur.max);
                list.push(Target {
                    form: piece,
                    template,
                    max,
                    height,
                });
            }
            if let Some(slot) = lists.get_mut(at) {
                *slot = Some(list);
            }
        }
        self.leading_table = None;
        Ok(())
    }

    /// The leader or trailer instance `piece` laid out into `pieces` where it is not yet, and
    /// its height.
    fn piece(&mut self, pieces: &mut Pieces, piece: usize) -> Result<f64, LayoutError> {
        if let std::collections::btree_map::Entry::Vacant(vacant) = pieces.entry(piece) {
            vacant.insert(self.lay_piece(piece)?);
        }
        Ok(piece_height(pieces, piece))
    }

    /// The breaks the galley states, in the order of the heights they cut it at: a subform's
    /// before break where it begins and its after break where it ends (page 269), each with its
    /// leader and trailer laid out into `pieces` (pages 314–316).
    ///
    /// A break is taken where every container it lies in, up to the root, flows top to bottom
    /// or is tiled or positioned (ADR 8934). In a tiled flow the member that breaks before, and
    /// the member after one that breaks after, begins a new line ([`Self::flow`]), so a tiled
    /// member's before break cuts at its own top and its after break at the bottom of its line:
    /// page 269 lays the member down in the next content area, where the flow begins again at
    /// its top. Where a positioned member goes is a choice: the cut at its top or bottom, as a
    /// tiled one's. A cut that another member of a tiled or positioned container on the way
    /// crosses would split that member where nothing asked for a split, and is declined by
    /// name, as is a break from inside a table's row.
    fn events(&mut self, galley: &Galley, pieces: &mut Pieces) -> Result<Vec<Event>, LayoutError> {
        let mut events = Vec::new();
        let Some(root) = galley.root else {
            return Ok(events);
        };
        // Whether an event was taken inside a tiled or positioned container, whose events need
        // not come in the order of their heights.
        let mut unordered = false;
        // An explicit stack of (node, whether it is being left, whether breaks are taken in it,
        // whether every container above it flows top to bottom).
        let mut stack = vec![(root, false, true, true)];
        while let Some((at, leaving, chained, downward)) = stack.pop() {
            self.bounded(&galley.looks)?;
            let Some(node) = galley.nodes.get(at) else {
                continue;
            };
            let Source::Container { template: t, form } = node.source else {
                continue;
            };
            let Some(container) = self.template.get(t) else {
                continue;
            };
            let paging = &container.paging;
            let rule = if leaving {
                paging.after.as_ref()
            } else {
                paging.before.as_ref()
            };
            if let Some(rule) = rule.filter(|_| container.class == Class::Subform) {
                if chained {
                    if rule.scripted {
                        self.decline(
                            form,
                            "decides its break by a script at layout time (page 363), which \
                             this layout does not run; the break is taken",
                        );
                    }
                    let mut piece = |spec: Option<&String>| -> Result<_, LayoutError> {
                        let Some(piece) = spec.and_then(|spec| self.piece_of(form, spec)) else {
                            return Ok(None);
                        };
                        let height = self.piece(pieces, piece)?;
                        // The stand-in content area is no holder: a piece of the root's own
                        // break lies in the content area.
                        let holder = node.parent.filter(|&parent| parent != 0);
                        Ok(Some(Piece {
                            form: piece,
                            holder,
                            height,
                        }))
                    };
                    // not a repair: `galley` gives every node its footprint.
                    let extent = galley.footprints.get(at).copied().unwrap_or(node.extent);
                    let y = match (leaving, downward) {
                        (false, _) => extent.y,
                        (true, true) => extent.bottom(),
                        (true, false) => galley.line_bottom(at, extent),
                    };
                    if downward || !galley.crossed(at, y) {
                        let leader = piece(rule.leader.as_ref())?;
                        let trailer = piece(rule.trailer.as_ref())?;
                        unordered |= !downward;
                        events.push(Event {
                            y,
                            rule: rule.clone(),
                            form,
                            before: !leaving,
                            leader,
                            trailer,
                        });
                    } else {
                        self.decline(
                            form,
                            "breaks to a new content area or page from inside a positioned or \
                             tiled container at a height another of its members spans, which \
                             would split that member where nothing asks for a split",
                        );
                    }
                } else {
                    self.decline(
                        form,
                        "breaks to a new content area or page from inside a table's row, whose \
                         cells page 327 lays side by side; this layout does not place it yet",
                    );
                }
            }
            if leaving {
                continue;
            }
            stack.push((at, true, chained, downward));
            let flow = galley.flows.get(at).copied().flatten();
            let in_row = flow.is_some_and(Flow::row);
            let flows_down = flow.is_some_and(Flow::downward);
            for &member in galley
                .children
                .get(at)
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .rev()
            {
                stack.push((member, false, chained && !in_row, downward && flows_down));
            }
        }
        if unordered {
            // A stable sort: events at one height keep the order the layout reaches them in.
            events.sort_by(|a, b| a.y.total_cmp(&b.y));
        }
        Ok(events)
    }

    /// Holds the looks taken at a galley to their bound.
    fn bounded(&self, looks: &Looks) -> Result<(), LayoutError> {
        if looks.get() > self.most_looks() {
            return Err(LayoutError::TooMuchWork);
        }
        Ok(())
    }

    /// How many looks pagination may take at the galley, and as many at the page set tree.
    fn most_looks(&self) -> usize {
        self.budget.saturating_mul(LOOKS_FOR_EACH_NODE)
    }

    /// The galley's stretches, each in the content area it is poured into (pages 290–310), with
    /// the leaders and trailers of breaks and overflows laid down at their edges (pages 314–326).
    fn bands(
        &mut self,
        galley: &Galley,
        pager: &mut Pager,
        root: usize,
        events: Vec<Event>,
        overflow: &Overflow,
    ) -> Result<Vec<Band>, LayoutError> {
        let mut bands = Vec::new();
        let flowing = galley
            .root
            .is_some_and(|at| galley.flows.get(at).copied().flatten().is_some());
        // not a repair: a root out of layout (page 732) places nothing, so the galley ends at zero.
        let end = galley
            .root
            .and_then(|at| galley.reach.get(at))
            .copied()
            .unwrap_or_default()
            .max(0.0);
        let mut events = if flowing { events } else { Vec::new() };
        let slot = self.start(pager, root, &mut events);
        let Some(slot) = slot else {
            return Ok(bands);
        };
        if !flowing {
            // Page 290: only a flowing layout defers or splits; a positioned root is placed on
            // its first content area whatever its height.
            bands.push(Band::plain(slot, 0.0, end));
            return Ok(bands);
        }
        let Some(groot) = galley.root else {
            return Ok(bands);
        };
        let mut pour = Pour {
            slot,
            top: 0.0,
            at: 0.0,
            start: None,
            page: slot.sheet,
            spent: Spent::default(),
        };
        let mut events = events.into_iter().peekable();
        loop {
            self.bounded(&galley.looks)?;
            self.bounded(&pager.looks)?;
            pour.mark();
            let Pour {
                slot,
                top,
                at,
                start,
                ..
            } = pour;
            let space = pager.height(slot) - at - start.map_or(0.0, |piece| piece.height);
            let floor = top + space;
            // A break where the pour stands is taken though what the content area begins with
            // leaves it no room.
            if let Some(event) = events.next_if(|event| event.y <= floor.max(top) + EPSILON) {
                if !self.take_break(galley, pager, &mut bands, overflow, &mut pour, &event) {
                    self.exhausted(root, pager);
                    return Ok(bands);
                }
                continue;
            }
            if end <= floor + EPSILON {
                bands.push(Band {
                    slot,
                    top,
                    bottom: end,
                    at,
                    start,
                    end: None,
                    broke: false,
                });
                break;
            }
            let next_break = events.peek().map(|event| event.y);
            Self::pour_out(
                (self.template, self.dom, self.searches),
                galley,
                pager,
                &mut bands,
                overflow,
                &mut pour,
                (space, end, next_break),
            );
            pour.at = 0.0;
            if pour.top >= end - EPSILON && events.peek().is_none() {
                break;
            }
            let target = overflow.target_at(galley, pour.top);
            let Some(next) = pager.overflow_to(
                slot,
                scoped((self.template, self.dom, self.searches), target),
            ) else {
                self.exhausted(root, pager);
                return Ok(bands);
            };
            pour.slot = next;
        }
        match pager.strategy() {
            // A refusal is the pager's to say, and `paginate`'s to read.
            Pagination::Ordered => {
                pager.finish_ordered();
            }
            Pagination::Simplex | Pagination::Duplex => {
                pour.mark();
                Self::terminate(galley, groot, pager, &mut bands, end, overflow, &pour.spent);
                pager.back();
            }
        }
        Ok(bands)
    }

    /// The cut the pour, standing at `top` in the content area `slot`, makes where `floor` is the
    /// lowest it may: with room above `floor` for its overflow trailer (page 320), and that
    /// trailer. One no lower than `top` says that nothing fits.
    fn cut_in(
        trees: (&Template, &FormDom, &Cell<usize>),
        galley: &Galley,
        pager: &Pager,
        overflow: &Overflow,
        spent: &Spent,
        slot: Slot,
        (top, floor): (f64, f64),
    ) -> (f64, Option<Chosen>) {
        let Some(root) = galley.root else {
            return (floor, None);
        };
        // A `pageArea` keep asks whether the next layout container is on this page, which an
        // overflow target decides, and the target is the overflowing subform's at the cut: the
        // cut is taken by the target at the floor and taken again where its own target differs.
        let same_page =
            |y: f64| pager.overflows_on_page(slot, scoped(trees, overflow.target_at(galley, y)));
        let cut_by =
            |same_page: bool| overflow.cut(galley, spent, root, floor, Cutting { top, same_page });
        let same = same_page(floor);
        let (cut, trailer) = cut_by(same);
        let same_at_cut = same_page(cut);
        if same_at_cut == same {
            (cut, trailer)
        } else {
            cut_by(same_at_cut)
        }
    }

    /// Pours the galley into the content area `pour` is in, which is too short for the rest
    /// of it (pages 290–295 and 318–325): the cut with room for its overflow trailer, else the
    /// boundary overridden — never past the next break — and the next content area's overflow
    /// leader chosen. `space` is what the content area has left, `end` the galley's end.
    fn pour_out(
        trees: (&Template, &FormDom, &Cell<usize>),
        galley: &Galley,
        pager: &mut Pager,
        bands: &mut Vec<Band>,
        overflow: &Overflow,
        pour: &mut Pour,
        (space, end, next_break): (f64, f64, Option<f64>),
    ) {
        let Pour {
            slot,
            top,
            at,
            start,
            ..
        } = *pour;
        let floor = top + space;
        let (mut cut, mut trailer) = Self::cut_in(
            trees,
            galley,
            pager,
            overflow,
            &pour.spent,
            slot,
            (top, floor),
        );
        if cut <= top + EPSILON
            && !Self::next_takes(trees, galley, pager, overflow, pour, (end, next_break))
        {
            cut = Self::overriding(galley, pager, slot, (top, floor, end));
            if let Some(y) = next_break {
                cut = cut.min(y.max(top));
            }
            trailer = overflow.at(galley, &pour.spent, cut, true);
        }
        if cut <= top + EPSILON {
            // Nothing of this content area's share is laid down: what it began with is
            // carried to the next, so that it is not laid down twice.
            bands.push(Band {
                at,
                ..Band::plain(slot, top, top)
            });
        } else {
            let end_piece = pour.spent.spend(trailer);
            bands.push(Band {
                slot,
                top,
                bottom: cut,
                at,
                start,
                end: end_piece,
                broke: false,
            });
            pour.top = cut;
            let leader = overflow.at(galley, &pour.spent, cut, false);
            pour.start = pour.spent.spend(leader);
        }
    }

    /// Takes the break `event` where `pour` is (pages 269–270, 310 and 314–316): the band so
    /// far ended at it with the break's leader, a qualified page set it leaves terminated, and
    /// the pour moved where it goes, to begin with the break's trailer; `false` where the page
    /// sets have no page left for it.
    fn take_break(
        &self,
        galley: &Galley,
        pager: &mut Pager,
        bands: &mut Vec<Band>,
        overflow: &Overflow,
        pour: &mut Pour,
        event: &Event,
    ) -> bool {
        let Some(groot) = galley.root else {
            return false;
        };
        let y = event.y.max(pour.top);
        let band = Band {
            slot: pour.slot,
            top: pour.top,
            bottom: y,
            at: pour.at,
            start: pour.start,
            end: event.leader,
            broke: true,
        };
        // Page 310: a qualified page set left by a break is terminated first.
        let scope = self.scope(event.form);
        let leaves =
            pager.strategy() != Pagination::Ordered && pager.leaves_set(&event.rule, scope);
        if leaves {
            bands.push(band);
            Self::terminate(galley, groot, pager, bands, y, overflow, &pour.spent);
        }
        let Some(next) = pager.break_to(Some(pour.slot), &event.rule, scope) else {
            return false;
        };
        // Page 315: the leader where the break is, the trailer where it goes, even where it
        // goes nowhere.
        let pieces = event.leader.is_some() || event.trailer.is_some();
        let moves = next != pour.slot;
        if !leaves && (moves || pieces) {
            let depth = band.depth() + event.leader.map_or(0.0, |piece| piece.height);
            pour.at = if moves { 0.0 } else { depth };
            bands.push(band);
        } else if leaves {
            pour.at = 0.0;
        }
        if leaves || moves || pieces {
            pour.top = y;
            pour.slot = next;
            pour.start = event.trailer;
        }
        true
    }

    /// Page 296's start: the page the root subform's before break names, else its first subform
    /// child's, which that break is then satisfied by; else the first page. The first subform
    /// child is the first that takes part in layout: a `hidden` or `inactive` one does not
    /// (page 630's `presence`), so neither does its break (ADR 8352). A start break that
    /// names a leader is not satisfied by the start: page 315 lays its leader down in the layout
    /// region before the break, so the layout starts on page 288's first content area and takes
    /// that break as any other.
    fn start(&self, pager: &mut Pager, root: usize, events: &mut Vec<Event>) -> Option<Slot> {
        let first_child = self.form_children(root).find(|&child| {
            self.class_of(child) == Some(Class::Subform)
                && self.node(child).is_some_and(|node| {
                    !matches!(node.presence, Presence::Hidden | Presence::Inactive)
                })
        });
        let starts = |form: usize| {
            self.node(form)
                .and_then(|node| self.template.get(node.template))
                .and_then(|container| container.paging.before.clone())
        };
        // The break that chose the start is satisfied by it: the root's, else the first child's.
        let (start, chose) = match starts(root) {
            Some(rule) => (Some(rule), Some(root)),
            None => (first_child.and_then(starts), first_child),
        };
        if start.as_ref().is_some_and(|rule| rule.leader.is_some()) {
            let first = pager.next_content_page();
            return pager.entering(first);
        }
        if let Some(chose) = chose {
            events.retain(|event| !(event.before && event.form == chose));
        }
        if let (Some(rule), Some(chose)) = (&start, chose) {
            pager.break_to(None, rule, self.scope(chose))
        } else {
            let first = pager.next_content_page();
            pager.entering(first)
        }
    }

    /// Whether the content area `pour` is in, which takes nothing, may be left for the next one:
    /// page 295 refuses "to allow content overflow to result in leaving both the current and next
    /// content areas empty". The next is the one the overflow goes to, by its target where it
    /// states one (page 366), and it takes something where the pour, arriving there with the
    /// leader it carries, would: the rest of the galley to `end`, a break at `next_break`, or a
    /// cut below where the pour stands. A content area that already holds something above a
    /// break is not empty, and is left whatever the next takes, for the pour to ask there.
    fn next_takes(
        trees: (&Template, &FormDom, &Cell<usize>),
        galley: &Galley,
        pager: &mut Pager,
        overflow: &Overflow,
        pour: &Pour,
        (end, next_break): (f64, Option<f64>),
    ) -> bool {
        let top = pour.top;
        let target = scoped(trees, overflow.target_at(galley, top));
        pager
            .ahead(pour.slot, target, |pager, next| {
                let lead = pour.start.map_or(0.0, |piece| piece.height);
                let floor = top + pager.height(next) - lead;
                let cut = || {
                    let spent = &pour.spent;
                    Self::cut_in(trees, galley, pager, overflow, spent, next, (top, floor)).0
                };
                pour.at > EPSILON
                    || end <= floor + EPSILON
                    || next_break.is_some_and(|y| y <= floor + EPSILON)
                    || cut() > top + EPSILON
            })
            // not a repair: with no content area left to go to, this one is the last to hold
            //   anything.
            .unwrap_or(false)
    }

    /// Page 295: the boundaries of the content area `slot` overridden, the lowest cut below `top`
    /// taken and the object running past the content area, whose bottom is `floor`.
    fn overriding(
        galley: &Galley,
        pager: &Pager,
        slot: Slot,
        (top, floor, end): (f64, f64, f64),
    ) -> f64 {
        let Some(root) = galley.root else {
            return end;
        };
        // The cut is monotonic in the height it may reach, so the lowest that makes progress
        // is found by halving: sixty-four halvings reach the resolution of a double.
        let cutting = Cutting {
            top,
            same_page: pager.has_next_content(slot),
        };
        let (mut low, mut high) = (floor, end);
        for _ in 0..64 {
            let middle = low + (high - low) / 2.0;
            if galley.cut(root, middle, cutting) > top + EPSILON {
                high = middle;
            } else {
                low = middle;
            }
            if high - low <= EPSILON {
                break;
            }
        }
        galley.cut(root, high, cutting)
    }

    /// Page 300: the page set's occurrences are exhausted with content left, which is not laid
    /// out; the pages so far are kept.
    fn exhausted(&mut self, root: usize, pager: &mut Pager) {
        for what in std::mem::take(&mut pager.declined) {
            self.note(root, what, false);
        }
        if pager.strategy() == Pagination::Ordered {
            self.note(
                root,
                "has more content than its page set's occurrences hold; page 300 keeps the pages \
                 laid out and lays out no more",
                true,
            );
        }
    }

    /// Pages 306–308's termination of the page set the layout is in, its content ending at
    /// `end`: the last page laid out again on its page area qualified `only` where it is the
    /// set's only page, else `last`. It replaces the page where the content fits; otherwise a
    /// `last` page is laid down blank after it. `spent` is what the overflows have spent, of
    /// which the last page's new layout spends its own again. A page broken within itself is not
    /// laid out again: its breaks are not the new page area's.
    fn terminate(
        galley: &Galley,
        root: usize,
        pager: &mut Pager,
        bands: &mut Vec<Band>,
        end: f64,
        overflow: &Overflow,
        spent: &Spent,
    ) {
        let Some(last) = pager.sheets.len().checked_sub(1) else {
            return;
        };
        let active = pager.active;
        let began = pager.sets.get(active).map_or(0, |set| set.began);
        let current = pager.sheets.get(last).map_or(0, |sheet| sheet.area);
        let find =
            |position| pager.first_area(|area| area.set == active && area.position == position);
        // The bands come in the order of their pages, so the last page's are the last of them.
        let before = bands.partition_point(|band| band.slot.sheet < last);
        // not a repair: `before` is a place among the bands, or their end.
        let on_last = bands.get(before..).unwrap_or_default().to_vec();
        let first = on_last.first().copied();
        let closing = on_last.last().and_then(|band| band.end);
        let broken = on_last
            .iter()
            .rev()
            .skip(1)
            .any(|band| band.broke || band.at > EPSILON)
            || on_last.last().is_some_and(|band| band.at > EPSILON);
        let redo = |area: usize, pager: &Pager| {
            if broken {
                return None;
            }
            let (top, start) = first.map_or((end, None), |band| (band.top, band.start));
            Self::fit(
                galley,
                root,
                pager,
                (overflow, &mut spent.before_page()),
                area,
                last,
                (top, start),
                end,
            )
            .map(|mut redone| {
                if let Some(band) = redone.last_mut() {
                    band.end = closing;
                    band.broke = on_last.last().is_some_and(|band| band.broke);
                }
                redone
            })
        };
        let only =
            find(PagePosition::Only).filter(|_| pager.sheets.len().saturating_sub(began) == 1);
        if let Some(only) = only
            && let Some(redone) = redo(only, pager)
        {
            bands.truncate(before);
            bands.extend(redone);
            if let Some(sheet) = pager.sheets.get_mut(last) {
                sheet.area = only;
            }
            return;
        }
        let Some(final_area) = find(PagePosition::Last) else {
            return;
        };
        let (Some(was), Some(new)) = (pager.areas.get(current), pager.areas.get(final_area)) else {
            return;
        };
        let matches = was.contents.len() == new.contents.len()
            && !matches!(was.position, PagePosition::First | PagePosition::Last);
        let redone = matches.then(|| redo(final_area, pager)).flatten();
        if let Some(redone) = redone {
            bands.truncate(before);
            bands.extend(redone);
            if let Some(sheet) = pager.sheets.get_mut(last) {
                sheet.area = final_area;
            }
        } else {
            pager.lay(final_area);
        }
    }

    /// The galley from `top` to `end` poured into the content areas of the page area `area` as
    /// the page `sheet`, after the piece `start`, where it fits without overriding a boundary;
    /// overflow leaders and trailers laid down and spent as the pour goes.
    #[expect(
        clippy::too_many_arguments,
        reason = "the pour's state, each read once; a struct would name them no better"
    )]
    fn fit(
        galley: &Galley,
        root: usize,
        pager: &Pager,
        (overflow, spent): (&Overflow, &mut Spent),
        area: usize,
        sheet: usize,
        (mut top, mut start): (f64, Option<Piece>),
        end: f64,
    ) -> Option<Vec<Band>> {
        let contents = &pager.areas.get(area)?.contents;
        let mut bands = Vec::new();
        for (content, (_, rect, _)) in contents.iter().enumerate() {
            let slot = Slot { sheet, content };
            let floor = top + rect.h - start.map_or(0.0, |piece| piece.height);
            if end <= floor + EPSILON {
                bands.push(Band {
                    start,
                    ..Band::plain(slot, top, end)
                });
                return Some(bands);
            }
            let cutting = Cutting {
                top,
                same_page: content.saturating_add(1) < contents.len(),
            };
            let (cut, trailer) = overflow.cut(galley, spent, root, floor, cutting);
            // A galley looked at past the bound ends the layout, so what is left of the page is
            // not asked of it.
            if cut <= top + EPSILON || galley.looks.get() > pager.most_looks {
                return None;
            }
            let end_piece = spent.spend(trailer);
            bands.push(Band {
                start,
                end: end_piece,
                ..Band::plain(slot, top, cut)
            });
            top = cut;
            let leader = overflow.at(galley, spent, cut, false);
            start = spent.spend(leader);
        }
        None
    }

    /// Lays out each page `pager` laid down: the page area and its background (page 288), then
    /// each content area and the galley's stretch poured into it, each node moved from the
    /// galley to the page and cut to its stretch, with the leaders and trailers of its edges
    /// (pages 314–326).
    fn lay_pages(
        &mut self,
        pager: &Pager,
        galley: Option<&Galley>,
        bands: &[Band],
        pieces: &Pieces,
    ) -> Result<(), LayoutError> {
        let empty = Vec::new();
        let nodes = galley.map_or(&empty, |galley| &galley.nodes);
        let bounds = bounds(galley, bands);
        // Each node is placed once for each band it crosses, the first within what it was charged
        // when the galley was laid out.
        let room = self
            .budget
            .saturating_sub(self.placed)
            .saturating_add(nodes.len());
        let in_band = match galley {
            Some(galley) => assign(galley, &bounds, room)?,
            None => Vec::new(),
        };
        let mut poured: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
        for (k, band) in bands.iter().enumerate() {
            let slot = (band.slot.sheet, band.slot.content);
            poured.entry(slot).or_default().push(k);
        }
        let mut copied = vec![false; nodes.len()];
        let mut said = BTreeSet::new();
        let mut first_area = true;
        for (index, sheet) in pager.sheets.iter().enumerate() {
            let Some(area) = pager.areas.get(sheet.area) else {
                continue;
            };
            let Some((page, mut placed)) = self.page(area, &mut said)? else {
                continue;
            };
            for (content, &(at, rect, _)) in area.contents.iter().enumerate() {
                if !std::mem::take(&mut first_area) {
                    self.charge()?;
                }
                let area_at = placed.len();
                placed.push(Node {
                    source: Source::ContentArea(at),
                    parent: Some(page),
                    extent: rect,
                    content: rect,
                    visible: true,
                    text: Vec::new(),
                    border: None,
                    figure: None,
                    cut: Cut::default(),
                    widget: None,
                    image: None,
                    caption_graphic: None,
                    barcode: None,
                    turn: None,
                });
                for &k in poured.get(&(index, content)).into_iter().flatten() {
                    let Some(band) = bands.get(k) else {
                        continue;
                    };
                    // not a repair: `bounds` gives every band its bounds.
                    let (lower, upper) = bounds.get(k).copied().unwrap_or_default();
                    let lead = band.start.map_or(0.0, |piece| piece.height);
                    let shift = (rect.x, rect.y + band.at + lead - band.top);
                    let mut moved = BTreeMap::new();
                    for &galley_at in in_band.get(k).into_iter().flatten() {
                        let Some(node) = nodes.get(galley_at) else {
                            continue;
                        };
                        // not a repair: `copied` has a flag for every galley node.
                        if copied.get(galley_at).copied().unwrap_or(true) {
                            self.charge()?;
                        } else if let Some(done) = copied.get_mut(galley_at) {
                            *done = true;
                        }
                        let parent = match node.parent {
                            Some(0) | None => Some(area_at),
                            Some(parent) => moved.get(&parent).copied(),
                        };
                        moved.insert(galley_at, placed.len());
                        // Page 291: a turned container moves whole, nothing in it cut.
                        let turned = galley
                            .and_then(|galley| galley.turned.get(galley_at).copied().flatten())
                            .is_some();
                        let band = if turned {
                            (f64::NEG_INFINITY, f64::INFINITY)
                        } else {
                            (lower, upper)
                        };
                        let mut node = cut_to(node, parent, band, shift);
                        node.source = self.exposed(node.source);
                        placed.push(node);
                    }
                    let edge = Edge {
                        nodes,
                        moved: &moved,
                        area: area_at,
                        x: rect.x,
                        shift: shift.0,
                    };
                    if let Some(piece) = band.start {
                        self.lay_down(&mut placed, pieces, piece, &edge, rect.y + band.at)?;
                    }
                    if let Some(piece) = band.end {
                        let y = rect.y + band.at + lead + (band.bottom - band.top);
                        self.lay_down(&mut placed, pieces, piece, &edge, y)?;
                    }
                }
            }
            self.layout.pages.push(Page { nodes: placed });
        }
        Ok(())
    }

    /// The page of the page area `area`, its background laid out (pages 288 and 780–781), with
    /// the page area's node among its nodes; `None`
    /// where its template container is missing. `said` holds the page areas whose missing medium
    /// was declined already.
    fn page(
        &mut self,
        area: &Area,
        said: &mut BTreeSet<usize>,
    ) -> Result<Option<(usize, Vec<Node>)>, LayoutError> {
        let Some(container) = self.template.get(area.template) else {
            return Ok(None);
        };
        // Pages 780–781: the page is the size of the page area's `medium`. A medium that
        // states no size names its stock only as a key into an XDC file, which no resource
        // carries, so the page keeps no size and says so rather than taking one from a file
        // it does not hold.
        if container.medium.is_none() && said.insert(area.template) {
            self.decline(
                area.form,
                "states no medium size; page 781 keys its stock to an XDC file",
            );
        }
        let sheet_rect = container.medium.map_or_default(|medium| Rect {
            x: 0.0,
            y: 0.0,
            w: medium.width,
            h: medium.height,
        });
        let page = self.push(Node {
            source: Source::PageArea(area.template),
            parent: None,
            extent: sheet_rect,
            content: sheet_rect,
            visible: true,
            text: Vec::new(),
            border: None,
            figure: None,
            cut: Cut::default(),
            widget: None,
            image: None,
            caption_graphic: None,
            barcode: None,
            turn: None,
        })?;
        // Page 288: the page area's own content is the page's background, placed ahead of
        // every other content of the page.
        self.lay_members(area.form, page)?;
        let mut placed = std::mem::take(&mut self.nodes);
        self.reach.clear();
        self.flowing.clear();
        self.flows.clear();
        self.paragraphs.clear();
        super::absolute(&mut placed);
        Ok(Some((page, placed)))
    }

    /// Lays the leader or trailer `piece` down at `y` on the page `placed`, at the left of its
    /// holder's content region — a member of a flow placed at its left edge (page 280) — and
    /// grows the holder's fragment and each it lies in to hold it (pages 315 and 320).
    fn lay_down(
        &mut self,
        placed: &mut Vec<Node>,
        pieces: &Pieces,
        piece: Piece,
        edge: &Edge<'_>,
        y: f64,
    ) -> Result<(), LayoutError> {
        let Some(laid) = pieces.get(&piece.form) else {
            return Ok(());
        };
        let holder = piece.holder.and_then(|at| edge.moved.get(&at).copied());
        let x = piece
            .holder
            .and_then(|at| edge.nodes.get(at))
            .map_or(edge.x, |node| node.content.x + edge.shift);
        let base = placed.len();
        for node in laid {
            self.charge()?;
            self.hold_runs(&node.text);
            let mut node = node.clone();
            // not a repair: page 315 lays a piece with no holder in the content area.
            let parent = holder.unwrap_or(edge.area);
            node.parent = Some(node.parent.map_or(parent, |p| base.saturating_add(p)));
            node.moved_by(x, y);
            node.source = self.exposed(node.source);
            placed.push(node);
        }
        let (top, bottom) = (y, y + piece.height);
        let mut chain = piece.holder;
        for _ in 0..edge.nodes.len() {
            let Some(at) = chain.filter(|&at| at != 0) else {
                break;
            };
            if let Some(node) = edge.moved.get(&at).and_then(|&k| placed.get_mut(k)) {
                for rect in [&mut node.extent, &mut node.content] {
                    let (from, to) = (rect.y.min(top), rect.bottom().max(bottom));
                    rect.y = from;
                    rect.h = to - from;
                }
            }
            chain = edge.nodes.get(at).and_then(|node| node.parent);
        }
        Ok(())
    }

    /// Says `what` of the Form DOM node `form`: a warning where `warned`, else a decline.
    pub(super) fn note(&mut self, form: usize, what: &'static str, warned: bool) {
        let object = self
            .node(form)
            .and_then(|node| self.template.get(node.template))
            .map_or_else(|| "?".to_owned(), super::label);
        let remark = Remark { object, what };
        if warned {
            self.layout.warned.push(remark);
        } else {
            self.layout.declined.push(remark);
        }
    }
}

/// The lowest bottom of each of `nodes` and everything in it, `footprints` beside them.
fn reaches(nodes: &[Node], footprints: &[Rect]) -> Vec<f64> {
    let mut reach: Vec<f64> = footprints.iter().map(|extent| extent.bottom()).collect();
    // A node comes after its parent, so a walk from the end carries each reach upward.
    for at in (0..nodes.len()).rev() {
        let (Some(parent), Some(&own)) = (nodes.get(at).and_then(|n| n.parent), reach.get(at))
        else {
            continue;
        };
        if let Some(above) = reach.get_mut(parent) {
            *above = above.max(own);
        }
    }
    reach
}

/// The heights each of `members` spans, from its top to its reach.
fn members_spans(members: &[usize], footprints: &[Rect], reach: &[f64]) -> Spans {
    Spans::new(members.iter().map(|&member| {
        // not a repair: every node has its footprint and its reach.
        let top = footprints.get(member).map_or(0.0, |extent| extent.y);
        (top, reach.get(member).copied().unwrap_or(top))
    }))
}

/// Each band's bounds: the first is open above, and the last below where it reaches the galley's
/// end, so that what lies past the galley's ends is still placed; a last band that stops short
/// leaves what page 300 does not lay out off the page.
fn bounds(galley: Option<&Galley>, bands: &[Band]) -> Vec<(f64, f64)> {
    // not a repair: with no galley, or a root out of layout (page 732), nothing is placed.
    let end = galley
        .and_then(|galley| galley.root.and_then(|root| galley.reach.get(root)))
        .copied()
        .unwrap_or_default();
    let last = bands.len().saturating_sub(1);
    bands
        .iter()
        .enumerate()
        .map(|(k, band)| {
            let lower = if k == 0 { f64::NEG_INFINITY } else { band.top };
            let open = k == last && band.bottom >= end - EPSILON;
            (lower, if open { f64::INFINITY } else { band.bottom })
        })
        .collect()
}

/// Which nodes of `galley` lie in each band of `bounds`: each that crosses it, with its parents,
/// cut to the band, so that it has one to lie in; a turned container and everything in it in the
/// first band its footprint reaches, whole (page 291). The stand-in content area, node zero, is
/// none. At most `room` nodes are placed, since a form whose members all reach over every page
/// asks for the square of its size.
fn assign(
    galley: &Galley,
    bounds: &[(f64, f64)],
    mut room: usize,
) -> Result<Vec<BTreeSet<usize>>, LayoutError> {
    let mut in_band: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); bounds.len()];
    for (at, node) in galley.nodes.iter().enumerate().skip(1) {
        let turned = galley.turned.get(at).copied().flatten();
        // not a repair: `galley` gives every node its footprint.
        let extent = galley
            .footprints
            .get(turned.unwrap_or(at))
            .copied()
            .unwrap_or(node.extent);
        let (top, bottom) = (extent.y, extent.bottom());
        let first = bounds.partition_point(|&(_, upper)| upper <= top);
        for (k, &(lower, _)) in bounds.iter().enumerate().skip(first) {
            if !(lower < bottom || (extent.h <= 0.0 && lower <= top)) {
                break;
            }
            if turned.is_some() && k > first {
                break;
            }
            let mut next = Some(at);
            while let Some(member) = next.filter(|&m| m != 0) {
                if !in_band.get_mut(k).is_some_and(|set| set.insert(member)) {
                    break;
                }
                room = room.checked_sub(1).ok_or(LayoutError::TooLarge)?;
                next = galley.nodes.get(member).and_then(|node| node.parent);
            }
        }
    }
    Ok(in_band)
}

/// `node` moved from the galley onto a page: its rectangles cut to the band `lower` to `upper`
/// where it crosses a cut (pages 290–294), its lines kept where their baselines lie in the band,
/// then moved by `shift`, under `parent`.
fn cut_to(
    node: &Node,
    parent: Option<usize>,
    (lower, upper): (f64, f64),
    shift: (f64, f64),
) -> Node {
    let clip = |rect: Rect| {
        let top = rect.y.max(lower);
        let bottom = rect.bottom().min(upper).max(top);
        Rect {
            x: rect.x + shift.0,
            y: top + shift.1,
            w: rect.w,
            h: bottom - top,
        }
    };
    Node {
        source: node.source,
        parent,
        turn: node.turn.map(|turn| super::Turn {
            about: (turn.about.0 + shift.0, turn.about.1 + shift.1),
            ..turn
        }),
        extent: clip(node.extent),
        content: clip(node.content),
        visible: node.visible,
        border: node.border.clone(),
        figure: node.figure.clone(),
        // Page 291: a widget and an image never split, so they move whole with their piece.
        widget: node.widget.clone().map(|mut widget| {
            widget.region = moved(widget.region, shift);
            if let Some(check) = &mut widget.check {
                check.region = moved(check.region, shift);
            }
            widget
        }),
        image: node.image.clone().map(|mut image| {
            image.region = moved(image.region, shift);
            image
        }),
        // A caption's image or figure moves whole with its piece, as the node's image does (page
        // 291).
        caption_graphic: node.caption_graphic.clone().map(|mut graphic| {
            *graphic.region_mut() = moved(graphic.region(), shift);
            graphic
        }),
        // Page 291: nor does a barcode.
        barcode: node.barcode.clone().map(|mut barcode| {
            if let Ok(bars) = &mut barcode.symbol {
                for bar in bars {
                    *bar = moved(*bar, shift);
                }
            }
            barcode
        }),
        // A piece's own cut, and a cut an earlier copy of it already carried.
        cut: Cut {
            above: node.cut.above || node.extent.y < lower,
            below: node.cut.below || node.extent.bottom() > upper,
        },
        text: node
            .text
            .iter()
            .filter(|run| run.baseline >= lower && run.baseline < upper)
            .map(|run| {
                let mut run = run.clone();
                run.x += shift.0;
                run.baseline += shift.1;
                run
            })
            .collect(),
    }
}

/// `rect` moved by `shift`.
fn moved(rect: Rect, shift: (f64, f64)) -> Rect {
    Rect {
        x: rect.x + shift.0,
        y: rect.y + shift.1,
        ..rect
    }
}
