//! Pagination: a flowing root subform poured into content areas and pages (XFA 3.3 pages
//! 288–314, ADR 7613).
//!
//! The root subform is laid out once, into a *galley* as tall as its content, by the rules the
//! rest of this module places a page with. Page 280 places a flowed member below the one before,
//! so moving the rest of a flow to the next content area moves every later member by the same
//! distance; pagination is therefore a choice of *cuts*, heights in the galley, each the top of
//! what the next content area holds. A cut is where every object it crosses may split (pages
//! 290–294): between the lines of text (page 291), never through a barcode, a figure, an image, a
//! widget or rotated text (page 291), never within a top or bottom margin (page 291), nowhere in
//! an object kept intact (page 292), and inside a container only where every member it crosses
//! agrees — page 294's consensus, the cut creeping upward until none objects. An object that
//! cannot split at the bottom of a content area is moved whole to the next one, which is the cut
//! at its top (page 290). Two siblings that adhere (pages 311–314) cannot be cut apart, so the cut
//! creeps into the first of them.
//!
//! The content areas are taken in document order within a page area (page 294), then pages by
//! the page set's strategy (pages 295–310): `orderedOccurrence` by each page area's and the page
//! set's `occur` (pages 296–302), `simplexPaginated` and `duplexPaginated` by each page area's
//! `pagePosition`, `oddOrEven` and `blankOrNotBlank` (pages 302–308). Breaks (pages 269–270 and
//! 360–363) are cuts made where the subform that states them begins or ends.

use std::collections::{BTreeMap, BTreeSet};

use super::{Flow, LayoutError, Node, Page, Rect, Remark, Run, Source};
use crate::template::{
    Blank, Break, BreakTo, Class, Fixed, Keeping, Member, PagePosition, Pagination, Parity,
};

/// How close two heights are to be one, in points: far below anything a page shows, and far
/// above the rounding of the sums that place the galley's nodes.
const EPSILON: f64 = 1e-6;

/// The most page areas of no content area a qualified page set may choose in a row: after three
/// its state — first or not, odd or even — has repeated, so a fourth would be chosen for ever.
const BOILERPLATE_RUN: usize = 3;

/// The root subform laid out once, as tall as its content: every node's rectangles from the top
/// left of the content area it starts in, and what each says about where it may be cut.
pub(super) struct Galley {
    nodes: Vec<Node>,
    /// Each node's members, in document order.
    children: Vec<Vec<usize>>,
    /// The lowest bottom of a node and everything in it.
    reach: Vec<f64>,
    /// Each node's own lines of text, their tops and bottoms: page 291 splits between them.
    lines: Vec<Vec<(f64, f64)>>,
    /// Each node's flow, `None` where it lays out positioned.
    flows: Vec<Option<Flow>>,
    /// How each node may be cut, by its content and its `keep`.
    rules: Vec<Rule>,
    /// The root subform's node; `None` where its presence keeps it out of layout.
    root: Option<usize>,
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
    /// The highest cut at or above `want` that the node `at`, and everything in it, accepts;
    /// `want` itself where the node lies wholly above or below it. `same_page` says whether the
    /// content area after the cut is on the same page, which a `pageArea` keep allows (pages 292
    /// and 312).
    fn cut(&self, at: usize, want: f64, same_page: bool) -> f64 {
        let Some(node) = self.nodes.get(at) else {
            return want;
        };
        let (top, bottom) = (node.extent.y, node.extent.bottom());
        // not a repair: `galley` gives every node its reach, so the node's own bottom is never
        //   taken.
        let reach = self.reach.get(at).copied().unwrap_or(bottom);
        if want >= reach - EPSILON || want <= top + EPSILON {
            return want;
        }
        if want >= bottom - EPSILON {
            // The node itself fits; only members placed past its extent are crossed.
            return self.members_cut(at, want, same_page);
        }
        // not a repair: `galley` gives every node its rule, so the default is never taken.
        let rule = self.rules.get(at).copied().unwrap_or_default();
        let splits = !rule.whole
            && match rule.intact {
                Keeping::None => true,
                Keeping::ContentArea => false,
                Keeping::PageArea => same_page,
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
            let was = y;
            y = self.lines_cut(at, y);
            y = self.members_cut(at, y, same_page);
            y = self.adhesion_cut(at, y, same_page);
            if was - y <= EPSILON {
                return y;
            }
        }
    }

    /// Page 291: a line of text is not cut through; a cut that would cross one moves to the
    /// bottom of the line above it, the lowest descender, or to the line's top where none is.
    fn lines_cut(&self, at: usize, mut y: f64) -> f64 {
        let Some(lines) = self.lines.get(at) else {
            return y;
        };
        while let Some(&(top, _)) = lines
            .iter()
            .find(|&&(top, bottom)| top < y - EPSILON && y < bottom - EPSILON)
        {
            // not a repair: page 291 splits below a line; with none above, the line's own top.
            y = lines
                .iter()
                .map(|&(_, bottom)| bottom)
                .filter(|&bottom| bottom <= top + EPSILON)
                .reduce(f64::max)
                .unwrap_or(top);
        }
        y
    }

    /// Page 294's consensus: the highest cut every member of `at` accepts at or above `y`.
    fn members_cut(&self, at: usize, mut y: f64, same_page: bool) -> f64 {
        for &member in self.children.get(at).map_or(&[][..], Vec::as_slice) {
            y = y.min(self.cut(member, y, same_page));
        }
        y
    }

    /// Pages 311–314: a cut between two members of a `tb` flow that adhere moves into the first,
    /// so that its last fragment and the next one's first share a content area.
    fn adhesion_cut(&self, at: usize, y: f64, same_page: bool) -> f64 {
        if self.flows.get(at).copied().flatten() != Some(Flow::TopToBottom) {
            return y;
        }
        let members = self.children.get(at).map_or(&[][..], Vec::as_slice);
        for pair in members.windows(2) {
            let &[first, second] = pair else {
                continue;
            };
            let (Some(above), Some(below)) = (self.nodes.get(first), self.nodes.get(second)) else {
                continue;
            };
            let boundary = above.extent.bottom();
            let between = y >= boundary - EPSILON && y <= below.extent.y + EPSILON;
            if between && self.adhere(first, second, same_page) {
                return self.cut(first, boundary - 2.0 * EPSILON, same_page);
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

/// A page area of the page set, as pagination reads it.
#[derive(Debug, Clone)]
struct Area {
    /// Its Form DOM node, whose members are the page's background.
    form: usize,
    /// Its template container.
    template: usize,
    /// Its content areas: each one's index and its rectangle on the page.
    contents: Vec<(usize, Rect, Option<String>)>,
    min: u32,
    /// Its occurrence limit; `None` for no limit.
    max: Option<u32>,
    /// Its instances in the page set's current instance (pages 298–302).
    count: u32,
    id: Option<String>,
    position: PagePosition,
    parity: Parity,
    blank: Blank,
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

/// A stretch of the galley poured into one content area: from `top` to `bottom`.
#[derive(Debug, Clone, Copy)]
struct Band {
    slot: Slot,
    top: f64,
    bottom: f64,
}

/// A break the galley states: where, what, and whose.
struct Event {
    y: f64,
    rule: Break,
    form: usize,
    before: bool,
}

/// The pages of one page set, chosen as content needs them (pages 294–310).
#[derive(Debug, Clone)]
struct Pager {
    strategy: Pagination,
    areas: Vec<Area>,
    set_min: u32,
    set_max: Option<u32>,
    /// The ordered strategy's place: the page set's instances begun, and the page area it is in
    /// (pages 298–302).
    sets: u32,
    index: usize,
    /// Page areas of no content area chosen in a row by a qualified strategy.
    boilerplate: usize,
    sheets: Vec<Sheet>,
    /// What was said, with the page each is on; drained into the layout's remarks.
    warned: Vec<&'static str>,
    declined: Vec<&'static str>,
}

impl Pager {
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
        let area = match self.strategy {
            Pagination::Ordered => self.ordered(),
            Pagination::Simplex | Pagination::Duplex => self.qualified(blank),
        }?;
        Some(self.lay(area))
    }

    /// Adds a page of the page area `area`.
    fn lay(&mut self, area: usize) -> usize {
        self.sheets.push(Sheet { area });
        self.sheets.len().saturating_sub(1)
    }

    /// Pages 298–300: the current page area while its maximum allows another instance, else the
    /// next page area, else a new instance of the page set while its own maximum allows.
    fn ordered(&mut self) -> Option<usize> {
        let mut renewed = false;
        loop {
            if let Some(area) = self.areas.get_mut(self.index) {
                if area.max.is_none_or(|max| area.count < max) {
                    area.count = area.count.saturating_add(1);
                    return Some(self.index);
                }
                self.index = self.index.saturating_add(1);
                continue;
            }
            // Every page area of this instance is used up. A new instance that yields no page
            // would be renewed for ever, so one renewal without a page ends it.
            if renewed || self.set_max.is_some_and(|max| self.sets >= max) {
                return None;
            }
            renewed = true;
            self.renew();
        }
    }

    /// Begins a new instance of the page set (page 299).
    fn renew(&mut self) {
        self.sets = self.sets.saturating_add(1);
        self.index = 0;
        self.areas.iter_mut().for_each(|area| area.count = 0);
    }

    /// Page 301: each page area from `from` to before `to` laid down as often as its minimum
    /// asks beyond what it has, with no content.
    fn pad(&mut self, from: usize, to: usize) {
        for at in from..to.min(self.areas.len()) {
            let Some(area) = self.areas.get_mut(at) else {
                continue;
            };
            let missing = area.min.saturating_sub(area.count);
            area.count = area.count.max(area.min);
            for _ in 0..missing {
                self.lay(at);
            }
        }
    }

    /// Pages 302–304: the first page area in document order whose qualifications match the
    /// layout state — first page of the set or not, odd or even surface, filler page or not.
    /// `last` and `only` are left to termination (page 306).
    fn qualified(&mut self, blank: bool) -> Option<usize> {
        let first = self.sheets.is_empty();
        // Page 303: simplex is always a front surface; the surface count starts at one.
        let odd = self.strategy == Pagination::Simplex || self.sheets.len().is_multiple_of(2);
        let found = self.areas.iter().position(|area| {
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
            position && parity && filler
        });
        let Some(found) = found else {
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

    /// A new page of the page area `area`, as a break to it asks (page 360): by the ordered
    /// strategy forward through the page set, padding what it passes to its minimum, or in a new
    /// instance of the set; by a qualified one, the page area itself (page 310).
    fn page_of(&mut self, area: usize) -> Option<usize> {
        if self.strategy != Pagination::Ordered {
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
            return Some(self.lay(area));
        }
        let (max, count) = self.areas.get(area).map(|it| (it.max, it.count))?;
        let ahead = area > self.index || (area == self.index && max.is_none_or(|max| count < max));
        if !ahead {
            self.pad(self.index, self.areas.len());
            if self.set_max.is_some_and(|max| self.sets >= max) {
                return None;
            }
            self.renew();
        }
        self.pad(self.index, area);
        self.index = area;
        let it = self.areas.get_mut(area)?;
        if max.is_some_and(|max| it.count >= max) {
            return None;
        }
        it.count = it.count.saturating_add(1);
        Some(self.lay(area))
    }

    /// Page 301: the ordered strategy's minimums met once content runs out — the page areas
    /// left in this instance of the set, then further instances while the set's own minimum
    /// asks for them.
    fn finish_ordered(&mut self) {
        self.pad(self.index, self.areas.len());
        while self.sets < self.set_min {
            self.renew();
            self.pad(0, self.areas.len());
        }
    }

    /// The page area and content area a break's target names, by `#` and an XML ID (page 360).
    fn target(&mut self, rule: &Break) -> Option<(usize, Option<usize>)> {
        let target = rule.target.as_deref()?;
        let Some(id) = target.strip_prefix('#') else {
            self.declined.push(
                "names its break target by a SOM expression (page 360), which this layout does \
                 not evaluate; the next content area or page is taken",
            );
            return None;
        };
        let found = self.areas.iter().enumerate().find_map(|(at, area)| {
            if rule.to == BreakTo::PageArea && area.id.as_deref() == Some(id) {
                return Some((at, None));
            }
            let content = area
                .contents
                .iter()
                .position(|(_, _, own)| own.as_deref() == Some(id));
            content
                .filter(|_| rule.to == BreakTo::ContentArea)
                .map(|content| (at, Some(content)))
        });
        if found.is_none() {
            self.warned.push(
                "names a break target that is no page area or content area of its type (page \
                 361); the next content area or page is taken",
            );
        }
        found
    }

    /// Where `rule` sends the layout from `slot` (`None` before the first page): pages 269–270,
    /// 305 and 360–363.
    fn break_to(&mut self, slot: Option<Slot>, rule: &Break) -> Option<Slot> {
        let current = slot.and_then(|slot| self.sheets.get(slot.sheet).map(|it| (slot, it.area)));
        match (rule.to, self.target(rule)) {
            (BreakTo::ContentArea | BreakTo::PageArea, Some((area, content))) => {
                // not a repair: page 361 takes a page area's first content area.
                let content = content.unwrap_or_default();
                if let Some((slot, on)) = current
                    && on == area
                {
                    // Page 634: without `startNew` the content area or page it is in already
                    // satisfies a target it is an instance of; page 269 takes an unused content
                    // area of the same page before a new page.
                    let here = rule.to == BreakTo::PageArea || content == slot.content;
                    if here && !rule.start_new {
                        return Some(slot);
                    }
                    if rule.to == BreakTo::ContentArea && content > slot.content {
                        return Some(Slot {
                            sheet: slot.sheet,
                            content,
                        });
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

impl Run<'_> {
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
            return self.lay_pages(&pager, None, &[]);
        }
        let galley = self.galley(root)?;
        let bands = self.bands(&galley, &mut pager, root);
        for what in std::mem::take(&mut pager.warned) {
            self.note(root, what, true);
        }
        for what in std::mem::take(&mut pager.declined) {
            self.note(root, what, false);
        }
        self.lay_pages(&pager, Some(&galley), &bands)
    }

    /// The page set `set`'s page areas as pagination reads them; `None` where it has none.
    fn pager(&mut self, set: usize) -> Option<Pager> {
        let template = self.template;
        let set_container = self.form.get(set).and_then(|n| template.get(n.template))?;
        let children: Vec<usize> = self.form_children(set).collect();
        let mut areas = Vec::new();
        for child in children {
            match self.class_of(child) {
                Some(Class::PageArea) => {}
                Some(Class::PageSet) => {
                    self.decline(
                        child,
                        "nests a page set in a page set (pages 309–311), which this layout \
                         does not enter",
                    );
                    continue;
                }
                _ => continue,
            }
            let Some(at) = self.form.get(child).map(|node| node.template) else {
                continue;
            };
            let Some(container) = template.get(at) else {
                continue;
            };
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
            areas.push(Area {
                form: child,
                template: at,
                contents,
                min: container.occur.min,
                count: 0,
                max,
                id: container.paging.id.clone(),
                position: container.paging.position,
                parity: container.paging.parity,
                blank: container.paging.blank,
            });
        }
        if areas.is_empty() {
            return None;
        }
        let mut set_max = set_container.occur.max;
        if set_max.is_none() && areas.iter().all(|area| area.contents.is_empty()) {
            set_max = Some(1);
        }
        // Page 296: a qualified strategy ignores the occurrences, which only `ordered` reads.
        let strategy = set_container.paging.pagination;
        Some(Pager {
            strategy,
            areas,
            set_min: set_container.occur.min,
            set_max,
            sets: 1,
            index: 0,
            boilerplate: 0,
            sheets: Vec::new(),
            warned: Vec::new(),
            declined: Vec::new(),
        })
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
        })?;
        self.lay_container(root, stand_in)?;
        let mut nodes = std::mem::take(&mut self.nodes);
        self.reach.clear();
        self.flowing.clear();
        let flows = std::mem::take(&mut self.flows);
        super::absolute(&mut nodes);
        let count = nodes.len();
        let mut children = vec![Vec::new(); nodes.len()];
        for (at, node) in nodes.iter().enumerate() {
            if let Some(list) = node.parent.and_then(|parent| children.get_mut(parent)) {
                list.push(at);
            }
        }
        let mut reach: Vec<f64> = nodes.iter().map(|node| node.extent.bottom()).collect();
        // A node comes after its parent, so a walk from the end carries each reach upward.
        for at in (0..count).rev() {
            let (Some(parent), Some(&own)) = (nodes.get(at).and_then(|n| n.parent), reach.get(at))
            else {
                continue;
            };
            if let Some(above) = reach.get_mut(parent) {
                *above = above.max(own);
            }
        }
        let lines = nodes
            .iter()
            .map(|node| {
                node.text
                    .iter()
                    .map(|run| {
                        let line = self.metrics.line(&run.font);
                        (run.baseline - line.ascent, run.baseline + line.descent)
                    })
                    .collect()
            })
            .collect();
        let flows: Vec<Option<Flow>> = (0..count).map(|at| flows.get(&at).copied()).collect();
        let rules = (0..count)
            .map(|at| {
                let parent = nodes.get(at).and_then(|node| node.parent);
                let in_flow = parent.is_some_and(|p| flows.get(p).copied().flatten().is_some());
                nodes
                    .get(at)
                    .map_or_default(|node| self.rule(node, in_flow, parent == Some(stand_in)))
            })
            .collect();
        Ok(Galley {
            root: nodes.iter().position(|node| node.parent == Some(stand_in)),
            nodes,
            children,
            reach,
            lines,
            flows,
            rules,
        })
    }

    /// How the node `node` may be cut (pages 291–292 and 311–312): `in_flow` where its parent
    /// flows, `root` for the root subform.
    fn rule(&self, node: &Node, in_flow: bool, root: bool) -> Rule {
        match node.source {
            Source::Container { template: at, .. } => {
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
                            Fixed::Empty | Fixed::Text(_) | Fixed::Typed(..)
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

    /// The breaks the galley states, in the order the layout reaches them: a subform's before
    /// break where it begins and its after break where it ends (page 269). A break is taken
    /// where every container it lies in flows top to bottom from the root; one stated inside a
    /// positioned or tiled container is declined by name.
    fn events(&mut self, galley: &Galley) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(root) = galley.root else {
            return events;
        };
        // An explicit stack of (node, whether it is being left, whether breaks are taken in it).
        let mut stack = vec![(root, false, true)];
        while let Some((at, leaving, chained)) = stack.pop() {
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
                    if rule.leader_or_trailer {
                        self.decline(
                            form,
                            "names a break leader or trailer (pages 314–316), which this \
                             layout does not place",
                        );
                    }
                    events.push(Event {
                        y: if leaving {
                            node.extent.bottom()
                        } else {
                            node.extent.y
                        },
                        rule: rule.clone(),
                        form,
                        before: !leaving,
                    });
                } else {
                    self.decline(
                        form,
                        "breaks to a new content area or page from inside a positioned or \
                         tiled container, which this layout does not place yet",
                    );
                }
            }
            if leaving {
                continue;
            }
            stack.push((at, true, chained));
            let flows_down = galley.flows.get(at).copied().flatten() == Some(Flow::TopToBottom);
            for &member in galley
                .children
                .get(at)
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .rev()
            {
                stack.push((member, false, chained && flows_down));
            }
        }
        events
    }

    /// The galley's stretches, each in the content area it is poured into (pages 290–310).
    fn bands(&mut self, galley: &Galley, pager: &mut Pager, root: usize) -> Vec<Band> {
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
        let mut events = if flowing {
            self.events(galley)
        } else {
            Vec::new()
        };
        let slot = self.start(pager, root, &mut events);
        let Some(mut slot) = slot else {
            return bands;
        };
        if !flowing {
            // Page 290: only a flowing layout defers or splits; a positioned root is placed on
            // its first content area whatever its height.
            bands.push(Band {
                slot,
                top: 0.0,
                bottom: end,
            });
            return bands;
        }
        let Some(groot) = galley.root else {
            return bands;
        };
        let mut top = 0.0;
        let mut events = events.into_iter().peekable();
        loop {
            let floor = top + pager.height(slot);
            if let Some(event) = events.next_if(|event| event.y <= floor + EPSILON) {
                let y = event.y.max(top);
                let Some(next) = pager.break_to(Some(slot), &event.rule) else {
                    self.exhausted(root, pager);
                    return bands;
                };
                if next != slot {
                    bands.push(Band {
                        slot,
                        top,
                        bottom: y,
                    });
                    top = y;
                    slot = next;
                }
                continue;
            }
            if end <= floor + EPSILON {
                bands.push(Band {
                    slot,
                    top,
                    bottom: end,
                });
                break;
            }
            let mut cut = galley.cut(groot, floor, pager.has_next_content(slot));
            if cut <= top + EPSILON {
                cut = Self::overriding(galley, pager, slot, top, end);
                if let Some(event) = events.peek() {
                    cut = cut.min(event.y.max(top));
                }
            }
            bands.push(Band {
                slot,
                top,
                bottom: cut,
            });
            top = cut;
            if top >= end - EPSILON && events.peek().is_none() {
                break;
            }
            let Some(next) = pager.next_slot(slot) else {
                self.exhausted(root, pager);
                return bands;
            };
            slot = next;
        }
        match pager.strategy {
            Pagination::Ordered => pager.finish_ordered(),
            Pagination::Simplex | Pagination::Duplex => {
                Self::terminate(galley, groot, pager, &mut bands, end);
            }
        }
        bands
    }

    /// Page 296's start: the page the root subform's before break names, else its first subform
    /// child's, which that break is then satisfied by; else the first page.
    fn start(&self, pager: &mut Pager, root: usize, events: &mut Vec<Event>) -> Option<Slot> {
        let first_child = self
            .form_children(root)
            .find(|&child| self.class_of(child) == Some(Class::Subform));
        let starts = |form: usize| {
            self.form
                .get(form)
                .and_then(|node| self.template.get(node.template))
                .and_then(|container| container.paging.before.clone())
        };
        // The break that chose the start is satisfied by it: the root's, else the first child's.
        let (start, chose) = match starts(root) {
            Some(rule) => (Some(rule), Some(root)),
            None => (first_child.and_then(starts), first_child),
        };
        if let Some(chose) = chose {
            events.retain(|event| !(event.before && event.form == chose));
        }
        match &start {
            Some(rule) => pager.break_to(None, rule),
            None => pager.next_content_page(),
        }
    }

    /// Page 295: where nothing fits the empty content area at `top`, the next content area is
    /// left to take it if it would; otherwise the boundaries are overridden and the lowest cut
    /// below `top` is taken, the object running past the content area.
    fn overriding(galley: &Galley, pager: &Pager, slot: Slot, top: f64, end: f64) -> f64 {
        let Some(root) = galley.root else {
            return end;
        };
        let mut ahead = pager.clone();
        if let Some(next) = ahead.next_slot(slot) {
            let floor = top + ahead.height(next);
            let fits = end <= floor + EPSILON
                || galley.cut(root, floor, ahead.has_next_content(next)) > top + EPSILON;
            if fits {
                return top;
            }
        }
        // The cut is monotonic in the height it may reach, so the lowest that makes progress
        // is found by halving: sixty-four halvings reach the resolution of a double.
        let same = pager.has_next_content(slot);
        let (mut low, mut high) = (top + pager.height(slot), end);
        for _ in 0..64 {
            let middle = low + (high - low) / 2.0;
            if galley.cut(root, middle, same) > top + EPSILON {
                high = middle;
            } else {
                low = middle;
            }
            if high - low <= EPSILON {
                break;
            }
        }
        galley.cut(root, high, same)
    }

    /// Page 300: the page set's occurrences are exhausted with content left, which is not laid
    /// out; the pages so far are kept.
    fn exhausted(&mut self, root: usize, pager: &mut Pager) {
        for what in std::mem::take(&mut pager.declined) {
            self.note(root, what, false);
        }
        if pager.strategy == Pagination::Ordered {
            self.note(
                root,
                "has more content than its page set's occurrences hold; page 300 keeps the pages \
                 laid out and lays out no more",
                true,
            );
        }
    }

    /// Pages 306–308's termination: the last page laid out again on the page area qualified
    /// `only` where it is the set's only page, else `last`. It replaces the page where the
    /// content fits; otherwise a `last` page is laid down blank after it.
    fn terminate(galley: &Galley, root: usize, pager: &mut Pager, bands: &mut Vec<Band>, end: f64) {
        let Some(last) = pager.sheets.len().checked_sub(1) else {
            return;
        };
        let current = pager.sheets.get(last).map_or(0, |sheet| sheet.area);
        let find = |position| {
            pager
                .areas
                .iter()
                .position(|area| area.position == position)
        };
        let top = bands
            .iter()
            .find(|band| band.slot.sheet == last)
            .map_or(end, |band| band.top);
        let only = find(PagePosition::Only).filter(|_| pager.sheets.len() == 1);
        if let Some(only) = only
            && let Some(redone) = Self::fit(galley, root, pager, only, last, top, end)
        {
            bands.retain(|band| band.slot.sheet != last);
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
        let redone = matches
            .then(|| Self::fit(galley, root, pager, final_area, last, top, end))
            .flatten();
        if let Some(redone) = redone {
            bands.retain(|band| band.slot.sheet != last);
            bands.extend(redone);
            if let Some(sheet) = pager.sheets.get_mut(last) {
                sheet.area = final_area;
            }
        } else {
            pager.lay(final_area);
        }
    }

    /// The galley from `top` to `end` poured into the content areas of the page area `area` as
    /// the page `sheet`, where it fits without overriding a boundary.
    fn fit(
        galley: &Galley,
        root: usize,
        pager: &Pager,
        area: usize,
        sheet: usize,
        mut top: f64,
        end: f64,
    ) -> Option<Vec<Band>> {
        let contents = &pager.areas.get(area)?.contents;
        let mut bands = Vec::new();
        for (content, (_, rect, _)) in contents.iter().enumerate() {
            let slot = Slot { sheet, content };
            let floor = top + rect.h;
            if end <= floor + EPSILON {
                bands.push(Band {
                    slot,
                    top,
                    bottom: end,
                });
                return Some(bands);
            }
            let cut = galley.cut(root, floor, content.saturating_add(1) < contents.len());
            if cut <= top + EPSILON {
                return None;
            }
            bands.push(Band {
                slot,
                top,
                bottom: cut,
            });
            top = cut;
        }
        None
    }

    /// Lays out each page `pager` laid down: the page area and its background (page 288), then
    /// each content area and the galley's stretch poured into it, each node moved from the
    /// galley to the page and cut to its stretch.
    fn lay_pages(
        &mut self,
        pager: &Pager,
        galley: Option<&Galley>,
        bands: &[Band],
    ) -> Result<(), LayoutError> {
        let empty = Vec::new();
        let nodes = galley.map_or(&empty, |galley| &galley.nodes);
        let bounds = bounds(galley, bands);
        let in_band = assign(nodes, &bounds);
        let mut copied = vec![false; nodes.len()];
        let mut said = BTreeSet::new();
        let mut first_area = true;
        for (index, sheet) in pager.sheets.iter().enumerate() {
            let Some(area) = pager.areas.get(sheet.area) else {
                continue;
            };
            let Some(container) = self.template.get(area.template) else {
                continue;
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
            })?;
            // Page 288: the page area's own content is the page's background, placed ahead of
            // every other content of the page.
            self.lay_members(area.form, page)?;
            let mut placed = std::mem::take(&mut self.nodes);
            self.reach.clear();
            self.flowing.clear();
            self.flows.clear();
            super::absolute(&mut placed);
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
                });
                let slot = Slot {
                    sheet: index,
                    content,
                };
                for (k, band) in bands.iter().enumerate() {
                    if band.slot != slot {
                        continue;
                    }
                    // not a repair: `bounds` gives every band its bounds.
                    let (lower, upper) = bounds.get(k).copied().unwrap_or_default();
                    let shift = (rect.x, rect.y - if k == 0 { 0.0 } else { band.top });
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
                        placed.push(cut_to(node, parent, (lower, upper), shift));
                    }
                }
            }
            self.layout.pages.push(Page { nodes: placed });
        }
        Ok(())
    }

    /// Says `what` of the Form DOM node `form`: a warning where `warned`, else a decline.
    fn note(&mut self, form: usize, what: &'static str, warned: bool) {
        let object = self
            .form
            .get(form)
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

/// Which galley nodes lie in each band of `bounds`: each that crosses it, with its parents, cut
/// to the band, so that it has one to lie in. The stand-in content area, node zero, is none.
fn assign(nodes: &[Node], bounds: &[(f64, f64)]) -> Vec<BTreeSet<usize>> {
    let mut in_band: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); bounds.len()];
    for (at, node) in nodes.iter().enumerate().skip(1) {
        let (top, bottom) = (node.extent.y, node.extent.bottom());
        let first = bounds.partition_point(|&(_, upper)| upper <= top);
        for (k, &(lower, _)) in bounds.iter().enumerate().skip(first) {
            if !(lower < bottom || (node.extent.h <= 0.0 && lower <= top)) {
                break;
            }
            let mut next = Some(at);
            while let Some(member) = next.filter(|&m| m != 0) {
                if !in_band.get_mut(k).is_some_and(|set| set.insert(member)) {
                    break;
                }
                next = nodes.get(member).and_then(|node| node.parent);
            }
        }
    }
    in_band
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
        extent: clip(node.extent),
        content: clip(node.content),
        visible: node.visible,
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
