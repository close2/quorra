//! ISO/TS 32005:2023 Table 5 as `doc/md/` prints it, beside [`CHILDREN`], the copy the program
//! reads.
//!
//! The clause's sentence is "PDF 1.7 elements and PDF 2.0 elements shall not have child or parent
//! PDF 1.7 elements or PDF 2.0 elements that are not explicitly listed in Table 5", so a pair
//! missing from the copy refuses a document the standard admits, and a pair too many admits one it
//! refuses. The printed table states each relationship twice, once in the Children column of the
//! parent and once in the Parents column of the child, and both columns are read here.

use std::collections::BTreeMap;
use std::path::Path;

use crate::pdfua::containment::{Occ, table::CHILDREN};

/// Table 5's pairs with their occurrences: `(parent, child)` to the legend's own mark.
type Pairs = BTreeMap<(String, String), String>;

/// One column of a part: its marks, and the types they stand beside.
type Column = (Vec<String>, Vec<String>);

/// Table 4's marks, and `c`, which Table 5 prints for `WP` and `Figure` and no legend defines.
const MARKS: [&str; 10] = [
    "0..n", "1..n", "0..1", "1", "‡", "[a]", "[b]", "∅*", "ø*", "c",
];

/// One structure type's part of the printed table, its cells in reading order.
struct Section {
    /// The structure type the part is of.
    of: String,
    /// The Children column.
    children: Column,
    /// The Parents column.
    parents: Column,
}

/// Files a cell's words as marks and types. A cell the conversion merged from two rows holds two
/// marks and the next row none, so the two are paired by their order in the column.
fn file(column: &mut Column, cell: &str) {
    for word in cell
        .replace("content item", "content_item")
        .split_whitespace()
    {
        let word = word.replace('_', " ");
        if MARKS.contains(&word.as_str()) {
            column.0.push(word);
        } else {
            column.1.push(word);
        }
    }
}

/// Table 5 as the converted text of the standard holds it.
struct Printed {
    /// What the Children column lists.
    by_children: Pairs,
    /// What the Parents column lists.
    by_parents: Pairs,
    /// How many `content item` rows the conversion pushed out of the table at a page's foot, where
    /// they name no parent.
    stray_content_items: usize,
}

/// Reads Table 5's two columns.
///
/// The conversion lost `Div`'s name where its part begins, which is the one table of the run with
/// four columns. It also pushed each page's last row out of the table: a row of `Artifact`'s is in
/// the Parents column as well, and `content item`, which has no part of its own, is counted.
fn printed(text: &str) -> Printed {
    let mut sections: Vec<Section> = Vec::new();
    let mut stray_content_items = 0_usize;
    let run = text
        .lines()
        .skip_while(|line| !line.starts_with("Table 5 - Parent-child relationships"))
        .skip(1)
        .take_while(|line| *line != "## Bibliography");
    for line in run.map(str::trim) {
        if line.is_empty() || line.starts_with('#') || line.starts_with("Table 5") {
            continue;
        }
        let Some(row) = line.strip_prefix('|') else {
            if line.ends_with("content item") {
                stray_content_items = stray_content_items.saturating_add(1);
            }
            continue;
        };
        if line.starts_with("|-") || line.contains("Structure Type") {
            continue;
        }
        let cells: Vec<&str> = row
            .trim_end_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        let (of, cells) = match cells.as_slice() {
            [of, rest @ ..] if rest.len() == 4 => (*of, rest),
            rest if rest.len() == 4 => ("Div", rest),
            other => panic!("a row of Table 5 with {} cells: {line}", other.len()),
        };
        if !of.is_empty() && sections.last().is_none_or(|last| last.of != of) {
            sections.push(Section {
                of: of.to_owned(),
                children: Column::default(),
                parents: Column::default(),
            });
        }
        let last = sections.last_mut().expect("the first row names its type");
        file(&mut last.children, cells[0]);
        file(&mut last.children, cells[1]);
        file(&mut last.parents, cells[2]);
        file(&mut last.parents, cells[3]);
    }
    let mut by_children = Pairs::new();
    let mut by_parents = Pairs::new();
    for section in sections {
        let (marks, types) = section.children;
        assert_eq!(marks.len(), types.len(), "{}'s children", section.of);
        for (mark, child) in marks.into_iter().zip(types) {
            by_children.insert((section.of.clone(), child), mark);
        }
        let (marks, types) = section.parents;
        assert_eq!(marks.len(), types.len(), "{}'s parents", section.of);
        for (mark, parent) in marks.into_iter().zip(types) {
            by_parents.insert((parent, section.of.clone()), mark);
        }
    }
    Printed {
        by_children,
        by_parents,
        stray_content_items,
    }
}

/// How [`CHILDREN`] reads one printed mark. pdf-issues #440 agrees `0..n` for the pair printed
/// `c`, and the two notes' cells refer to a type's own description as `‡` does.
fn read_as(mark: &str) -> &'static str {
    match mark {
        "0..n" | "c" => "any",
        "0..1" => "at most one",
        "1" => "one",
        "‡" | "[a]" | "[b]" => "described",
        "∅*" | "ø*" => "never unless grouping",
        other => panic!("a mark CHILDREN has no reading of: {other}"),
    }
}

/// Every pair either column prints is one of [`CHILDREN`], with its occurrence, and every pair of
/// [`CHILDREN`] is in one of the columns. The pairs left are those of a `content item` whose row
/// the conversion pushed out of the table, one for each such row.
#[test]
fn the_copy_of_table_5_is_the_printed_table() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/md/ISO-TS-32005-2023-sponsored.md");
    let text = std::fs::read_to_string(&path)
        .expect("doc/md/ links into the doc/specs submodule; see ADR 5429 and NOTICE section 3");
    let printed = printed(&text);
    let held: BTreeMap<(String, String), &'static str> = CHILDREN
        .iter()
        .flat_map(|(parent, children)| {
            children.iter().map(|(child, occ)| {
                let occ = match occ {
                    Occ::Any => "any",
                    Occ::AtMostOne => "at most one",
                    Occ::One => "one",
                    Occ::Described => "described",
                    Occ::NeverUnlessGrouping => "never unless grouping",
                };
                (((*parent).to_owned(), (*child).to_owned()), occ)
            })
        })
        .collect();
    let differing: Vec<_> = printed
        .by_children
        .iter()
        .chain(&printed.by_parents)
        .filter(|(pair, mark)| held.get(*pair) != Some(&read_as(mark)))
        .collect();
    assert!(
        differing.is_empty(),
        "printed, and read otherwise or not at all: {differing:?}"
    );
    let (content_items, unprinted): (Vec<_>, Vec<_>) = held
        .keys()
        .filter(|pair| {
            !printed.by_children.contains_key(*pair) && !printed.by_parents.contains_key(*pair)
        })
        .partition(|(_, child)| child == "content item");
    assert!(unprinted.is_empty(), "read and not printed: {unprinted:?}");
    assert_eq!(
        content_items.len(),
        printed.stray_content_items,
        "{content_items:?}"
    );
}
