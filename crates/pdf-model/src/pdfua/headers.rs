//! Table headers: part 1's `Scope` on every `TH` where `Headers` and `ID` do not determine the
//! table (ISO 14289-1 section 7.5; ADR 4756), and part 2's header cells determined as ISO 32000-2
//! §14.8.5.7 specifies (ISO 14289-2 section 8.2.5.26; ADR 4822).
//!
//! # Part 1
//!
//! ISO 14289-1 section 7.5: "Structure elements of type TH should have a Scope attribute. If the
//! table's structure is not determinable via Headers and IDs, then structure elements of type TH
//! shall have a Scope attribute." The first sentence is a "should" and is not read (ADR 4642). The
//! second is read as ISO 32000-1:2008 Table 349 describes `Headers`: an array of element
//! identifiers, each the identifier of a `TH` element used as a header of the cell. So a table's structure is determinable via `Headers` and IDs
//! where every one of its `TD` cells states `Headers`, and each identifier it lists is the `ID` of
//! one of that table's `TH` cells; a cell stating an empty array has said it has no headers, which
//! determines it too. Where any `TD` is not so determined, each of the table's `TH` states `Scope`.
//!
//! A cell belongs to the innermost `Table` it stands in, so a table inside a cell is read on its
//! own.
//!
//! # Part 2
//!
//! ISO 14289-2 section 8.2.5.26: a table that contains header cells "shall provide sufficient
//! semantic information to accurately determine which table header cells" pertain to other cells,
//! as ISO 32000-2 specifies in the clause on table attributes.
//!
//! Three sentences of §14.8.5.7's Table 384 decide that without asking what a cell means, and
//! they are what [`part_2`] reads:
//!
//! - `Scope` is "\[a] name whose value shall be one of the following: Row, Column, or Both". A
//!   `TH` stating any other value has stated no scope the search can use ([`HeaderBreach::ScopeUndefined`]).
//! - each string of `Headers` "shall be the element identifier … for a TH structure element". An
//!   identifier no `TH` of the document states names no header ([`HeaderBreach::NamesNoHeader`]).
//! - the clause's own last sentence, "the Headers attribute shall be present for all cells to which
//!   a header applies", which its NOTE 4 reads as "if the Headers attribute is used anywhere in the
//!   table, it is required for all cells in the table that have headers". Where a cell of the table
//!   states `Headers`, each `TD` that states none and to which §14.8.4.8.3's search finds a header
//!   is the breach ([`HeaderBreach::HeadersIncomplete`]). Read over data cells: the clause's subject
//!   is which headers pertain to the table's other cells, and a data cell's `Headers` reaches the
//!   headers' own through Table 384's recursion. A table past what the search reads is not passed on
//!   that account: it is said to be unsettled ([`HeaderBreach::Unsettled`]).
//!
//! The sentences about sufficiency — whether an assumed `Scope` is "insufficient to describe the
//! relationship", and whether a scope "cannot describe" every cell — depend on what the table's
//! cells mean, and are not read (ADR 4766).

use std::collections::BTreeSet;

use crate::structure::{Child, HeaderScope, StandardType, TableStack, Tree};
use pdf_syntax::Document;

use super::Unmet;

/// What one open table has shown.
struct Open {
    /// The walk depth of the `Table` element.
    depth: usize,
    /// Each `TH`'s `ID`, where it states one.
    header_ids: BTreeSet<Vec<u8>>,
    /// Whether a `TH` states no `Scope`.
    unscoped: bool,
    /// Each `TD`'s `Headers`, `None` where it states none.
    data: Vec<Option<Vec<Vec<u8>>>>,
}

impl Open {
    fn breached(&self) -> bool {
        let determinable = self.data.iter().all(|headers| {
            headers
                .as_ref()
                .is_some_and(|ids| ids.iter().all(|id| self.header_ids.contains(id)))
        });
        self.unscoped && !determinable
    }
}

/// Section 7.5's `Scope` sentence over part 1's structure tree, reported once.
pub(super) fn headers(document: &Document, unmet: &mut Vec<Unmet>) {
    let Some(tree) = Tree::of(document) else {
        return;
    };
    let mut open: Vec<Open> = Vec::new();
    let mut breached = false;
    for (depth, child) in tree.walk(document).items {
        let Child::Element(element) = child else {
            continue;
        };
        while open.last().is_some_and(|table| table.depth >= depth) {
            if let Some(done) = open.pop() {
                breached |= done.breached();
            }
        }
        match tree.standard_role(document, &element) {
            Some(StandardType::Table) => open.push(Open {
                depth,
                header_ids: BTreeSet::new(),
                unscoped: false,
                data: Vec::new(),
            }),
            Some(StandardType::TableHeader) => {
                if let Some(table) = open.last_mut() {
                    if let Some(id) = document.get_key(&element, "ID").as_string() {
                        table.header_ids.insert(id.to_vec());
                    }
                    table.unscoped |= tree.header_scope(document, &element).is_none();
                }
            }
            Some(StandardType::TableData) => {
                if let Some(table) = open.last_mut() {
                    table.data.push(tree.cell_headers(document, &element));
                }
            }
            _ => {}
        }
    }
    while let Some(done) = open.pop() {
        breached |= done.breached();
    }
    if breached {
        unmet.push(Unmet::HeaderScope);
    }
}

/// What part 2's reading of a table's header cells finds (ISO 14289-2 section 8.2.5.26, ISO 32000-2
/// §14.8.5.7; ADR 4822).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HeaderBreach {
    /// A `TH` states a `Scope` that is not `Row`, `Column` or `Both`.
    #[error("a TH states a Scope other than Row, Column or Both (ISO 32000-2 Table 384)")]
    ScopeUndefined,
    /// A cell's `Headers` lists an identifier that no `TH` states as its `ID`.
    #[error("a cell's Headers names an ID that no TH states (ISO 32000-2 Table 384)")]
    NamesNoHeader,
    /// A table one of whose cells states `Headers` has a `TD` with a header and no `Headers`.
    #[error("uses Headers, and a TD to which a header applies states none (ISO 14289-2 8.2.5.26)")]
    HeadersIncomplete,
    /// A table one of whose cells states `Headers` is too large for this reading to have settled
    /// whether every `TD` with a header states its own. Not a breach that was found: the sentence is
    /// not known to be met, and a claim is not passed on what was not read (ADR 10045).
    #[error(
        "uses Headers and is too large for this program to settle whether each TD with a header \
         states them (ISO 14289-2 8.2.5.26)"
    )]
    Unsettled,
}

/// One cell [`part_2`] placed, by the token it gave [`TableStack::enter`].
struct Cell {
    /// Which table, as [`TableStack::innermost_table`] counts them.
    table: usize,
    /// Whether it is a `TH`.
    header: bool,
    /// Its `Headers`, where it states the entry.
    stated: Option<Vec<Vec<u8>>>,
}

/// Section 8.2.5.26's header sentences over part 2's structure tree, each kind once.
pub(super) fn part_2(document: &Document, unmet: &mut Vec<Unmet>) {
    let Some(tree) = Tree::of(document) else {
        return;
    };
    let mut found = Vec::new();
    let mut stack = TableStack::new();
    let mut cells: Vec<Cell> = Vec::new();
    let mut header_ids: BTreeSet<Vec<u8>> = BTreeSet::new();
    let mut headers_used = false;
    for (depth, child) in tree.walk(document).items {
        let Child::Element(element) = child else {
            continue;
        };
        let kind = tree.standard_role(document, &element);
        let header = kind == Some(StandardType::TableHeader);
        let facts = matches!(
            kind,
            Some(StandardType::TableHeader | StandardType::TableData)
        )
        .then(|| tree.cell_facts(document, &element));
        if header {
            let stated = tree
                .table_attribute(document, &element, "Scope")
                .is_some_and(|value| {
                    value
                        .as_name()
                        .and_then(|name| HeaderScope::read(name.as_bytes()))
                        .is_none()
                });
            if stated && !found.contains(&HeaderBreach::ScopeUndefined) {
                found.push(HeaderBreach::ScopeUndefined);
            }
            if let Some(id) = facts.as_ref().and_then(|facts| facts.id.clone()) {
                header_ids.insert(id);
            }
        }
        let stated = facts.as_ref().and_then(|facts| facts.headers.clone());
        headers_used |= stated.is_some();
        let token = cells.len();
        // not a repair: `enter` asks for the facts only of a cell, and every cell has them read
        //   above, so the default is never what a cell is read as.
        let placed = stack.enter(depth, kind.as_ref(), token, || facts.unwrap_or_default());
        if placed.is_some()
            && let Some(table) = stack.innermost_table()
        {
            cells.push(Cell {
                table,
                header,
                stated,
            });
        }
    }
    if cells.iter().any(|cell| {
        cell.stated
            .iter()
            .flatten()
            .any(|id| !header_ids.contains(id))
    }) {
        found.push(HeaderBreach::NamesNoHeader);
    }
    let using_headers: BTreeSet<usize> = cells
        .iter()
        .filter(|cell| cell.stated.is_some())
        .map(|cell| cell.table)
        .collect();
    let owed = |tokens: Vec<usize>| {
        tokens.into_iter().any(|token| {
            cells.get(token).is_some_and(|cell| {
                !cell.header && cell.stated.is_none() && using_headers.contains(&cell.table)
            })
        })
    };
    let searched = stack.cells_with_a_header();
    if owed(searched.headed) {
        found.push(HeaderBreach::HeadersIncomplete);
    } else if owed(searched.unread) || (headers_used && stack.truncated()) {
        found.push(HeaderBreach::Unsettled);
    }
    unmet.extend(
        found
            .into_iter()
            .map(|breach| Unmet::TableHeaders { breach }),
    );
}
