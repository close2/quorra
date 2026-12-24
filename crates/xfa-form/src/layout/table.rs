//! Tables: a `table` subform's rows aligned into columns (XFA 3.3 pages 327–332, ADR 7669).
//!
//! Page 329 gives the algorithm in its order: the cells of each row laid out "with their natural
//! sizes"; each row's cells expanded "vertically to the height of the tallest cell in the row";
//! the rows laid out from top to bottom; and the cells of each column expanded "horizontally to the
//! designated width, or if the width is not specified to the width of the widest cell in the
//! column". A table is therefore laid out twice. The first layout is at natural sizes and is
//! measured into a [`Plan`] — each column's width, and each cell's allotment, its columns' width
//! and its row's height — and then taken back. The second lays the table out again with each cell
//! allotted its plan's size as a fixed `w` and `h` (page 275), so that what a cell holds is laid
//! out within it like any fixed-size object's, and "the visible representation of the object may
//! extend beyond the allotted region" (page 329). A table's plan is kept by its Form DOM node, so
//! a table inside another is measured once, however often the outer one is laid out.
//!
//! What a row is: a member of a table whose own layout is `row` or `rl-row` (page 327); a row in
//! a subform set is the table's member, because a subform set has no box of its own (page 851).
//! Any other member of a table "is laid out in the same place where a row would appear, but it and
//! its contents are not adjusted for alignment in height or width" (page 332). A row anywhere
//! else is declined by name, its cells placed left to right at their natural sizes — except a row
//! laid down as a table's overflow leader or trailer (page 332: "A table subform may employ a row
//! subform as a leader or trailer"), which takes that table's columns so that a repeated header
//! lines up with the rows it heads.
//!
//! Columns: `columnWidths` names them in order, a measurement or `-1`, and a column the list does
//! not reach is `-1` (pages 327 and 844). A cell spans `colSpan` columns, `-1` every column that
//! remains, and a cell after one of those is not displayed (page 330). A `-1` column that only
//! spanning cells reach is "not well-defined and the resulting layout is up to the
//! implementation" (page 331): this one makes it as wide as its widest single-column cell, which
//! is zero where there is none, and warns of it by the table's name.

use std::collections::BTreeMap;

use super::{Flow, Flowed, LayoutError, Remark, Run, Source, Turn};
use crate::template::BoxModel;

/// The most columns one table is given.
///
/// XFA 3.3 states no limit, and a `colSpan` or a `columnWidths` list is the file's to make as large
/// as it likes, so this is a resource bound rather than a reading (principle 3): sixty-five
/// thousand columns are far past any table a page shows. The columns past it are declined, with
/// the cells in them.
const MAX_COLUMNS: usize = 1 << 16;

/// What a table past [`MAX_COLUMNS`] is declined with.
const TOO_MANY_COLUMNS: &str = "spans more columns than the 65 536 a table is given, a resource \
                                bound XFA 3.3 states none of; the cells past them are not laid out";

/// What a table with a column only spanning cells reach is warned of (page 331).
const ONLY_SPANNED: &str = "has a column of no stated width that only spanning cells reach, which \
                            page 331 leaves to the implementation; it is as wide as its widest \
                            single cell, zero where it has none";

/// A table's columns and rows as its first layout measured them (page 329).
#[derive(Debug, Clone, Default)]
pub(super) struct Plan {
    /// Each column's width, left to right.
    columns: Vec<f64>,
    /// Each row's cells, in order: each its allotment, `None` for a cell after one that spans
    /// every remaining column, which is not displayed (page 330).
    rows: Vec<Vec<Option<Cell>>>,
}

impl Plan {
    /// The width of every column together: a row's width, whatever cells it holds, so that a row
    /// short of cells "leaves an empty region on the right of that row" (page 329).
    fn width(&self) -> f64 {
        self.columns.iter().sum()
    }
}

/// A cell's allotment: where its first column begins, from the row's start, and the size it
/// is given — its columns' width and its row's height (page 329).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Cell {
    pub(super) x: f64,
    pub(super) w: f64,
    pub(super) h: f64,
}

impl Cell {
    /// `model` with the allotment as its fixed `w` and `h` (pages 275 and 329). A cell turned a
    /// quarter or three quarters lies across its row (page 286's "adjusted axes"), so its own
    /// width is the row's height and its own height its columns' width.
    pub(super) fn allotted(&self, model: &BoxModel) -> BoxModel {
        let across = matches!(
            Turn::of(model.rotate, (0.0, 0.0)),
            Ok(Some(Turn {
                quarters: 1 | 3,
                ..
            }))
        );
        let (w, h) = if across {
            (self.h, self.w)
        } else {
            (self.w, self.h)
        };
        BoxModel {
            w: Some(w),
            h: Some(h),
            ..model.clone()
        }
    }
}

/// The tables, rows and cells being laid out against a plan, each by its layout node.
#[derive(Debug, Default)]
pub(super) struct Aligning {
    /// Each table being aligned: its plan's key and the next row's index.
    tables: BTreeMap<usize, (usize, usize)>,
    /// Each row being aligned: its plan's key, its index, and the next cell's index.
    rows: BTreeMap<usize, (usize, usize, usize)>,
    /// Each cell's allotment, until its row places it.
    pub(super) cells: BTreeMap<usize, Cell>,
    /// Each aligned row's width, until it closes.
    widths: BTreeMap<usize, f64>,
    /// A row about to be laid alone against the plan of this key.
    lone: Option<usize>,
}

impl Aligning {
    /// The node `at` opened as the table of the Form DOM node `form`: it is aligned where a plan
    /// is held for it.
    pub(super) fn table_opened(&mut self, at: usize, form: usize, plans: &BTreeMap<usize, Plan>) {
        if plans.contains_key(&form) {
            self.tables.insert(at, (form, 0));
        }
    }

    /// The node `at`, a row, opened in `parent`: aligned as its table's next row, or as the row
    /// laid alone that a plan waits for.
    pub(super) fn row_opened(&mut self, at: usize, parent: usize, plans: &BTreeMap<usize, Plan>) {
        let (key, row) = if let Some((key, next)) = self.tables.get_mut(&parent) {
            let row = *next;
            *next = next.saturating_add(1);
            (*key, row)
        } else if let Some(key) = self.lone.take() {
            (key, 0)
        } else {
            return;
        };
        if let Some(plan) = plans.get(&key) {
            self.rows.insert(at, (key, row, 0));
            self.widths.insert(at, plan.width());
        }
    }

    /// What the next object opened in `parent` is allotted: a cell's allotment where `parent` is
    /// a row being aligned.
    pub(super) fn next_cell(&mut self, parent: usize, plans: &BTreeMap<usize, Plan>) -> Next {
        let Some((key, row, next)) = self.rows.get_mut(&parent) else {
            return Next::Free;
        };
        let cell = plans
            .get(key)
            .and_then(|plan| plan.rows.get(*row))
            .and_then(|cells| cells.get(*next))
            .copied();
        *next = next.saturating_add(1);
        match cell {
            Some(Some(cell)) => Next::Allotted(cell),
            Some(None) => Next::Hidden,
            // The second layout opens the cells the first measured, one for one; a cell past them
            // has no allotment and keeps its natural size.
            None => Next::Free,
        }
    }

    /// The node `at` closed: it is no longer a table or a row being aligned.
    pub(super) fn closed(&mut self, at: usize) {
        self.tables.remove(&at);
        self.rows.remove(&at);
    }
}

/// What an object opened in a row is allotted (page 329).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Next {
    /// Nothing: its parent is no row being aligned.
    Free,
    /// Not displayed: it follows a cell that spans every remaining column (page 330).
    Hidden,
    /// Its columns' width and its row's height.
    Allotted(Cell),
}

/// Where the columns a layout aligns to come from.
#[derive(Debug, Clone, Copy)]
pub(super) enum Columns {
    /// The table's own `columnWidths` and cells (pages 327 and 329).
    Own,
    /// The plan of the table, by its Form DOM node, whose leader or trailer this row is
    /// (page 332).
    Of(usize),
}

/// What a first layout changed, so that it can be taken back.
struct Mark {
    nodes: usize,
    declined: usize,
    warned: usize,
    placed: usize,
    text: usize,
    weighed: (usize, usize),
    parent_reach: Option<(f64, f64)>,
}

impl Run<'_> {
    /// Whether the Form DOM node `form` is laid out twice, and against which columns: a table
    /// whose plan is not yet held, or a row laid down as a table's overflow leader or trailer
    /// outside any table.
    pub(super) fn alignment(&self, form: usize, parent: usize) -> Option<Columns> {
        let flow = self
            .node(form)
            .and_then(|node| self.template.get(node.template))
            // not a repair: a layout the grammar does not list is declined where it is laid out
            //   (`Flow::of`), and is neither a table nor a row here.
            .and_then(|container| Flow::of(&container.box_model.strategy).ok().flatten())?;
        if flow == Flow::Table {
            return (!self.plans.contains_key(&form)).then_some(Columns::Own);
        }
        let table = self.leading_table?;
        (flow.row() && !self.flows_as(parent, Flow::Table) && self.plans.contains_key(&table))
            .then_some(Columns::Of(table))
    }

    /// Whether the open node `at` flows by `flow`.
    pub(super) fn flows_as(&self, at: usize, flow: Flow) -> bool {
        self.flowing.get(&at).is_some_and(|(open, _)| *open == flow)
    }

    /// Declines the row `form`, laid out as the node `at` outside a table, by its name, unless it
    /// is laid against a table's columns.
    pub(super) fn row_outside_a_table(&mut self, form: usize, at: usize) {
        if !self.aligning.rows.contains_key(&at) {
            self.decline_as(
                form,
                "lays its content out as a row outside a table, where page 327 lets no row \
                 exist; its cells are placed left to right at their natural sizes",
                false,
            );
        }
    }

    /// Lays out the table or row `form` inside `parent` at its natural sizes, measures it into a
    /// plan by `columns`, takes that layout back, and lays it out again aligned (page 329).
    pub(super) fn lay_aligned(
        &mut self,
        form: usize,
        parent: usize,
        columns: Columns,
    ) -> Result<(), LayoutError> {
        let mark = self.mark(parent);
        self.lay_container_once(form, parent)?;
        if self.nodes.len() == mark.nodes {
            // Out of layout by its presence (page 732): there is nothing to align.
            return Ok(());
        }
        self.looked_at = self
            .looked_at
            .saturating_add(self.nodes.len().saturating_sub(mark.nodes));
        let (plan, warnings) = self.measure_plan(mark.nodes, form, columns);
        self.rewind(&mark, parent);
        for what in warnings {
            self.decline_as(form, what, what == ONLY_SPANNED);
        }
        // One cell may span every column a table is given, and a plan outlives the first layout
        // of every table it lies in, so its columns are counted apart from what that one held.
        self.columns = self.columns.saturating_add(plan.columns.len());
        self.within_text()?;
        self.plans.insert(form, plan);
        if matches!(columns, Columns::Of(_)) {
            self.aligning.lone = Some(form);
        }
        let laid = self.lay_container_once(form, parent);
        self.aligning.lone = None;
        laid
    }

    /// The plan of the table or lone row whose node is `at`, laid out at natural sizes, by
    /// `columns`; and what page 331 leaves to the implementation, to be warned of.
    fn measure_plan(&self, at: usize, form: usize, columns: Columns) -> (Plan, Vec<&'static str>) {
        let stated: Vec<Option<f64>> = match columns {
            Columns::Own => self
                .node(form)
                .and_then(|node| self.template.get(node.template))
                .map_or_default(|table| table.box_model.column_widths.clone()),
            Columns::Of(table) => self
                .plans
                .get(&table)
                .map_or_default(|plan| plan.columns.iter().copied().map(Some).collect()),
        };
        // The members of each node of the table, in order, from one look at each: a row asked for
        // its cells by a look at every later node would cost the table's rows times its nodes. A
        // node comes after its parent, so they are all after it.
        let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (child, node) in self.nodes.iter().enumerate().skip(at.saturating_add(1)) {
            if let Some(parent) = node.parent {
                members.entry(parent).or_default().push(child);
            }
        }
        let children_of = |at: usize| {
            members
                .get(&at)
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .copied()
        };
        let rows: Vec<usize> = match columns {
            Columns::Own => children_of(at).filter(|&row| self.is_row(row)).collect(),
            Columns::Of(_) => vec![at],
        };
        // Each row's cells: natural width, natural height and `colSpan` (page 330).
        let measured: Vec<Vec<(f64, f64, i64)>> = rows
            .iter()
            .map(|&row| {
                children_of(row)
                    .filter_map(|cell| {
                        // Page 286: a turned cell is measured by the box it covers turned.
                        let node = self.nodes.get(cell)?;
                        let natural = node.footprint();
                        Some((natural.w, natural.h, self.col_span(node.source)))
                    })
                    .collect()
            })
            .collect();
        let (columns, count, warnings) = column_widths(&stated, &measured);
        // Where each column begins, and after them where the last ends: a cell's width is the
        // difference of two, whatever its span.
        let mut edges = Vec::with_capacity(columns.len().saturating_add(1));
        edges.push(0.0);
        for width in &columns {
            // not a repair: `edges` holds the first edge before any width is added.
            let last = edges.last().copied().unwrap_or_default();
            edges.push(last + width);
        }
        let rows = measured
            .iter()
            .map(|cells| {
                // Page 329: each row as tall as its tallest cell, of those displayed.
                let placed: Vec<(usize, usize, (f64, f64, i64))> = spans(cells, count).collect();
                let height = placed
                    .iter()
                    .map(|&(_, _, (_, h, _))| h)
                    .fold(0.0, f64::max);
                let mut allotted: Vec<Option<Cell>> = placed
                    .iter()
                    .map(|&(column, span, _)| {
                        // not a repair: `spans` keeps every cell's columns within `edges`.
                        let edge = |at: usize| edges.get(at).copied().unwrap_or_default();
                        Some(Cell {
                            x: edge(column),
                            w: edge(column.saturating_add(span)) - edge(column),
                            h: height,
                        })
                    })
                    .collect();
                allotted.resize(cells.len(), None);
                allotted
            })
            .collect();
        (Plan { columns, rows }, warnings)
    }

    /// Whether the layout node `at` is a row (page 327).
    fn is_row(&self, at: usize) -> bool {
        self.flows.get(&at).is_some_and(|flow| flow.row())
    }

    /// The `colSpan` of what the node copied from `source` is a copy of, one where it states
    /// none (page 330).
    fn col_span(&self, source: Source) -> i64 {
        let model: Option<&BoxModel> = match source {
            Source::Container { template: at, .. } | Source::Laid(at) => {
                self.template.get(at).map(|container| &container.box_model)
            }
            Source::Draw(at) => self.template.draw(at).map(|draw| &draw.box_model),
            Source::PageArea(_) | Source::ContentArea(_) => None,
        };
        // not a repair: page 330, "If colSpan is not supplied the value defaults to 1".
        model.and_then(|model| model.col_span).unwrap_or(1)
    }

    /// `members`, the cells of the row `at` that flows by `flow`, placed in their columns, or
    /// where the row is not aligned, each right of the last at its natural size; the row as wide
    /// as its table and as tall as its tallest cell (page 329).
    pub(super) fn row(&mut self, at: usize, flow: Flow, members: &[usize]) -> Flowed {
        let aligned = self.aligning.widths.remove(&at);
        let mut placed = Vec::with_capacity(members.len());
        let (mut x, mut width, mut height) = (0.0_f64, 0.0_f64, 0.0_f64);
        for &member in members {
            let Some(extent) = self.nodes.get(member).map(super::Node::footprint) else {
                continue;
            };
            let along = self.aligning.cells.remove(&member).map_or(x, |cell| cell.x);
            placed.push((member, along, 0.0));
            x = along + extent.w;
            width = width.max(x);
            height = height.max(extent.h);
        }
        Flowed {
            flow,
            placed,
            // not a repair: a row not aligned is as wide as its cells (page 327's row outside a
            //   table, declined by name).
            width: aligned.unwrap_or(width),
            height,
        }
    }

    /// Marks what a first layout inside `parent` will change.
    fn mark(&self, parent: usize) -> Mark {
        Mark {
            nodes: self.nodes.len(),
            declined: self.layout.declined.len(),
            warned: self.layout.warned.len(),
            placed: self.placed,
            text: self.text,
            weighed: self.weighed,
            parent_reach: self.reach.get(parent).copied(),
        }
    }

    /// Takes back everything laid out inside `parent` since `mark`.
    fn rewind(&mut self, mark: &Mark, parent: usize) {
        let from = mark.nodes;
        self.nodes.truncate(from);
        self.reach.truncate(from);
        if let (Some(reach), Some(was)) = (self.reach.get_mut(parent), mark.parent_reach) {
            *reach = was;
        }
        if let Some((_, members)) = self.flowing.get_mut(&parent) {
            // The members close in document order, so what the first layout added is at the end.
            let kept = members.partition_point(|&member| member < from);
            members.truncate(kept);
        }
        forget(&mut self.flowing, from);
        forget(&mut self.flows, from);
        forget(&mut self.paragraphs, from);
        forget(&mut self.aligning.tables, from);
        forget(&mut self.aligning.rows, from);
        forget(&mut self.aligning.cells, from);
        forget(&mut self.aligning.widths, from);
        self.layout.declined.truncate(mark.declined);
        self.layout.warned.truncate(mark.warned);
        self.placed = mark.placed;
        self.text = mark.text;
        self.weighed = mark.weighed;
    }

    /// Declines, or where `warn` warns of, the Form DOM node `form`'s `what`, by its name.
    fn decline_as(&mut self, form: usize, what: &'static str, warn: bool) {
        let object = self
            .node(form)
            .and_then(|node| self.template.get(node.template))
            .map_or_else(|| "?".to_owned(), super::label);
        let remark = Remark { object, what };
        if warn {
            self.layout.warned.push(remark);
        } else {
            self.layout.declined.push(remark);
        }
    }
}

/// Drops what `kept` holds of the layout nodes from `from` on. Each is taken from the end, so that
/// a form of many tables does not look at every node before a table to take that table back.
fn forget<T>(kept: &mut BTreeMap<usize, T>, from: usize) {
    while let Some(last) = kept.last_entry()
        && *last.key() >= from
    {
        last.remove();
    }
}

/// Each column's width (pages 327, 329 and 331): `stated`, or for a `-1` and a column the list
/// does not reach, its widest single-column cell of `measured` — each row's cells' natural width,
/// height and `colSpan`; with how many columns there are and what is to be said of them.
fn column_widths(
    stated: &[Option<f64>],
    measured: &[Vec<(f64, f64, i64)>],
) -> (Vec<f64>, usize, Vec<&'static str>) {
    // The columns the rows reach, a span counted as at least one; past `MAX_COLUMNS` the rest
    // are declined.
    let wanted = measured
        .iter()
        .map(|cells| {
            cells
                .iter()
                .map(|&(_, _, span)| span.max(1).unsigned_abs())
                .fold(0_u64, u64::saturating_add)
        })
        .max()
        // not a repair: a reach past the platform's word is past `MAX_COLUMNS` as well, and is
        //   declined there; no row reaches no column.
        .map_or(0, |reach| usize::try_from(reach).unwrap_or(usize::MAX))
        .max(stated.len());
    let count = wanted.min(MAX_COLUMNS);
    let mut warnings = Vec::new();
    if wanted > count {
        warnings.push(TOO_MANY_COLUMNS);
    }
    // Page 329: a stated width, or the widest cell that is in that column alone.
    let mut widths: Vec<Option<f64>> = (0..count)
        .map(|column| stated.get(column).copied().flatten())
        .collect();
    let mut single = vec![false; widths.len()];
    // How many spanning cells begin at a column less how many end before it, so that a
    // column's running sum says whether one reaches it, in work linear in the cells.
    let mut spanning = vec![0_i64; widths.len().saturating_add(1)];
    let mut widest = vec![0.0_f64; widths.len()];
    for cells in measured {
        for (column, span, (w, _, _)) in spans(cells, count) {
            if span == 1 {
                if let Some(flag) = single.get_mut(column) {
                    *flag = true;
                }
                if let Some(widest) = widest.get_mut(column) {
                    *widest = widest.max(w);
                }
            } else {
                if let Some(begins) = spanning.get_mut(column) {
                    *begins = begins.saturating_add(1);
                }
                if let Some(ends) = spanning.get_mut(column.saturating_add(span)) {
                    *ends = ends.saturating_sub(1);
                }
            }
        }
    }
    let mut reaching = 0_i64;
    let mut ill_defined = false;
    for (column, width) in widths.iter_mut().enumerate() {
        // not a repair: `spanning` is one longer than `widths`.
        reaching = reaching.saturating_add(spanning.get(column).copied().unwrap_or_default());
        if width.is_some() {
            continue;
        }
        ill_defined |= reaching > 0 && single.get(column) != Some(&true);
        *width = widest.get(column).copied();
    }
    if ill_defined {
        warnings.push(ONLY_SPANNED);
    }
    // not a repair: every column was given its width above.
    let columns = widths.into_iter().map(Option::unwrap_or_default).collect();
    (columns, count, warnings)
}

/// The displayed cells of a row of `cells` in a table of `count` columns: each its first
/// column, the columns it spans, and its measurement. A `-1` spans every column that remains,
/// and the cells after it are not displayed (page 330); a span past the last column ends there.
fn spans(
    cells: &[(f64, f64, i64)],
    count: usize,
) -> impl Iterator<Item = (usize, usize, (f64, f64, i64))> + '_ {
    cells.iter().scan(0_usize, move |column, &cell| {
        if *column >= count {
            return None;
        }
        let remaining = count.saturating_sub(*column);
        // not a repair: page 330's `-1`, and a span held to the columns there are.
        let span = match usize::try_from(cell.2) {
            Ok(span) => span.clamp(1, remaining),
            Err(_) => remaining,
        };
        let first = *column;
        *column = column.saturating_add(span);
        Some((first, span, cell))
    })
}
