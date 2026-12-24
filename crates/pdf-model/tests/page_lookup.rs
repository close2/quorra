//! Finding a page steps over the pages before it once in a document, and what an earlier lookup
//! noted never changes which page an index names.
//!
//! ISO 32000-2 §7.7.3.1 lets a page tree take any form, and its simplest is one node over every page.
//! §7.7.3.2's `/Count` lets a lookup pass a subtree unread and says nothing of an entry that is a page
//! itself, so what was read of those is noted beside the document (ADR 9985).
//!
//! # Where the expected answers come from
//!
//! A document opened afresh has no notes, so its first lookup is the walk of the tree alone. Every tree
//! below is asked for each index in several orders through one document, and each answer has to be
//! the one a fresh document gives.

#![expect(
    clippy::expect_used,
    reason = "a fixture this file wrote that does not open must fail loudly"
)]

use std::fmt::Write as _;

use pdf_model::Pages;
use pdf_syntax::Document;

/// A document whose object *n* is `objects[n - 1]`, the first its page tree's root.
fn document(objects: &[String]) -> Vec<u8> {
    let mut file = String::from("%PDF-2.0\n");
    for (index, object) in objects.iter().enumerate() {
        let number = index.saturating_add(1);
        // Writing to a `String` cannot fail, here and below.
        let _ = write!(file, "{number} 0 obj\n{object}\nendobj\n");
    }
    let catalog = objects.len().saturating_add(1);
    let _ = write!(
        file,
        "{catalog} 0 obj\n<< /Type /Catalog /Pages 1 0 R >>\nendobj\n\
         trailer\n<< /Root {catalog} 0 R /Size {} >>\n%%EOF\n",
        catalog.saturating_add(1)
    );
    file.into_bytes()
}

fn open(objects: &[String]) -> Document {
    Document::open(document(objects)).expect("the fixture opens")
}

/// A page as wide as `width`, so that its box says which object it is wherever it is found.
fn page(width: usize) -> String {
    format!("<< /Type /Page /MediaBox [0 0 {width} 10] >>")
}

fn node(count: &str, kids: &str) -> String {
    format!("<< /Type /Pages {count} /Kids [{kids}] >>")
}

/// `pages` pages under one node.
fn flat(pages: usize) -> Vec<String> {
    let mut kids = String::new();
    for page in 0..pages {
        let _ = write!(kids, "{} 0 R ", page.saturating_add(2));
    }
    let mut objects = vec![node(&format!("/Count {pages}"), &kids)];
    objects.extend((0..pages).map(|at| page(at.saturating_add(1))));
    objects
}

/// What `pages` answers for `index`: the page's identity and its box.
fn answer(pages: &Pages<'_>, index: usize) -> Option<String> {
    pages
        .get(index)
        .map(|page| format!("{:?} {:?} {:?}", page.id, page.media_box, page.rotate))
}

/// Every index of `objects`' tree, and three past its count, answered as a fresh document answers it,
/// in ascending order, then in descending and in strides.
fn is_answered_as_the_walk_answers(what: &str, objects: &[String]) {
    let asked = Pages::new(&open(objects)).len().saturating_add(3);
    let walked: Vec<_> = (0..asked)
        .map(|index| answer(&Pages::new(&open(objects)), index))
        .collect();
    let ascending: Vec<usize> = (0..asked).collect();
    let descending: Vec<usize> = (0..asked).rev().collect();
    let strides: Vec<usize> = (0..asked)
        .map(|at| at.saturating_mul(5).checked_rem(asked).unwrap_or(0))
        .collect();
    for order in [ascending, descending, strides] {
        let shared = open(objects);
        // Twice, so that the second round is answered from notes alone.
        for &index in order.iter().chain(&order) {
            assert_eq!(
                Some(&answer(&Pages::new(&shared), index)),
                walked.get(index),
                "{what}: page {index} of {asked} asked for in the order {order:?}"
            );
        }
    }
}

/// The finding: with the page before it found, the last page of a flat tree is a few nodes away.
#[test]
fn a_page_beside_one_already_found_is_not_a_walk_of_its_siblings() {
    let document = open(&flat(500));
    let pages = Pages::new(&document);
    assert!(pages.get(498).is_some());
    let before = pages.nodes_visited();
    assert!(Pages::new(&document).get(499).is_some());
    let visited = pages.nodes_visited().saturating_sub(before);
    assert!(
        visited <= 3,
        "the root, the page before and the page itself, and {visited} nodes were visited"
    );
}

/// And every page of it, one after another, is each page read twice at most and the root each time.
#[test]
fn every_page_in_turn_is_not_a_quadratic_walk() {
    let document = open(&flat(300));
    let pages = Pages::new(&document);
    assert!((0..300).all(|index| pages.get(index).is_some()));
    let visited = pages.nodes_visited();
    assert!(visited <= 900, "{visited} nodes were visited for 300 pages");
}

/// The pages before the first are none, so page one still costs the root and itself.
#[test]
fn page_one_reads_no_sibling() {
    let document = open(&flat(500));
    let pages = Pages::new(&document);
    assert!(pages.get(0).is_some());
    assert_eq!(pages.nodes_visited(), 2);
}

#[test]
fn a_flat_tree_and_a_balanced_one_are_answered_as_walked() {
    is_answered_as_the_walk_answers("flat", &flat(23));
    is_answered_as_the_walk_answers(
        "balanced",
        &[
            node("/Count 6", "2 0 R 3 0 R 4 0 R"),
            node("/Count 2", "5 0 R 6 0 R"),
            page(1),
            node("/Count 3", "7 0 R 8 0 R 9 0 R"),
            page(2),
            page(3),
            page(4),
            page(5),
            page(6),
        ],
    );
}

/// `/Count`s that say too much, too little, nothing or nonsense: how many pages a subtree takes off
/// the countdown then depends on the page looked for.
#[test]
fn wrong_counts_are_answered_as_walked() {
    for middle in [
        "/Count 5",
        "/Count 3",
        "/Count 2",
        "/Count 1",
        "/Count 0",
        "/Count -4",
        "/Count (three)",
        "/Count 4294967296",
        "/Count 9223372036854775807",
        "",
    ] {
        for total in [8, 5, 40] {
            is_answered_as_the_walk_answers(
                &format!("{middle} under /Count {total}"),
                &[
                    node(
                        &format!("/Count {total}"),
                        "2 0 R 3 0 R 4 0 R 5 0 R 3 0 R 4 0 R",
                    ),
                    page(1),
                    node(middle, "6 0 R 7 0 R 8 0 R"),
                    page(2),
                    node("/Count 1", "9 0 R 10 0 R"),
                    page(3),
                    page(4),
                    page(5),
                    page(6),
                    page(7),
                ],
            );
        }
    }
}

/// Entries that are no object, no node or no page, a node without children, and a page listed twice.
#[test]
fn entries_that_are_no_page_are_answered_as_walked() {
    is_answered_as_the_walk_answers(
        "no pages among pages",
        &[
            node(
                "/Count 12",
                "2 0 R null 99 0 R 3 0 R 7 4 0 R 2 0 R 5 0 R 6 0 R << /MediaBox [0 0 77 7] >> (x) \
                 7 0 R 3 0 R 8 0 R",
            ),
            page(1),
            page(2),
            "[1 2 3]".to_owned(),
            "<< /Type /Pages /Count 4 >>".to_owned(),
            node("/Count 4", ""),
            page(3),
            "<< /Count 1 /MediaBox [0 0 88 8] >>".to_owned(),
        ],
    );
}

/// A node two parents name closes a cycle beneath one of them and none beneath the other, so what was
/// noted of it at the one place may not be read at the other.
#[test]
fn a_cycle_at_one_place_is_answered_as_walked_at_both() {
    is_answered_as_the_walk_answers(
        "a cycle at one of two places",
        &[
            node("/Count 9", "2 0 R 3 0 R 4 0 R 1 0 R 2 0 R"),
            // 2 holds 3 and 3 holds 2: each is a page tree node of its own under the root.
            node("", "3 0 R 5 0 R"),
            node("", "6 0 R 2 0 R 5 0 R"),
            page(1),
            page(2),
            page(3),
        ],
    );
    is_answered_as_the_walk_answers(
        "a cycle a count passes over",
        &[
            node("/Count 9", "2 0 R 3 0 R 4 0 R 3 0 R"),
            node("/Count 3", "3 0 R 5 0 R"),
            node("/Count 3", "6 0 R 2 0 R 5 0 R"),
            page(1),
            page(2),
            page(3),
        ],
    );
}
